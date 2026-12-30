//! Reports to the parent (ADR 0030), over the real socket and real hook
//! requests: a worker ends its turn, its coordinator hears of it with its
//! next hook while it works, or is woken on its own socket while it rests.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::time::Duration;

use common::{FakeHarness, TRIES};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpStream, UnixListener};
use tokio::sync::mpsc::UnboundedReceiver;
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::AgentState;
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, FixSources, HoldSettings, HookServerConfig,
    ManualClock, UiFiles,
};
use volee_harness::Harness;
use volee_proto::act::{
    AnswerAgent, AnswerParams, Decide, DecideParams, Decision, IgnoreProject, JournalList,
    JournalParams, ProjectRef, ProjectsIgnore, ProjectsRestore, RiskParams, SetRisk,
};
use volee_proto::anomaly::{Anomalies, Anomaly, AnomalyKind};
use volee_proto::between::{Between, BetweenParams};
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::notice::NoticeState;
use volee_proto::paths::Paths;
use volee_proto::records::{
    EndingParams, FailedParams, LaunchRecord, RecordsClose, RecordsEnding, RecordsPut,
};
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};
use volee_proto::rpc::Notification;
use volee_proto::ui::{Place, Snapshot, UiSubscribe};

const TOKEN: &str = "reports-test-token";

async fn post(addr: SocketAddr, event: &str, body: &Value) -> String {
    let body = body.to_string();
    let request = format!(
        "POST /hooks/{event} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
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
    work: std::path::PathBuf,
    harness: Arc<FakeHarness>,
    sockets: std::path::PathBuf,
    socket: std::path::PathBuf,
    /// Where the stand-in for the system's notifications writes.
    notified: std::path::PathBuf,
    /// Where volee keeps what is chosen.
    files: std::path::PathBuf,
    /// Where the stand-in for `claude` writes the sessions it is asked to
    /// resume; it never manages to.
    resumed: std::path::PathBuf,
    /// How many sounds the daemon made.
    rung: Arc<std::sync::atomic::AtomicUsize>,
    _dir: tempfile::TempDir,
}

fn listed(work: &std::path::Path, id: &str, name: &str, state: AgentState) -> ListedSession {
    ListedSession {
        alive: true,
        name: Some(name.to_owned()),
        // A process that exists: volee checks it before it writes.
        pid: (id == "s-coord").then(std::process::id),
        ..ListedSession::new(SessionKey::claude(id), work, state)
    }
}

/// The delays of the daemon of these tests: a tenth of the real ones, in the same
/// order (a stop settles, its report waits for the next ones, a round sees it).
const PACE: volee_daemon::Pace = volee_daemon::Pace {
    settle: Duration::from_millis(600),
    group: Duration::from_millis(500),
    cut: Duration::from_millis(500),
    resume: Duration::from_millis(500),
    reports: Duration::from_secs(1),
    missions: Duration::from_millis(500),
    facts: Duration::from_secs(1),
};
/// Longer than a report takes to leave at that pace (its stop settles, it waits for
/// the next ones, and a round or two see it: about two seconds), with room for a
/// loaded machine: what did not leave by then does not leave.
const NEVER: Duration = Duration::from_secs(6);

/// A daemon with a lead, a coordinator in `coordinator` state and its worker.
async fn start(coordinator: AgentState, wake: bool) -> Running {
    start_holding(coordinator, wake, 600).await
}

/// The same, a request being held for `hold` seconds.
#[allow(clippy::too_many_lines)] // The whole daemon, set up in one place.
async fn start_holding(coordinator: AgentState, wake: bool, hold: u64) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let sockets = root.join("socks");
    std::fs::create_dir_all(&sockets).unwrap();
    let database = paths.database();
    let work = root.join("shop");
    common::repository(&work);
    let harness = Arc::new(FakeHarness::default());
    let sessions = vec![
        listed(&work, "s-lead", "boss", AgentState::Idle),
        listed(&work, "s-coord", "refunds", coordinator),
        listed(&work, "s-api", "api", AgentState::Working),
    ];
    // The person links them: no session has this process yet, else its calls
    // would be that agent's.
    let without_pid = |s: &ListedSession| ListedSession {
        pid: None,
        ..s.clone()
    };
    harness.set(sessions.iter().map(without_pid).collect());
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let mut evidence = EvidenceSources {
        git: Some(Arc::new(
            volee_git::GitCli::new()
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1"),
        )),
        ui: UiFiles {
            roles_file: Some(paths.state_dir.join("roles.json")),
            projects: Some(root.join("projects")),
            ..UiFiles::default()
        },
        fix: FixSources {
            socket_dir: Some(sockets.clone()),
            projects: Some(root.join("projects")),
            confirm_within: Some(Duration::from_secs(20)),
        },
        callers: common::typed,
        ..EvidenceSources::default()
    };
    evidence.settings.reports.wake = wake;
    evidence.pace = PACE;
    let rung = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&rung);
    let (config_file, home) = (paths.config_file(), root.clone());
    let files = config_file.parent().unwrap().to_owned();
    std::fs::create_dir_all(&files).unwrap();
    evidence.chime = Some(volee_daemon::Chime::new(
        move || volee_sound::Settings::load(&config_file, &home),
        move |_, _| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        },
    ));
    // Never the machine's own notifications.
    let (notified, player) = (root.join("notified"), root.join("notify"));
    std::fs::write(
        &player,
        format!("#!/bin/sh\necho \"$@\" >> '{}'\n", notified.display()),
    )
    .unwrap();
    std::fs::set_permissions(&player, std::fs::Permissions::from_mode(0o755)).unwrap();
    evidence.notifier = Some(volee_daemon::Notifier::with(
        player.to_string_lossy().into_owned(),
    ));
    // Never the machine's own `claude`: a stopped parent is resumed with it.
    let (resumed, claude) = (root.join("resumed"), root.join("claude"));
    std::fs::write(
        &claude,
        format!(
            "#!/bin/sh\n[ \"$2\" = --resume ] && echo \"$3\" >> '{}'\nexit 1\n",
            resumed.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    evidence.settings.claude.command = claude.to_string_lossy().into_owned();
    let config = Config {
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence,
        hook_server: Some(HookServerConfig {
            addr,
            token: TOKEN.into(),
            database: database.clone(),
            hold: HoldSettings {
                permission_timeout: Duration::from_secs(hold),
                question_timeout: Duration::from_secs(hold),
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
    if first.agents.len() != 3 {
        until(&mut updates, |s| s.agents.len() == 3).await;
    }
    let mut running = Running {
        client,
        updates,
        addr,
        work,
        harness,
        sockets,
        socket,
        notified,
        files,
        resumed,
        rung,
        _dir: dir,
    };
    for (session, role) in [
        ("s-lead", Role::Lead),
        (
            "s-coord",
            Role::Coordinator {
                mission: "refunds".to_owned(),
                objective: None,
                lead: Some("s-lead".to_owned()),
            },
        ),
        (
            "s-api",
            Role::Worker {
                mission: Some("refunds".to_owned()),
                lead: None,
            },
        ),
    ] {
        running
            .client
            .call::<RolesLink>(LinkParams {
                session: session.to_owned(),
                role,
                source: RoleSource::Linked,
                by: None,
            })
            .await
            .unwrap();
    }
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-api" && a.parent.as_deref() == Some("s-coord"))
    })
    .await;
    running.harness.set(sessions);
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-coord" && a.pid.is_some())
    })
    .await;
    running
}

fn hook(running: &Running, session: &str, event: &str) -> Value {
    json!({
        "hook_event_name": event,
        "session_id": session,
        "cwd": running.work,
        "tool_name": "Bash",
        "tool_input": {"command": "ls"},
        "last_assistant_message": "Done: two commits, cargo test passes.",
        "background_tasks": [],
    })
}

/// Two calls that wait for an answer: nothing reads what goes with them
/// before it comes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_question_carries_no_report_until_its_answer_is_read() {
    let mut running = start(AgentState::Working, true).await;
    the_worker_ends(&mut running, AgentState::Working).await;
    let shown = |state: NoticeState| {
        move |s: &Snapshot| {
            s.agents.iter().any(|a| {
                a.session_id == "s-coord" && a.report.as_ref().is_some_and(|r| r.state == state)
            })
        }
    };
    until(&mut running.updates, shown(NoticeState::Waiting)).await;
    let base = hook(&running, "s-coord", "PreToolUse");
    let call = |event: &str, tool: &str| {
        let mut sent = base.clone();
        sent["hook_event_name"] = json!(event);
        sent["tool_name"] = json!(tool);
        sent
    };
    for tool in ["AskUserQuestion", "ExitPlanMode"] {
        let answer = post(running.addr, "PreToolUse", &call("PreToolUse", tool)).await;
        assert!(!answer.contains("From volee, a report"), "{answer}");
    }
    let asks = until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord" && a.report.as_ref().is_some_and(|r| r.why.is_some())
        })
    })
    .await;
    let report = asks
        .agents
        .iter()
        .find(|a| a.session_id == "s-coord")
        .and_then(|a| a.report.clone())
        .unwrap();
    assert_eq!(report.state, NoticeState::Waiting);
    assert!(report.words().contains("reads it with the answer"));
    // The answer: the same call carries it, once.
    let sent = call("PostToolUse", "AskUserQuestion");
    let answer = post(running.addr, "PostToolUse", &sent).await;
    assert!(answer.contains("From volee, a report"), "{answer}");
    until(&mut running.updates, shown(NoticeState::Delivered)).await;
    let again = post(running.addr, "PostToolUse", &sent).await;
    assert!(!again.contains("From volee, a report"), "{again}");
}

