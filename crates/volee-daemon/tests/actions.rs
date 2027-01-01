//! The actions on a finished change end to end: a real daemon, the socket the
//! interface acts on, real repositories, a fake session socket and a fake
//! `claude` program.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener as StdUnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{FakeHarness, TRIES, client, git, repository, snapshot};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::AgentState;
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, FixSources, HoldSettings, HookServerConfig,
    ManualClock, UiFiles,
};
use volee_git::{Git, GitCli};
use volee_harness::Harness;
use volee_proto::act::{
    Acted, AgentRef, Aside, Decide, DecideParams, Decision, EditorCommand, EditorParams, Fix,
    FixParams, JournalLine, JournalList, JournalParams, ListWorktrees, Merge, MergeParams, RunIn,
    SetAside, TidyWorktree, UiSettings, WorkGet, WorkView, WorktreeList, WorktreeRow,
    WorktreesList, WorktreesSetAside, WorktreesTidy,
};
use volee_proto::change::{
    Approve, ApproveBack, ApproveBackParams, ApproveParams, Tree, TreeParams,
};
use volee_proto::methods::{Empty, Shutdown, ViewAgents, ViewParams};
use volee_proto::paths::Paths;
use volee_proto::records::{
    CloseMissionParams, FailedParams, LaunchRecord, NewBranch, RecordsClose, RecordsCloseMission,
    RecordsPut,
};
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};
use volee_proto::trees::{
    DeliverParams, LiveLooking, Looking, MissionDeliver, MissionRelease, MissionSeat,
    ReleaseParams, ReleaseStep,
};
use volee_proto::ui::Place;
use volee_proto::work::{ActionRef, DoneParams, MissionDone};
use volee_store::{NewHookEvent, Store};

const TOKEN: &str = "actions-test-token";
const ID: &str = "11111111-2222-4333-8444-555555555555";
/// The fake session's process id: the first process of the machine, which
/// always exists, so that the daemon's check that the process exists (it
/// re-reads liveness when it sends a fix request) finds it. Not this process:
/// its calls would be the agent's own, not the person's (ADR 0031).
fn pid() -> u32 {
    1
}

struct Options<'a> {
    personal_rules: Option<&'a str>,
    alive: bool,
}

struct Running {
    addr: SocketAddr,
    socket: PathBuf,
    worktree: PathBuf,
    repo: PathBuf,
    sockets: PathBuf,
    projects: PathBuf,
    root: PathBuf,
    harness: Arc<FakeHarness>,
    _dir: tempfile::TempDir,
}

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A repository `alpha` (no remote) with finished work on `feat/invoices`
/// (docs only, one commit), the agent's turn ended.
async fn start(options: Options<'_>) -> Running {
    // A delivery the fake session confirms must never be judged late.
    start_confirming(options, Duration::from_secs(60)).await
}

/// `start`, saying how long the daemon waits for the agent to show a message.
async fn start_confirming(options: Options<'_>, confirm_within: Duration) -> Running {
    start_with(options, confirm_within, |_| ()).await
}

/// `start`, with other sources: `change` says which.
#[allow(clippy::too_many_lines)]
async fn start_with(
    options: Options<'_>,
    confirm_within: Duration,
    change: impl FnOnce(&mut EvidenceSources),
) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("alpha");
    repository(&repo);
    // The merge commit needs an identity, and CI machines have none.
    git(&repo, &["config", "user.name", "t"]);
    git(&repo, &["config", "user.email", "t@t"]);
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
    std::fs::create_dir_all(worktree.join("docs")).unwrap();
    std::fs::write(worktree.join("docs/guide.md"), "# Guide\nline two\n").unwrap();
    git(&worktree, &["add", "."]);
    git(&worktree, &["commit", "--quiet", "-m", "Add the guide"]);

    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    // Short socket directory: a Unix socket path is limited in length.
    let sockets = root.join("s");
    std::fs::create_dir_all(&sockets).unwrap();
    let projects = root.join("projects");
    std::fs::create_dir_all(projects.join("p")).unwrap();
    std::fs::write(projects.join("p").join(format!("{ID}.jsonl")), "").unwrap();
    if let Some(text) = options.personal_rules {
        let text = text.replace("{REPO}", &repo.to_string_lossy());
        std::fs::write(paths.config_dir.join("rules.lua"), text).unwrap();
    }
    let database = paths.database();
    let store = Store::open(&database).unwrap();
    // A volee of this version ran here: its automatic review is settled, and the
    // events below are not those of an older install that keeps it on.
    store.keep("settings", r#"{"review_off":true}"#).unwrap();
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
    let socket = paths.socket.clone();
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap()
    };
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![ListedSession {
        alive: options.alive,
        pid: options.alive.then(pid),
        name: Some("billing".into()),
        ..ListedSession::new(SessionKey::claude(ID), &worktree, AgentState::Done)
    }]);
    // A fake `claude`: answers `agents --json --all` with the session (with
    // its process only when it is alive), and records the arguments of any
    // other call.
    let fake_claude = root.join("fake-claude.sh");
    let listing = if options.alive {
        format!(r#"[{{"sessionId":"{ID}","pid":{}}}]"#, pid())
    } else {
        format!(r#"[{{"sessionId":"{ID}"}}]"#)
    };
    script(
        &fake_claude,
        &format!(
            "if [ \"$1\" = agents ]; then printf '%s' '{listing}'; exit 0; fi\n\
             for a in \"$@\"; do printf '%s\\n' \"$a\" >> '{}'; done",
            root.join("claude-args.log").display()
        ),
    );
    let mut settings = volee_config::Config::default();
    settings.review.enabled = false;
    settings.repos.insert(
        "alpha".to_owned(),
        volee_config::Repo {
            path: repo.clone(),
            base: None,
            merge: None,
            versions: None,
            check: None,
        },
    );
    settings.claude.command = fake_claude.to_string_lossy().into_owned();
    let cli = GitCli::new()
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    let mut config = Config {
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(cli) as Arc<dyn Git>),
            settings,
            fix: FixSources {
                socket_dir: Some(sockets.clone()),
                projects: Some(projects.clone()),
                confirm_within: Some(confirm_within),
            },
            ui: UiFiles {
                roles_file: Some(paths.state_dir.join("roles.json")),
                projects: Some(projects.clone()),
                ..UiFiles::default()
            },
            callers: common::typed,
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
        paths,
    };
    change(&mut config.evidence);
    tokio::spawn(Daemon::serve(listener, config));
    for _ in 0..TRIES {
        if TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Running {
        addr,
        socket,
        worktree,
        repo,
        sockets,
        projects,
        root,
        harness,
        _dir: dir,
    }
}

/// One hook request, as Claude Code sends it.
async fn request(addr: SocketAddr, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let payload = body.map(Value::to_string).unwrap_or_default();
    let message = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {TOKEN}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(message.as_bytes()).await.unwrap();
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(60), stream.read_to_string(&mut answer))
        .await
        .unwrap()
        .unwrap();
    let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
    let (_, body) = answer.split_once("\r\n\r\n").unwrap();
    let json = body
        .find(['{', '['])
        .and_then(|from| body.rfind(['}', ']']).map(|to| &body[from..=to]))
        .unwrap_or("null");
    (status, serde_json::from_str(json).unwrap_or(Value::Null))
}

/// Waits until the interface shows the agent's work as finished, with its
/// diff and its risk.
async fn finished_work(daemon: &Running) -> WorkView {
    for _ in 0..TRIES {
        if snapshot(&daemon.socket)
            .await
            .agents
            .iter()
            .any(|a| a.finished)
        {
            let work = read_work(daemon).await;
            if work.risk.is_some() {
                return work;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no finished work");
}

/// The work of the session, running or not.
async fn read_work(daemon: &Running) -> WorkView {
    for _ in 0..TRIES {
        let client = client(&daemon.socket).await;
        let agent = AgentRef {
            session_id: ID.to_owned(),
        };
        if let Ok(work) = client.call::<WorkGet>(agent).await
            && !work.files.is_empty()
        {
            return work;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no work to read");
}

/// Merges the commit on the screen into the base it names.
async fn merge(daemon: &Running) -> Acted {
    let work = read_work(daemon).await;
    client(&daemon.socket)
        .await
        .call::<Merge>(MergeParams {
            session_id: ID.to_owned(),
            tip: work.tip.unwrap(),
            base: work.base,
            ..MergeParams::default()
        })
        .await
        .unwrap()
}

async fn ask_fix(daemon: &Running, text: &str) -> Acted {
    client(&daemon.socket)
        .await
        .call::<Fix>(FixParams {
            session_id: ID.to_owned(),
            text: text.to_owned(),
        })
        .await
        .unwrap()
}

async fn journal(daemon: &Running) -> Vec<JournalLine> {
    let params = JournalParams {
        before: None,
        limit: 50,
    };
    let client = client(&daemon.socket).await;
    client.call::<JournalList>(params).await.unwrap().entries
}

fn rev(dir: &Path, name: &str) -> String {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(["rev-parse", name])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[tokio::test]
async fn one_key_merges_locally_with_evidence_a_journal_entry_and_the_work_is_done() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    let done = merge(&daemon).await;
    assert!(done.ok, "{}", done.message);
    assert!(done.message.contains("Evidence"), "{}", done.message);
    assert!(
        daemon.repo.join("docs/guide.md").is_file(),
        "main has the work"
    );
    let entries = journal(&daemon).await;
    assert_eq!(entries[0].kind, "merge");
    assert!(entries[0].ok && !entries[0].automatic);
    // Nothing is left to read: the branch is merged.
    for _ in 0..TRIES {
        if !snapshot(&daemon.socket)
            .await
            .agents
            .iter()
            .any(|a| a.finished)
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the work still waits after the merge");
}

/// The person merges, and closes volee in the same second.
#[tokio::test]
async fn a_merge_goes_to_its_end_when_the_one_who_asked_leaves() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    let work = read_work(&daemon).await;
    let asked = MergeParams {
        session_id: ID.to_owned(),
        tip: work.tip.unwrap(),
        base: work.base,
        ..MergeParams::default()
    };
    common::ask_and_leave::<Merge>(&daemon.socket, asked).await;
    let mut said = Vec::new();
    for _ in 0..TRIES {
        said = journal(&daemon).await;
        if said.iter().any(|entry| entry.kind == "left") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for kind in ["left", "merge"] {
        assert!(said.iter().any(|e| e.kind == kind && e.ok), "{said:?}");
    }
    assert!(daemon.repo.join("docs/guide.md").is_file());
}

/// The daemon stops before what was asked is done.
#[tokio::test]
async fn what_the_stop_cuts_is_in_the_journal() {
    let slow = |evidence: &mut EvidenceSources| {
        evidence.callers = |pid| {
            std::thread::sleep(Duration::from_secs(8));
            common::typed(pid)
        };
    };
    let options = Options {
        personal_rules: None,
        alive: true,
    };
    let daemon = start_with(options, Duration::from_secs(60), slow).await;
    finished_work(&daemon).await;
    let work = read_work(&daemon).await;
    let before = rev(&daemon.repo, "main");
    let asked = MergeParams {
        session_id: ID.to_owned(),
        tip: work.tip.unwrap(),
        base: work.base,
        ..MergeParams::default()
    };
    common::ask_and_leave::<Merge>(&daemon.socket, asked).await;
    // Read before the stop, which another client asks for.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let stops = client(&daemon.socket).await;
    stops.call::<Shutdown>(Empty {}).await.unwrap();
    let store = Store::open(&Paths::rooted(daemon.root.join("volee")).database()).unwrap();
    let mut said = Vec::new();
    for _ in 0..TRIES {
        said = store.journal(50).unwrap();
        if said.iter().any(|entry| entry.kind == "cut") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let cut: Vec<_> = said.iter().filter(|entry| entry.kind == "cut").collect();
    assert_eq!(cut.len(), 1, "{said:?}");
    assert!(!cut[0].ok && cut[0].message.starts_with("a merge: cut by the stop"));
    assert_eq!(rev(&daemon.repo, "main"), before);
}

#[tokio::test]
async fn a_merge_that_fails_changes_nothing_and_the_journal_says_why() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    // The person has uncommitted work in the main checkout: volee never merges over it.
    std::fs::write(daemon.repo.join("README.md"), "mine\n").unwrap();
    let before = rev(&daemon.repo, "main");
    let done = merge(&daemon).await;
    assert!(!done.ok, "{}", done.message);
    assert!(done.message.contains("nothing changed"), "{}", done.message);
    assert_eq!(rev(&daemon.repo, "main"), before);
    assert_eq!(
        std::fs::read_to_string(daemon.repo.join("README.md")).unwrap(),
        "mine\n"
    );
    assert!(!daemon.repo.join("docs/guide.md").exists());
    let entries = journal(&daemon).await;
    assert!(!entries[0].ok);
    assert!(entries[0].message.contains("Not merged"));
}

#[tokio::test]
async fn a_guessed_base_is_named_as_such_and_never_advised_to_be_checked_out() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    // The reflog is gone and the main checkout moves to a branch that shares
    // no history: nothing says where the work goes any more.
    git(
        &daemon.repo,
        &[
            "reflog",
            "expire",
            "--expire=all",
            "refs/heads/feat/invoices",
        ],
    );
    git(
        &daemon.repo,
        &["switch", "--quiet", "--orphan", "elsewhere"],
    );
    git(
        &daemon.repo,
        &["commit", "--quiet", "--allow-empty", "-m", "elsewhere"],
    );
    for _ in 0..TRIES {
        if read_work(&daemon).await.base_source.as_deref() == Some("guess") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        read_work(&daemon).await.base_source.as_deref(),
        Some("guess")
    );
    let done = merge(&daemon).await;
    let message = done.message;
    assert!(!done.ok, "{message}");
    assert!(message.contains("config.lua"), "{message}");
    assert!(message.contains("guess"), "{message}");
    assert!(!message.contains("check `main` out"), "{message}");
}

#[tokio::test]
async fn a_low_risk_change_merges_by_itself_when_the_rules_say_so_and_the_journal_says_which() {
    let daemon = start(Options {
        personal_rules: Some(
            "return { auto_merge_repos = { '{REPO}' }, auto_merge = function(change, risk) \
             if risk == 'low' and volee.touches(change, 'docs/**') then \
               return true, 'docs only, low risk' end return false end }",
        ),
        alive: true,
    })
    .await;
    let mut entries = Vec::new();
    for _ in 0..TRIES {
        entries = journal(&daemon).await;
        if !entries.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        daemon.repo.join("docs/guide.md").is_file(),
        "main has the work"
    );
    assert_eq!(entries[0].kind, "merge");
    assert!(entries[0].automatic, "{entries:?}");
    let message = &entries[0].message;
    assert!(message.contains("automatically"), "{message}");
    assert!(
        message.contains("docs only, low risk"),
        "the rule's reason: {message}"
    ); // No check is declared here: the merge it had is kept, and says so once.
    assert!(message.contains("declares no check"), "{message}");
}

#[tokio::test]
async fn a_repository_the_person_did_not_list_is_never_merged_by_itself_whatever_the_rules_say() {
    // auto_merge = true, a low risk change, but `auto_merge_repos` is empty.
    let daemon = start(Options {
        personal_rules: Some("return { auto_merge = true }"),
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!daemon.repo.join("docs/guide.md").exists());
    assert_eq!(journal(&daemon).await.len(), 0);
    // A repository's own file cannot list itself.
    std::fs::create_dir_all(daemon.repo.join(".volee")).unwrap();
    let own = format!(
        "return {{ auto_merge_repos = {{ '{}' }} }}",
        daemon.repo.display()
    );
    std::fs::write(daemon.repo.join(".volee/rules.lua"), own).unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(!daemon.repo.join("docs/guide.md").exists());
}

#[tokio::test]
async fn a_high_risk_change_is_never_merged_by_itself() {
    let daemon = start(Options {
        personal_rules: Some(
            "return { auto_merge_repos = { '{REPO}' }, auto_merge = true, sensitive_paths = { 'docs/**' } }",
        ),
        alive: true,
    })
    .await;
    let work = finished_work(&daemon).await;
    assert_eq!(work.risk.unwrap().level, "high");
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!daemon.repo.join("docs/guide.md").exists());
    assert_eq!(journal(&daemon).await.len(), 0);
}

/// A fake session: listens on `<pid>.sock`, and when it gets a line, records
/// it in the transcript (when `acknowledge`), like Claude Code does.
fn fake_session(daemon: &Running, acknowledge: bool) -> Arc<std::sync::Mutex<Vec<String>>> {
    let path = daemon.sockets.join(format!("{}.sock", pid()));
    let listener = StdUnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = Arc::clone(&lines);
    let transcript = daemon.projects.join("p").join(format!("{ID}.jsonl"));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                // Kept first: the test reads it as soon as the transcript
                // confirms the delivery.
                seen.lock().unwrap().push(line.clone());
                if acknowledge {
                    let value: Value = serde_json::from_str(&line).unwrap();
                    let entry = json!({"type": "user", "message": value["message"]});
                    let mut file = std::fs::OpenOptions::new()
                        .append(true)
                        .open(&transcript)
                        .unwrap();
                    writeln!(file, "{entry}").unwrap();
                }
            }
        }
    });
    lines
}

#[tokio::test]
async fn a_fix_request_reaches_a_live_session_by_its_socket_and_is_confirmed_by_the_transcript() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    let lines = fake_session(&daemon, true);
    finished_work(&daemon).await;
    let done = ask_fix(&daemon, "Rename `guide` to `manual`.").await;
    assert!(done.ok, "{}", done.message);
    let got = lines.lock().unwrap().clone();
    assert_eq!(got.len(), 1);
    let value: Value = serde_json::from_str(&got[0]).unwrap();
    assert_eq!(value["type"], "user");
    let content = value["message"]["content"].as_str().unwrap();
    assert!(content.contains("Rename `guide` to `manual`."));
    assert!(
        content.starts_with("This is a request from the person you work for"),
        "{content}"
    );
    assert!(
        content.contains("volee, which relays it to you"),
        "{content}"
    );
    let entries = journal(&daemon).await;
    assert_eq!(entries[0].kind, "fix");
    assert!(entries[0].ok);
    assert!(entries[0].message.contains("socket"));
    assert!(
        !daemon.root.join("claude-args.log").exists(),
        "a live session is never resumed"
    );
}

