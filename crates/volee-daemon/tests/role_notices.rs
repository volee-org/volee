//! The notice of a role: it waits for the next turn of the session and leaves
//! with the answer to its next hook (ADR 0025), over the real socket and real
//! hook requests.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use common::{FakeHarness, TRIES};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener};
use tokio::sync::mpsc::UnboundedReceiver;
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::AgentState;
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, HoldSettings, HookServerConfig, ManualClock,
    UiFiles,
};
use volee_harness::Harness;
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::notice::{NoticeState, RolesTell, TellParams};
use volee_proto::paths::Paths;
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};
use volee_proto::rpc::Notification;
use volee_proto::ui::{Snapshot, UiSubscribe};

const TOKEN: &str = "ui-test-token";

async fn post(addr: SocketAddr, event: &str, headers: &str, body: &Value) -> String {
    let body = body.to_string();
    let request = format!(
        "POST /hooks/{event} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {TOKEN}\r\n{headers}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    answer
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or_default()
        .to_owned()
}

/// The next snapshot for which `wanted` answers, within a few seconds.
async fn until(
    updates: &mut UnboundedReceiver<Notification>,
    wanted: impl Fn(&Snapshot) -> bool,
) -> Snapshot {
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            let notification = updates.recv().await.unwrap();
            let snapshot: Snapshot = serde_json::from_value(notification.params).unwrap();
            if wanted(&snapshot) {
                return snapshot;
            }
        }
    })
    .await
    .expect("no such snapshot")
}

struct Running {
    client: Client,
    updates: UnboundedReceiver<Notification>,
    addr: SocketAddr,
    socket: std::path::PathBuf,
    work: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

async fn start() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let work = root.join("shop");
    common::repository(&work);
    let listed = |id: &str, name: &str| ListedSession {
        alive: true,
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), &work, AgentState::Idle)
    };
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![listed("s-alpha", "alpha"), listed("s-beta", "beta")]);
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(
                volee_git::GitCli::new()
                    .env("GIT_CONFIG_GLOBAL", "/dev/null")
                    .env("GIT_CONFIG_NOSYSTEM", "1"),
            )),
            ui: UiFiles {
                roles_file: Some(paths.state_dir.join("roles.json")),
                ..UiFiles::default()
            },
            callers: common::typed,
            ..EvidenceSources::default()
        },
        hook_server: Some(HookServerConfig {
            addr,
            token: TOKEN.into(),
            database: database.clone(),
            hold: HoldSettings {
                permission_timeout: Duration::from_secs(600),
                question_timeout: Duration::from_secs(600),
            },
        }),
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(100),
            database,
        }),
        paths,
    };
    tokio::spawn(Daemon::serve(listener, config));
    for _ in 0..TRIES {
        if TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut client = Client::connect(&socket).await.unwrap();
    let mut updates = client.take_notifications().unwrap();
    // What is there already is in the answer: only a change comes after it.
    let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    if first.agents.len() != 2 {
        until(&mut updates, |s| s.agents.len() == 2).await;
    }
    Running {
        client,
        updates,
        addr,
        socket,
        work,
        _dir: dir,
    }
}

fn hook(running: &Running, session: &str, event: &str) -> Value {
    json!({
        "hook_event_name": event,
        "session_id": session,
        "cwd": running.work,
        "tool_name": "Bash",
        "tool_input": {"command": "ls"},
    })
}

fn worker_of_alpha() -> Role {
    Role::Worker {
        mission: None,
        lead: Some("alpha".to_owned()),
    }
}