/// The worker works, then ends its turn and rests.
async fn the_worker_ends(running: &mut Running, coordinator: AgentState) {
    post(
        running.addr,
        "UserPromptSubmit",
        &hook(running, "s-api", "UserPromptSubmit"),
    )
    .await;
    post(running.addr, "Stop", &hook(running, "s-api", "Stop")).await;
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Idle),
        listed(&running.work, "s-coord", "refunds", coordinator),
        listed(&running.work, "s-api", "api", AgentState::Idle),
    ]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_working_coordinator_hears_of_its_worker_with_its_next_hook_once() {
    let mut running = start(AgentState::Working, true).await;
    the_worker_ends(&mut running, AgentState::Working).await;
    let waits = until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord"
                && a.report
                    .as_ref()
                    .is_some_and(|r| r.state == NoticeState::Waiting)
        })
    })
    .await;
    let coordinator = waits
        .agents
        .iter()
        .find(|a| a.session_id == "s-coord")
        .unwrap();
    assert!(
        coordinator
            .report
            .as_ref()
            .unwrap()
            .summary
            .contains("api ended its turn")
    );
    // It works: nothing wakes it; its next tool call carries the report.
    let answer = post(
        running.addr,
        "PreToolUse",
        &hook(&running, "s-coord", "PreToolUse"),
    )
    .await;
    let context: Value = serde_json::from_str(&answer).unwrap();
    let words = context["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(words.contains("From volee, a report"), "{answer}");
    assert!(
        words.contains("worker \"api\" of the mission \"refunds\" ended its turn"),
        "{words}"
    );
    assert!(
        words.contains("Done: two commits, cargo test passes."),
        "{words}"
    );
    let delivered = until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord"
                && a.report
                    .as_ref()
                    .is_some_and(|r| r.state == NoticeState::Delivered)
        })
    })
    .await;
    let report = delivered
        .agents
        .iter()
        .find(|a| a.session_id == "s-coord")
        .and_then(|a| a.report.clone())
        .unwrap();
    assert_eq!(report.via.as_deref(), Some("hook PreToolUse"));
    // Said once: the next hook carries no report.
    let again = post(
        running.addr,
        "PostToolUse",
        &hook(&running, "s-coord", "PostToolUse"),
    )
    .await;
    assert!(!again.contains("From volee, a report"), "{again}");
    // The lead heard nothing: its coordinator has not rested after the worker.
    let lead = delivered
        .agents
        .iter()
        .find(|a| a.session_id == "s-lead")
        .unwrap();
    assert_eq!(lead.report, None);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_resting_coordinator_is_woken_on_its_socket_once() {
    let mut running = start(AgentState::Idle, true).await;
    let path = running.sockets.join(format!("{}.sock", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    the_worker_ends(&mut running, AgentState::Idle).await;
    // The daemon writes one line on the coordinator's socket.
    let (stream, _) = tokio::time::timeout(Duration::from_secs(60), listener.accept())
        .await
        .expect("no wake")
        .unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).await.unwrap();
    let sent: Value = serde_json::from_str(&line).unwrap();
    let words = sent["message"]["content"].as_str().unwrap();
    assert!(words.starts_with("From volee, a report"), "{words}");
    assert!(words.contains("ended its turn"), "{words}");
    assert!(words.contains("(volee report "), "{words}");
    // The coordinator takes it: it turns to working.
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Idle),
        listed(&running.work, "s-coord", "refunds", AgentState::Working),
        listed(&running.work, "s-api", "api", AgentState::Idle),
    ]);
    let delivered = until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord"
                && a.report
                    .as_ref()
                    .is_some_and(|r| r.state == NoticeState::Delivered)
        })
    })
    .await;
    let report = delivered
        .agents
        .iter()
        .find(|a| a.session_id == "s-coord")
        .and_then(|a| a.report.clone())
        .unwrap();
    assert_eq!(report.via.as_deref(), Some("socket"));
    // No second wake for the same end of turn.
    let second = tokio::time::timeout(Duration::from_secs(15), listener.accept()).await;
    assert!(second.is_err(), "woken twice");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn with_the_wake_off_a_resting_coordinator_is_left_alone() {
    let mut running = start(AgentState::Idle, false).await;
    let path = running.sockets.join(format!("{}.sock", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    the_worker_ends(&mut running, AgentState::Idle).await;
    until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord"
                && a.report
                    .as_ref()
                    .is_some_and(|r| r.state == NoticeState::Waiting)
        })
    })
    .await;
    let woken = tokio::time::timeout(NEVER, listener.accept()).await;
    assert!(woken.is_err(), "woken although the wake is off");
}

