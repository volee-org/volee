//! Held permission requests and questions end to end: a real daemon, real
//! HTTP requests standing in for Claude Code's hooks, and the socket the
//! interface decides on.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::{FakeHarness, TRIES, client, snapshot};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UnixListener};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::AgentState;
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, HoldSettings, HookServerConfig, ManualClock,
};
use volee_harness::Harness;
use volee_proto::act::{Decide, DecideParams, Decision, JournalList, JournalParams};
use volee_proto::letters::{LettersList, ListLetters};
use volee_proto::methods::Empty;
use volee_proto::paths::Paths;
use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot, UiSubscribe};

const TOKEN: &str = "decisions-test-token";

struct Running {
    addr: SocketAddr,
    socket: PathBuf,
    harness: Arc<FakeHarness>,
    _dir: tempfile::TempDir,
}

async fn start(permission_ms: u64, question_ms: u64) -> Running {
    start_for(permission_ms, question_ms, common::typed).await
}

/// The same, where `callers` says who asks.
async fn start_for(
    permission_ms: u64,
    question_ms: u64,
    callers: volee_mux::process::ReadLine,
) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    // How long a question is held is a rule: the personal file says it.
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_dir.join("rules.lua"),
        format!(
            "return {{ held_question_timeout = {} }}",
            Duration::from_millis(question_ms).as_secs_f64()
        ),
    )
    .unwrap();
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = {
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap()
    };
    let harness = Arc::new(FakeHarness::default());
    let socket = paths.socket.clone();
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            callers,
            ..EvidenceSources::default()
        },
        hook_server: Some(HookServerConfig {
            addr,
            token: TOKEN.into(),
            database: database.clone(),
            hold: HoldSettings {
                permission_timeout: Duration::from_millis(permission_ms),
                question_timeout: Duration::from_millis(permission_ms),
            },
        }),
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(200),
            database,
        }),
    };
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
        harness,
        _dir: dir,
    }
}

fn message(addr: SocketAddr, method: &str, path: &str, token: &str, body: &str) -> String {
    format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// One request; the status and the body.
async fn call(
    addr: SocketAddr,
    method: &str,
    path: &str,
    token: &str,
    body: &Value,
) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    stream
        .write_all(message(addr, method, path, token, &text).as_bytes())
        .await
        .unwrap();
    let mut answer = String::new();
    tokio::time::timeout(Duration::from_secs(60), stream.read_to_string(&mut answer))
        .await
        .unwrap()
        .unwrap();
    let status = answer.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    (status, body.to_owned())
}

/// Starts a hook request in the background, as Claude Code would send it.
fn hook(addr: SocketAddr, path: &str, body: Value) -> tokio::task::JoinHandle<(u16, String)> {
    let path = path.to_owned();
    tokio::spawn(async move { call(addr, "POST", &path, TOKEN, &body).await })
}