async fn link(running: &mut Running, session: &str, role: Role) -> volee_proto::roles::Linked {
    running
        .client
        .call::<RolesLink>(LinkParams {
            session: session.to_owned(),
            role,
            source: RoleSource::Linked,
            by: None,
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn a_role_waits_then_leaves_with_the_answer_of_the_next_hook_and_only_once() {
    let mut running = start().await;
    link(&mut running, "alpha", Role::Lead).await;
    let said = link(&mut running, "beta", worker_of_alpha()).await;
    assert!(said.told.starts_with("waiting"), "{}", said.told);
    let text = said.notice.clone().unwrap();
    assert!(text.starts_with("From volee"), "{text}");
    let waiting = until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-beta" && a.role_notice.is_some())
    })
    .await;
    let beta = waiting.agents.iter().find(|a| a.session_id == "s-beta");
    assert_eq!(
        beta.unwrap().role_notice.as_ref().unwrap().state,
        NoticeState::Waiting
    );

    // Stop never carries it, and neither does another session's hook.
    let answer = post(running.addr, "Stop", "", &hook(&running, "s-beta", "Stop")).await;
    assert_eq!(answer, "");
    let answer = post(
        running.addr,
        "PreToolUse",
        "",
        &hook(&running, "s-other", "PreToolUse"),
    )
    .await;
    assert_eq!(answer, "");

    // The next turn of the session does.
    let answer = post(
        running.addr,
        "PreToolUse",
        "",
        &hook(&running, "s-beta", "PreToolUse"),
    )
    .await;
    let answer: Value = serde_json::from_str(&answer).unwrap();
    assert_eq!(answer["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    assert_eq!(answer["hookSpecificOutput"]["additionalContext"], text);
    let again = post(
        running.addr,
        "PreToolUse",
        "",
        &hook(&running, "s-beta", "PreToolUse"),
    )
    .await;
    assert_eq!(again, "", "said once");
    let told = until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-beta"
                && a.role_notice
                    .as_ref()
                    .is_some_and(|n| n.state == NoticeState::Delivered)
        })
    })
    .await;
    let beta = told.agents.iter().find(|a| a.session_id == "s-beta");
    assert_eq!(
        beta.unwrap().role_notice.as_ref().unwrap().hook.as_deref(),
        Some("PreToolUse")
    );
    let journal = running
        .client
        .call::<volee_proto::act::JournalList>(volee_proto::act::JournalParams {
            limit: 20,
            before: None,
        })
        .await
        .unwrap();
    let said: Vec<&str> = journal
        .entries
        .iter()
        .filter(|e| e.kind == "role")
        .map(|e| e.message.as_str())
        .collect();
    assert!(said.iter().any(|m| m.contains("waiting")), "{said:?}");
    assert!(
        said.iter()
            .any(|m| m.contains("delivered (hook PreToolUse)")),
        "{said:?}"
    );
}

#[tokio::test]
async fn each_hook_that_may_carry_the_role_does_and_a_new_link_replaces_what_waits() {
    for event in ["UserPromptSubmit", "PostToolUse", "SessionStart"] {
        let mut running = start().await;
        link(&mut running, "alpha", Role::Lead).await;
        link(&mut running, "beta", worker_of_alpha()).await;
        // Changed its mind: the new link replaces the notice that waits.
        let second = link(&mut running, "beta", Role::Lead).await;
        let text = second.notice.unwrap();
        assert!(text.contains("a lead"), "{text}");
        let answer = post(running.addr, event, "", &hook(&running, "s-beta", event)).await;
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["hookSpecificOutput"]["hookEventName"], event);
        assert_eq!(answer["hookSpecificOutput"]["additionalContext"], text);
        let again = post(running.addr, event, "", &hook(&running, "s-beta", event)).await;
        assert_eq!(again, "");
    }
}

#[tokio::test]
async fn linking_to_nothing_cancels_the_notice_that_waits() {
    let mut running = start().await;
    link(&mut running, "alpha", Role::Lead).await;
    link(&mut running, "beta", worker_of_alpha()).await;
    let alone = link(&mut running, "beta", Role::Alone).await;
    assert!(alone.notice.is_none());
    let answer = post(
        running.addr,
        "UserPromptSubmit",
        "",
        &hook(&running, "s-beta", "UserPromptSubmit"),
    )
    .await;
    assert_eq!(answer, "");
}

#[tokio::test]
async fn an_ignored_project_hears_nothing() {
    use volee_proto::act::{IgnoreProject, ProjectsIgnore};
    let mut running = start().await;
    link(&mut running, "alpha", Role::Lead).await;
    link(&mut running, "beta", worker_of_alpha()).await;
    let ignored = running
        .client
        .call::<ProjectsIgnore>(IgnoreProject {
            path: running.work.clone(),
            reason: None,
        })
        .await
        .unwrap();
    assert!(ignored.ok, "{}", ignored.message);
    let answer = post(
        running.addr,
        "UserPromptSubmit",
        "",
        &hook(&running, "s-beta", "UserPromptSubmit"),
    )
    .await;
    assert_eq!(answer, "", "volee says nothing in an ignored project");
}

#[tokio::test]
async fn tell_it_now_never_wakes_a_session_that_does_not_run() {
    let mut running = start().await;
    link(&mut running, "alpha", Role::Lead).await;
    link(&mut running, "beta", worker_of_alpha()).await;
    // The fake session has no process: there is no socket to write to.
    let done = running
        .client
        .call::<RolesTell>(TellParams {
            session_id: "s-beta".to_owned(),
        })
        .await
        .unwrap();
    assert!(!done.ok, "{}", done.message);
    assert!(
        done.message.contains("waits for its next turn"),
        "{}",
        done.message
    );
    let answer = post(
        running.addr,
        "UserPromptSubmit",
        "",
        &hook(&running, "s-beta", "UserPromptSubmit"),
    )
    .await;
    assert!(
        answer.contains("additionalContext"),
        "still waiting: {answer}"
    );
    let missing = running
        .client
        .call::<RolesTell>(TellParams {
            session_id: "s-beta".to_owned(),
        })
        .await
        .unwrap_err();
    assert!(missing.to_string().contains("no notice"), "{missing}");
    let _ = &running.socket;
}