/// The coordinator's own socket, which this process answers for.
fn socket(running: &Running) -> UnixListener {
    let path = running.sockets.join(format!("{}.sock", std::process::id()));
    let listener = UnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    listener
}

/// The words of the next wake written on `listener`.
async fn wake(listener: &UnixListener) -> String {
    let (stream, _) = tokio::time::timeout(Duration::from_secs(40), listener.accept())
        .await
        .expect("nothing woke the coordinator")
        .unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).await.unwrap();
    let sent: Value = serde_json::from_str(&line).unwrap();
    sent["message"]["content"].as_str().unwrap().to_owned()
}

/// The coordinator takes what woke it, as an agent does, and the daemon sees it: it
/// does not go on looking for that until the test is over.
async fn takes_it(running: &mut Running) {
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Idle),
        listed(&running.work, "s-coord", "refunds", AgentState::Working),
        listed(&running.work, "s-api", "api", AgentState::Idle),
    ]);
    until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord"
                && a.report
                    .as_ref()
                    .is_some_and(|r| r.state == NoticeState::Delivered)
        })
    })
    .await;
}

/// A turn of `session` begins, and ends when told to.
async fn turn(running: &Running, session: &str, events: &[&str]) {
    for event in events {
        post(running.addr, event, &hook(running, session, event)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_session_start_with_no_turn_after_it_does_not_swallow_a_report() {
    let mut running = start(AgentState::Idle, true).await;
    let listener = socket(&running);
    the_worker_ends(&mut running, AgentState::Idle).await;
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-coord" && a.report.is_some())
    })
    .await;
    // Claude Code starts the resting session's process again: the hook runs,
    // and nothing makes the session read what it answers.
    let answer = post(
        running.addr,
        "SessionStart",
        &hook(&running, "s-coord", "SessionStart"),
    )
    .await;
    assert!(!answer.contains("a report"), "{answer}");
    let words = wake(&listener).await;
    assert!(words.contains("worker \"api\""), "{words}");
    takes_it(&mut running).await;
}

/// A worker and its coordinator end their turns in the same instant, in this
/// order, under a lead whose session is stopped: the coordinator is woken,
/// and once it rested again the lead hears of the mission.
async fn both_end_at_once(order: [&str; 2]) {
    let mut running = start(AgentState::Working, true).await;
    let listener = socket(&running);
    turn(&running, "s-coord", &["UserPromptSubmit"]).await;
    turn(&running, "s-api", &["UserPromptSubmit"]).await;
    for session in order {
        turn(&running, session, &["Stop"]).await;
    }
    let mut lead = listed(&running.work, "s-lead", "boss", AgentState::Stopped);
    lead.alive = false;
    running.harness.set(vec![
        lead,
        listed(&running.work, "s-coord", "refunds", AgentState::Idle),
        listed(&running.work, "s-api", "api", AgentState::Idle),
    ]);
    let words = wake(&listener).await;
    assert!(words.contains("worker \"api\""), "{words}");
    // Its turn is over before volee saw it begin: the end of a turn while the
    // report is still being handed over.
    turn(&running, "s-coord", &["UserPromptSubmit", "Stop"]).await;
    // The transcript would show it; here, the listing does.
    running.harness.set({
        let mut lead = listed(&running.work, "s-lead", "boss", AgentState::Stopped);
        lead.alive = false;
        vec![
            lead,
            listed(&running.work, "s-coord", "refunds", AgentState::Working),
            listed(&running.work, "s-api", "api", AgentState::Idle),
        ]
    });
    until(&mut running.updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-coord"
                && a.report
                    .as_ref()
                    .is_some_and(|r| r.state == NoticeState::Delivered)
        })
    })
    .await;
    running.harness.set({
        let mut lead = listed(&running.work, "s-lead", "boss", AgentState::Stopped);
        lead.alive = false;
        vec![
            lead,
            listed(&running.work, "s-coord", "refunds", AgentState::Idle),
            listed(&running.work, "s-api", "api", AgentState::Idle),
        ]
    });
    let told = until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-lead" && a.report.is_some())
    })
    .await;
    let lead = told
        .agents
        .iter()
        .find(|a| a.session_id == "s-lead")
        .unwrap();
    let report = lead.report.as_ref().unwrap();
    assert!(report.summary.contains("refunds"), "{report:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_worker_that_ends_with_its_coordinator_is_heard_up_to_a_stopped_lead() {
    both_end_at_once(["s-api", "s-coord"]).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_worker_that_ends_just_after_its_coordinator_is_heard_up_to_a_stopped_lead() {
    both_end_at_once(["s-coord", "s-api"]).await;
}

/// The three agents, `caller` being this very process: what it calls is then
/// that agent's.
async fn called_by(running: &mut Running, caller: &str) {
    let mut sessions = vec![
        listed(&running.work, "s-lead", "boss", AgentState::Idle),
        listed(&running.work, "s-coord", "refunds", AgentState::Working),
        listed(&running.work, "s-api", "api", AgentState::Working),
    ];
    for session in &mut sessions {
        session.pid = (session.key.id == caller).then(std::process::id);
    }
    running.harness.set(sessions);
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .all(|a| a.pid.is_some() == (a.session_id == caller))
    })
    .await;
}

/// `volee answer api --question <card> blue`, from a command that says it is
/// `says`.
async fn answer(
    running: &Running,
    says: Option<&str>,
    card: Option<&str>,
) -> volee_proto::act::Acted {
    running
        .client
        .call::<AnswerAgent>(AnswerParams {
            agent: "api".to_owned(),
            question: card.map(str::to_owned),
            answers: vec!["blue".to_owned()],
            by: says.map(str::to_owned),
        })
        .await
        .unwrap()
}