/// Waits until the interface shows `count` decision cards, and returns them.
async fn decisions(socket: &Path, count: usize) -> Vec<DecisionCard> {
    for _ in 0..TRIES {
        let found = snapshot(socket).await.decisions;
        if found.len() == count {
            return found;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the interface never held {count} decision cards");
}

async fn first_id(socket: &Path) -> String {
    decisions(socket, 1).await[0].id.clone()
}

fn permission_request(session: &str, command: &str) -> Value {
    json!({
        "hook_event_name": "PermissionRequest",
        "session_id": session,
        "cwd": "/work/app",
        "tool_name": "Bash",
        "tool_input": { "command": command },
        "permission_suggestions": [{
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": command }],
            "behavior": "allow",
            "destination": "localSettings",
        }],
    })
}

fn question_request(session: &str) -> Value {
    json!({
        "hook_event_name": "PreToolUse",
        "session_id": session,
        "tool_name": "AskUserQuestion",
        "tool_use_id": "toolu_1",
        "tool_input": { "questions": [{
            "question": "Which color?",
            "header": "Color",
            "multiSelect": false,
            "options": [
                { "label": "Red", "description": "warm" },
                { "label": "Blue", "description": "cold" },
            ],
        }] },
    })
}

/// The `PermissionRequest` Claude Code sends for the same question, while its
/// own dialog is shown.
fn question_dialog(session: &str) -> Value {
    let mut request = question_request(session);
    request["hook_event_name"] = json!("PermissionRequest");
    request
}

/// What the person chose; whether there was something to choose.
async fn decide(socket: &Path, id: &str, decision: Decision) -> bool {
    client(socket)
        .await
        .call::<Decide>(DecideParams {
            id: id.to_owned(),
            decision,
        })
        .await
        .unwrap()
        .ok
}

fn allow(suggestion: Option<usize>) -> Decision {
    Decision::Allow { suggestion }
}

fn deny(message: &str) -> Decision {
    Decision::Deny {
        message: Some(message.to_owned()),
    }
}

fn answer(question: &str, answer: &str) -> Decision {
    Decision::Answer {
        answers: [(question.to_owned(), answer.to_owned())].into(),
    }
}

#[tokio::test]
async fn a_permission_is_held_until_the_person_allows_it() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "npm test"),
    );
    let cards = decisions(&daemon.socket, 1).await;
    assert_eq!(cards[0].kind, DecisionKind::Permission);
    assert_eq!(cards[0].tool_name, "Bash");
    assert_eq!(cards[0].summary, "npm test");
    assert_eq!(cards[0].session_id, "s1");
    assert_eq!(cards[0].suggestions[0].index, 0);
    assert!(!held.is_finished(), "the request waits for the person");

    assert!(decide(&daemon.socket, &cards[0].id, allow(Some(0))).await);
    let (status, body) = held.await.unwrap();
    assert_eq!(status, 200);
    let body: Value = serde_json::from_str(&body).unwrap();
    let decision = &body["hookSpecificOutput"]["decision"];
    assert_eq!(decision["behavior"], "allow");
    assert_eq!(
        decision["updatedPermissions"][0]["rules"][0]["ruleContent"],
        "npm test"
    );
    decisions(&daemon.socket, 0).await;
}

/// What the Journal says of a request whose client left, once it says something.
async fn left(socket: &Path) -> (bool, String) {
    for _ in 0..TRIES {
        let params = JournalParams {
            before: None,
            limit: 50,
        };
        let journal = client(socket).await.call::<JournalList>(params).await;
        let mut entries = journal.unwrap().entries.into_iter();
        if let Some(entry) = entries.find(|entry| entry.kind == "left") {
            return (entry.ok, entry.message);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the Journal says nothing of it");
}

/// The person accepts, and closes volee in the same second.
#[tokio::test]
async fn an_answer_arrives_when_the_one_who_gave_it_leaves() {
    let daemon = start_for(600_000, 600_000, common::slowly_typed).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "npm test"),
    );
    let id = first_id(&daemon.socket).await;
    let decision = allow(None);
    common::ask_and_leave::<Decide>(&daemon.socket, DecideParams { id, decision }).await;
    let (_, body) = held.await.unwrap();
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["hookSpecificOutput"]["decision"]["behavior"], "allow");
    let (ok, said) = left(&daemon.socket).await;
    assert!(ok && said.contains("the answer to an agent"), "{said}");
}

/// Its process was gone before volee read who it was: nobody is guessed.
#[tokio::test]
async fn an_answer_of_nobody_is_refused_and_said() {
    let daemon = start_for(600_000, 600_000, |_| None).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "npm test"),
    );
    let id = first_id(&daemon.socket).await;
    let decision = allow(None);
    common::ask_and_leave::<Decide>(&daemon.socket, DecideParams { id, decision }).await;
    let (ok, said) = left(&daemon.socket).await;
    assert!(!ok && said.contains("cannot tell who asks"), "{said}");
    assert!(!held.is_finished(), "the agent still waits");
    decisions(&daemon.socket, 1).await;
}

#[tokio::test]
async fn a_permission_is_denied_with_a_message() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "rm -rf /"),
    );
    let id = first_id(&daemon.socket).await;
    assert!(decide(&daemon.socket, &id, deny("no way")).await);
    let (_, body) = held.await.unwrap();
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["hookSpecificOutput"]["decision"]["behavior"], "deny");
    assert_eq!(body["hookSpecificOutput"]["decision"]["message"], "no way");
}