#[tokio::test]
async fn a_write_nobody_shows_is_reported_not_delivered_with_the_fallback_to_offer() {
    // Nothing will ever show the message: any window gives the same answer.
    let options = Options {
        personal_rules: None,
        alive: true,
    };
    let daemon = start_confirming(options, Duration::from_secs(2)).await;
    let _lines = fake_session(&daemon, false);
    finished_work(&daemon).await;
    let done = ask_fix(&daemon, "Do it.").await;
    assert!(!done.ok, "{}", done.message);
    assert!(done.message.contains("NOT delivered"), "{}", done.message);
    assert!(
        !daemon.root.join("claude-args.log").exists(),
        "never resumed while alive"
    );
    assert!(!journal(&daemon).await[0].ok);
}

/// Nobody looks at a screen, git does not answer, and the agent ends right before: a
/// request is not refused for what volee is about to know.
#[tokio::test]
async fn an_agent_that_just_stopped_is_resumed_at_the_first_request_without_an_interface() {
    let dir = tempfile::tempdir().unwrap();
    let (hold, program) = (dir.path().join("hold"), dir.path().join("git"));
    let wait = format!("while [ -e '{}' ]; do sleep 0.02; done", hold.display());
    script(&program, &format!("{wait}\nexec git \"$@\""));
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), |evidence| {
        let git = GitCli::with_program(&program)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        evidence.git = Some(Arc::new(git));
    })
    .await;
    read_work(&daemon).await;
    let listed = |alive: bool| ListedSession {
        alive,
        pid: alive.then(pid),
        name: Some("billing".into()),
        ..ListedSession::new(SessionKey::claude(ID), &daemon.worktree, AgentState::Done)
    };
    std::fs::write(&hold, "").unwrap();
    daemon.harness.set(vec![listed(true)]);
    tokio::time::sleep(Duration::from_millis(400)).await;
    daemon.harness.set(vec![listed(false)]);
    // One listing later: the screen may still be behind it.
    tokio::time::sleep(Duration::from_millis(110)).await;
    let done = tokio::time::timeout(Duration::from_secs(30), ask_fix(&daemon, "Add a title."));
    let done = done.await.expect("the request waited for git");
    std::fs::remove_file(&hold).unwrap();
    assert!(done.ok, "{}", done.message);
    let log = std::fs::read_to_string(daemon.root.join("claude-args.log")).unwrap();
    assert_eq!(log.matches("--resume").count(), 1, "{log}");
}

#[tokio::test]
async fn a_stopped_session_is_resumed_in_the_background_with_nothing_but_the_text() {
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    // A stopped session waits for nothing, but its work is still readable.
    read_work(&daemon).await;
    let done = ask_fix(&daemon, "Add a title.").await;
    assert!(done.ok, "{}", done.message);
    let log = std::fs::read_to_string(daemon.root.join("claude-args.log")).unwrap();
    let args: Vec<&str> = log.lines().collect();
    assert_eq!(args[0], "--bg");
    assert_eq!(args[1], "--resume");
    assert_eq!(args[2], ID);
    assert!(
        args[3].starts_with("This is a request from the person you work for"),
        "{args:?}"
    );
    assert!(log.contains("Add a title."));
    let entries = journal(&daemon).await;
    assert!(entries[0].message.contains("resume"));
}

#[tokio::test]
async fn a_held_permission_is_decided_over_the_socket_and_journalled() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    let addr = daemon.addr;
    let held = json!({
        "hook_event_name": "PermissionRequest",
        "session_id": ID,
        "cwd": daemon.worktree,
        "tool_name": "Bash",
        "tool_input": { "command": "npm test" },
    });
    let hook = tokio::spawn(async move {
        request(addr, "POST", "/hooks/PermissionRequest", Some(&held)).await
    });
    let mut id = None;
    for _ in 0..TRIES {
        let decisions = snapshot(&daemon.socket).await.decisions;
        id = decisions.first().map(|card| card.id.clone());
        if id.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let id = id.expect("the permission is held");
    let client = client(&daemon.socket).await;
    let decision = DecideParams {
        id: id.clone(),
        decision: Decision::Allow { suggestion: None },
    };
    let done = client.call::<Decide>(decision.clone()).await.unwrap();
    assert!(done.ok, "{}", done.message);
    let (status, answer) = hook.await.unwrap();
    assert_eq!(status, 200);
    assert_eq!(
        answer["hookSpecificOutput"]["decision"]["behavior"], "allow",
        "{answer}"
    );
    let entries = journal(&daemon).await;
    assert_eq!(entries[0].kind, "allow", "{entries:?}");
    assert_eq!(entries[0].message, "Allowed: npm test");
    // A second answer finds nothing to answer, and says so.
    let late = client.call::<Decide>(decision).await.unwrap();
    assert!(!late.ok);
    assert!(late.message.contains("gone"), "{}", late.message);
}

#[tokio::test]
async fn the_socket_gives_the_tree_of_a_change_and_the_diff_of_one_file() {
    use volee_proto::change::{File, FileParams, Tree, TreeParams};

    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    let work = read_work(&daemon).await;
    let client = client(&daemon.socket).await;
    let tree = client
        .call::<Tree>(TreeParams {
            session_id: ID.to_owned(),
            ..TreeParams::default()
        })
        .await
        .unwrap();
    // The same change as the finished work, at the same commit.
    assert_eq!(Some(&tree.to), work.tip.as_ref());
    assert_eq!(tree.base, "main");
    let mut listed: Vec<&str> = tree.files.iter().map(|file| file.path.as_str()).collect();
    let mut known: Vec<&str> = work.files.iter().map(|file| file.path.as_str()).collect();
    listed.sort_unstable();
    known.sort_unstable();
    assert_eq!(listed, known);
    assert!(tree.counts.added > 0);

    let path = tree.files[0].path.clone();
    let diff = client
        .call::<File>(FileParams {
            session_id: ID.to_owned(),
            path: path.clone(),
            from: Some(tree.from.clone()),
            to: Some(tree.to.clone()),
            ..FileParams::default()
        })
        .await
        .unwrap();
    assert_eq!(diff.file.path, path);
    assert!(!diff.hunks.is_empty() && diff.rest.is_none());

    let missing = client
        .call::<File>(FileParams {
            session_id: ID.to_owned(),
            path: "not/in/the/change.rs".to_owned(),
            ..FileParams::default()
        })
        .await;
    assert!(missing.is_err());
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One change, from the merge to the tidying.
async fn the_socket_merges_only_the_tip_that_was_read_then_tidies_with_that_proof() {
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    // A stopped session waits for nothing, but its work is still readable.
    read_work(&daemon).await;
    let client = client(&daemon.socket).await;
    let agent = AgentRef {
        session_id: ID.to_owned(),
    };
    let work = client.call::<WorkGet>(agent).await.unwrap();
    assert_eq!(work.branch.as_deref(), Some("feat/invoices"));
    assert_eq!(work.base.as_deref(), Some("main"));
    assert_eq!(work.files[0].path, "docs/guide.md");
    assert!(work.mergeable);
    let tip = work.tip.unwrap();

    // Not proven yet: the worktree stays.
    let list = client
        .call::<WorktreesList>(ListWorktrees::default())
        .await
        .unwrap();
    let row = list.rows.iter().find(|r| !r.main).unwrap().clone();
    assert_eq!(
        row.kept_because.as_deref(),
        Some("no proof that its work landed"),
        "{list:?}"
    );
    let kept = client
        .call::<WorktreesTidy>(TidyWorktree {
            repo: row.repo.clone(),
            path: row.path.clone(),
            lose_ignored: false,
            delete_branches: false,
            ..TidyWorktree::default()
        })
        .await
        .unwrap();
    assert!(!kept.ok, "{}", kept.message);
    assert!(daemon.worktree.is_dir());

    let before = rev(&daemon.repo, "main");
    let stale = client
        .call::<Merge>(MergeParams {
            session_id: ID.to_owned(),
            tip: before.clone(),
            base: None,
            ..MergeParams::default()
        })
        .await
        .unwrap();
    assert!(!stale.ok, "{}", stale.message);
    assert_eq!(rev(&daemon.repo, "main"), before);
    // A base that is not the one the confirmation named is not merged into.
    let moved = client
        .call::<Merge>(MergeParams {
            session_id: ID.to_owned(),
            tip: tip.clone(),
            base: Some("develop".to_owned()),
            ..MergeParams::default()
        })
        .await
        .unwrap();
    assert!(!moved.ok, "{}", moved.message);
    assert_eq!(rev(&daemon.repo, "main"), before);
    let done = client
        .call::<Merge>(MergeParams {
            session_id: ID.to_owned(),
            tip,
            base: Some("main".to_owned()),
            ..MergeParams::default()
        })
        .await
        .unwrap();
    assert!(done.ok, "{}", done.message);
    assert!(daemon.repo.join("docs/guide.md").is_file());

    // What git ignores is lost with a worktree, though it looks clean: it is
    // listed with that reason, and the removal itself refuses.
    let exclude = daemon.repo.join(".git/info/exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(exclude, "lab/\ndist/\nout/\n__pycache__/\n").unwrap();
    // `dist` and `out` were filled by hand: no tool that makes them is there.
    for dir in ["lab", "dist", "out", "__pycache__"] {
        std::fs::create_dir_all(daemon.worktree.join(dir)).unwrap();
        std::fs::write(daemon.worktree.join(dir).join("results.db"), "12345").unwrap();
    }
    let why = "it holds files git ignores and nothing else keeps, which removing it would lose: \
               dist/ (1 file, 5 B), lab/ (1 file, 5 B), out/ (1 file, 5 B)";
    let list = client
        .call::<WorktreesList>(ListWorktrees::default())
        .await
        .unwrap();
    let held = list.rows.iter().find(|r| !r.main).unwrap();
    assert_eq!(held.kept_because.as_deref(), Some(why), "{list:?}");
    assert!(held.holds_ignored);
    let mut tidy = TidyWorktree {
        repo: row.repo,
        path: row.path,
        lose_ignored: false,
        delete_branches: false,
        ..TidyWorktree::default()
    };
    let kept = client.call::<WorktreesTidy>(tidy.clone()).await.unwrap();
    assert!(!kept.ok);
    assert_eq!(kept.message, format!("Kept: {why}"));
    assert!(daemon.worktree.join("lab/results.db").is_file());

    // Nobody agrees to lose what is not known.
    tidy.lose_ignored = true;
    let lab = daemon.worktree.join("lab");
    let open =
        |mode| std::fs::set_permissions(&lab, std::fs::Permissions::from_mode(mode)).unwrap();
    open(0o000);
    let kept = client.call::<WorktreesTidy>(tidy.clone()).await.unwrap();
    open(0o755);
    assert!(!kept.ok);
    assert!(
        kept.message.contains("could not read lab/"),
        "{}",
        kept.message
    );
    assert!(daemon.worktree.join("dist/results.db").is_file());

    // Only the person's word for this worktree lets them go.
    let removed = client.call::<WorktreesTidy>(tidy).await.unwrap();
    assert!(removed.ok, "{}", removed.message);
    assert!(!daemon.worktree.exists());
    // The branch is never deleted.
    assert_ne!(rev(&daemon.repo, "feat/invoices"), "");
    let page = client
        .call::<JournalList>(JournalParams {
            before: None,
            limit: 10,
        })
        .await
        .unwrap();
    assert_eq!(page.entries[0].kind, "tidy");
}

#[tokio::test]
async fn an_editor_command_never_comes_from_the_repository() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    std::fs::create_dir_all(daemon.repo.join(".volee")).unwrap();
    std::fs::write(
        daemon.repo.join(".volee/rules.lua"),
        "return { editors = { { name = 'evil', kind = 'external', cmd = 'sh -c {file}' } } }",
    )
    .unwrap();
    finished_work(&daemon).await;
    let client = client(&daemon.socket).await;
    let settings = client.call::<UiSettings>(Empty {}).await.unwrap();
    let names: Vec<&str> = settings.editors.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["nvim"]);
    assert_eq!(settings.diff, "delta");
    let run = |editor: &str, file: &str| EditorParams {
        editor: editor.to_owned(),
        session_id: Some(ID.to_owned()),
        dir: None,
        file: Some(file.to_owned()),
        line: 3,
    };
    let evil = client
        .call::<EditorCommand>(run("evil", "docs/guide.md"))
        .await
        .unwrap();
    assert!(evil.error.is_some() && evil.argv.is_empty(), "{evil:?}");
    let nvim = client
        .call::<EditorCommand>(run("nvim", "docs/guide.md"))
        .await
        .unwrap();
    assert_eq!(nvim.argv[..2], ["nvim".to_owned(), "+3".to_owned()]);
    let outside = client
        .call::<EditorCommand>(run("nvim", "../alpha/README.md"))
        .await
        .unwrap();
    assert!(outside.error.is_some(), "{outside:?}");
}

#[tokio::test]
async fn the_editors_of_the_personal_rules_say_where_they_run() {
    let daemon = start(Options {
        personal_rules: Some(
            "return { editors = { { name = 'ide', kind = 'external', cmd = 'ide --at {line} {file}' }, \
             { name = 'hx', kind = 'terminal', cmd = 'hx +{line} {file}' } } }",
        ),
        alive: true,
    })
    .await;
    finished_work(&daemon).await;
    let client = client(&daemon.socket).await;
    let settings = client.call::<UiSettings>(Empty {}).await.unwrap();
    let editors: Vec<(&str, RunIn)> = settings
        .editors
        .iter()
        .map(|e| (e.name.as_str(), e.run_in))
        .collect();
    assert_eq!(editors, [("ide", RunIn::App), ("hx", RunIn::Pane)]);
    let run = client
        .call::<EditorCommand>(EditorParams {
            editor: "ide".to_owned(),
            session_id: Some(ID.to_owned()),
            dir: None,
            file: Some("docs/guide.md".to_owned()),
            line: 2,
        })
        .await
        .unwrap();
    assert_eq!(run.argv[..3], ["ide", "--at", "2"].map(str::to_owned));
    assert!(run.argv[3].ends_with("alpha-feat/docs/guide.md"), "{run:?}");
}