/// The agent that asked reads whose answer it is.
fn assert_said_by_the_lead(answered: &Value) {
    let read = &answered["hookSpecificOutput"]["decision"]["updatedInput"]["answers"];
    let read = read["Which color?"].as_str().unwrap();
    assert!(
        read.starts_with("blue\n(Answered by the lead \"boss\", not by the person"),
        "{read}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_the_lead_above_answers_a_question_and_only_when_the_person_lets_it() {
    let mut running = start(AgentState::Working, false).await;
    let config = Paths::rooted(running.work.parent().unwrap().join("volee")).config_file();
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let let_it = |on: bool| {
        std::fs::write(&config, format!("return {{ lead = {{ answers = {on} }} }}")).unwrap();
    };
    let question = json!({
        "hook_event_name": "PermissionRequest",
        "session_id": "s-api",
        "cwd": running.work,
        "tool_name": "AskUserQuestion",
        "tool_input": {"questions": [{
            "question": "Which color?",
            "header": "Color",
            "multiSelect": false,
            "options": [{"label": "red", "description": ""}, {"label": "blue", "description": ""}],
        }]},
    });
    let addr = running.addr;
    let hook = tokio::spawn(async move { post(addr, "PermissionRequest", &question).await });
    let held = until(&mut running.updates, |s| !s.decisions.is_empty()).await;
    let card = held.decisions[0].id.clone();
    let id = volee_proto::act::short_id(&card);
    let short = Some(id.as_str());

    // Off: its own lead is refused, and the person's card stays.
    called_by(&mut running, "s-lead").await;
    let off = answer(&running, Some("s-lead"), short).await;
    assert!(
        !off.ok && off.message.contains("lead = { answers = true }"),
        "{off:?}"
    );
    // On: the coordinator is refused, even when it says it is the lead.
    let_it(true);
    called_by(&mut running, "s-coord").await;
    let coordinator = answer(&running, Some("s-lead"), short).await;
    assert!(
        !coordinator.ok && coordinator.message.contains("refunds is a coordinator"),
        "{coordinator:?}"
    );
    // Nor does it make itself a lead to get there.
    let climb = running
        .client
        .call::<RolesLink>(LinkParams {
            session: "s-coord".to_owned(),
            role: Role::Lead,
            source: RoleSource::Linked,
            by: None,
        })
        .await;
    assert!(climb.is_err(), "{climb:?}");
    // The interface's own way is closed to an agent too.
    let around = DecideParams {
        id: card.clone(),
        decision: Decision::Terminal,
    };
    let around = running.client.call::<Decide>(around).await.unwrap();
    assert!(
        !around.ok && around.message.contains("refused"),
        "{around:?}"
    );
    assert!(!hook.is_finished(), "the question still waits");

    called_by(&mut running, "s-lead").await;
    // The lead names the question it read: never the one asked meanwhile.
    for wrong in [None, Some("abc123")] {
        let blind = answer(&running, None, wrong).await;
        assert!(
            !blind.ok && blind.message.contains("Which color?") && blind.message.contains(&id),
            "it says what is asked now: {blind:?}"
        );
    }
    assert!(!hook.is_finished(), "nothing was answered");
    let done = answer(&running, None, short).await;
    assert!(done.ok, "{done:?}");
    assert_eq!(
        done.message,
        "answered by the lead boss: \"Which color?\": blue"
    );
    let answered: Value = serde_json::from_str(&hook.await.unwrap()).unwrap();
    assert_said_by_the_lead(&answered);
    let settled = until(&mut running.updates, |s| s.decisions.is_empty()).await;
    assert_eq!(settled.settled[0].id, card);
    assert_eq!(settled.settled[0].how, "answered by the lead boss");

    // Whoever comes second is told who was first.
    called_by(&mut running, "nobody").await;
    let late = answer(&running, None, short).await;
    assert!(
        !late.ok && late.message.contains("answered by the lead boss"),
        "{late:?}"
    );
    let journal = running
        .client
        .call::<JournalList>(JournalParams {
            before: None,
            limit: 20,
        })
        .await
        .unwrap();
    let entry = journal.entries.iter().find(|e| e.kind == "answer").unwrap();
    assert_eq!(
        entry.message,
        "Answered by the lead boss \"Which color?\": blue"
    );
    assert!(entry.automatic, "not the person's own hand");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_tool_permission_stays_the_persons_even_when_the_lead_answers_for_them() {
    let mut running = start(AgentState::Working, false).await;
    let config = Paths::rooted(running.work.parent().unwrap().join("volee")).config_file();
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "return { lead = { answers = true } }").unwrap();
    let request = json!({
        "hook_event_name": "PermissionRequest",
        "session_id": "s-api",
        "cwd": running.work,
        "tool_name": "Bash",
        "tool_input": {"command": "npm publish"},
    });
    let addr = running.addr;
    let hook = tokio::spawn(async move { post(addr, "PermissionRequest", &request).await });
    let held = until(&mut running.updates, |s| !s.decisions.is_empty()).await;
    called_by(&mut running, "s-lead").await;
    let said = answer(&running, None, None).await;
    assert!(
        !said.ok && said.message.contains("Only the person gives"),
        "{said:?}"
    );
    let around = DecideParams {
        id: held.decisions[0].id.clone(),
        decision: Decision::Allow { suggestion: None },
    };
    let around = running.client.call::<Decide>(around).await.unwrap();
    assert!(
        !around.ok && around.message.contains("refused"),
        "{around:?}"
    );
    assert!(!hook.is_finished(), "the person's card still waits");
    hook.abort();
}

/// Asks a question as `s-api`, held for `hold` seconds, with the setting `on`;
/// says how long after the card the first sound came, watching for `watch`.
async fn first_sound(on: bool, hold: u64, watch: Duration) -> Option<Duration> {
    let mut running = start_holding(AgentState::Working, true, hold).await;
    let paths = Paths::rooted(running.work.parent().unwrap().join("volee"));
    std::fs::create_dir_all(&paths.config_dir).unwrap();
    std::fs::write(
        paths.config_file(),
        format!("return {{ lead = {{ answers = {on} }} }}"),
    )
    .unwrap();
    let question = json!({
        "hook_event_name": "PermissionRequest",
        "session_id": "s-api",
        "cwd": running.work,
        "tool_name": "AskUserQuestion",
        "tool_input": {"questions": [{
            "question": "Publish?",
            "header": "Publish",
            "multiSelect": false,
            "options": [{"label": "yes", "description": ""}, {"label": "no", "description": ""}],
        }]},
    });
    let addr = running.addr;
    let hook = tokio::spawn(async move { post(addr, "PermissionRequest", &question).await });
    let asked = until(&mut running.updates, |s| !s.decisions.is_empty()).await;
    let card = &asked.decisions[0];
    let seconds = (card.expires_at - card.created_at) / 1000;
    assert_eq!(seconds, i64::try_from(hold).unwrap(), "how long it is held");
    let shown = std::time::Instant::now();
    let mut heard = None;
    while heard.is_none() && shown.elapsed() < watch {
        tokio::time::sleep(Duration::from_millis(20)).await;
        heard =
            (running.rung.load(std::sync::atomic::Ordering::SeqCst) > 0).then(|| shown.elapsed());
    }
    hook.abort();
    heard
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_question_the_lead_has_first_rings_only_when_it_stays_unanswered() {
    let (off, first, due) = tokio::join!(
        first_sound(false, 600, Duration::from_secs(10)),
        first_sound(true, 600, Duration::from_secs(10)),
        first_sound(true, 16, Duration::from_secs(14)),
    );
    assert!(off.is_some(), "it rings for the person when it is theirs");
    assert_eq!(first, None, "the lead has it first");
    // Nothing changes on the screen: the clock alone makes it ring.
    let due = due.expect("nobody answered: it rings");
    assert!(due > Duration::from_secs(6), "{due:?}");
}

/// Asks to run `command` as `s-api`; the request stays held.
fn asks_to_run(running: &Running, command: &str) -> tokio::task::JoinHandle<String> {
    let request = json!({
        "hook_event_name": "PermissionRequest",
        "session_id": "s-api",
        "cwd": running.work,
        "tool_name": "Bash",
        "tool_input": {"command": command},
    });
    let addr = running.addr;
    tokio::spawn(async move { post(addr, "PermissionRequest", &request).await })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_system_notifies_when_no_interface_is_open_and_only_then() {
    let mut running = start(AgentState::Working, true).await;
    // The reports to parents read the snapshots too: they are no interface.
    let seen = asks_to_run(&running, "make seen");
    until(&mut running.updates, |s| s.decisions.len() == 1).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!running.notified.exists(), "an interface shows it");
    let other = Client::connect(&running.socket).await.unwrap();
    // The interface closes.
    running.client = other;
    running.updates.close();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let unseen = asks_to_run(&running, "make unseen");
    let mut said = String::new();
    for _ in 0..TRIES {
        said = std::fs::read_to_string(&running.notified).unwrap_or_default();
        if said.contains("unseen") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(said.contains("make unseen"), "no notification: {said:?}");
    assert!(!said.contains("make seen"), "{said}");
    seen.abort();
    unseen.abort();
}

/// The interface closes: nothing but a hook or a file wakes the daemon then.
async fn closes(running: &mut Running) {
    use volee_proto::settings::{SetParams, SettingsSet};
    // Only the person is told what is asked below.
    called_by(running, "nobody").await;
    running.client = Client::connect(&running.socket).await.unwrap();
    running.updates.close();
    // The daemon hears it a little later: this is refused once no interface is open.
    let mut said = String::new();
    for _ in 0..TRIES {
        let from_an_interface = SetParams {
            key: "lead.answers".to_owned(),
            value: Some(false.into()),
        };
        let asked = running.client.call::<SettingsSet>(from_an_interface).await;
        said = asked.unwrap().message;
        if said.contains("never by a command") {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the interface never closed: {said}");
}

/// The notifications shown, once `wanted` is among them.
async fn told(running: &Running, wanted: &str) -> String {
    for _ in 0..TRIES {
        let said = std::fs::read_to_string(&running.notified).unwrap_or_default();
        if said.contains(wanted) {
            return said;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{wanted} was never told");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn quiet_hours_taken_away_by_hand_end_at_once() {
    use std::sync::atomic::Ordering::SeqCst;
    let mut running = start(AgentState::Working, true).await;
    closes(&mut running).await;
    let at = |hours: i64| {
        let time = chrono::Local::now() + chrono::Duration::hours(hours);
        time.format("%H:%M").to_string()
    };
    let sounds = running.files.join("sound.json");
    let write = |hours: Option<String>| {
        let said = json!({"quiet_hours": hours, "permission": {"enabled": true}});
        std::fs::write(&sounds, said.to_string()).unwrap();
    };
    write(Some(format!("{}-{}", at(-2), at(2))));
    let asked = asks_to_run(&running, "make later");
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(running.rung.load(SeqCst), 0, "it is quiet");
    assert!(!running.notified.exists(), "it is quiet");
    write(None);
    told(&running, "make later").await;
    assert_eq!(running.rung.load(SeqCst), 1);
    asked.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_came_while_the_notifications_were_off_is_not_told_later() {
    let mut running = start(AgentState::Working, true).await;
    closes(&mut running).await;
    let write = |on: bool| {
        let said = json!({"notifications": {"enabled": on}});
        std::fs::write(running.files.join("settings.json"), said.to_string()).unwrap();
    };
    // The sound comes right before the notification: it says that the daemon saw it.
    let sounds = json!({"permission": {"enabled": true}});
    std::fs::write(running.files.join("sound.json"), sounds.to_string()).unwrap();
    write(false);
    let muted = asks_to_run(&running, "make muted");
    for _ in 0..TRIES {
        if running.rung.load(std::sync::atomic::Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!running.notified.exists(), "they are off");
    write(true);
    let heard = asks_to_run(&running, "make heard");
    let said = told(&running, "make heard").await;
    assert!(!said.contains("make muted"), "{said}");
    muted.abort();
    heard.abort();
}

/// The coordinator's session stopped, its worker ends its turn after it.
async fn ends_under_a_stopped_coordinator(running: &mut Running) {
    turn(running, "s-api", &["UserPromptSubmit", "Stop"]).await;
    let mut coordinator = listed(&running.work, "s-coord", "refunds", AgentState::Stopped);
    (coordinator.alive, coordinator.pid) = (false, None);
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Working),
        coordinator,
        listed(&running.work, "s-api", "api", AgentState::Idle),
    ]);
}

/// The coordinator has no process any more: what calls from here is the
/// person's.
async fn the_person_calls(running: &mut Running) {
    let mut coordinator = listed(&running.work, "s-coord", "refunds", AgentState::Working);
    coordinator.pid = None;
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Working),
        coordinator,
        listed(&running.work, "s-api", "api", AgentState::Working),
    ]);
    until(&mut running.updates, |s| {
        s.agents.iter().all(|a| a.pid.is_none())
    })
    .await;
}

fn resumes(running: &Running) -> String {
    std::fs::read_to_string(&running.resumed).unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_coordinator_the_person_ended_stays_ended_and_its_lead_hears() {
    let mut running = start(AgentState::Working, true).await;
    the_person_calls(&mut running).await;
    running
        .client
        .call::<RecordsEnding>(EndingParams {
            sessions: vec!["s-coord".to_owned()],
            mission: None,
            ends: true,
            by: None,
            undone: Vec::new(),
            leaves: None,
        })
        .await
        .unwrap();
    ends_under_a_stopped_coordinator(&mut running).await;
    let told = until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-lead" && a.report.is_some())
    })
    .await;
    let lead = told.agents.iter().find(|a| a.session_id == "s-lead");
    let summary = &lead.unwrap().report.as_ref().unwrap().summary;
    assert!(summary.contains("api ended its turn"), "{summary}");
    assert_eq!(resumes(&running), "", "it was started again");
}

/// `/exit`, or ctrl+c twice, in its own terminal: only the person does that, and
/// Claude Code says so. Any other end may be nobody's choice.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_coordinator_the_person_quit_stays_ended_and_its_lead_hears() {
    for (reason, stays) in [("prompt_input_exit", true), ("other", false)] {
        let mut running = start(AgentState::Working, true).await;
        let mut end = hook(&running, "s-coord", "SessionEnd");
        end["reason"] = json!(reason);
        post(running.addr, "SessionEnd", &end).await;
        ends_under_a_stopped_coordinator(&mut running).await;
        if stays {
            let told = until(&mut running.updates, |s| {
                s.agents
                    .iter()
                    .any(|a| a.session_id == "s-lead" && a.report.is_some())
            })
            .await;
            let quit = told.agents.iter().find(|a| a.session_id == "s-coord");
            assert_eq!(
                quit.unwrap().ended,
                Some(volee_proto::ui::Ended::ByThePerson)
            );
            assert_eq!(resumes(&running), "", "it was started again");
            continue;
        }
        for _ in 0..TRIES {
            if !resumes(&running).is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(resumes(&running).lines().next(), Some("s-coord"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_cannot_say_that_the_person_ended_its_coordinator() {
    let mut running = start(AgentState::Working, true).await;
    // This process is the coordinator's, whatever it says of itself.
    let refused = running
        .client
        .call::<RecordsEnding>(EndingParams::ends("s-coord"))
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("Only the person"), "{refused}");
    ends_under_a_stopped_coordinator(&mut running).await;
    for _ in 0..TRIES {
        if !resumes(&running).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(resumes(&running).lines().next(), Some("s-coord"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_mission_being_closed_starts_no_coordinator_again() {
    let mut running = start(AgentState::Working, true).await;
    the_person_calls(&mut running).await;
    let closing = |ends| EndingParams {
        sessions: Vec::new(),
        mission: Some("refunds".to_owned()),
        ends,
        by: None,
        undone: Vec::new(),
        leaves: None,
    };
    // Not while they work: nobody would be stopped in the middle of a turn.
    let asked = running.client.call::<RecordsEnding>(closing(true)).await;
    let refused = asked.unwrap_err().to_string();
    assert!(refused.contains("api is working."), "{refused}");
    let mut coordinator = listed(&running.work, "s-coord", "refunds", AgentState::Idle);
    coordinator.pid = None;
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Working),
        coordinator,
        listed(&running.work, "s-api", "api", AgentState::Idle),
    ]);
    until(&mut running.updates, |s| {
        let its = |a: &&volee_proto::ui::UiAgent| a.session_id != "s-lead";
        let mut its = s.agents.iter().filter(its);
        its.all(|a| a.state == Some(AgentState::Idle))
    })
    .await;
    running
        .client
        .call::<RecordsEnding>(closing(true))
        .await
        .unwrap();
    ends_under_a_stopped_coordinator(&mut running).await;
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-coord" && a.report.is_some())
    })
    .await;
    tokio::time::sleep(NEVER).await;
    assert_eq!(resumes(&running), "", "started while its mission closes");
    // The close failed: the report leaves.
    running
        .client
        .call::<RecordsEnding>(closing(false))
        .await
        .unwrap();
    for _ in 0..TRIES {
        if !resumes(&running).is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(resumes(&running).lines().next(), Some("s-coord"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_report_that_cannot_be_marked_as_sent_does_not_leave() {
    let mut running = start(AgentState::Idle, true).await;
    let listener = socket(&running);
    the_worker_ends(&mut running, AgentState::Idle).await;
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-coord" && a.report.is_some())
    })
    .await;
    // As on a full disk: the file is read, and cannot be written.
    let state = running.work.parent().unwrap().join("volee");
    let blocked = files_named(&state, "child-reports.json")
        .pop()
        .unwrap()
        .with_extension("json.tmp");
    std::fs::create_dir(&blocked).unwrap();
    let woken = tokio::time::timeout(NEVER, listener.accept()).await;
    assert!(woken.is_err(), "woken with nothing to remember it by");
    std::fs::remove_dir(&blocked).unwrap();
    assert!(wake(&listener).await.contains("worker \"api\""));
    takes_it(&mut running).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_agents_write_to_one_another_is_read_when_asked() {
    let running = start(AgentState::Working, false).await;
    let mut sent = hook(&running, "s-api", "PreToolUse");
    sent["tool_name"] = json!("SendMessage");
    sent["tool_input"] = json!({"to": "refunds", "message": "Which currency?\nEuros?"});
    post(running.addr, "PreToolUse", &sent).await;
    let page = running
        .client
        .call::<Between>(BetweenParams::default())
        .await
        .unwrap();
    assert_eq!((page.messages.len(), page.more, page.days), (1, false, 14));
    let message = &page.messages[0];
    assert_eq!(
        (message.from.name.as_str(), message.to.name.as_str()),
        ("api", "refunds")
    );
    assert_eq!(message.to.session_id.as_deref(), Some("s-coord"));
    assert_eq!(message.mission.as_deref(), Some("refunds"));
    assert_eq!(message.text, "Which currency?\nEuros?");
    // One is read by its id, however many came after it.
    let mut last = sent.clone();
    last["tool_input"]["message"] = json!("Later.");
    post(running.addr, "PreToolUse", &last).await;
    let read = async |limit, id: Option<&str>| {
        let id = id.map(str::to_owned);
        let call = running.client.call::<Between>(BetweenParams { limit, id });
        let messages = call.await.unwrap().messages;
        messages.into_iter().map(|m| m.text).collect::<Vec<_>>()
    };
    assert_eq!(read(Some(1), None).await, ["Later."]);
    assert_eq!(
        read(Some(1), Some(&message.id)).await,
        [message.text.as_str()]
    );
    assert_eq!(read(None, Some("event-0")).await, [""; 0]);
}

fn files_named(dir: &std::path::Path, name: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_named(&path, name));
        } else if path.file_name().is_some_and(|n| n == name) {
            found.push(path);
        }
    }
    found
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_reports_on_a_project_ignored_since_are_not_shown() {
    let mut running = start(AgentState::Working, true).await;
    the_worker_ends(&mut running, AgentState::Working).await;
    until(&mut running.updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-coord" && a.report.is_some())
    })
    .await;
    post(
        running.addr,
        "PreToolUse",
        &hook(&running, "s-coord", "PreToolUse"),
    )
    .await;
    let told = async || {
        let call = running.client.call::<Between>(BetweenParams::default());
        let messages = call.await.unwrap().messages;
        messages.iter().filter(|m| m.by_volee).count()
    };
    assert_eq!(told().await, 1);
    // And one that failed, for `volee anomalies`.
    let state = running.work.parent().unwrap().join("volee");
    let file = files_named(&state, "child-reports.json").pop().unwrap();
    let mut kept: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    kept["reports"][0]["state"] = json!("not-delivered");
    std::fs::write(&file, kept.to_string()).unwrap();
    let wrong = async || {
        let call = running.client.call::<Anomalies>(Empty {});
        let found = call.await.unwrap().anomalies;
        let failed = |a: &&Anomaly| a.kind == AnomalyKind::NotDelivered;
        found.iter().filter(failed).count()
    };
    assert_eq!(wrong().await, 1);
    let ignored = IgnoreProject {
        path: running.work.clone(),
        reason: None,
    };
    // An agent hides no project from the person, and lowers no risk.
    let ignore = async || running.client.call::<ProjectsIgnore>(ignored.clone()).await;
    let refused = ignore().await.unwrap();
    assert!(!refused.ok && refused.message.contains("only the person"));
    let risk = RiskParams {
        session_id: "s-api".to_owned(),
        level: Some("low".to_owned()),
    };
    let risk = running.client.call::<SetRisk>(risk).await.unwrap();
    assert!(!risk.ok && risk.message.contains("only the person"));
    // The same call, once no session is this process: the person's.
    let alone = |id, name| ListedSession {
        pid: None,
        ..listed(&running.work, id, name, AgentState::Working)
    };
    let sessions = [("s-lead", "boss"), ("s-coord", "refunds"), ("s-api", "api")];
    running
        .harness
        .set(sessions.map(|(id, name)| alone(id, name)).to_vec());
    let mut tries = 0;
    while !ignore().await.unwrap().ok {
        tries += 1;
        assert!(tries < TRIES);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(told().await, 0);
    assert_eq!(wrong().await, 0);
    // Taken back, it is there at the next reading: nothing was kept.
    let path = ignored.path.clone();
    let back = running.client.call::<ProjectsRestore>(ProjectRef { path });
    let back = back.await.unwrap();
    assert!(back.ok, "{}", back.message);
    assert_eq!(told().await, 1);
    assert_eq!(wrong().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_makes_itself_no_lead_and_closes_no_launch_of_its_mission() {
    let mut running = start(AgentState::Working, false).await;
    let launch = |id: &str, kind: Place, session: Option<&str>| LaunchRecord {
        id: id.to_owned(),
        kind,
        name: "web".to_owned(),
        session_id: session.map(str::to_owned),
        mission: Some("refunds".to_owned()),
        parent: Some("s-coord".to_owned()),
        cwd: running.work.clone(),
        ..LaunchRecord::default()
    };
    let put = async |record: LaunchRecord| running.client.call::<RecordsPut>(record).await;
    // This process is the coordinator's.
    let refused = put(launch("l1", Place::Lead, Some("s-coord")))
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("launches another lead"),
        "{refused}"
    );
    put(launch("l2", Place::Worker, None)).await.unwrap();
    put(launch("l2", Place::Worker, Some("s-web")))
        .await
        .unwrap();
    let close = async |id: &str| {
        running
            .client
            .call::<RecordsClose>(FailedParams::of(id))
            .await
    };
    // What it launched and never came is its to take back.
    close("l2").await.unwrap();
    // Once the session is there, only the person or the lead closes it.
    put(launch("l3", Place::Worker, None)).await.unwrap();
    put(launch("l3", Place::Worker, Some("s-web")))
        .await
        .unwrap();
    running.harness.set(vec![
        listed(&running.work, "s-lead", "boss", AgentState::Idle),
        listed(&running.work, "s-coord", "refunds", AgentState::Working),
        listed(&running.work, "s-web", "web", AgentState::Working),
    ]);
    until(&mut running.updates, |s| {
        s.agents.iter().any(|a| a.session_id == "s-web")
    })
    .await;
    let refused = close("l3").await.unwrap_err();
    assert!(
        refused.to_string().contains("is a coordinator"),
        "{refused}"
    );
}

/// The coordinator has nobody above it: the person started it themselves.
async fn with_no_lead(running: &mut Running) {
    the_person_calls(running).await;
    running
        .client
        .call::<RolesLink>(LinkParams {
            session: "s-coord".to_owned(),
            role: Role::Coordinator {
                mission: "refunds".to_owned(),
                objective: None,
                lead: None,
            },
            source: RoleSource::Linked,
            by: None,
        })
        .await
        .unwrap();
    until(&mut running.updates, |s| {
        let mut agents = s.agents.iter();
        agents.any(|a| a.session_id == "s-coord" && a.parent.is_none())
    })
    .await;
}

async fn is_resumed(running: &Running) -> bool {
    resumed_within(running, Duration::from_secs(60)).await
}

/// Whether it is started again before `long` is over.
async fn resumed_within(running: &Running, long: Duration) -> bool {
    let asked = std::time::Instant::now();
    while asked.elapsed() < long {
        if !resumes(running).is_empty() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

/// Nobody is told: its reports wait for the person to open it again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_coordinator_with_no_lead_the_person_quit_stays_ended_too() {
    for (reason, stays) in [("prompt_input_exit", true), ("other", false)] {
        let mut running = start(AgentState::Working, true).await;
        with_no_lead(&mut running).await;
        let mut end = hook(&running, "s-coord", "SessionEnd");
        end["reason"] = json!(reason);
        post(running.addr, "SessionEnd", &end).await;
        ends_under_a_stopped_coordinator(&mut running).await;
        // One that stays ended is looked at for longer than a start takes.
        let long = if stays {
            2 * NEVER
        } else {
            Duration::from_secs(60)
        };
        assert_ne!(resumed_within(&running, long).await, stays, "{reason}");
    }
}

/// Ended in volee, then opened again: what it does after that is no part of the
/// end the person asked for.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_coordinator_with_no_lead_opened_again_hears_its_workers() {
    let mut running = start(AgentState::Working, true).await;
    with_no_lead(&mut running).await;
    let ends = EndingParams::ends("s-coord");
    running.client.call::<RecordsEnding>(ends).await.unwrap();
    // Longer than an end takes: the turn that follows is another one.
    tokio::time::sleep(Duration::from_secs(16)).await;
    turn(
        &running,
        "s-coord",
        &["SessionStart", "UserPromptSubmit", "Stop"],
    )
    .await;
    ends_under_a_stopped_coordinator(&mut running).await;
    assert!(is_resumed(&running).await, "its reports never reach it");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_agent_changes_a_setting_and_what_the_person_changes_is_in_every_interface() {
    use volee_proto::settings::{SetParams, SettingsList, SettingsSet, Source, find};
    let mut running = start(AgentState::Working, false).await;
    let set = |key: &str, on: bool| SetParams {
        key: key.to_owned(),
        value: Some(on.into()),
    };
    // The lead, its coordinator and the worker: none widens what an agent may do.
    for caller in ["s-lead", "s-coord", "s-api"] {
        called_by(&mut running, caller).await;
        for key in ["lead.answers", "animations"] {
            let asked = running.client.call::<SettingsSet>(set(key, true));
            let refused = asked.await.unwrap();
            assert!(
                !refused.ok && refused.message.contains("only the person"),
                "{caller}, {key}: {refused:?}"
            );
        }
        let listed = running.client.call::<SettingsList>(Empty {}).await.unwrap();
        assert!(listed.iter().all(|s| s.refused.is_some()), "{listed:?}");
    }
    // The person: not from a program with no interface open, whatever it says.
    called_by(&mut running, "nobody").await;
    running.client = Client::connect(&running.socket).await.unwrap();
    let mut refused = Vec::new();
    for _ in 0..TRIES {
        let typed = running
            .client
            .call::<SettingsSet>(set("lead.answers", true));
        refused.push(typed.await.unwrap());
        // The daemon hears a little later that the interface left.
        if !refused.last().unwrap().ok {
            break;
        }
        let back = running
            .client
            .call::<SettingsSet>(set("lead.answers", false));
        back.await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let last = refused.last().unwrap();
    assert!(
        !last.ok && last.message.contains("never by a command"),
        "{last:?}"
    );
    running.updates = running.client.take_notifications().unwrap();
    let on = |s: &Snapshot| {
        find(&s.settings, "lead.answers").is_some_and(volee_proto::settings::Setting::on)
    };
    // What was turned off just before may still be on in the answer: turned on again
    // at once, it would be no change.
    let first = running.client.call::<UiSubscribe>(Empty {}).await.unwrap();
    if on(&first) {
        until(&mut running.updates, |s| !on(s)).await;
    }
    let before = journal_of_settings(&running).await.len();
    let done = running
        .client
        .call::<SettingsSet>(set("lead.answers", true));
    let done = done.await.unwrap();
    assert!(done.ok, "{done:?}");
    let seen = until(&mut running.updates, on).await;
    let row = find(&seen.settings, "lead.answers").unwrap();
    assert_eq!((row.source, &row.refused), (Source::Chosen, &None));
    let said = journal_of_settings(&running).await;
    assert_eq!(said.len(), before + 1, "{said:?}");
    let line = "lead.answers: off → on, in volee, from a terminal, not proven to be you";
    assert!(said[0].starts_with(line), "{said:?}");
}

/// The words of the conversation of an agent are read by the person, in an interface.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_agent_reads_the_conversation_of_another_one() {
    use volee_proto::conversation::{ConversationTail, Speaker, TailParams};
    let mut running = start(AgentState::Working, false).await;
    let project = running.work.with_file_name("projects").join("p");
    std::fs::create_dir_all(&project).unwrap();
    let line = |kind: &str, content: &str| {
        json!({"type": kind, "message": {"role": kind, "content": content}}).to_string()
    };
    let lines = [
        line("user", "Read the cart."),
        line("assistant", "It has *two* queries.\u{1b}[2J"),
    ];
    std::fs::write(project.join("s-api.jsonl"), lines.join("\n")).unwrap();
    let of = |session: &str| TailParams {
        session_id: session.to_owned(),
        ..TailParams::default()
    };
    // Its coordinator, its lead, the agent itself: though an interface is open there.
    for caller in ["s-lead", "s-coord", "s-api"] {
        called_by(&mut running, caller).await;
        let tail = running.client.call::<ConversationTail>(of("s-api"));
        let tail = tail.await.unwrap();
        assert_eq!(tail.messages, [], "{caller}");
        let why = tail.why.unwrap();
        assert!(why.contains("only the person"), "{caller}: {why}");
    }
    called_by(&mut running, "nobody").await;
    let tail = running.client.call::<ConversationTail>(of("s-api"));
    let tail = tail.await.unwrap();
    assert_eq!((tail.left_out, &tail.why), (false, &None));
    let said: Vec<_> = tail.messages.iter().map(|m| (m.by, &*m.text)).collect();
    assert_eq!(
        said,
        [
            (Speaker::Person, "Read the cart."),
            (Speaker::Agent, "It has *two* queries.[2J"),
        ]
    );
    let only = TailParams {
        limit: Some(1),
        ..of("s-api")
    };
    let tail = running.client.call::<ConversationTail>(only).await.unwrap();
    assert_eq!((tail.messages.len(), tail.left_out), (1, true));
    // One that has none, one nobody knows, a path in place of a session.
    for session in ["s-lead", "nobody", "../p/s-api"] {
        let tail = running.client.call::<ConversationTail>(of(session));
        let tail = tail.await.unwrap();
        assert!(tail.messages.is_empty() && tail.why.is_some(), "{session}");
    }
    // The same process, once its interface is closed: a command.
    running.client = Client::connect(&running.socket).await.unwrap();
    let mut why = None;
    for _ in 0..TRIES {
        let tail = running.client.call::<ConversationTail>(of("s-api"));
        why = tail.await.unwrap().why;
        // The daemon hears a little later that the interface left.
        if why.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(why.unwrap().contains("never by a command"));
}

/// What the Journal says of the settings, the newest first.
async fn journal_of_settings(running: &Running) -> Vec<String> {
    let last = JournalParams {
        before: None,
        limit: 50,
    };
    let journal = running.client.call::<JournalList>(last).await.unwrap();
    let of = journal.entries.into_iter().filter(|e| e.kind == "setting");
    of.map(|entry| entry.message).collect()
}