#[tokio::test]
async fn answering_in_the_terminal_first_clears_the_card() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "ls"),
    );
    let id = first_id(&daemon.socket).await;
    // The tool ran: the terminal's dialog was answered.
    let (status, _) = call(
        daemon.addr,
        "POST",
        "/hooks/PostToolUse",
        TOKEN,
        &json!({
            "hook_event_name": "PostToolUse",
            "session_id": "s1",
            "tool_name": "Bash",
            "tool_input": { "command": "ls" },
        }),
    )
    .await;
    assert_eq!(status, 200);
    let (status, body) = held.await.unwrap();
    assert_eq!((status, body.as_str()), (200, ""), "nothing is answered");
    decisions(&daemon.socket, 0).await;
    assert!(
        !decide(&daemon.socket, &id, allow(None)).await,
        "a late key finds nothing to decide"
    );
}

#[tokio::test]
async fn a_permission_nobody_decides_runs_out_and_the_terminal_keeps_its_dialog() {
    let daemon = start(3_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "ls"),
    );
    decisions(&daemon.socket, 1).await;
    let (status, body) = held.await.unwrap();
    assert_eq!((status, body.as_str()), (200, ""));
    decisions(&daemon.socket, 0).await;
}

#[tokio::test]
async fn a_connection_closed_by_claude_code_clears_the_card() {
    let daemon = start(600_000, 600_000).await;
    let mut stream = TcpStream::connect(daemon.addr).await.unwrap();
    let body = permission_request("s1", "ls").to_string();
    stream
        .write_all(
            message(
                daemon.addr,
                "POST",
                "/hooks/PermissionRequest",
                TOKEN,
                &body,
            )
            .as_bytes(),
        )
        .await
        .unwrap();
    decisions(&daemon.socket, 1).await;
    drop(stream);
    decisions(&daemon.socket, 0).await;
}

#[tokio::test]
async fn what_the_terminal_keeps_is_not_held() {
    let daemon = start(600_000, 600_000).await;
    let mut request = permission_request("s1", "x");
    request["tool_name"] = json!("ExitPlanMode");
    let (status, body) = call(
        daemon.addr,
        "POST",
        "/hooks/PermissionRequest",
        TOKEN,
        &request,
    )
    .await;
    assert_eq!((status, body.as_str()), (200, ""));
    assert_eq!(snapshot(&daemon.socket).await.decisions, []);
}

#[tokio::test]
async fn a_wrong_decision_is_refused_and_keeps_the_card() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "ls"),
    );
    let id = first_id(&daemon.socket).await;
    assert!(!decide(&daemon.socket, &id, allow(Some(7))).await);
    let empty = Decision::Answer {
        answers: std::collections::BTreeMap::new(),
    };
    assert!(!decide(&daemon.socket, &id, empty).await);
    assert!(!decide(&daemon.socket, "nope", allow(None)).await);
    assert_eq!(decisions(&daemon.socket, 1).await.len(), 1);
    decide(&daemon.socket, &id, Decision::Terminal).await;
    let (_, body) = held.await.unwrap();
    assert_eq!(body, "", "the terminal asks");
}

#[tokio::test]
async fn two_interfaces_both_see_the_card_come_and_go() {
    let daemon = start(600_000, 600_000).await;
    let mut interfaces = Vec::new();
    for _ in 0..2 {
        let mut client = client(&daemon.socket).await;
        let updates = client.take_notifications().unwrap();
        client.call::<UiSubscribe>(Empty {}).await.unwrap();
        interfaces.push((client, updates));
    }
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "make"),
    );
    for (_, updates) in &mut interfaces {
        until(updates, |s| s.decisions.iter().any(|d| d.summary == "make")).await;
    }
    let id = first_id(&daemon.socket).await;
    decide(&daemon.socket, &id, allow(None)).await;
    held.await.unwrap();
    for (_, updates) in &mut interfaces {
        until(updates, |s| s.decisions.is_empty()).await;
    }
}

/// Waits for a pushed snapshot that `wanted` accepts.
async fn until(
    updates: &mut tokio::sync::mpsc::UnboundedReceiver<volee_proto::rpc::Notification>,
    wanted: impl Fn(&Snapshot) -> bool,
) {
    tokio::time::timeout(Duration::from_secs(60), async {
        loop {
            let notification = updates.recv().await.unwrap();
            let snapshot: Snapshot = serde_json::from_value(notification.params).unwrap();
            if wanted(&snapshot) {
                return;
            }
        }
    })
    .await
    .expect("no such snapshot");
}