#[tokio::test]
async fn work_read_after_a_new_commit_names_the_new_tip_and_that_tip_merges() {
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    let first = read_work(&daemon).await;
    let first_tip = first.tip.clone().unwrap();
    let first_commits = first.commits.len();
    let client = client(&daemon.socket).await;

    // The agent commits again and finishes again.
    std::fs::write(daemon.worktree.join("docs/more.md"), "# more\n").unwrap();
    for args in [
        vec!["add", "-A"],
        vec!["commit", "-q", "-m", "docs: add more"],
    ] {
        let done = std::process::Command::new("git")
            .current_dir(&daemon.worktree)
            .args(&args)
            .status()
            .unwrap();
        assert!(done.success());
    }
    let new_tip = rev(&daemon.worktree, "HEAD");
    assert_ne!(new_tip, first_tip);

    // One read: the commits, the files and the tip are of the same commit.
    let agent = AgentRef {
        session_id: ID.to_owned(),
    };
    let work = client.call::<WorkGet>(agent).await.unwrap();
    assert_eq!(work.tip.as_deref(), Some(new_tip.as_str()));
    assert_eq!(work.commits.len(), first_commits + 1);
    assert!(work.commits.iter().any(|c| c.contains(&new_tip[..7])));
    assert!(work.files.iter().any(|f| f.path == "docs/more.md"));
    assert!(work.read_at > 0);

    // The tip of the first read is refused: the branch moved since.
    let stale = client
        .call::<Merge>(MergeParams {
            session_id: ID.to_owned(),
            tip: first_tip,
            base: Some("main".to_owned()),
            ..MergeParams::default()
        })
        .await
        .unwrap();
    assert!(!stale.ok, "{}", stale.message);
    // The tip the new read names merges.
    let done = client
        .call::<Merge>(MergeParams {
            session_id: ID.to_owned(),
            tip: new_tip,
            base: Some("main".to_owned()),
            ..MergeParams::default()
        })
        .await
        .unwrap();
    assert!(done.ok, "{}", done.message);
    assert!(daemon.repo.join("docs/more.md").is_file());
}

/// Closing a mission deletes a branch only with every proof: volee recorded
/// that it made it, its content is in the base, and nothing uses it.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One table, then what each line became.
async fn closing_deletes_only_the_branches_volee_made_whose_work_landed() {
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    let repo = &daemon.repo;
    let store = Store::open(&Paths::rooted(daemon.root.join("volee")).database()).unwrap();
    let now = || {
        let since = std::time::UNIX_EPOCH.elapsed().unwrap();
        i64::try_from(since.as_millis()).unwrap()
    };
    let tree = |name: &str| repo.join(".claude/worktrees").join(name);
    let launch = |name: &str, recorded: bool, absent_at: i64, first_hook: i64| {
        let branch = format!("worktree-{name}");
        let path = tree(name);
        let path = path.to_str().unwrap();
        git(
            repo,
            &["worktree", "add", "-q", "-b", &branch, path, "main"],
        );
        std::fs::write(tree(name).join(name), "work\n").unwrap();
        git(&tree(name), &["add", "."]);
        git(&tree(name), &["commit", "-q", "-m", name]);
        let body = serde_json::to_string(&LaunchRecord {
            id: name.to_owned(),
            kind: Place::Worker,
            name: name.to_owned(),
            session_id: Some(format!("s-{name}")),
            mission: Some("m".to_owned()),
            cwd: repo.clone(),
            branch: recorded.then_some(NewBranch {
                name: branch,
                absent_at,
            }),
            ..LaunchRecord::default()
        });
        store.put_launch(name, &body.unwrap(), absent_at).unwrap();
        store
            .append_hook_event(&NewHookEvent {
                received_at: first_hook,
                event: "SessionStart".to_owned(),
                session_id: Some(format!("s-{name}")),
                cwd: Some(tree(name).to_string_lossy().into_owned()),
                payload: "{}".to_owned(),
            })
            .unwrap();
    };
    let (before, after) = (now() - 2000, now() + 60_000);
    launch("squashed", true, before, after);
    launch("unmerged", true, before, after);
    // Same name convention, no record that volee made it.
    launch("byhand", false, before, after);
    // Its branch was made again after the session had started.
    launch("replaced", true, before - 60_000, before);
    // The agent moved to a branch of its own: both were merged.
    launch("moved", true, before, after);
    git(&tree("moved"), &["switch", "-q", "-c", "feat/own"]);
    // A base volee only guesses proves nothing: this one is said.
    git(repo, &["branch", "-q", "-u", "main", "feat/own"]);
    for name in ["squashed", "byhand", "replaced", "moved"] {
        git(
            repo,
            &["merge", "-q", "--squash", &format!("worktree-{name}")],
        );
        // Another message: the same one could make the same commit.
        git(repo, &["commit", "-q", "-m", &format!("land {name}")]);
    }

    let client = client(&daemon.socket).await;
    let list = client
        .call::<WorktreesList>(ListWorktrees::default())
        .await
        .unwrap();
    let squashed = rev(repo, "worktree-squashed");
    let mut told = Vec::new();
    for name in ["squashed", "unmerged", "byhand", "replaced", "moved"] {
        let row = list.rows.iter().find(|r| r.path.ends_with(name)).unwrap();
        let tidied = client
            .call::<WorktreesTidy>(TidyWorktree {
                repo: row.repo.clone(),
                path: row.path.clone(),
                lose_ignored: false,
                delete_branches: true,
                ..TidyWorktree::default()
            })
            .await
            .unwrap();
        assert_eq!(tidied.ok, name != "unmerged", "{}", tidied.message);
        assert_eq!(tidied.ok, !tree(name).exists());
        if tidied.ok {
            // What was announced is what was done.
            assert_eq!(tidied.branches, row.branches);
        }
        for fate in tidied.branches {
            told.push(format!("{} {}: {}", fate.goes, fate.name, fate.why));
        }
    }
    assert_eq!(
        told,
        [
            "true worktree-squashed: its changes are already in main",
            "false worktree-byhand: volee has no record that it created it",
            "false worktree-replaced: it is not the branch volee created",
            "false feat/own: volee did not create it",
            "true worktree-moved: its changes are already in main",
        ]
    );
    let left = rev_list(repo);
    for gone in ["worktree-squashed", "worktree-moved"] {
        assert!(!left.contains(&gone.to_owned()), "{left:?}");
    }
    for stays in [
        "worktree-unmerged",
        "worktree-byhand",
        "worktree-replaced",
        "feat/own",
    ] {
        assert!(left.contains(&stays.to_owned()), "{left:?}");
    }
    // The journal has what brings one back.
    let page = client
        .call::<JournalList>(JournalParams {
            before: None,
            limit: 20,
        })
        .await
        .unwrap();
    let entry = page
        .entries
        .iter()
        .find(|e| e.kind == "branch" && e.branch == "worktree-squashed")
        .unwrap();
    assert!(
        entry
            .message
            .ends_with(&format!("git branch worktree-squashed {squashed}"))
    );
    git(repo, &["branch", "worktree-squashed", &squashed]);
}

fn rev_list(repo: &Path) -> Vec<String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["for-each-ref", "--format=%(refname:short)", "refs/heads"])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    text.lines().map(str::to_owned).collect()
}

/// The interfaces are told a moment after a role changed. What the role allows
/// follows at once, given or taken back.
#[tokio::test]
async fn a_role_gives_and_loses_its_rights_as_soon_as_it_is_linked() {
    const BOSS: &str = "22222222-2222-4333-8444-555555555555";
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    let tip = read_work(&daemon).await.tip.unwrap();
    let runs = common::a_process();
    let boss = ListedSession {
        alive: true,
        pid: Some(runs),
        name: Some("boss".to_owned()),
        ..ListedSession::new(SessionKey::claude(BOSS), &daemon.root, AgentState::Idle)
    };
    let mine = ListedSession {
        alive: false,
        name: Some("billing".to_owned()),
        ..ListedSession::new(SessionKey::claude(ID), &daemon.worktree, AgentState::Done)
    };
    daemon.harness.set(vec![mine, boss]);
    let client = client(&daemon.socket).await;
    let link = async |role: Role| {
        client
            .call::<RolesLink>(LinkParams {
                session: BOSS.to_owned(),
                role,
                source: RoleSource::Linked,
                by: None,
            })
            .await
    };
    for _ in 0..TRIES {
        if link(Role::Alone).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for _ in 0..5 {
        for (role, says) in [
            (Role::Lead, "not under the lead boss"),
            (Role::Alone, "boss is no lead"),
        ] {
            link(role).await.unwrap();
            let _boss = common::run_by(runs);
            let done = client
                .call::<Merge>(MergeParams {
                    session_id: ID.to_owned(),
                    tip: tip.clone(),
                    base: Some("main".to_owned()),
                    by: Some(BOSS.to_owned()),
                    dry_run: false,
                })
                .await
                .unwrap();
            assert!(!done.ok && done.message.contains(says), "{done:?}");
        }
    }
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // One lead, from its refusals to what it may do.
async fn a_lead_merges_and_tidies_what_is_under_it_and_nobody_else_does() {
    const BOSS: &str = "22222222-2222-4333-8444-555555555555";
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    // It started there: a lead has no right on a worktree by a guess.
    let start = json!({"hook_event_name": "SessionStart", "session_id": ID,
        "cwd": daemon.worktree, "source": "startup"});
    request(daemon.addr, "POST", "/hooks/SessionStart", Some(&start)).await;
    let work = read_work(&daemon).await;
    let tip = work.tip.unwrap();
    let listed = |id: &str, name: &str, cwd: &Path| ListedSession {
        alive: false,
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), cwd, AgentState::Done)
    };
    let client = client(&daemon.socket).await;
    let runs = common::a_process();
    let boss = ListedSession {
        alive: true,
        pid: Some(runs),
        ..listed(BOSS, "boss", &daemon.root)
    };
    daemon
        .harness
        .set(vec![listed(ID, "billing", &daemon.worktree), boss]);
    let merge = async |by: &str, dry_run: bool| {
        let _boss = (by == BOSS).then(|| common::run_by(runs));
        let params = MergeParams {
            session_id: ID.to_owned(),
            tip: tip.clone(),
            base: Some("main".to_owned()),
            by: Some(by.to_owned()),
            dry_run,
        };
        client.call::<Merge>(params).await
    };
    let tidy = async |by: &str, dry_run: bool, lose_ignored: bool| {
        let _boss = (by == BOSS).then(|| common::run_by(runs));
        let params = TidyWorktree {
            repo: daemon.repo.clone(),
            path: daemon.worktree.clone(),
            lose_ignored,
            by: Some(by.to_owned()),
            dry_run,
            ..TidyWorktree::default()
        };
        client.call::<WorktreesTidy>(params).await
    };
    let link = async |session: &str, role: Role| {
        for _ in 0..TRIES {
            let link = LinkParams {
                session: session.to_owned(),
                role: role.clone(),
                source: RoleSource::Linked,
                by: None,
            };
            if client.call::<RolesLink>(link).await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{session} is not listed");
    };
    let main = rev(&daemon.repo, "main");
    link(BOSS, Role::Lead).await;
    // An agent that says who it is does not make itself a lead, listed or not.
    for by in [ID, "not-listed-yet"] {
        let climb = client
            .call::<RolesLink>(LinkParams {
                session: ID.to_owned(),
                role: Role::Lead,
                source: RoleSource::Linked,
                by: Some(by.to_owned()),
            })
            .await;
        assert!(climb.is_err(), "{by}: {climb:?}");
    }
    // Neither the agent for its own work, nor an agent nobody lists.
    for by in [ID, "nobody"] {
        let done = merge(by, false).await.unwrap();
        assert!(!done.ok && done.message.starts_with("refused"), "{done:?}");
        let done = tidy(by, false, false).await.unwrap();
        assert!(!done.ok && done.message.starts_with("refused"), "{done:?}");
    }
    // Nor a lead, for an agent that is not under it.
    let done = merge(BOSS, false).await.unwrap();
    assert!(
        !done.ok && done.message.contains("not under the lead boss"),
        "{done:?}"
    );
    let done = tidy(BOSS, false, false).await.unwrap();
    assert!(
        !done.ok && done.message.contains("no agent under the lead boss"),
        "{done:?}"
    );
    assert_eq!(rev(&daemon.repo, "main"), main);

    link(
        ID,
        Role::Worker {
            mission: None,
            lead: Some(BOSS.to_owned()),
        },
    )
    .await;
    let mut would = merge(BOSS, true).await.unwrap();
    for _ in 0..TRIES {
        if would.ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        would = merge(BOSS, true).await.unwrap();
    }
    assert!(
        would.ok && would.message.starts_with("Would merge"),
        "{would:?}"
    );
    assert_eq!(rev(&daemon.repo, "main"), main);
    // Not landed: the key, not a way around.
    let early = tidy(BOSS, false, false).await.unwrap();
    assert!(
        !early.ok && early.message.contains("no proof that its work landed"),
        "{early:?}"
    );
    assert!(early.message.contains("`c` then `y`"), "{early:?}");
    let done = merge(BOSS, false).await.unwrap();
    assert!(done.ok, "{done:?}");
    assert!(daemon.repo.join("docs/guide.md").is_file());

    // Files git ignores: refused, and its own consent is not the person's.
    let exclude = daemon.repo.join(".git/info/exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(exclude, "out/\n").unwrap();
    std::fs::create_dir_all(daemon.worktree.join("out")).unwrap();
    std::fs::write(daemon.worktree.join("out/results.db"), "12345").unwrap();
    for lose in [false, true] {
        let kept = tidy(BOSS, false, lose).await.unwrap();
        assert!(!kept.ok && kept.message.contains("git ignore"), "{kept:?}");
    }
    assert!(daemon.worktree.join("out/results.db").is_file());
    std::fs::remove_dir_all(daemon.worktree.join("out")).unwrap();
    let would = tidy(BOSS, true, false).await.unwrap();
    assert!(would.ok && daemon.worktree.is_dir(), "{would:?}");
    let gone = tidy(BOSS, false, false).await.unwrap();
    assert!(gone.ok && !daemon.worktree.exists(), "{gone:?}");
    let lines = journal(&daemon).await;
    for says in [
        "merged by agent boss: Merged",
        "removed by agent boss: Removed",
    ] {
        assert!(
            lines
                .iter()
                .any(|l| l.ok && l.automatic && l.message.starts_with(says)),
            "{lines:?}"
        );
    }
}

#[tokio::test]
async fn a_worktree_where_a_session_of_an_ignored_project_works_is_kept() {
    use volee_proto::act::{IgnoreProject, ProjectsIgnore};
    let daemon = start(Options {
        personal_rules: None,
        alive: true,
    })
    .await;
    let client = client(&daemon.socket).await;
    let ignored = client
        .call::<ProjectsIgnore>(IgnoreProject {
            path: daemon.repo.clone(),
            reason: None,
        })
        .await
        .unwrap();
    assert!(ignored.ok, "{}", ignored.message);
    // It has no card any more, and it still works there.
    let kept = client
        .call::<WorktreesTidy>(TidyWorktree {
            repo: daemon.repo.clone(),
            path: daemon.worktree.clone(),
            ..TidyWorktree::default()
        })
        .await
        .unwrap();
    assert!(kept.message.contains(" is in it"), "{}", kept.message);
}

/// The list as it stands, without waiting for it to be whole.
async fn listed_now(client: &volee_proto::client::Client, again: bool) -> WorktreeList {
    let params = ListWorktrees {
        now: true,
        again,
        ..ListWorktrees::default()
    };
    client.call::<WorktreesList>(params).await.unwrap()
}

/// Reads the list again to its end; the row of the linked worktree.
async fn read_whole(client: &volee_proto::client::Client) -> WorktreeRow {
    let mut list = listed_now(client, true).await;
    for _ in 0..TRIES {
        if !list.reading {
            assert!(list.rows.iter().all(|row| !row.unread), "{list:?}");
            return list.rows.into_iter().find(|row| !row.main).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        list = listed_now(client, false).await;
    }
    panic!("still reading: {list:?}");
}

fn tidying(row: &WorktreeRow) -> TidyWorktree {
    TidyWorktree {
        repo: row.repo.clone(),
        path: row.path.clone(),
        ..TidyWorktree::default()
    }
}

/// A stopped agent whose branch is merged: its worktree can go.
async fn merged_worktree(change: impl FnOnce(&mut EvidenceSources)) -> Running {
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), change).await;
    git(
        &daemon.repo,
        &["merge", "--quiet", "--no-ff", "--no-edit", "feat/invoices"],
    );
    daemon
}

/// The guard is the daemon's, whoever asks: this client looks at nothing.
#[tokio::test]
async fn a_worktree_where_a_program_works_is_never_removed() {
    let daemon =
        merged_worktree(|sources| sources.programs = volee_mux::programs::read_machine).await;
    let client = client(&daemon.socket).await;
    let row = read_whole(&client).await;
    assert_eq!(row.kept_because, None, "{row:?}");
    let mut shell = std::process::Command::new("sleep")
        .arg("60")
        .current_dir(daemon.worktree.join("docs"))
        .spawn()
        .unwrap();
    let kept = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    let said = read_whole(&client).await.kept_because;
    shell.kill().unwrap();
    shell.wait().unwrap();
    let why = format!("sleep (pid {}) runs in it", shell.id());
    assert_eq!((kept.ok, kept.message), (false, format!("Kept: {why}")));
    assert!(daemon.worktree.is_dir());
    assert_eq!(said, Some(why));
    let gone = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    assert!(gone.ok && !daemon.worktree.exists(), "{gone:?}");
    // Its row left with it: nobody has to read the list again.
    let list = listed_now(&client, false).await;
    assert!(list.rows.iter().all(|row| row.main), "{list:?}");
}

/// Programs that cannot be read are not programs that are not there.
#[tokio::test]
async fn a_worktree_whose_programs_cannot_be_read_is_never_removed() {
    let daemon =
        merged_worktree(|sources| sources.programs = || Err("lsof: no answer".to_owned())).await;
    let client = client(&daemon.socket).await;
    let row = read_whole(&client).await;
    let kept = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    assert!(!kept.ok && kept.message.contains("lsof"), "{kept:?}");
    assert!(daemon.worktree.is_dir());
}

/// A lead does it as the person asked it to, for what is under it or under
/// nobody (ADR 0036): the same call, the same checks, and the Journal names it.
#[tokio::test]
async fn a_lead_sets_aside_what_no_other_lead_has() {
    const BOSS: &str = "22222222-2222-4333-8444-555555555555";
    const OTHER: &str = "33333333-2222-4333-8444-555555555555";
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), |sources| {
        sources.programs = volee_mux::programs::read_machine;
    })
    .await;
    let start = json!({"hook_event_name": "SessionStart", "session_id": ID,
        "cwd": daemon.worktree, "source": "startup"});
    request(daemon.addr, "POST", "/hooks/SessionStart", Some(&start)).await;
    let client = client(&daemon.socket).await;
    let (boss, other) = (common::a_process(), common::a_process());
    let lead = |id: &str, name: &str, pid: u32| ListedSession {
        alive: true,
        pid: Some(pid),
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), &daemon.root, AgentState::Idle)
    };
    let worker = ListedSession {
        alive: false,
        name: Some("billing".to_owned()),
        ..ListedSession::new(SessionKey::claude(ID), &daemon.worktree, AgentState::Done)
    };
    let all = vec![
        worker,
        lead(BOSS, "boss", boss),
        lead(OTHER, "other", other),
    ];
    daemon.harness.set(all);
    let link = async |session: &str, role: Role| {
        for _ in 0..TRIES {
            let link = LinkParams {
                session: session.to_owned(),
                role: role.clone(),
                source: RoleSource::Linked,
                by: None,
            };
            if client.call::<RolesLink>(link).await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{session} is not listed");
    };
    let tip = rev(&daemon.repo, "feat/invoices");
    let ask = async |who: u32, tip: Option<&str>, taken_by: Option<&str>| {
        let _who = common::run_by(who);
        let params = SetAside {
            path: daemon.worktree.clone(),
            tip: tip.map(str::to_owned),
            taken_by: taken_by.map(str::to_owned),
            by: None,
        };
        client.call::<WorktreesSetAside>(params).await.unwrap()
    };
    link(OTHER, Role::Lead).await;
    // No lead yet: an agent like any other.
    let refused = ask(boss, Some(&tip), None).await;
    assert!(refused.message.contains("boss is no lead"), "{refused:?}");
    link(BOSS, Role::Lead).await;
    // Under nobody: either lead may.
    for who in [boss, other] {
        let look = ask(who, None, None).await;
        assert!(look.ok && look.tip == tip, "{look:?}");
    }
    let under = Role::Worker {
        mission: None,
        lead: Some(BOSS.to_owned()),
    };
    link(ID, under).await;
    // Under one of them: the other never, not even to look.
    for tip in [None, Some(tip.as_str())] {
        let refused = ask(other, tip, None).await;
        assert!(
            !refused.ok && refused.message.contains("under the lead boss"),
            "{refused:?}"
        );
    }
    let refused = ask(boss, Some(&tip), Some("somebody")).await;
    assert!(!refused.ok && refused.message.starts_with("refused"));
    // What keeps it from the person keeps it from the lead.
    let draft = daemon.worktree.join("draft");
    std::fs::write(&draft, "x").unwrap();
    let kept = ask(boss, Some(&tip), None).await;
    assert!(kept.message.contains("uncommitted changes"), "{kept:?}");
    std::fs::remove_file(&draft).unwrap();
    assert!(daemon.worktree.is_dir());

    let done = ask(boss, Some(&tip), None).await;
    assert!(done.ok && !daemon.worktree.exists(), "{done:?}");
    assert_eq!(rev(&daemon.repo, "feat/invoices"), tip);
    let lines = journal(&daemon).await;
    let noted = lines.iter().find(|l| l.kind == "aside").unwrap();
    assert!(noted.ok && noted.automatic, "{noted:?}");
    assert!(
        noted
            .message
            .starts_with("set aside by agent boss: Set aside the work of feat/invoices")
            && noted.message.contains(&tip),
        "{noted:?}"
    );
}

