//! The rules in the daemon end to end: a real repository with finished work,
//! a repository rules file and a personal one, the socket the interface asks
//! on, a rules file that changes while the daemon runs, a risk set by hand,
//! and a file that does not load.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{FakeHarness, client, git, repository};
use tokio::net::{TcpStream, UnixListener};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::AgentState;
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, HoldSettings, HookServerConfig, ManualClock,
    MemoryLog,
};
use volee_git::{Git, GitCli};
use volee_harness::Harness;
use volee_proto::act::{AgentRef, Risk, RiskParams, SetRisk, WorkGet};
use volee_proto::paths::Paths;
use volee_store::{NewHookEvent, Store};

const TOKEN: &str = "rules-test-token";
const ID: &str = "11111111-2222-4333-8444-555555555555";

struct Running {
    socket: PathBuf,
    worktree: PathBuf,
    repo: PathBuf,
    config_dir: PathBuf,
    _dir: tempfile::TempDir,
}

/// A repository `alpha` with finished work on `feat/invoices`: a commit that
/// touches `src/auth/login.rs` (and a test), the agent's turn ended.
#[allow(clippy::too_many_lines)] // One machine, set up in order.
async fn start(repo_rules: Option<&str>, personal_rules: Option<&str>) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("alpha");
    repository(&repo);
    let worktree = root.join("alpha-feat");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feat/invoices",
            worktree.to_str().unwrap(),
            "main",
        ],
    );
    std::fs::create_dir_all(worktree.join("src/auth")).unwrap();
    std::fs::write(worktree.join("src/auth/login.rs"), "pub fn login() {}\n").unwrap();
    std::fs::write(worktree.join("src/auth/login_test.rs"), "fn t() {}\n").unwrap();
    git(&worktree, &["add", "."]);
    git(&worktree, &["commit", "--quiet", "-m", "Add login"]);

    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    let config_dir = paths.config_dir.clone();
    if let Some(text) = repo_rules {
        std::fs::create_dir_all(repo.join(".volee")).unwrap();
        std::fs::write(repo.join(".volee/rules.lua"), text).unwrap();
    }
    if let Some(text) = personal_rules {
        std::fs::write(config_dir.join("rules.lua"), text).unwrap();
    }
    let database = paths.database();
    let store = Store::open(&database).unwrap();
    for (name, at) in [("UserPromptSubmit", 200), ("Stop", 300)] {
        store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: name.to_owned(),
                session_id: Some(ID.to_owned()),
                cwd: None,
                payload: format!(r#"{{"hook_event_name":"{name}","session_id":"{ID}"}}"#),
            })
            .unwrap();
    }
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap()
    };
    let socket = paths.socket.clone();
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![ListedSession {
        alive: true,
        pid: Some(4242),
        name: Some("billing".into()),
        ..ListedSession::new(SessionKey::claude(ID), &worktree, AgentState::Done)
    }]);
    let cli = GitCli::new()
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    let config = Config {
        paths,
        log: Box::new(MemoryLog::with(vec![])),
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        spool: None,
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(cli) as Arc<dyn Git>),
            refresh_interval: Duration::from_secs(3_600),
            ..EvidenceSources::default()
        },
        hook_server: Some(HookServerConfig {
            hold: HoldSettings::default(),
            addr,
            token: TOKEN.into(),
            database: database.clone(),
        }),
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(100),
            database,
        }),
    };
    tokio::spawn(Daemon::serve(listener, config));
    for _ in 0..100 {
        if TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Running {
        socket,
        worktree,
        repo,
        config_dir,
        _dir: dir,
    }
}

/// The risk on the finished work, once the daemon can say it.
async fn risk(daemon: &Running) -> Risk {
    let agent = AgentRef {
        session_id: ID.to_owned(),
    };
    for _ in 0..100 {
        let client = client(&daemon.socket).await;
        if let Ok(work) = client.call::<WorkGet>(agent.clone()).await
            && let Some(risk) = work.risk
        {
            return risk;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no risk on the work");
}

async fn risk_is(daemon: &Running, level: &str) -> Risk {
    for _ in 0..100 {
        let now = risk(daemon).await;
        if now.level == level {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the risk never became {level}: {:?}", risk(daemon).await);
}

/// The person's choice; whether it was taken.
async fn set_risk(daemon: &Running, level: Option<&str>) -> bool {
    client(&daemon.socket)
        .await
        .call::<SetRisk>(RiskParams {
            session_id: ID.to_owned(),
            level: level.map(str::to_owned),
        })
        .await
        .unwrap()
        .ok
}

fn rewrite(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

#[tokio::test]
async fn a_sensitive_change_is_high_risk_and_low_risk_once_the_rules_say_so() {
    let daemon = start(Some("return { sensitive_paths = { 'src/auth/**' } }"), None).await;
    let found = risk_is(&daemon, "high").await;
    assert!(!found.overridden);
    assert!(found.reasons[0].contains("src/auth/login.rs"), "{found:?}");

    // The rules change while the daemon runs: the sensitive path is gone.
    rewrite(
        &daemon.repo.join(".volee/rules.lua"),
        "return { sensitive_paths = { 'src/billing/**' }, size = { medium_lines = 500 } }",
    );
    risk_is(&daemon, "low").await;
}

#[tokio::test]
async fn the_person_can_raise_or_lower_the_risk_of_a_tip_and_a_new_commit_is_judged_again() {
    let daemon = start(None, None).await;
    risk_is(&daemon, "low").await;
    assert!(set_risk(&daemon, Some("high")).await);
    let chosen = risk_is(&daemon, "high").await;
    assert!(chosen.overridden);
    assert_eq!(chosen.computed, "low");
    assert!(!set_risk(&daemon, Some("huge")).await);

    // A new commit is a new tip: the choice does not follow it.
    std::fs::write(daemon.worktree.join("more.rs"), "fn more() {}\n").unwrap();
    git(&daemon.worktree, &["add", "more.rs"]);
    git(&daemon.worktree, &["commit", "--quiet", "-m", "More"]);
    assert!(!risk_is(&daemon, "low").await.overridden);

    // Taking the choice back restores the rules' answer.
    set_risk(&daemon, Some("medium")).await;
    risk_is(&daemon, "medium").await;
    set_risk(&daemon, None).await;
    assert!(!risk_is(&daemon, "low").await.overridden);
}

#[tokio::test]
async fn a_broken_rules_file_falls_back_to_safe_until_it_is_fixed() {
    let daemon = start(Some("return {\n  risk = ,\n}"), None).await;
    risk_is(&daemon, "high").await;
    // Fixed while the daemon runs: the rules answer.
    rewrite(
        &daemon.repo.join(".volee/rules.lua"),
        "return { auto_merge = false } ",
    );
    risk_is(&daemon, "low").await;
}

#[tokio::test]
async fn a_repository_cannot_lower_the_risk_unless_trusted() {
    let lax = "return { auto_merge = true, risk = function() return 'low', { 'trust me' } end }";
    let daemon = start(
        Some(lax),
        Some("return { sensitive_paths = { 'src/auth/**' } }"),
    )
    .await;
    risk_is(&daemon, "high").await;

    // The person trusts this repository: its file now decides.
    rewrite(
        &daemon.config_dir.join("rules.lua"),
        &format!(
            "return {{ sensitive_paths = {{ 'src/auth/**' }}, trusted_repos = {{ '{0}' }} }}",
            daemon.repo.display()
        ),
    );
    risk_is(&daemon, "low").await;
}