#[tokio::test]
async fn a_question_is_answered_from_the_interface_and_the_questions_are_echoed() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/decide/AskUserQuestion",
        question_request("s1"),
    );
    let cards = decisions(&daemon.socket, 1).await;
    assert_eq!(cards[0].kind, DecisionKind::Question);
    assert_eq!(cards[0].questions[0]["options"][1]["label"], "Blue");
    let blue = answer("Which color?", "Blue");
    assert!(decide(&daemon.socket, &cards[0].id, blue).await);
    let (status, body) = held.await.unwrap();
    assert_eq!(status, 200);
    let body: Value = serde_json::from_str(&body).unwrap();
    let output = &body["hookSpecificOutput"];
    assert_eq!(output["permissionDecision"], "allow");
    assert_eq!(output["updatedInput"]["answers"]["Which color?"], "Blue");
    assert_eq!(output["updatedInput"]["questions"][0]["header"], "Color");
}

#[tokio::test]
async fn a_question_of_the_dialog_is_held_like_a_permission_and_answered_as_one() {
    // The hold is the permission's, not the question's short delay.
    let daemon = start(600_000, 300).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        question_dialog("s1"),
    );
    let cards = decisions(&daemon.socket, 1).await;
    assert_eq!(cards[0].kind, DecisionKind::Question);
    assert_eq!(cards[0].questions[0]["options"][1]["label"], "Blue");
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(decisions(&daemon.socket, 1).await.len(), 1, "still held");
    assert!(decide(&daemon.socket, &cards[0].id, answer("Which color?", "Blue")).await);
    let (status, body) = held.await.unwrap();
    assert_eq!(status, 200);
    let body: Value = serde_json::from_str(&body).unwrap();
    let output = &body["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "PermissionRequest");
    assert_eq!(output["decision"]["behavior"], "allow");
    let updated = &output["decision"]["updatedInput"];
    assert_eq!(updated["answers"]["Which color?"], "Blue");
    assert_eq!(updated["questions"][0]["header"], "Color");
}

#[tokio::test]
async fn a_question_of_the_dialog_can_be_declined_with_a_reason() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        question_dialog("s1"),
    );
    let id = first_id(&daemon.socket).await;
    decide(&daemon.socket, &id, deny("pick one yourself")).await;
    let (_, body) = held.await.unwrap();
    let body: Value = serde_json::from_str(&body).unwrap();
    let decision = &body["hookSpecificOutput"]["decision"];
    assert_eq!(decision["behavior"], "deny");
    assert_eq!(decision["message"], "pick one yourself");
}

#[tokio::test]
async fn answering_the_question_in_the_terminal_first_clears_the_card() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        question_dialog("s1"),
    );
    first_id(&daemon.socket).await;
    // What Claude Code sends once the dialog was answered: the input now
    // carries the answers, measured on Claude Code 2.1.352.
    let mut done = question_request("s1");
    done["hook_event_name"] = json!("PostToolUse");
    done["tool_input"]["answers"] = json!({ "Which color?": "Red" });
    let (status, _) = call(daemon.addr, "POST", "/hooks/PostToolUse", TOKEN, &done).await;
    assert_eq!(status, 200);
    let (status, body) = held.await.unwrap();
    assert_eq!((status, body.as_str()), (200, ""), "nothing is answered");
    decisions(&daemon.socket, 0).await;
}

#[tokio::test]
async fn a_question_of_the_dialog_survives_its_own_pre_tool_use_only() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        question_dialog("s1"),
    );
    first_id(&daemon.socket).await;
    // Its own `PreToolUse` came first and again changes nothing.
    let (status, _) = call(
        daemon.addr,
        "POST",
        "/hooks/PreToolUse",
        TOKEN,
        &question_request("s1"),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(decisions(&daemon.socket, 1).await.len(), 1);
    // Another tool is about to run: the dialog is behind us.
    let mut other = permission_request("s1", "ls");
    other["hook_event_name"] = json!("PreToolUse");
    call(daemon.addr, "POST", "/hooks/PreToolUse", TOKEN, &other).await;
    let (_, body) = held.await.unwrap();
    assert_eq!(body, "");
    decisions(&daemon.socket, 0).await;
}