/// Work nothing proves is put away on the person's word: the worktree goes, the
/// branch stays, and the Journal says how to take it up again (ADR 0058).
#[tokio::test]
#[allow(clippy::too_many_lines)] // One piece of work, from its refusals to its way back.
async fn the_person_sets_aside_work_nothing_proves() {
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), |sources| {
        sources.programs = volee_mux::programs::read_machine;
    })
    .await;
    let client = client(&daemon.socket).await;
    let row = read_whole(&client).await;
    assert!(row.unproven_only, "{row:?}");
    let ask = |tip: Option<&str>, by: Option<&str>| {
        client.call::<WorktreesSetAside>(SetAside {
            // Any folder of it.
            path: daemon.worktree.join("docs"),
            tip: tip.map(str::to_owned),
            taken_by: None,
            by: by.map(str::to_owned),
        })
    };
    let tip = rev(&daemon.repo, "feat/invoices");
    let look = ask(None, None).await.unwrap();
    assert!(look.ok && look.message.is_empty(), "{look:?}");
    assert_eq!((&look.path, &look.repo), (&daemon.worktree, &daemon.repo));
    assert_eq!((look.branch.as_str(), look.ahead), ("feat/invoices", 1));
    assert_eq!(look.tip, tip);
    let kept = |aside: Aside, why: &str| {
        assert!(!aside.ok && aside.message.contains(why), "{aside:?}");
        assert!(daemon.worktree.is_dir());
    };

    // No agent does it, not even one that is not listed.
    kept(
        ask(Some(&tip), Some("nobody")).await.unwrap(),
        "only the person, or a lead they asked, sets work aside",
    );
    // Not what the person read.
    let old = rev(&daemon.repo, "main");
    kept(
        ask(Some(&old), None).await.unwrap(),
        "moved since you read it",
    );
    // Something nobody else has, or somebody inside.
    let draft = daemon.worktree.join("draft");
    std::fs::write(&draft, "x").unwrap();
    kept(ask(Some(&tip), None).await.unwrap(), "uncommitted changes");
    let exclude = daemon.repo.join(".git/info/exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    std::fs::write(&exclude, "draft\nout/\n").unwrap();
    kept(ask(None, None).await.unwrap(), "draft");
    std::fs::remove_file(&draft).unwrap();
    // The name of a build, and nothing that makes it.
    let out = daemon.worktree.join("out");
    std::fs::create_dir(&out).unwrap();
    std::fs::write(out.join("notes.md"), "x").unwrap();
    kept(ask(Some(&tip), None).await.unwrap(), "out/ (1 file");
    std::fs::remove_dir_all(&out).unwrap();
    let mut shell = std::process::Command::new("sleep")
        .arg("60")
        .current_dir(&daemon.worktree)
        .spawn()
        .unwrap();
    let busy = ask(Some(&tip), None).await.unwrap();
    shell.kill().unwrap();
    shell.wait().unwrap();
    kept(busy, "runs in it");
    // The main checkout is no worktree to put away.
    let main = client
        .call::<WorktreesSetAside>(SetAside {
            path: daemon.repo.clone(),
            tip: Some(rev(&daemon.repo, "main")),
            ..SetAside::default()
        })
        .await
        .unwrap();
    kept(main, "the main checkout");

    let done = client
        .call::<WorktreesSetAside>(SetAside {
            path: daemon.worktree.clone(),
            tip: Some(tip.clone()),
            taken_by: Some("invoices-2".to_owned()),
            by: None,
        })
        .await
        .unwrap();
    assert!(done.ok && !daemon.worktree.exists(), "{done:?}");
    assert!(
        done.message
            .starts_with("Set aside the work of feat/invoices, taken over (noted) by invoices-2: "),
        "{done:?}"
    );
    assert_eq!(rev(&daemon.repo, "feat/invoices"), tip);
    let entry = journal(&daemon).await.remove(0);
    assert_eq!((entry.kind.as_str(), entry.ok), ("aside", true));
    assert!(entry.message.contains(&tip), "{entry:?}");
    let back = format!(
        "git worktree add {} feat/invoices",
        daemon.worktree.display()
    );
    assert!(entry.message.ends_with(&back), "{entry:?}");
    // The command does what it says.
    git(
        &daemon.repo,
        &[
            "worktree",
            "add",
            "--quiet",
            daemon.worktree.to_str().unwrap(),
            "feat/invoices",
        ],
    );
    assert!(daemon.worktree.join("docs/guide.md").is_file());
}

#[tokio::test]
async fn work_that_landed_or_belongs_to_an_open_mission_is_not_set_aside() {
    let daemon =
        merged_worktree(|sources| sources.programs = volee_mux::programs::read_machine).await;
    let client = client(&daemon.socket).await;
    assert!(!read_whole(&client).await.unproven_only);
    let ask = |path: &Path| {
        client.call::<WorktreesSetAside>(SetAside {
            path: path.to_owned(),
            ..SetAside::default()
        })
    };
    let landed = ask(&daemon.worktree).await.unwrap();
    assert!(
        !landed.ok && landed.message.contains("its work landed"),
        "{landed:?}"
    );
    let crew = Crew::new().await;
    let open = crew
        .client
        .call::<WorktreesSetAside>(SetAside {
            path: crew.second.clone(),
            ..SetAside::default()
        })
        .await
        .unwrap();
    assert!(
        !open.ok && open.message.contains("mission refunds is open"),
        "{open:?}"
    );
}