#[tokio::test]
async fn a_question_can_be_denied_with_a_reason() {
    let daemon = start(600_000, 600_000).await;
    let held = hook(
        daemon.addr,
        "/decide/AskUserQuestion",
        question_request("s1"),
    );
    let id = first_id(&daemon.socket).await;
    decide(&daemon.socket, &id, deny("pick one yourself")).await;
    let (_, body) = held.await.unwrap();
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["hookSpecificOutput"]["permissionDecision"], "deny");
    assert_eq!(
        body["hookSpecificOutput"]["permissionDecisionReason"],
        "pick one yourself"
    );
}

#[tokio::test]
async fn an_unanswered_question_goes_back_to_the_terminal_after_the_delay() {
    let daemon = start(600_000, 3_000).await;
    let started = std::time::Instant::now();
    let held = hook(
        daemon.addr,
        "/decide/AskUserQuestion",
        question_request("s1"),
    );
    let cards = decisions(&daemon.socket, 1).await;
    assert!(cards[0].expires_at > cards[0].created_at);
    let (status, body) = held.await.unwrap();
    assert_eq!((status, body.as_str()), (200, ""));
    assert!(started.elapsed() >= Duration::from_millis(2_900));
    decisions(&daemon.socket, 0).await;
}

#[tokio::test]
async fn a_hook_without_the_token_is_refused_and_holds_nothing() {
    let daemon = start(600_000, 600_000).await;
    let (status, _) = call(
        daemon.addr,
        "POST",
        "/decide/AskUserQuestion",
        "wrong",
        &question_request("s1"),
    )
    .await;
    assert_eq!(status, 401);
    let (status, _) = call(
        daemon.addr,
        "POST",
        "/hooks/PermissionRequest",
        "wrong",
        &permission_request("s1", "ls"),
    )
    .await;
    assert_eq!(status, 401);
    assert_eq!(snapshot(&daemon.socket).await.decisions, []);
}

#[tokio::test]
async fn a_slow_reading_of_the_agents_never_delays_a_card() {
    let daemon = start(600_000, 600_000).await;
    // The daemon's first reading is over: the one stalled below is the one
    // the hook asks for.
    snapshot(&daemon.socket).await;
    let before = daemon.harness.listings();
    let reading = daemon.harness.stall_listings();
    // A hook event makes the poller read now, and that reading does not end.
    let (status, _) = call(
        daemon.addr,
        "POST",
        "/hooks/UserPromptSubmit",
        TOKEN,
        &json!({ "hook_event_name": "UserPromptSubmit", "session_id": "s1" }),
    )
    .await;
    assert_eq!(status, 200);
    // The card proves something only once that reading is under way.
    for _ in 0..TRIES {
        if daemon.harness.listings() > before {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(daemon.harness.listings() > before, "no reading started");
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "ls"),
    );
    // The reading cannot end before `reading` is dropped: a card that waited
    // for it would never come. The limit turns that into a failure, and the
    // unwinding drops `reading`, so nothing is left hanging.
    let id = tokio::time::timeout(Duration::from_secs(60), first_id(&daemon.socket))
        .await
        .expect("the card waited for the reading");
    drop(reading);
    decide(&daemon.socket, &id, Decision::Terminal).await;
    held.await.unwrap();
    assert_eq!(decisions(&daemon.socket, 0).await.len(), 0);
}

#[tokio::test]
async fn an_ignored_project_is_never_held_and_comes_back_when_restored() {
    use volee_proto::act::{
        IgnoreProject, ProjectList, ProjectRef, ProjectsIgnore, ProjectsList, ProjectsRestore,
    };
    let daemon = start(600_000, 600_000).await;
    let ignored = client(&daemon.socket)
        .await
        .call::<ProjectsIgnore>(IgnoreProject {
            path: PathBuf::from("/work/app"),
            reason: Some("a trial".into()),
        })
        .await
        .unwrap();
    assert!(ignored.ok, "{}", ignored.message);
    let listed: ProjectList = client(&daemon.socket)
        .await
        .call::<ProjectsList>(Empty {})
        .await
        .unwrap();
    assert_eq!(listed.projects[0].path, PathBuf::from("/work/app"));
    assert!(listed.projects[0].ignored);
    assert_eq!(listed.projects[0].reason.as_deref(), Some("a trial"));

    // The request is answered at once, with no opinion, and nothing is held.
    let (status, body) = call(
        daemon.addr,
        "POST",
        "/hooks/PermissionRequest",
        TOKEN,
        &permission_request("s1", "npm test"),
    )
    .await;
    assert_eq!((status, body.as_str()), (200, ""));
    assert_eq!(snapshot(&daemon.socket).await.decisions, []);
    // So is a question.
    let mut question = question_request("s1");
    question["cwd"] = json!("/work/app");
    let (status, body) = call(
        daemon.addr,
        "POST",
        "/decide/AskUserQuestion",
        TOKEN,
        &question,
    )
    .await;
    assert_eq!((status, body.as_str()), (200, ""));
    assert_eq!(snapshot(&daemon.socket).await.decisions, []);

    let restored = client(&daemon.socket)
        .await
        .call::<ProjectsRestore>(ProjectRef {
            path: PathBuf::from("/work/app"),
        })
        .await
        .unwrap();
    assert!(restored.ok, "{}", restored.message);
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        permission_request("s1", "npm test"),
    );
    decisions(&daemon.socket, 1).await;
    assert!(!held.is_finished());
}

/// The session `s1`, as Claude Code lists it.
fn listed(alive: bool, pid: u32) -> Vec<ListedSession> {
    let key = SessionKey::claude("s1".to_owned());
    vec![ListedSession {
        alive,
        pid: alive.then_some(pid),
        name: Some("api".into()),
        ..ListedSession::new(key, "/work/app", AgentState::Working)
    }]
}

/// The first picture `wanted` accepts.
async fn once(socket: &Path, wanted: impl Fn(&Snapshot) -> bool) -> Snapshot {
    for _ in 0..TRIES {
        let now = snapshot(socket).await;
        if wanted(&now) {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no such picture");
}

/// Waits until the interface shows `s1`.
async fn shown(socket: &Path) {
    let runs = |now: &Snapshot| now.agents.iter().any(|a| a.session_id == "s1" && a.alive);
    once(socket, runs).await;
}

/// The hook of a killed session goes on holding its question.
#[tokio::test]
async fn a_question_of_a_killed_session_becomes_one_whose_hold_ended() {
    let daemon = start(600_000, 600_000).await;
    daemon.harness.set(listed(true, std::process::id()));
    shown(&daemon.socket).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        question_dialog("s1"),
    );
    let card = decisions(&daemon.socket, 1).await.remove(0);
    daemon.harness.set(listed(false, 0));
    let now = once(&daemon.socket, |now| !now.lapsed.is_empty()).await;
    assert_eq!(now.decisions, []);
    assert_eq!(now.lapsed[0].card.questions, card.questions);
    assert_eq!(now.lapsed[0].only_there, None);
    let (_, body) = held.await.unwrap();
    assert_eq!(body, "", "nothing is answered to nobody");
}

/// The listing is seconds old: it still says that the session runs.
#[tokio::test]
async fn an_answer_to_a_process_that_is_gone_goes_as_a_message() {
    let daemon = start(600_000, 600_000).await;
    let mut agent = std::process::Command::new("sleep")
        .arg("600")
        .spawn()
        .unwrap();
    daemon.harness.set(listed(true, agent.id()));
    shown(&daemon.socket).await;
    let held = hook(
        daemon.addr,
        "/hooks/PermissionRequest",
        question_dialog("s1"),
    );
    let id = first_id(&daemon.socket).await;
    agent.kill().unwrap();
    agent.wait().unwrap();
    decide(&daemon.socket, &id, answer("Which color?", "Blue")).await;
    let (_, body) = held.await.unwrap();
    assert_eq!(body, "", "the hook has nobody to give it to");
    let now = once(&daemon.socket, |now| !now.settled.is_empty()).await;
    let how = &now.settled[0].how;
    assert!(!how.starts_with("answered by the "), "{how}");
    let letters = client(&daemon.socket)
        .await
        .call::<LettersList>(ListLetters::default())
        .await
        .unwrap();
    assert!(letters[0].text.contains("My answer: Blue"), "{letters:?}");
}