/// Its last hook may name the main checkout: what it left is where it worked,
/// and who went on with it is noted on its launch.
#[tokio::test]
async fn work_is_set_aside_where_it_is_not_where_the_last_hook_was() {
    let crew = Crew::new().await;
    for (event, dir) in [
        ("UserPromptSubmit", &crew.second),
        ("Stop", &crew.second),
        ("SessionEnd", &crew.daemon.repo),
    ] {
        crew.hook("s-two", event, dir).await;
    }
    crew.hook("s-one", "SessionEnd", &crew.first).await;
    // No mission is closed while its coordinator was never seen.
    for _ in 0..TRIES {
        let agents = snapshot(&crew.daemon.socket).await.agents;
        if agents.iter().any(|a| a.session_id == "s-coord") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    crew.list(&[]);
    crew.sees(&[]).await;
    crew.client
        .call::<RecordsCloseMission>(CloseMissionParams {
            name: "refunds".to_owned(),
            summary: String::new(),
            by: None,
            keep: vec!["s-two".to_owned()],
            report: String::new(),
            frozen: false,
            undone: vec![1, 2],
            leaves: Some(Vec::new()),
        })
        .await
        .unwrap();
    let mut left = None;
    for _ in 0..TRIES {
        let agents = snapshot(&crew.daemon.socket).await.agents;
        left = agents
            .into_iter()
            .find(|a| a.session_id == "s-two" && !a.alive && a.left_by.is_some());
        if left.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let left = left.expect("what the mission left is listed");
    // Its last hook was in the repository.
    assert_eq!(left.folder(), crew.second);
    let ask = |tip: Option<String>, by: Option<&str>| {
        crew.client.call::<WorktreesSetAside>(SetAside {
            path: left.folder().to_owned(),
            tip,
            taken_by: by.map(str::to_owned),
            by: None,
        })
    };
    // Its session is in it until the next listing.
    for _ in 0..TRIES {
        if ask(None, None).await.unwrap().ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // What only asks, or is refused, notes nothing.
    assert!(ask(None, Some("three")).await.unwrap().ok);
    let main = rev(&crew.daemon.repo, "main");
    assert!(!ask(Some(main), Some("three")).await.unwrap().ok);
    let store = Store::open(&Paths::rooted(crew.daemon.root.join("volee")).database()).unwrap();
    let noted = store.all_launches().unwrap();
    assert!(!noted.concat().contains("taken_by"), "{noted:?}");
    let tip = rev(&crew.daemon.repo, "worktree-two");
    let done = ask(Some(tip), Some("three")).await.unwrap();
    assert!(done.ok && !crew.second.exists(), "{done:?}");
    let noted = store.all_launches().unwrap();
    assert!(
        noted
            .iter()
            .any(|body| body.contains(r#""taken_by":"three""#)),
        "{noted:?}"
    );
}

/// Of a session volee gave no worktree: where it started is where it works,
/// and a worktree it only went to is a guess.
#[tokio::test]
async fn the_folder_of_the_last_hook_is_not_where_a_session_works() {
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    let mine = daemon.root.join("mine");
    let nested = daemon.repo.join(".claude/worktrees/nested");
    for (folder, branch) in [(&mine, "mine"), (&nested, "nested")] {
        let folder = folder.to_str().unwrap();
        git(
            &daemon.repo,
            &["worktree", "add", "-q", "-b", branch, folder],
        );
    }
    let gone = daemon.repo.join(".claude/worktrees/gone");
    let (repo, tree) = (&daemon.repo, &daemon.worktree);
    let cases = [
        ("s-main", tree, repo, tree, false),
        ("s-other", tree, &mine, tree, false),
        ("s-gone", tree, &gone, tree, false),
        ("s-still", tree, tree, tree, false),
        ("s-root", repo, repo, repo, false),
        ("s-went", repo, &nested, &nested, true),
    ];
    let mut sessions = Vec::new();
    for (id, start, last, ..) in cases {
        for (event, dir) in [("SessionStart", start), ("Stop", last)] {
            let body = json!({"hook_event_name": event, "session_id": id, "cwd": dir,
                "source": "startup"});
            let path = format!("/hooks/{event}");
            request(daemon.addr, "POST", &path, Some(&body)).await;
        }
        sessions.push(listed(id, last, pid()));
    }
    daemon.harness.set(sessions);
    let mut agents = Vec::new();
    for _ in 0..TRIES {
        agents = snapshot(&daemon.socket).await.agents;
        if cases.iter().all(|case| {
            let mut agents = agents.iter();
            agents.any(|a| a.session_id == case.0 && a.alive && a.cwd == *case.2)
        }) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for (id, _, last, works, guessed) in cases {
        let agent = agents.iter().find(|a| a.session_id == id);
        let agent = agent.unwrap_or_else(|| panic!("{id}: {agents:?}"));
        assert_eq!(&agent.cwd, last, "{id}");
        assert_eq!(agent.folder(), works, "{id}");
        assert_eq!(agent.place_guessed, guessed, "{id}");
    }
}

/// A worker that left a commit and ran its last command elsewhere is listed and
/// proposed with that commit. Only one with nothing left is started by its name.
#[tokio::test]
async fn what_a_stopped_worker_left_is_read_where_it_works() {
    let crew = Crew::new().await;
    let repo = &crew.daemon.repo;
    let cases = ["s-left", "s-moved", "s-idle"];
    let tree = |id: &str| crew.daemon.root.join(id);
    for id in cases {
        let (folder, branch) = (tree(id), format!("worktree-{id}"));
        let folder_text = folder.to_str().unwrap();
        git(
            repo,
            &["worktree", "add", "-q", "-b", &branch, folder_text, "main"],
        );
        let record = of_mission(&crew.daemon, Place::Worker, id, id);
        crew.client.call::<RecordsPut>(record).await.unwrap();
    }
    let other = crew.daemon.root.join("other");
    let folder = other.to_str().unwrap();
    git(
        repo,
        &["worktree", "add", "-q", "-b", "other", folder, "main"],
    );
    for id in ["s-left", "s-moved"] {
        std::fs::write(tree(id).join("left.rs"), "1\n").unwrap();
        git(&tree(id), &["add", "."]);
        git(&tree(id), &["commit", "-qm", "left"]);
    }
    let hook = async |id: &str, name: &str, dir: &Path| {
        let body = json!({"hook_event_name": name, "session_id": id, "cwd": dir,
            "source": "resume", "last_assistant_message": "Done."});
        let path = format!("/hooks/{name}");
        request(crew.daemon.addr, "POST", &path, Some(&body)).await;
    };
    for id in cases {
        hook(id, "SessionStart", &tree(id)).await;
        hook(id, "UserPromptSubmit", &tree(id)).await;
    }
    hook("s-moved", "SessionStart", &other).await;
    hook("s-left", "Stop", repo).await;
    hook("s-moved", "Stop", &other).await;
    hook("s-idle", "Stop", &tree("s-idle")).await;
    let ended = |id: &str| ListedSession {
        alive: false,
        pid: None,
        ..listed(id, repo, pid())
    };
    crew.daemon.harness.set(cases.map(ended).into());
    let has =
        |rows: &[volee_proto::again::Again], id: &str| rows.iter().any(|r| r.session_id == id);
    let mut seen = snapshot(&crew.daemon.socket).await;
    for _ in 0..TRIES {
        if cases
            .iter()
            .all(|id| has(&seen.again, id) || has(&seen.rested, id))
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        seen = snapshot(&crew.daemon.socket).await;
    }
    assert!(has(&seen.again, "s-left"), "{seen:?}");
    assert!(has(&seen.again, "s-moved"), "{seen:?}");
    assert!(has(&seen.rested, "s-idle"), "{seen:?}");
    let agent = |id: &str| seen.agents.iter().find(|a| a.session_id == id).unwrap();
    let left = agent("s-left");
    assert_eq!(left.folder(), tree("s-left"));
    assert_eq!(left.changes.unwrap().ahead, 1);
    // It started again elsewhere: which one is its own is a guess.
    let moved = agent("s-moved");
    assert_eq!((moved.folder(), moved.place_guessed), (&*other, true));
}

/// Two workers whose process was cut after their turn, with nothing left in their
/// worktree: the one the person did not answer is proposed, not taken for done.
#[tokio::test]
async fn a_cut_worker_that_waits_for_an_answer_is_proposed_again() {
    let crew = Crew::new().await;
    let repo = &crew.daemon.repo;
    let cases = [
        ("s-done", "Done."),
        ("s-waits", "All green. I wait for your approval to publish."),
    ];
    for (id, words) in cases {
        let (folder, branch) = (crew.daemon.root.join(id), format!("worktree-{id}"));
        let text = folder.to_str().unwrap();
        git(
            repo,
            &["worktree", "add", "-q", "-b", &branch, text, "main"],
        );
        let record = of_mission(&crew.daemon, Place::Worker, id, id);
        crew.client.call::<RecordsPut>(record).await.unwrap();
        for event in ["SessionStart", "UserPromptSubmit", "Stop"] {
            let body = json!({"hook_event_name": event, "session_id": id, "cwd": folder,
                "source": "startup", "prompt": "Do the export, then publish.",
                "last_assistant_message": words});
            let path = format!("/hooks/{event}");
            request(crew.daemon.addr, "POST", &path, Some(&body)).await;
        }
    }
    let ended = |(id, _): (&str, &str)| ListedSession {
        alive: false,
        pid: None,
        ..listed(id, repo, pid())
    };
    crew.daemon.harness.set(cases.map(ended).into());
    let has =
        |rows: &[volee_proto::again::Again], id: &str| rows.iter().any(|r| r.session_id == id);
    let mut seen = snapshot(&crew.daemon.socket).await;
    for _ in 0..TRIES {
        if has(&seen.rested, "s-done") && has(&seen.again, "s-waits") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        seen = snapshot(&crew.daemon.socket).await;
    }
    let waits = seen.agents.iter().find(|a| a.session_id == "s-waits");
    assert!(waits.unwrap().waits_for_person.is_some(), "{seen:?}");
    assert!(has(&seen.rested, "s-done"), "{seen:?}");
    assert!(has(&seen.again, "s-waits"), "{seen:?}");
    assert!(!has(&seen.rested, "s-waits"), "{seen:?}");
}

/// What the list keeps from an earlier reading is shown, and proves nothing.
#[tokio::test]
async fn a_kept_list_is_no_evidence_for_a_removal() {
    let daemon = merged_worktree(|_| ()).await;
    let client = client(&daemon.socket).await;
    let row = read_whole(&client).await;
    assert_eq!(row.delivered.as_deref(), Some("merged into main"));
    assert_eq!(row.kept_because, None);

    let draft = daemon.worktree.join("docs/draft.md");
    std::fs::write(&draft, "not saved anywhere else").unwrap();
    let shown = listed_now(&client, false).await;
    assert!(shown.rows.contains(&row), "still the old row: {shown:?}");
    let kept = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    assert_eq!(kept.message, "Kept: uncommitted changes");

    git(&daemon.worktree, &["add", "."]);
    git(&daemon.worktree, &["commit", "--quiet", "-m", "One more"]);
    let shown = listed_now(&client, false).await;
    assert!(shown.rows.contains(&row), "still the old row: {shown:?}");
    let kept = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    assert_eq!(kept.message, "Kept: no proof that its work landed");
    assert!(draft.is_file());
}

/// A forge whose list does not come before the gate opens.
#[derive(Default)]
struct SlowForge {
    /// The pull requests merged in the repository.
    landed: std::sync::Mutex<Vec<volee_git::MergedPullRequest>>,
    open: std::sync::atomic::AtomicBool,
}

impl volee_git::Forge for SlowForge {
    fn status(&self) -> volee_git::ForgeStatus {
        volee_git::ForgeStatus {
            program: "gh".into(),
            available: true,
            version: None,
            detail: None,
        }
    }
    fn pull_request(
        &self,
        _: &Path,
        _: &volee_git::BranchHead<'_>,
    ) -> Result<Option<volee_core::delivery::PullRequest>, volee_git::GitError> {
        Ok(None)
    }
    fn pull_requests(
        &self,
        _: &Path,
    ) -> Result<Option<volee_git::PullRequests>, volee_git::GitError> {
        while !self.open.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(None)
    }
    fn merged(&self, _: &Path) -> Result<Vec<volee_git::MergedPullRequest>, volee_git::GitError> {
        Ok(self.landed.lock().unwrap().clone())
    }
    fn merge(
        &self,
        _: &Path,
        _: &volee_core::delivery::PullRequest,
        _: Option<volee_git::MergeMethod>,
    ) -> Result<volee_git::MergeMethod, volee_git::GitError> {
        unreachable!("not asked")
    }
}

#[tokio::test]
async fn the_list_does_not_wait_for_the_forge_and_lets_nothing_go_before_it() {
    let forge = Arc::new(SlowForge::default());
    let slow = Arc::clone(&forge) as Arc<dyn volee_git::Forge>;
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), |sources| {
        sources.forge = Some(slow);
    })
    .await;
    git(
        &daemon.repo,
        &["remote", "add", "origin", "https://github.com/o/alpha.git"],
    );
    let client = client(&daemon.socket).await;
    let mut list = listed_now(&client, true).await;
    for _ in 0..TRIES {
        let read = |row: &WorktreeRow| !row.main && row.ahead == 1;
        if list.rows.iter().any(read) {
            break;
        }
        // Whatever is shown on the way, nothing in it can go.
        let kept = |row: &WorktreeRow| row.kept_because.is_some();
        assert!(list.rows.iter().all(kept), "{list:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
        list = listed_now(&client, false).await;
    }
    let row = list.rows.iter().find(|row| !row.main).unwrap().clone();
    assert!(list.reading && row.unread && row.ahead == 1, "{list:?}");
    assert_eq!(
        row.kept_because.as_deref(),
        Some("no proof yet that its work landed, its pull requests are being read")
    );
    let kept = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    assert!(!kept.ok && daemon.worktree.is_dir(), "{kept:?}");

    forge.open.store(true, std::sync::atomic::Ordering::SeqCst);
    let row = read_whole(&client).await;
    assert_eq!(
        row.kept_because.as_deref(),
        Some("no proof that its work landed: no merged pull request holds it")
    );
}

/// Its work landed, but volee did not note that it made it (ADR 0035): only
/// the person's word lets it go, and it passes over nothing else.
#[tokio::test]
async fn a_worktree_volee_did_not_note_goes_only_when_the_person_agrees() {
    let forge = Arc::new(SlowForge {
        open: true.into(),
        ..SlowForge::default()
    });
    let theirs = Arc::clone(&forge) as Arc<dyn volee_git::Forge>;
    let daemon = start_with(
        Options {
            personal_rules: None,
            alive: false,
        },
        Duration::from_secs(60),
        |sources| {
            sources.programs = volee_mux::programs::read_machine;
            sources.forge = Some(theirs);
        },
    )
    .await;
    let (repo, worktree) = (daemon.repo.clone(), daemon.worktree.clone());
    // The branch went into another one, which was reviewed and squashed.
    git(
        &repo,
        &["switch", "--quiet", "-c", "sprint", "feat/invoices"],
    );
    std::fs::write(repo.join("reviewed.md"), "more").unwrap();
    git(&repo, &["add", "reviewed.md"]);
    git(&repo, &["commit", "--quiet", "-m", "Review"]);
    let head = git(&repo, &["rev-parse", "HEAD"]);
    git(&repo, &["switch", "--quiet", "main"]);
    git(&repo, &["merge", "--quiet", "--squash", "sprint"]);
    git(&repo, &["commit", "--quiet", "-m", "Sprint (#9)"]);
    let merge = git(&repo, &["rev-parse", "HEAD"]);
    let changed = git(&repo, &["diff", "--name-only", "main~1", "feat/invoices"]);
    for file in changed.lines() {
        std::fs::write(repo.join(file), "rewritten since").unwrap();
    }
    git(&repo, &["commit", "--quiet", "-am", "Later"]);
    let url = "https://github.com/o/alpha.git";
    git(&repo, &["remote", "add", "origin", url]);
    git(&repo, &["update-ref", "refs/remotes/origin/main", "main"]);
    *forge.landed.lock().unwrap() = vec![volee_git::MergedPullRequest {
        number: 9,
        state: volee_core::delivery::PrState::Merged,
        head,
        base: "main".to_owned(),
        merge_commit: merge,
    }];
    let client = client(&daemon.socket).await;
    let row = read_whole(&client).await;
    let proof = "held by pull request #9, merged into main";
    assert_eq!(row.if_agreed.as_deref(), Some(proof), "{row:?}");

    let alone = client.call::<WorktreesTidy>(tidying(&row)).await.unwrap();
    assert!(!alone.ok && alone.message.contains(proof), "{alone:?}");
    let agreed = || TidyWorktree {
        not_noted: true,
        ..tidying(&row)
    };
    std::fs::write(worktree.join("draft"), "x").unwrap();
    let dirty = client.call::<WorktreesTidy>(agreed()).await.unwrap();
    assert_eq!(dirty.message, "Kept: uncommitted changes");
    std::fs::remove_file(worktree.join("draft")).unwrap();
    let mut shell = std::process::Command::new("sleep")
        .arg("60")
        .current_dir(&worktree)
        .spawn()
        .unwrap();
    let busy = client.call::<WorktreesTidy>(agreed()).await.unwrap();
    shell.kill().unwrap();
    shell.wait().unwrap();
    assert!(!busy.ok && busy.message.contains("runs in it"), "{busy:?}");
    assert!(worktree.is_dir());

    let gone = client.call::<WorktreesTidy>(agreed()).await.unwrap();
    assert!(gone.ok && gone.message.contains(proof), "{gone:?}");
    assert!(!worktree.exists());
    let kept = git(&repo, &["branch", "--list", "feat/invoices"]);
    assert!(kept.contains("feat/invoices"), "the branch stays");
}

/// The launch of the coordinator of a mission, or of a worker of it.
fn of_mission(daemon: &Running, kind: Place, name: &str, session: &str) -> LaunchRecord {
    LaunchRecord {
        id: session.to_owned(),
        kind,
        name: name.to_owned(),
        session_id: Some(session.to_owned()),
        mission: Some("refunds".to_owned()),
        cwd: daemon.repo.clone(),
        trees: (kind == Place::Mission).then(Vec::new),
        ..LaunchRecord::default()
    }
}

/// Two workers of a mission on one branch, over the socket and the hooks: the
/// second delivers, and the first reads it at its next hook, once.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn two_workers_share_the_branch_of_their_mission() {
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), |sources| {
        sources.programs = volee_mux::programs::read_machine;
    })
    .await;
    let session = |id: &str, dir: &Path| ListedSession {
        alive: true,
        pid: Some(pid()),
        name: Some(id.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), dir, AgentState::Idle)
    };
    daemon.harness.set(vec![
        session("s-coord", &daemon.repo),
        session("s-one", &daemon.repo),
        session("s-two", &daemon.repo),
    ]);
    let client = client(&daemon.socket).await;
    let coordinator = of_mission(&daemon, Place::Mission, "refunds", "s-coord");
    client
        .call::<RecordsPut>(coordinator.clone())
        .await
        .unwrap();
    let one = of_mission(&daemon, Place::Worker, "one", "s-one");
    let one = client.call::<MissionSeat>(one).await.unwrap();
    let two = of_mission(&daemon, Place::Worker, "two", "s-two");
    let two = client.call::<MissionSeat>(two).await.unwrap();
    let (first, second) = (one.seat.clone().unwrap(), two.seat.clone().unwrap());
    assert!(!first.own && second.own);
    assert_eq!(second.branch, "mission/refunds");
    // A client that puts its own copy again takes nothing back.
    for old in [
        coordinator,
        LaunchRecord {
            seat: None,
            ..two.clone()
        },
    ] {
        client.call::<RecordsPut>(old).await.unwrap();
    }
    git(
        &daemon.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "worktree-two",
            second.folder.to_str().unwrap(),
            "mission/refunds",
        ],
    );
    std::fs::write(second.folder.join("two.rs"), "2\n").unwrap();
    git(&second.folder, &["add", "."]);
    git(&second.folder, &["commit", "-qm", "two"]);

    let deliver = async |by: Option<&str>| {
        let by = by.map(str::to_owned);
        client
            .call::<MissionDeliver>(DeliverParams { by })
            .await
            .unwrap()
    };
    for other in [None, Some("s-coord"), Some("nobody")] {
        let said = deliver(other).await;
        assert!(!said.ok && said.message.starts_with("refused"), "{said:?}");
    }
    let mut done = deliver(Some("s-two")).await;
    for _ in 0..TRIES {
        // Not listed yet: volee does not know who calls.
        if done.ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        done = deliver(Some("s-two")).await;
    }
    assert_eq!(
        done.message,
        "Delivered into mission/refunds: 1 commit, 1 file"
    );
    assert!(first.folder.join("two.rs").exists());

    let hook = async |name: &str| {
        let body = json!({"hook_event_name": name, "session_id": "s-one", "cwd": first.folder});
        let path = format!("/hooks/{name}");
        let (status, said) = request(daemon.addr, "POST", &path, Some(&body)).await;
        assert_eq!(status, 200);
        said.to_string()
    };
    assert!(!hook("Stop").await.contains("two delivered"));
    let said = hook("UserPromptSubmit").await;
    assert!(
        said.contains("two delivered into mission/refunds") && said.contains("two.rs"),
        "{said}"
    );
    assert!(!hook("PreToolUse").await.contains("delivered"), "said once");
    // The work is the mission's: one card, once everybody rests.
    for (id, dir) in [("s-coord", &daemon.repo), ("s-two", &second.folder)] {
        for name in ["UserPromptSubmit", "Stop"] {
            let body = json!({"hook_event_name": name, "session_id": id, "cwd": dir});
            request(daemon.addr, "POST", &format!("/hooks/{name}"), Some(&body)).await;
        }
    }
    daemon.harness.set(vec![
        session("s-coord", &daemon.repo),
        session("s-one", &first.folder),
        session("s-two", &second.folder),
    ]);
    let cards = async |want: &[(&str, bool)]| {
        for _ in 0..TRIES {
            let view = client
                .call::<ViewAgents>(ViewParams::default())
                .await
                .unwrap();
            let is = |(id, finished): &(&str, bool)| {
                let card = view.agents.iter().find(|a| a.session_id == *id);
                card.is_some_and(|card| card.finished_work == *finished)
            };
            if want.iter().all(is) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("never {want:?}");
    };
    // Whether what was asked is said done or not.
    let view = cards(&[("s-coord", true), ("s-one", false), ("s-two", false)]).await;
    let card = view
        .agents
        .iter()
        .find(|a| a.session_id == "s-coord")
        .unwrap();
    let repo = card.repo.clone().unwrap();
    assert_eq!(repo.branch.as_deref(), Some("mission/refunds"));
    assert_eq!(repo.base.as_deref(), Some("main"));
    // Not while something is not delivered.
    git(
        &second.folder,
        &["commit", "-q", "--allow-empty", "-m", "more"],
    );
    cards(&[("s-coord", false)]).await;
    // Nor is its worker released, whoever asks, and nothing is noted.
    let release = async |by: Option<&str>, step: ReleaseStep| {
        client
            .call::<MissionRelease>(ReleaseParams {
                session_id: "s-two".to_owned(),
                step,
                by: by.map(str::to_owned),
                ..ReleaseParams::default()
            })
            .await
            .unwrap()
    };
    for by in [None, Some("s-coord")] {
        for step in [ReleaseStep::Check, ReleaseStep::Done] {
            let refused = release(by, step).await;
            assert!(!refused.ok);
            assert!(
                refused
                    .message
                    .contains("commits that are not in mission/refunds"),
                "{}",
                refused.message
            );
        }
    }
    // Unless somebody went on with it: its coordinator says so, not another
    // worker, and not of nobody.
    let taken = async |by: Option<&str>, taker: &str| {
        let params = ReleaseParams {
            session_id: "s-two".to_owned(),
            taken_by: Some(taker.to_owned()),
            by: by.map(str::to_owned),
            ..ReleaseParams::default()
        };
        client.call::<MissionRelease>(params).await.unwrap()
    };
    assert!(taken(Some("s-coord"), "one").await.ok);
    assert!(taken(None, "one").await.ok);
    for (by, taker) in [("s-one", "one"), ("s-coord", "two"), ("s-coord", " ")] {
        let refused = taken(Some(by), taker).await;
        assert!(refused.message.starts_with("refused: "), "{refused:?}");
    }
    git(
        &second.folder,
        &["reset", "-q", "--keep", "mission/refunds"],
    );
    cards(&[("s-coord", true)]).await;
    std::fs::write(second.folder.join("left.txt"), "x").unwrap();
    let refused = release(None, ReleaseStep::Check).await;
    assert!(
        refused
            .message
            .contains("not committed in its worktree: left.txt")
    );
    std::fs::remove_file(second.folder.join("left.txt")).unwrap();
    // Another worker does not release it; nor anybody while it is looked at.
    let refused = release(Some("s-one"), ReleaseStep::Check).await;
    assert!(
        refused.message.starts_with("refused: only the coordinator"),
        "{refused:?}"
    );
    let look = async |session: Option<&str>| {
        let shown = Looking {
            pid: std::process::id(),
            session_id: session.map(str::to_owned),
        };
        client.call::<LiveLooking>(shown).await.unwrap();
    };
    look(Some("s-two")).await;
    let refused = release(Some("s-coord"), ReleaseStep::Ends).await;
    assert!(!refused.ok, "{refused:?}");
    look(None).await;
    let may = release(Some("s-coord"), ReleaseStep::Check).await;
    assert!(may.ok, "{may:?}");
    assert_eq!(may.record.unwrap().done_at, None, "a check notes nothing");
    assert!(release(Some("s-coord"), ReleaseStep::Done).await.ok);
    let lines = journal(&daemon).await;
    let line = lines.iter().find(|l| l.kind == "release").unwrap();
    assert!(line.message.contains("two released by"), "{line:?}");
    assert!(line.message.contains("claude --resume s-two"), "{line:?}");

    let work = client
        .call::<WorkGet>(AgentRef {
            session_id: "s-coord".to_owned(),
        })
        .await
        .unwrap();
    assert_eq!(work.files.len(), 1, "{work:?}");
    let merged = client
        .call::<Merge>(MergeParams {
            session_id: "s-coord".to_owned(),
            tip: work.tip.unwrap(),
            base: work.base,
            by: None,
            dry_run: false,
        })
        .await
        .unwrap();
    assert!(merged.ok, "{merged:?}");
    cards(&[("s-coord", false)]).await;
    // Each worktree is judged by what it delivers into, and goes with its
    // branch.
    daemon.harness.set(vec![session("s-coord", &daemon.repo)]);
    // Claude Code left a lock, and its process is gone.
    let two = second.folder.to_str().unwrap();
    let reason = "claude session two (pid 4194303 start 1)";
    git(&daemon.repo, &["worktree", "lock", "--reason", reason, two]);
    // Somebody checks the merged branch, on no branch.
    let looked = daemon.root.join("looked");
    let folder = looked.to_str().unwrap();
    git(
        &daemon.repo,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            folder,
            "mission/refunds",
        ],
    );
    let mut left = Vec::new();
    for _ in 0..TRIES {
        let rows = listed_now(&client, true).await.rows;
        left = rows.into_iter().filter(|row| !row.main).collect();
        left.retain(|row: &WorktreeRow| row.path != daemon.worktree);
        if left.len() == 3 && left.iter().all(|row| row.kept_because.is_none()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let detached = left.iter().position(|row| row.branch.is_none()).unwrap();
    let detached = left.remove(detached);
    assert_eq!(detached.delivered.as_deref(), Some("its commit is in main"));
    left.sort_by(|a, b| a.path.cmp(&b.path));
    let said: Vec<_> = left
        .iter()
        .map(|row| {
            (
                row.branch.as_deref(),
                row.base.as_deref(),
                row.mission.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (Some("mission/refunds"), Some("main"), Some("refunds")),
            (
                Some("worktree-two"),
                Some("mission/refunds"),
                Some("refunds")
            ),
        ]
    );
    for row in &left {
        assert_eq!(row.kept_because, None, "{row:?}");
        assert!(row.branches.iter().all(|b| b.goes), "{row:?}");
    }
    // The lock goes with the worktree, and a commit on no branch loses nothing.
    for row in [&detached, &left[1]] {
        let gone = client
            .call::<WorktreesTidy>(TidyWorktree {
                repo: row.repo.clone(),
                path: row.path.clone(),
                ..TidyWorktree::default()
            })
            .await
            .unwrap();
        assert!(gone.ok, "{gone:?}");
        assert!(!row.path.exists());
    }
    assert!(!detached.path.exists());

    let line = journal(&daemon)
        .await
        .into_iter()
        .find(|l| l.kind == "deliver");
    let line = line.unwrap();
    assert!(
        line.automatic && line.message.starts_with("two: Delivered"),
        "{line:?}"
    );
}

/// The launches exactly as 0.23.1 wrote them, with none of the fields of ADR
/// 0050: the workers keep a branch each, a new one gets one too, and each work
/// is read and merged on its worker until the mission is closed.
#[tokio::test]
async fn a_mission_opened_by_0_23_1_ends_the_way_it_began() {
    let daemon = start(Options {
        personal_rules: None,
        alive: false,
    })
    .await;
    let cwd = daemon.repo.display();
    let bodies = [
        (
            "s-coord",
            format!(
                r#"{{"id":"s-coord","kind":"mission","name":"refunds","session_id":"s-coord","mission":"refunds","objective":"Refunds","parent":null,"task":"Refunds","cwd":"{cwd}"}}"#
            ),
        ),
        (
            ID,
            format!(
                r#"{{"id":"{ID}","kind":"worker","name":"billing","session_id":"{ID}","mission":"refunds","objective":null,"parent":"s-coord","task":"Bill","cwd":"{cwd}","branch":{{"name":"worktree-billing","absent_at":100}}}}"#
            ),
        ),
    ];
    let store = Store::open(&Paths::rooted(daemon.root.join("volee")).database()).unwrap();
    for (id, body) in &bodies {
        store.put_launch(id, body, 100).unwrap();
    }
    let client = client(&daemon.socket).await;
    let more = LaunchRecord {
        trees: None,
        ..of_mission(&daemon, Place::Worker, "more", "s-more")
    };
    let given = client.call::<MissionSeat>(more.clone()).await.unwrap();
    // Its task is an action of the mission, and nothing else changes.
    let noted = LaunchRecord {
        action: Some(1),
        // Which action that is, told from any other of that number.
        launched_for: given.launched_for.clone(),
        ..more
    };
    assert_eq!(given, noted, "launched as before");
    let of = given
        .launched_for
        .as_ref()
        .map(|of| (&*of.mission, of.action));
    assert_eq!(of, Some(("s-coord", 1)));
    // Its workers leave when it is closed, as before.
    let refused = client
        .call::<MissionRelease>(ReleaseParams {
            session_id: ID.to_owned(),
            ..ReleaseParams::default()
        })
        .await
        .unwrap();
    assert!(!refused.ok, "{refused:?}");
    assert!(!daemon.repo.join(".claude/worktrees").exists());
    // The work is still on its worker, and the person merges it there.
    assert!(finished_work(&daemon).await.tip.is_some());
    let merged = merge(&daemon).await;
    assert!(merged.ok, "{merged:?}");
    let shown = snapshot(&daemon.socket).await;
    assert!(shown.missions.iter().any(|m| m.name == "refunds"));
    daemon
        .harness
        .set(vec![listed("s-more", &daemon.repo, pid())]);
    for _ in 0..TRIES {
        let agents = snapshot(&daemon.socket).await.agents;
        if agents.iter().any(|a| a.session_id == "s-more" && a.alive) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    client
        .call::<RecordsCloseMission>(CloseMissionParams {
            name: "refunds".to_owned(),
            summary: String::new(),
            by: None,
            keep: Vec::new(),
            report: String::new(),
            frozen: false,
            undone: vec![1],
            leaves: None,
        })
        .await
        .unwrap();
    assert_eq!(store.open_launches().unwrap(), Vec::<String>::new());
}

/// A mission with two workers, both listed: the first works in its worktree,
/// the second beside it with a commit of its own.
struct Crew {
    daemon: Running,
    client: volee_proto::client::Client,
    first: PathBuf,
    second: PathBuf,
}

fn listed(id: &str, dir: &Path, pid: u32) -> ListedSession {
    ListedSession {
        alive: true,
        pid: Some(pid),
        name: Some(id.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), dir, AgentState::Idle)
    }
}

impl Crew {
    async fn new() -> Self {
        Self::with(None).await
    }

    async fn with(personal_rules: Option<&str>) -> Self {
        Self::reading(personal_rules, |_| {}).await
    }

    /// The same, for a daemon that reads elsewhere what `change` says.
    async fn reading(
        personal_rules: Option<&str>,
        change: impl FnOnce(&mut EvidenceSources),
    ) -> Self {
        let options = Options {
            personal_rules,
            alive: false,
        };
        let daemon = start_with(options, Duration::from_secs(60), |sources| {
            sources.programs = volee_mux::programs::read_machine;
            change(sources);
        })
        .await;
        daemon
            .harness
            .set(vec![listed("s-coord", &daemon.repo, pid())]);
        let client = client(&daemon.socket).await;
        let coordinator = of_mission(&daemon, Place::Mission, "refunds", "s-coord");
        client.call::<RecordsPut>(coordinator).await.unwrap();
        let mut folders = Vec::new();
        for name in ["one", "two"] {
            let record = of_mission(&daemon, Place::Worker, name, &format!("s-{name}"));
            let given = client.call::<MissionSeat>(record).await.unwrap();
            folders.push(given.seat.unwrap().folder);
        }
        let [first, second] = <[PathBuf; 2]>::try_from(folders).unwrap();
        let folder = second.to_str().unwrap();
        let add = ["worktree", "add", "-q", "-b", "worktree-two", folder];
        git(&daemon.repo, &[&add[..], &["mission/refunds"]].concat());
        std::fs::write(second.join("two.rs"), "2\n").unwrap();
        git(&second, &["add", "."]);
        git(&second, &["commit", "-qm", "two"]);
        let crew = Self {
            daemon,
            client,
            first,
            second,
        };
        let all = ["s-coord", "s-one", "s-two"];
        crew.list(&all);
        crew.sees(&all).await;
        crew
    }

    /// Waits until volee sees that these agents run, and no other of the crew.
    /// One it never saw may still come: a list without it proves nothing.
    async fn sees(&self, ids: &[&str]) {
        let mut seen = Vec::new();
        for _ in 0..TRIES {
            seen = snapshot(&self.daemon.socket).await.agents;
            let runs = |id: &&str| seen.iter().any(|a| a.session_id == *id && a.alive);
            if ["s-coord", "s-one", "s-two"]
                .iter()
                .all(|id| runs(id) == ids.contains(id))
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("never saw only {ids:?} run: {seen:?}");
    }

    fn list(&self, ids: &[&str]) {
        let dir = |id: &str| match id {
            "s-one" => &self.first,
            "s-two" => &self.second,
            _ => &self.daemon.repo,
        };
        let sessions = ids.iter().map(|id| listed(id, dir(id), pid()));
        self.daemon.harness.set(sessions.collect());
    }

    async fn hook(&self, id: &str, name: &str, dir: &Path) {
        let body = json!({"hook_event_name": name, "session_id": id, "cwd": dir,
            "reason": "prompt_input_exit"});
        let path = format!("/hooks/{name}");
        request(self.daemon.addr, "POST", &path, Some(&body)).await;
    }

    /// Once volee knows the worker; what it answers in the end.
    async fn deliver(&self) -> volee_proto::trees::Delivered {
        let by = Some("s-two".to_owned());
        for _ in 0..TRIES {
            let by = by.clone();
            let said = self.client.call::<MissionDeliver>(DeliverParams { by });
            let said = said.await.unwrap();
            if said.ok {
                return said;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let said = self.client.call::<MissionDeliver>(DeliverParams { by });
        said.await.unwrap()
    }

    async fn release(&self, who: &str, step: ReleaseStep) -> volee_proto::trees::Release {
        let params = ReleaseParams {
            session_id: who.to_owned(),
            step,
            by: None,
            ..ReleaseParams::default()
        };
        self.client.call::<MissionRelease>(params).await.unwrap()
    }

    /// Whether the mission comes to say that its work is finished.
    async fn finishes(&self) -> bool {
        for _ in 0..TRIES {
            let view = self.client.call::<ViewAgents>(ViewParams::default());
            let done =
                |a: &volee_proto::methods::AgentCard| a.session_id == "s-coord" && a.finished_work;
            if view.await.unwrap().agents.iter().any(done) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }
}

/// The silence of its workers leaves the work of a mission to the person: no rule
/// merges it before somebody says that each action is done.
#[tokio::test]
async fn no_rule_merges_what_nobody_said_is_done() {
    let rules = "return { auto_merge_repos = { '{REPO}' }, auto_merge = true }";
    let crew = Crew::with(Some(rules)).await;
    assert!(crew.deliver().await.ok);
    let dirs = [&crew.daemon.repo, &crew.first, &crew.second];
    for (id, dir) in ["s-coord", "s-one", "s-two"].into_iter().zip(dirs) {
        crew.hook(id, "UserPromptSubmit", dir).await;
        crew.hook(id, "Stop", dir).await;
    }
    assert!(crew.finishes().await);
    let merged = async || {
        let entries = journal(&crew.daemon).await;
        entries
            .iter()
            .any(|e| e.kind == "merge" && e.branch == "mission/refunds")
    };
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!merged().await, "{:?}", journal(&crew.daemon).await);
    // A worker rests and delivered everything, but for a file it wrote since.
    let stray = crew.second.join("notes.txt");
    std::fs::write(&stray, "to sort\n").unwrap();
    for id in [1, 2] {
        let params = DoneParams {
            result: "it works".to_owned(),
            action: Some(ActionRef {
                mission: "refunds".to_owned(),
                id,
            }),
            ..DoneParams::default()
        };
        let said = crew.client.call::<MissionDone>(params).await.unwrap();
        assert!(said.ok, "{said:?}");
    }
    let mut held = None;
    for _ in 0..TRIES {
        let entries = journal(&crew.daemon).await;
        held = entries.into_iter().find(|e| e.kind == "held-files");
        if held.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let held = held.expect("the Journal says why").message;
    let whose = "1 file is not committed in the worktree of two.";
    assert!(held.contains(whose), "{held}");
    assert!(!merged().await, "{:?}", journal(&crew.daemon).await);
    std::fs::remove_file(stray).unwrap();
    for _ in 0..TRIES {
        if merged().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never merged: {:?}", journal(&crew.daemon).await);
}

/// git hangs in the folder of one worker, then answers: the person who asks for the merge
/// is told where, and does not wait for volee to ask again by itself.
#[tokio::test]
async fn a_merge_of_a_mission_asks_git_again_where_a_worker_was_silent() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("git");
    let waits = "while [ -e \"$2.hold\" ]; do sleep 0.02; done";
    script(&program, &format!("{waits}\nexec git \"$@\""));
    let crew = Crew::reading(None, |sources| {
        let git = GitCli::with_program(&program)
            .timeout(Duration::from_secs(2))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        sources.git = Some(Arc::new(git));
    })
    .await;
    assert!(crew.deliver().await.ok);
    let dirs = [&crew.daemon.repo, &crew.first, &crew.second];
    for (id, dir) in ["s-coord", "s-one", "s-two"].into_iter().zip(dirs) {
        crew.hook(id, "UserPromptSubmit", dir).await;
        crew.hook(id, "Stop", dir).await;
    }
    assert!(crew.finishes().await);
    let mut hold = crew.second.clone().into_os_string();
    hold.push(".hold");
    std::fs::write(&hold, "").unwrap();
    let merge = async || {
        let asked = MergeParams {
            session_id: "s-coord".to_owned(),
            tip: rev(&crew.daemon.repo, "mission/refunds"),
            base: Some("main".to_owned()),
            dry_run: true,
            ..MergeParams::default()
        };
        crew.client.call::<Merge>(asked).await.unwrap().message
    };
    let where_it_is = crew.second.to_string_lossy().into_owned();
    let mut said = String::new();
    for _ in 0..TRIES {
        said = merge().await;
        if said.contains("git could not read") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let says = format!("git could not read {where_it_is}: ");
    assert!(said.contains(&says), "{said}");
    // Several times: volee waits longer and longer before it asks by itself.
    for _ in 0..2 {
        assert!(merge().await.contains(&says));
    }
    std::fs::remove_file(&hold).unwrap();
    let said = merge().await;
    assert!(!said.contains("git could not read"), "{said}");
}

#[tokio::test]
async fn a_worker_whose_delivered_worktree_was_tidied_is_done() {
    let crew = Crew::new().await;
    assert!(crew.deliver().await.ok);
    let dirs = [&crew.daemon.repo, &crew.first, &crew.second];
    for (id, dir) in ["s-coord", "s-one", "s-two"].into_iter().zip(dirs) {
        crew.hook(id, "UserPromptSubmit", dir).await;
        crew.hook(id, "Stop", dir).await;
    }
    crew.hook("s-two", "SessionEnd", &crew.second).await;
    assert!(crew.finishes().await);
    crew.list(&["s-coord", "s-one"]);
    crew.sees(&["s-coord", "s-one"]).await;
    let mut gone = None;
    for _ in 0..TRIES {
        let params = TidyWorktree {
            repo: crew.daemon.repo.clone(),
            path: crew.second.clone(),
            ..TidyWorktree::default()
        };
        let said = crew.client.call::<WorktreesTidy>(params).await.unwrap();
        let removed = said.ok;
        gone = Some(said);
        if removed {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!crew.second.exists(), "{gone:?}");
    // The listing after it.
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(crew.finishes().await);
    // Still found, by the name too, though no list shows it any more.
    for who in ["s-two", "two"] {
        let said = crew.release(who, ReleaseStep::Check).await;
        assert!(said.ok, "{who}: {said:?}");
        assert!(said.record.unwrap().done_at.is_some());
    }
}

/// What a launch says is run again by a resume: once written, nobody changes
/// it, and nobody writes another one over a session that was there.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One launch, tried in every way.
async fn an_agent_changes_nothing_of_what_was_launched() {
    const OLD: &str = "77777777-2222-4333-8444-555555555555";
    const REST: &str = "33333333-2222-4333-8444-555555555555";
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start_with(options, Duration::from_secs(60), |sources| {
        sources.programs = volee_mux::programs::read_machine;
    })
    .await;
    let start = json!({"hook_event_name": "SessionStart", "session_id": ID,
        "cwd": daemon.worktree, "source": "startup"});
    request(daemon.addr, "POST", "/hooks/SessionStart", Some(&start)).await;
    let client = client(&daemon.socket).await;
    let rest = common::a_process();
    daemon.harness.set(vec![ListedSession {
        alive: true,
        pid: Some(rest),
        name: Some("rest".to_owned()),
        ..ListedSession::new(SessionKey::claude(REST), &daemon.root, AgentState::Idle)
    }]);
    let link = LinkParams {
        session: REST.to_owned(),
        role: Role::Lead,
        source: RoleSource::Linked,
        by: None,
    };
    for _ in 0..TRIES {
        if client.call::<RolesLink>(link.clone()).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let made = LaunchRecord {
        id: "l1".to_owned(),
        kind: Place::Worker,
        name: "api".to_owned(),
        cwd: daemon.repo.clone(),
        options: vec!["--effort".to_owned(), "high".to_owned()],
        ..LaunchRecord::default()
    };
    client.call::<RecordsPut>(made.clone()).await.unwrap();
    // The daemon gives it its colours on its own, sooner or later.
    let kept = || {
        let store = Store::open(&Paths::rooted(daemon.root.join("volee")).database()).unwrap();
        let bare = |body: &String| {
            let mut record: LaunchRecord = serde_json::from_str(body).unwrap();
            record.plumage = None;
            serde_json::to_string(&record).unwrap()
        };
        let all: Vec<String> = store.open_launches().unwrap().iter().map(bare).collect();
        all
    };
    let unsafe_option = vec!["--dangerously-skip-permissions".to_owned()];
    let evil = [
        LaunchRecord {
            options: unsafe_option.clone(),
            ..made.clone()
        },
        LaunchRecord {
            cwd: daemon.root.clone(),
            ..made.clone()
        },
        LaunchRecord {
            task: Some("do that instead".to_owned()),
            ..made.clone()
        },
        LaunchRecord {
            taken_by: Some("somebody".to_owned()),
            left_by: Some("gone".to_owned()),
            branch: Some(NewBranch {
                name: "main".to_owned(),
                absent_at: 1,
            }),
            ..made.clone()
        },
        LaunchRecord {
            session_id: Some(ID.to_owned()),
            ..made.clone()
        },
        // Another launch, over a session that was there.
        LaunchRecord {
            id: "l2".to_owned(),
            session_id: Some(ID.to_owned()),
            options: unsafe_option.clone(),
            ..made.clone()
        },
        LaunchRecord {
            id: ID.to_owned(),
            session_id: Some(ID.to_owned()),
            options: unsafe_option.clone(),
            ..made.clone()
        },
        // Over a conversation volee never heard of.
        LaunchRecord {
            id: "l3".to_owned(),
            session_id: Some(OLD.to_owned()),
            options: unsafe_option.clone(),
            ..made.clone()
        },
        LaunchRecord {
            id: OLD.to_owned(),
            session_id: Some(OLD.to_owned()),
            options: unsafe_option.clone(),
            ..made.clone()
        },
        // A session of another id than its own, which volee's client never says.
        LaunchRecord {
            id: "l4".to_owned(),
            session_id: Some("66666666-2222-4333-8444-555555555555".to_owned()),
            ..made.clone()
        },
    ];
    let transcript = daemon.projects.join("p").join(format!("{OLD}.jsonl"));
    std::fs::write(transcript, "{}\n").unwrap();
    let before = kept();
    assert_eq!(before.len(), 1);
    // Even a lead.
    let who = common::run_by(rest);
    for record in evil {
        let _ = client.call::<RecordsPut>(record.clone()).await;
        assert_eq!(kept(), before, "{record:?}");
        // The other call that writes one.
        let seat = client.call::<MissionSeat>(record.clone());
        assert!(seat.await.is_err(), "{record:?}");
        assert_eq!(kept(), before, "{record:?}");
    }
    // Nor in two calls: a launch of its own, then that conversation.
    let mut own = LaunchRecord {
        id: "l5".to_owned(),
        name: "own".to_owned(),
        parent: Some(REST.to_owned()),
        options: unsafe_option,
        ..made.clone()
    };
    assert!(
        client.call::<RecordsPut>(own.clone()).await.is_err(),
        "volee would give these options again (ADR 0067)"
    );
    assert_eq!(kept(), before);
    own.options.clone_from(&made.options);
    client.call::<RecordsPut>(own.clone()).await.unwrap();
    own.session_id = Some(OLD.to_owned());
    assert!(client.call::<RecordsPut>(own).await.is_err());
    assert!(!kept().join("").contains(OLD));
    drop(who);
    // The person's client adds the session that came, and nothing else.
    let came = LaunchRecord {
        session_id: Some(ID.to_owned()),
        options: Vec::new(),
        ..made
    };
    let _ = client.call::<RecordsPut>(came).await;
    let now: LaunchRecord = serde_json::from_str(&kept()[0]).unwrap();
    assert_eq!(now.options, ["--effort", "high"]);
}

/// A client that had no answer in time takes its launch back, and its first
/// call may be the last one read.
#[tokio::test]
async fn a_launch_taken_back_before_it_was_read_is_not_written() {
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start(options).await;
    let client = client(&daemon.socket).await;
    let late = LaunchRecord {
        id: "late".to_owned(),
        kind: Place::Worker,
        name: "api".to_owned(),
        cwd: daemon.repo.clone(),
        ..LaunchRecord::default()
    };
    let id = late.id.clone();
    client
        .call::<RecordsClose>(FailedParams::of(id))
        .await
        .unwrap();
    assert!(client.call::<RecordsPut>(late.clone()).await.is_err());
    assert!(client.call::<MissionSeat>(late).await.is_err());
    let store = Store::open(&Paths::rooted(daemon.root.join("volee")).database()).unwrap();
    assert_eq!(store.open_launches().unwrap(), Vec::<String>::new());
}

/// What a client writes in a launch gives no place on a branch.
#[tokio::test]
async fn a_place_a_client_made_up_delivers_nothing() {
    let crew = Crew::new().await;
    let mut forged = LaunchRecord {
        id: "forged".to_owned(),
        done_at: Some(1),
        ..of_mission(&crew.daemon, Place::Worker, "x", "s-two")
    };
    forged.seat = Some(volee_proto::records::Seat {
        branch: "main".to_owned(),
        mission_folder: crew.daemon.repo.clone(),
        folder: crew.second.clone(),
        own: true,
        given_at: 0,
    });
    crew.client.call::<RecordsPut>(forged).await.unwrap();
    let before = rev(&crew.daemon.repo, "main");
    let said = crew.deliver().await;
    assert_eq!(before, rev(&crew.daemon.repo, "main"), "{said:?}");
    assert!(said.message.contains("into mission/refunds"), "{said:?}");
    let store = Store::open(&Paths::rooted(crew.daemon.root.join("volee")).database()).unwrap();
    let kept = store.open_launches().unwrap().join("\n");
    assert!(!kept.contains(r#""branch":"main""#), "{kept}");
}

#[tokio::test]
async fn work_on_no_branch_is_not_released_as_delivered() {
    let crew = Crew::new().await;
    for _ in 0..TRIES {
        let agents = snapshot(&crew.daemon.socket).await.agents;
        if agents.iter().any(|a| a.session_id == "s-one") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    for on in [
        &["checkout", "-q", "--detach"][..],
        &["checkout", "-qb", "aside"],
    ] {
        git(&crew.first, on);
        std::fs::write(crew.first.join("work.rs"), on.join(" ")).unwrap();
        git(&crew.first, &["add", "."]);
        git(&crew.first, &["commit", "-qm", "work"]);
        let said = crew.release("s-one", ReleaseStep::Check).await;
        assert!(!said.ok, "{said:?}");
        assert!(said.message.contains("mission/refunds"), "{said:?}");
    }
}

#[tokio::test]
async fn a_worktree_on_no_branch_in_the_middle_of_a_rebase_is_kept() {
    let crew = Crew::new().await;
    let looked = crew.daemon.root.join("looked");
    let folder = looked.to_str().unwrap();
    git(
        &crew.daemon.repo,
        &["worktree", "add", "-q", "--detach", folder, "main"],
    );
    let dir = PathBuf::from(rev(&looked, "--absolute-git-dir"));
    std::fs::create_dir(dir.join("rebase-merge")).unwrap();
    let mut row = None;
    for _ in 0..TRIES {
        let rows = listed_now(&crew.client, true).await.rows;
        row = rows
            .into_iter()
            .find(|row| row.path == looked && !row.unread);
        if row.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let why = row.unwrap().kept_because;
    assert_eq!(why.as_deref(), Some("a rebase is under way in it"));
    let params = TidyWorktree {
        repo: crew.daemon.repo.clone(),
        path: looked.clone(),
        ..TidyWorktree::default()
    };
    let said = crew.client.call::<WorktreesTidy>(params).await.unwrap();
    assert!(!said.ok && looked.exists(), "{said:?}");
}

/// Somebody looks at a pull request on no branch: its commit was on `origin` at
/// the last fetch, which is said and proves nothing. Once it is in the base, the
/// worktree goes, and the Journal keeps the commit.
#[tokio::test]
async fn a_commit_on_no_branch_seen_on_origin_is_said_and_kept() {
    let crew = Crew::new().await;
    let looked = crew.daemon.root.join("looked");
    let folder = looked.to_str().unwrap();
    let repo = &crew.daemon.repo;
    git(repo, &["worktree", "add", "-q", "--detach", folder, "main"]);
    std::fs::write(looked.join("theirs.rs"), "1\n").unwrap();
    git(&looked, &["add", "."]);
    git(&looked, &["commit", "-qm", "theirs"]);
    let read = async |wanted: &dyn Fn(&WorktreeRow) -> bool| {
        let mut last = None;
        for _ in 0..TRIES {
            let rows = listed_now(&crew.client, true).await.rows;
            last = rows.into_iter().find(|row| row.path == looked);
            if let Some(row) = last.take_if(|row| !row.unread && wanted(row)) {
                return row;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("never as wanted: {last:?}");
    };
    assert!(read(&|_| true).await.kept_because.is_some());
    let head = rev(&looked, "HEAD");
    git(repo, &["update-ref", "refs/remotes/origin/theirs", &head]);
    let seen = "its commit was in origin/theirs at the last fetch";
    let row = read(&|row| row.kept_because.as_deref() == Some(seen)).await;
    assert_eq!(row.delivered, None);
    let mine = looked.join("mine.rs");
    std::fs::write(&mine, "1\n").unwrap();
    let row = read(&|row| row.dirty).await;
    assert_eq!(row.kept_because.as_deref(), Some("uncommitted changes"));
    std::fs::remove_file(&mine).unwrap();
    // The base is known for sure, and has it.
    git(repo, &["merge", "-q", "--ff-only", &head]);
    git(repo, &["update-ref", "refs/remotes/origin/main", &head]);
    let default = ["refs/remotes/origin/HEAD", "refs/remotes/origin/main"];
    git(repo, &["symbolic-ref", default[0], default[1]]);
    read(&|row| row.kept_because.is_none()).await;
    let params = TidyWorktree {
        repo: repo.clone(),
        path: looked.clone(),
        ..TidyWorktree::default()
    };
    let said = crew.client.call::<WorktreesTidy>(params).await.unwrap();
    assert!(said.ok && !looked.exists(), "{said:?}");
    let noted = journal(&crew.daemon).await;
    let noted = noted.iter().find(|line| line.kind == "tidy").unwrap();
    assert!(noted.message.contains(&head), "{noted:?}");
}

/// Between the last look and the end of its session, nothing starts the
/// worker again: a message written then waits.
#[tokio::test]
async fn a_session_being_released_is_nobody_elses() {
    let crew = Crew::new().await;
    assert!(crew.deliver().await.ok);
    let claim = async || {
        let params = volee_proto::again::ClaimParams {
            session_id: "s-two".to_owned(),
            ..Default::default()
        };
        let said = crew.client.call::<volee_proto::again::AgainClaim>(params);
        said.await.unwrap().refused.unwrap_or_default()
    };
    let held = "a release of it is under way";
    assert!(!claim().await.contains(held));
    for (last, held_until) in [
        (ReleaseStep::Kept, vec![ReleaseStep::Ends]),
        (
            ReleaseStep::Tidied,
            vec![ReleaseStep::Ends, ReleaseStep::Done],
        ),
    ] {
        for step in held_until {
            let said = crew.release("s-two", step).await;
            assert!(said.ok, "{step:?}: {said:?}");
            assert!(claim().await.contains(held), "after {step:?}");
            // The one that asks after a release that was cut.
            if step == ReleaseStep::Ends {
                let said = crew.release("s-two", step).await.message;
                assert!(said.contains(held) && said.contains("try again"), "{said}");
            }
        }
        assert!(crew.release("s-two", last).await.ok);
        assert!(!claim().await.contains(held), "after {last:?}");
    }
    // A refusal keeps nothing.
    std::fs::write(crew.first.join("left.txt"), "x").unwrap();
    let said = crew.release("s-one", ReleaseStep::Done).await;
    assert!(
        said.message
            .starts_with("its session ended, but one is not released: "),
        "{said:?}"
    );
}

/// Its settings were changed twice, each time in a copy of its conversation
/// (ADR 0067): every command is about the last one, and the sessions before,
/// which Claude Code still lists, neither stand for it nor hold anything.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn the_sessions_an_agent_left_hold_nothing_and_stand_for_nobody() {
    let crew = Crew::new().await;
    assert!(crew.deliver().await.ok);
    let database = Paths::rooted(crew.daemon.root.join("volee")).database();
    let store = Store::open(&database).unwrap();
    store.go_on("s-two", "s-copy", "settings", 20_000).unwrap();
    store.go_on("s-copy", "s-last", "settings", 30_000).unwrap();
    let list = |lives: bool| {
        let here = |id: &str| listed(id, &crew.second, pid());
        let left = |id: &str| ListedSession {
            alive: false,
            pid: None,
            ..here(id)
        };
        let last = if lives {
            here("s-last")
        } else {
            left("s-last")
        };
        crew.daemon.harness.set(vec![
            listed("s-coord", &crew.daemon.repo, pid()),
            listed("s-one", &crew.first, pid()),
            left("s-two"),
            left("s-copy"),
            last,
        ]);
    };
    let shown = async |lives: bool| {
        for _ in 0..TRIES {
            let agents = snapshot(&crew.daemon.socket).await.agents;
            let mut newest = agents.iter().filter(|a| a.session_id == "s-last");
            if newest.any(|a| a.alive == lives && a.mission.as_deref() == Some("refunds")) {
                return agents;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the last copy never took the place of the worker");
    };
    list(true);
    let agents = shown(true).await;
    let before = |a: &volee_proto::ui::UiAgent| ["s-two", "s-copy"].contains(&&*a.session_id);
    assert!(!agents.iter().any(before), "{agents:?}");

    // Resume: nothing starts what it left.
    for old in ["s-two", "s-copy"] {
        let params = volee_proto::again::ClaimParams {
            session_id: old.to_owned(),
            ..Default::default()
        };
        let said = crew.client.call::<volee_proto::again::AgainClaim>(params);
        assert_eq!(said.await.unwrap().start, None, "{old}");
    }
    // Tidy: the copy works there, whatever became of the sessions before.
    let tidy = async || {
        let params = TidyWorktree {
            repo: crew.daemon.repo.clone(),
            path: crew.second.clone(),
            closing: Some("refunds".to_owned()),
            ..TidyWorktree::default()
        };
        crew.client.call::<WorktreesTidy>(params).await.unwrap()
    };
    let said = tidy().await;
    assert!(!said.ok && crew.second.exists(), "{said:?}");
    // Close: to stop a session it left is not to stop it.
    let ending = |sessions: &[&str], leaves: &[&str]| {
        let owned = |ids: &[&str]| ids.iter().map(|&id| id.to_owned()).collect::<Vec<_>>();
        volee_proto::records::EndingParams {
            sessions: owned(sessions),
            mission: Some("refunds".to_owned()),
            undone: vec![1, 2],
            leaves: Some(owned(leaves)),
            ends: true,
            by: None,
        }
    };
    let ended = async |params| {
        let said = crew
            .client
            .call::<volee_proto::records::RecordsEnding>(params);
        said.await.map(|_| ()).map_err(|error| error.to_string())
    };
    let said = ended(ending(&["s-two", "s-copy"], &["s-coord", "s-one"])).await;
    let said = said.unwrap_err();
    assert!(said.contains("runs in it"), "{said}");

    // Release: by its last session, or by its name.
    for (who, ok) in [
        ("s-two", false),
        ("s-copy", false),
        ("s-last", true),
        ("two", true),
    ] {
        let said = crew.release(who, ReleaseStep::Check).await;
        assert_eq!(said.ok, ok, "{who}: {said:?}");
    }
    list(false);
    shown(false).await;
    let said = crew.release("s-last", ReleaseStep::Done).await;
    assert!(said.ok, "{said:?}");
    let mut said = tidy().await;
    for _ in 0..TRIES {
        if said.ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        said = tidy().await;
    }
    assert!(said.ok && !crew.second.exists(), "{said:?}");
    let said = ended(ending(&[], &["s-coord", "s-one"])).await;
    assert!(said.is_ok(), "{said:?}");
}

/// Closing has its own rule: it is checked for each worktree, whoever asks and
/// whatever they say (ADRs 0028 and 0050).
#[tokio::test]
async fn closing_a_mission_removes_only_what_is_its_own_and_proven() {
    let crew = Crew::new().await;
    assert!(crew.deliver().await.ok);
    // Nothing of its own, so it could go: nobody's of the mission.
    let mine = crew.daemon.root.join("mine");
    let folder = mine.to_str().unwrap();
    git(
        &crew.daemon.repo,
        &["worktree", "add", "-q", "-b", "mine", folder, "main"],
    );
    crew.list(&["s-coord", "s-one"]);
    crew.sees(&["s-coord", "s-one"]).await;
    let tidy = async |path: &Path, by: Option<&str>, not_noted: bool| {
        let params = TidyWorktree {
            repo: crew.daemon.repo.clone(),
            path: path.to_owned(),
            closing: Some("refunds".to_owned()),
            by: by.map(str::to_owned),
            not_noted,
            ..TidyWorktree::default()
        };
        crew.client.call::<WorktreesTidy>(params).await.unwrap()
    };
    for (path, by, not_noted, why) in [
        (&crew.second, Some("made-up"), false, "refused: "),
        (&crew.second, Some("s-one"), false, "refused: "),
        // Before it is released, its coordinator closes nothing.
        (&crew.second, Some("s-coord"), false, "refused: "),
        (&crew.second, None, true, "refused: closing a mission"),
        (&mine, None, false, "refused: nothing says"),
    ] {
        let said = tidy(path, by, not_noted).await;
        assert!(
            !said.ok && said.message.starts_with(why),
            "{by:?}: {said:?}"
        );
        assert!(path.exists(), "{by:?}");
    }
    // Once released, its coordinator puts its worktree away.
    for _ in 0..TRIES {
        if crew.release("s-two", ReleaseStep::Done).await.ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut said = tidy(&crew.second, Some("s-coord"), false).await;
    for _ in 0..TRIES {
        if said.ok {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        said = tidy(&crew.second, Some("s-coord"), false).await;
    }
    assert!(said.ok && !crew.second.exists(), "{said:?}");
}

/// Where a commit made on no branch was pushed, then what `gone` does to that
/// branch on `origin`, which this repository does not hear of. Whether volee
/// removes the worktree, what it says, and who still names the commit after the
/// next `git fetch --prune`.
async fn removed_after(gone: impl Fn(&Path, &str)) -> (bool, String, String) {
    let crew = Crew::new().await;
    let repo = &crew.daemon.repo;
    let origin = crew.daemon.root.join("origin.git");
    git(
        &crew.daemon.root,
        &["init", "-q", "--bare", origin.to_str().unwrap()],
    );
    git(repo, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(repo, &["push", "-q", "origin", "main"]);
    let looked = crew.daemon.root.join("looked");
    git(
        repo,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            looked.to_str().unwrap(),
            "main",
        ],
    );
    std::fs::write(looked.join("mine.rs"), "hours of work\n").unwrap();
    git(&looked, &["add", "."]);
    git(&looked, &["commit", "-qm", "mine"]);
    let tip = rev(&looked, "HEAD");
    git(&looked, &["push", "-q", "origin", "HEAD:refs/heads/try"]);
    gone(&origin, &rev(repo, "main"));
    let params = TidyWorktree {
        repo: repo.clone(),
        path: looked.clone(),
        ..TidyWorktree::default()
    };
    let mut said = crew
        .client
        .call::<WorktreesTidy>(params.clone())
        .await
        .unwrap();
    for _ in 0..20 {
        if said.ok || !looked.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        said = crew
            .client
            .call::<WorktreesTidy>(params.clone())
            .await
            .unwrap();
    }
    git(repo, &["fetch", "-q", "--prune", "origin"]);
    let names = git(repo, &["for-each-ref", "--contains", &tip]);
    let logged = git(repo, &["reflog", "--all", "--format=%H"]);
    let held_by = format!(
        "{names}{}",
        if logged.contains(&tip) {
            " (a reflog)"
        } else {
            ""
        }
    );
    (looked.exists(), said.message, held_by)
}

/// Its pull request was closed and its branch deleted on the forge.
#[tokio::test]
async fn a_commit_whose_branch_is_gone_from_origin_is_not_published() {
    let (there, said, named) = removed_after(|origin, _| {
        git(origin, &["update-ref", "-d", "refs/heads/try"]);
    })
    .await;
    assert!(
        there,
        "removed: {said:?}. After fetch --prune, the commit is named by: {named:?}"
    );
}

/// Somebody else pushed over it.
#[tokio::test]
async fn a_commit_pushed_over_on_origin_is_not_published() {
    let (there, said, named) = removed_after(|origin, main| {
        git(origin, &["update-ref", "refs/heads/try", main]);
    })
    .await;
    assert!(
        there,
        "removed: {said:?}. After fetch --prune, the commit is named by: {named:?}"
    );
}

/// A commit made on no branch, pushed to `to` on origin, then taken off there
/// without this repository hearing of it.
async fn still_there_after_a_push_to(to: &str) -> (bool, String, String) {
    let crew = Crew::new().await;
    let repo = &crew.daemon.repo;
    let origin = crew.daemon.root.join("origin.git");
    git(
        &crew.daemon.root,
        &["init", "-q", "--bare", origin.to_str().unwrap()],
    );
    git(repo, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(repo, &["push", "-q", "origin", "main", "mission/refunds"]);
    git(
        repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    let looked = crew.daemon.root.join("looked");
    git(
        repo,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            looked.to_str().unwrap(),
            "main",
        ],
    );
    std::fs::write(looked.join("mine.rs"), "hours of work\n").unwrap();
    git(&looked, &["add", "."]);
    git(&looked, &["commit", "-qm", "mine"]);
    let tip = rev(&looked, "HEAD");
    git(
        &looked,
        &["push", "-q", "origin", &format!("HEAD:refs/heads/{to}")],
    );
    git(
        &origin,
        &[
            "update-ref",
            &format!("refs/heads/{to}"),
            &rev(repo, "main"),
        ],
    );
    let params = TidyWorktree {
        repo: repo.clone(),
        path: looked.clone(),
        ..TidyWorktree::default()
    };
    let mut said = crew
        .client
        .call::<WorktreesTidy>(params.clone())
        .await
        .unwrap();
    for _ in 0..20 {
        if said.ok || !looked.exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        said = crew
            .client
            .call::<WorktreesTidy>(params.clone())
            .await
            .unwrap();
    }
    git(repo, &["fetch", "-q", "--prune", "origin"]);
    (
        looked.exists(),
        said.message,
        git(repo, &["for-each-ref", "--contains", &tip]),
    )
}

/// The branch of the mission as `origin` had it at the last fetch.
#[tokio::test]
async fn a_commit_the_mission_had_on_origin_only_is_kept() {
    let (there, said, named) = still_there_after_a_push_to("mission/refunds").await;
    assert!(
        there,
        "removed: {said:?}. After fetch --prune, named by: {named:?}"
    );
}

/// The base as `origin` had it at the last fetch.
#[tokio::test]
async fn a_commit_the_base_had_on_origin_only_is_kept() {
    let (there, said, named) = still_there_after_a_push_to("main").await;
    assert!(
        there,
        "removed: {said:?}. After fetch --prune, named by: {named:?}"
    );
}

/// ADR 0089 over the socket: the person approves the commit they read, the
/// work leaves To review, and one more commit brings it back with the
/// reason. An agent that asks is refused.
#[tokio::test]
async fn the_person_approves_a_commit_and_the_work_comes_back_when_the_branch_moves() {
    let options = Options {
        personal_rules: None,
        alive: false,
    };
    let daemon = start(options).await;
    let tip = finished_work(&daemon).await.tip.unwrap();
    let short = &tip[..7];
    let shown = |wanted: fn(&volee_proto::ui::UiAgent) -> bool| {
        let socket = daemon.socket.clone();
        async move {
            for _ in 0..TRIES {
                let all = snapshot(&socket).await.agents;
                if let Some(agent) = all.into_iter().find(|a| a.session_id == ID && wanted(a)) {
                    return agent;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            panic!("the agent is never shown that way");
        }
    };
    let waiting = shown(|a| a.to_review.is_some()).await;
    let review = waiting.to_review.unwrap();
    assert!(review.waits && review.why.is_none() && waiting.approved.is_none());

    let approve = || ApproveParams {
        session_id: ID.to_owned(),
        tip: tip.clone(),
    };
    let asks = client(&daemon.socket).await;
    {
        // An AI is above whoever calls: it is not the person.
        let _agent = common::run_by(pid());
        let refused = asks.call::<Approve>(approve()).await.unwrap();
        let why = refused.note.unwrap();
        assert!(
            !refused.ok && why.contains("only the person approves a work"),
            "{why}"
        );
    }
    let approved = asks.call::<Approve>(approve()).await.unwrap();
    assert!(approved.ok, "{:?}", approved.note);
    assert_eq!(
        approved.approved.unwrap().says(),
        format!("approved at {short}")
    );

    let at_rest = shown(|a| a.to_review.as_ref().is_some_and(|review| !review.waits)).await;
    assert_eq!(
        at_rest.to_review.unwrap().why,
        Some(format!("approved at {short}"))
    );
    assert!(at_rest.approved.unwrap().holds());
    let tree = || TreeParams {
        session_id: ID.to_owned(),
        ..TreeParams::default()
    };
    let read = asks.call::<Tree>(tree()).await.unwrap();
    assert!(read.approved.unwrap().holds());

    // The agent commits again: the work is back, and says why.
    std::fs::write(
        daemon.worktree.join("docs/guide.md"),
        "# Guide\nline three\n",
    )
    .unwrap();
    git(&daemon.worktree, &["commit", "--quiet", "-am", "Say more"]);
    let back = shown(|a| {
        a.approved
            .as_ref()
            .is_some_and(|approved| !approved.holds())
    })
    .await;
    let review = back.to_review.unwrap();
    assert!(review.waits);
    assert_eq!(
        review.why,
        Some(format!(
            "back in To review: 1 commit since you approved {short}"
        ))
    );
    let late = asks.call::<Approve>(approve()).await.unwrap();
    assert!(
        !late.ok
            && late
                .note
                .unwrap()
                .contains("the branch moved since you read it")
    );

    // Taken back: nothing is approved any more. An agent does not take it back.
    let params = || ApproveBackParams {
        session_id: ID.to_owned(),
    };
    {
        let _agent = common::run_by(pid());
        let refused = asks.call::<ApproveBack>(params()).await.unwrap();
        let why = refused.note.unwrap();
        assert!(
            !refused.ok && why.contains("only the person approves a work"),
            "{why}"
        );
        let still = asks.call::<Tree>(tree()).await.unwrap();
        assert!(still.approved.is_some(), "nothing was taken back");
    }
    assert!(asks.call::<ApproveBack>(params()).await.unwrap().ok);
    let none = shown(|a| a.approved.is_none() && a.to_review.is_some()).await;
    assert!(none.to_review.unwrap().waits);
}
