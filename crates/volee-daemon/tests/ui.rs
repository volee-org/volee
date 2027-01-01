//! The terminal interface's side of the daemon: `ui.subscribe` and
//! `agents.panes` over the real socket, with a fake Claude Code, real hook
//! requests and a transcript in a temporary directory.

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
use volee_proto::paths::Paths;
use volee_proto::records::{CloseMissionParams, LaunchRecord, RecordsCloseMission, RecordsPut};
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};
use volee_proto::rpc::Notification;
use volee_proto::ui::{
    AgentPanes, Drone, DroneEnd, DroneSource, PaneParams, Place, Snapshot, UiSubscribe,
};
use volee_proto::weight::{CacheState, QuotaState, WindowKind, WindowSource};

const TOKEN: &str = "ui-test-token";

async fn post(addr: SocketAddr, event: &str, headers: &str, body: &Value) {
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

#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn an_interface_follows_the_agents_and_asks_where_one_is() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();

    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let encoded: String = work
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = root.join("projects").join(encoded);
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("s-worker.jsonl"),
        r#"{"type":"assistant","isSidechain":false,"timestamp":"2020-01-01T00:00:00Z","message":{"model":"claude-haiku-4-5","usage":{"input_tokens":20000,"cache_creation":{"ephemeral_1h_input_tokens":5}}}}
"#,
    )
    .unwrap();
    let registry = root.join("agents.json");
    std::fs::write(
        &registry,
        json!({
            "leads": {"block:L": {"claude_session": "s-lead"}},
            "workers": {"block:W": {"claude_session": "gone", "lead_block": "block:L"}},
        })
        .to_string(),
    )
    .unwrap();

    let listed = |id: &str, name: &str, state: AgentState| ListedSession {
        alive: true,
        pid: Some(4242),
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), &work, state)
    };
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![
        listed("s-lead", "lead", AgentState::Idle),
        listed("s-worker", "api", AgentState::Working),
    ]);

    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            ui: UiFiles {
                projects: Some(root.join("projects")),
                external_registry: Some(registry),
                hook_port: None,
                roles_file: None,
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
    let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    assert_eq!(first.error, None);
    let worker = first.agents.iter().find(|a| a.session_id == "s-worker");
    let worker = worker.expect("the listed session");
    assert_eq!(worker.name.as_deref(), Some("api"));
    assert_eq!(worker.model.as_deref(), Some("Haiku 4.5"));
    // Nothing stated its window yet: its tokens, and no share that would be a guess.
    assert_eq!(worker.context_percent, None);
    assert_eq!(worker.context_tokens, Some(20_000));
    assert_eq!(worker.context_window, None);
    // Its last answer is years old and its cache lives an hour.
    let cache = worker.cache.expect("a transcript with a cache write");
    assert_eq!(cache.state, CacheState::Cold);
    assert_eq!(cache.lifetime_secs, Some(3_600));
    assert_eq!(worker.since, None, "no hook said since when");
    let lead = first.agents.iter().find(|a| a.session_id == "s-lead");
    assert_eq!(lead.unwrap().place, Place::Lead);

    // A session start says where the terminal is; a subagent appears and ends.
    post(
        addr,
        "SessionStart",
        "x-volee-rex-block: block:W\r\nx-volee-ppid: 4000\r\nx-volee-tmux-pane: \r\n",
        &json!({"hook_event_name": "SessionStart", "session_id": "s-worker"}),
    )
    .await;
    let linked = until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-worker" && a.place == Place::Worker)
    })
    .await;
    assert!(
        linked
            .agents
            .iter()
            .any(|a| a.parent.as_deref() == Some("s-lead"))
    );

    // A hook states the context window of the model: the share is of the
    // auto-compact window, which no settings file names here.
    post(
        addr,
        "PreToolUse",
        "",
        &json!({"hook_event_name": "PreToolUse", "session_id": "s-worker",
                "tool_name": "Read", "tool_input": {"file_path": "/work/a"},
                "context_window": {"context_window_size": 1_000_000}}),
    )
    .await;
    let weighed = until(&mut updates, |s| {
        let worker = s.agents.iter().find(|a| a.session_id == "s-worker");
        worker.is_some_and(|a| a.context_percent == Some(5))
    })
    .await;
    let worker = weighed.agents.iter().find(|a| a.session_id == "s-worker");
    let window = worker.unwrap().context_window.unwrap();
    assert_eq!(
        (window.tokens, window.kind, window.source),
        (400_000, WindowKind::AutoCompact, WindowSource::Default)
    );

    // A usage limit stops the turn of the lead: it waits for the quota, it did
    // not fail.
    post(
        addr,
        "StopFailure",
        "",
        &json!({"hook_event_name": "StopFailure", "session_id": "s-lead",
                "error": "rate_limit"}),
    )
    .await;
    let limited = until(&mut updates, |s| {
        let lead = s.agents.iter().find(|a| a.session_id == "s-lead");
        lead.is_some_and(|a| a.quota.is_some())
    })
    .await;
    let lead = limited.agents.iter().find(|a| a.session_id == "s-lead");
    let lead = lead.unwrap();
    assert_eq!(lead.state, Some(AgentState::Idle));
    assert_eq!(lead.quota.unwrap().state, QuotaState::Waiting);
    post(
        addr,
        "Notification",
        "",
        &json!({"hook_event_name": "Notification", "session_id": "s-lead",
                "notification_type": "quota_auto_resume_fired"}),
    )
    .await;
    until(&mut updates, |s| {
        let lead = s.agents.iter().find(|a| a.session_id == "s-lead");
        lead.is_some_and(|a| a.quota.is_none())
    })
    .await;

    let subagent = |event: &str| {
        json!({"hook_event_name": event, "session_id": "s-worker",
               "agent_id": "sub1", "agent_type": "Explore"})
    };
    post(addr, "SubagentStart", "", &subagent("SubagentStart")).await;
    let started = |s: &Snapshot| s.agents.iter().flat_map(|a| &a.drones).count() == 1;
    until(&mut updates, started).await;
    post(addr, "SubagentStop", "", &subagent("SubagentStop")).await;
    until(&mut updates, |s| {
        s.agents
            .iter()
            .flat_map(|a| &a.drones)
            .any(|s| s.ended_at.is_some())
    })
    .await;

    // A command the agent runs in the background is a drone too, until the
    // notification Claude Code hands the session says it ended.
    post(
        addr,
        "PostToolUse",
        "",
        &json!({"hook_event_name": "PostToolUse", "session_id": "s-worker",
                "tool_name": "Bash",
                "tool_input": {"command": "sleep 45", "description": "Sleep a while",
                               "run_in_background": true},
                "tool_response": {"backgroundTaskId": "bg1"}}),
    )
    .await;
    let command = |s: &Snapshot| {
        s.agents
            .iter()
            .flat_map(|a| &a.drones)
            .find(|d| d.source == DroneSource::Command)
            .cloned()
    };
    let running = until(&mut updates, |s| {
        command(s).is_some_and(|d| d.ended_at.is_none())
    })
    .await;
    assert_eq!(
        command(&running).unwrap().task.as_deref(),
        Some("Sleep a while")
    );
    post(
        addr,
        "UserPromptSubmit",
        "",
        &json!({"hook_event_name": "UserPromptSubmit", "session_id": "s-worker",
                "prompt": "<task-notification>\n<task-id>bg1</task-id>\n<status>completed</status>\n<summary>Background command \"x\" completed (exit code 0)</summary>\n</task-notification>"}),
    )
    .await;
    until(&mut updates, |s| {
        command(s).is_some_and(|d| d.ended_at.is_some() && d.end == DroneEnd::Done)
            // The descriptions come on their own time: the last change.
            && s.agents.iter().all(|a| a.description.is_some())
    })
    .await;

    // Nothing is sent while nothing changes.
    while updates.try_recv().is_ok() {}
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(updates.try_recv().is_err(), "a snapshot without a change");

    let pane = client
        .call::<AgentPanes>(PaneParams {
            session_id: "s-worker".into(),
        })
        .await
        .unwrap();
    assert_eq!(pane.pid, Some(4242));
    assert_eq!(pane.parent_pid, Some(4000));
    assert_eq!(pane.cwd, work);
    assert_eq!(pane.env.len(), 1, "{:?}", pane.env);
    assert_eq!(pane.env["REX_BLOCK"], "block:W");
    assert!(
        client
            .call::<AgentPanes>(PaneParams {
                session_id: "nobody".into()
            })
            .await
            .is_err()
    );
}

/// git can take seconds over many sessions, and a daemon that just started
/// has read none of it yet: the interface gets the sessions first.
#[tokio::test]
async fn the_first_snapshot_does_not_wait_for_git() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let repo = root.join("alpha");
    common::repository(&repo);
    let slow_git = root.join("slow-git");
    std::fs::write(&slow_git, "#!/bin/sh\nsleep 0.1\nexec git \"$@\"\n").unwrap();
    std::fs::set_permissions(&slow_git, std::fs::Permissions::from_mode(0o755)).unwrap();

    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![ListedSession {
        alive: true,
        name: Some("api".to_owned()),
        ..ListedSession::new(SessionKey::claude("s-api"), &repo, AgentState::Idle)
    }]);
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let socket = paths.socket.clone();
    let git = volee_git::GitCli::with_program(&slow_git)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(git)),
            callers: common::typed,
            ..EvidenceSources::default()
        },
        hook_server: None,
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_secs(3_600),
            database,
        }),
    };
    tokio::spawn(Daemon::serve(listener, config));

    let mut client = Client::connect(&socket).await.unwrap();
    let mut updates = client.take_notifications().unwrap();
    let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    assert_eq!(first.agents.len(), 1, "{first:?}");
    assert_eq!(first.agents[0].name.as_deref(), Some("api"));
    assert_eq!(first.agents[0].repo, None, "git was not read yet");

    let read = until(&mut updates, |s| s.agents.iter().any(|a| a.repo.is_some())).await;
    assert_eq!(read.agents[0].repo.as_deref(), Some("alpha"));
    assert_eq!(read.agents[0].branch.as_deref(), Some("main"));
}

/// A mission keeps its agents after their sessions ended, until the person
/// closes it.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn a_mission_keeps_its_ended_agents_until_it_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let work = root.join("shop");
    common::repository(&work);

    let runs = common::a_process();
    let listed = |id: &str, name: &str| ListedSession {
        alive: true,
        pid: (id == "s-lead").then_some(runs),
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), &work, AgentState::Idle)
    };
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![
        listed("s-lead", "boss"),
        listed("s-mission", "refunds"),
        listed("s-worker", "cart"),
    ]);

    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(
                volee_git::GitCli::new()
                    .env("GIT_CONFIG_GLOBAL", "/dev/null")
                    .env("GIT_CONFIG_NOSYSTEM", "1"),
            )),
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
    client.call::<UiSubscribe>(Empty {}).await.unwrap();
    for (kind, id, name, mission, parent) in [
        (Place::Lead, "s-lead", "boss", None, None),
        (
            Place::Mission,
            "s-mission",
            "refunds",
            Some("refunds"),
            Some("s-lead"),
        ),
        (Place::Worker, "s-worker", "cart", Some("refunds"), None),
    ] {
        client
            .call::<RecordsPut>(LaunchRecord {
                id: id.to_owned(),
                kind,
                name: name.to_owned(),
                session_id: Some(id.to_owned()),
                mission: mission.map(str::to_owned),
                objective: (kind == Place::Mission).then(|| "Give money back\nsafely".to_owned()),
                parent: parent.map(str::to_owned),
                task: None,
                cwd: work.clone(),
                left_by: None,
                branch: None,
                ..LaunchRecord::default()
            })
            .await
            .unwrap();
    }
    let open = until(&mut updates, |s| {
        s.agents.len() == 3 && s.agents.iter().all(|a| a.kept && a.branch.is_some())
    })
    .await;
    assert_eq!(open.missions.len(), 1);
    assert_eq!(open.missions[0].closed_on, None);

    // A worker at work refuses the close, with the reason, and nothing changes.
    harness.set(vec![
        listed("s-lead", "boss"),
        listed("s-mission", "refunds"),
        ListedSession {
            state: AgentState::Working,
            ..listed("s-worker", "cart")
        },
    ]);
    until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-worker" && a.state == Some(AgentState::Working))
    })
    .await;
    // A coordinator never closes its own mission.
    let refused = client
        .call::<RecordsCloseMission>(CloseMissionParams {
            name: "refunds".into(),
            summary: String::new(),
            by: Some("s-mission".into()),
            keep: vec![],
            report: String::new(),
            frozen: true,
            undone: Vec::new(),
            leaves: None,
        })
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("refunds is a coordinator"), "{refused}");
    let boss = common::run_by(runs);
    let refused = client
        .call::<RecordsCloseMission>(CloseMissionParams {
            name: "refunds".into(),
            summary: String::new(),
            by: Some("s-lead".into()),
            keep: vec![],
            report: String::new(),
            frozen: false,
            undone: Vec::new(),
            leaves: None,
        })
        .await
        .unwrap_err()
        .to_string();
    drop(boss);
    assert!(
        refused.contains("Not closed, nothing changed:") && refused.contains("cart is working."),
        "{refused}"
    );

    // The coordinator is listed as working, but its last hook is a stop and
    // the worker rests: it seems frozen. The daemon refuses without the
    // person's confirmation, and names the option.
    harness.set(vec![
        listed("s-lead", "boss"),
        ListedSession {
            state: AgentState::Working,
            ..listed("s-mission", "refunds")
        },
        listed("s-worker", "cart"),
    ]);
    post(
        addr,
        "Stop",
        "",
        &json!({"hook_event_name": "Stop", "session_id": "s-mission"}),
    )
    .await;
    until(&mut updates, |s| {
        s.agents.iter().any(|a| {
            a.session_id == "s-mission" && a.state == Some(AgentState::Working) && a.stopped_last
        })
    })
    .await;
    let params = |frozen| CloseMissionParams {
        name: "refunds".into(),
        summary: String::new(),
        by: None,
        keep: vec![],
        report: String::new(),
        frozen,
        undone: Vec::new(),
        leaves: None,
    };
    let refused = client
        .call::<RecordsCloseMission>(params(false))
        .await
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("refunds is listed as working") && refused.contains("--frozen"),
        "{refused}"
    );
    // Work a hook proves is never closed past: a prompt after the stop.
    post(
        addr,
        "UserPromptSubmit",
        "",
        &json!({"hook_event_name": "UserPromptSubmit", "session_id": "s-mission"}),
    )
    .await;
    until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-mission" && !a.stopped_last)
    })
    .await;
    let refused = client
        .call::<RecordsCloseMission>(params(true))
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("refunds is working."), "{refused}");
    harness.set(vec![
        listed("s-lead", "boss"),
        listed("s-mission", "refunds"),
        listed("s-worker", "cart"),
    ]);

    // Every session ends and leaves the listing.
    harness.set(vec![]);
    let ended = until(&mut updates, |s| {
        s.agents.len() == 3 && s.agents.iter().all(|a| !a.alive)
    })
    .await;
    let worker = ended.agents.iter().find(|a| a.session_id == "s-worker");
    let worker = worker.unwrap();
    assert_eq!(worker.state, Some(AgentState::Stopped));
    assert_eq!(worker.place, Place::Worker);
    assert_eq!(worker.parent.as_deref(), Some("s-mission"));
    assert_eq!(worker.repo.as_deref(), Some("shop"));
    assert_eq!(worker.branch.as_deref(), Some("main"));
    assert!(worker.kept);

    let close = CloseMissionParams {
        name: "refunds".into(),
        summary: "  ".into(),
        by: None,
        // The first close could not tidy the worker: it stays.
        keep: vec!["s-worker".into()],
        report: "kept cart".into(),
        frozen: false,
        undone: Vec::new(),
        leaves: None,
    };
    client
        .call::<RecordsCloseMission>(close.clone())
        .await
        .unwrap();
    let left = until(&mut updates, |s| {
        s.missions.iter().any(|m| m.closed_on.is_some())
            && s.agents.iter().any(|a| a.left_by.is_some())
    })
    .await;
    let worker = left.agents.iter().find(|a| a.session_id == "s-worker");
    let worker = worker.unwrap();
    assert_eq!(worker.left_by.as_deref(), Some("refunds"));
    assert_eq!(worker.mission, None);
    assert_eq!(worker.parent.as_deref(), Some("s-lead"));
    assert!(volee_proto::mission::resumed(&left, "refunds"));

    // Closing it again takes the worker up, and closes no second mission.
    let close = CloseMissionParams {
        keep: vec![],
        ..close
    };
    client
        .call::<RecordsCloseMission>(close.clone())
        .await
        .unwrap();
    // Nothing is kept for the mission any more. The lead, which volee also
    // launched, stays listed as ended, for what it may have left.
    let closed = until(&mut updates, |s| {
        s.agents.iter().all(|a| !a.kept) && s.missions.iter().any(|m| m.closed_on.is_some())
    })
    .await;
    assert!(closed.agents.iter().all(|a| !a.alive));
    assert_eq!(closed.missions.len(), 1);
    assert_eq!(
        closed.missions[0].summary.as_deref(),
        Some("Give money back")
    );
    assert!(closed.missions[0].closed_on.is_some());
    assert!(client.call::<RecordsCloseMission>(close).await.is_err());
}

/// A worker nobody put in a mission, whose session ended with commits nothing
/// merged, stays listed, as ended, with its finished work to read.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn finished_work_stays_listed_after_its_agent_ended() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let work = root.join("shop");
    common::repository(&work);
    common::git(&work, &["checkout", "--quiet", "-b", "feat/pay"]);
    std::fs::write(work.join("pay.txt"), "pay\n").unwrap();
    common::git(&work, &["add", "pay.txt"]);
    common::git(&work, &["commit", "--quiet", "-m", "Add pay"]);

    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![ListedSession {
        alive: true,
        name: Some("pay".to_owned()),
        ..ListedSession::new(SessionKey::claude("s-pay"), &work, AgentState::Idle)
    }]);
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(
                volee_git::GitCli::new()
                    .env("GIT_CONFIG_GLOBAL", "/dev/null")
                    .env("GIT_CONFIG_NOSYSTEM", "1"),
            )),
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
    client.call::<UiSubscribe>(Empty {}).await.unwrap();
    client
        .call::<RecordsPut>(LaunchRecord {
            id: "r-pay".to_owned(),
            kind: Place::Worker,
            name: "pay".to_owned(),
            session_id: Some("s-pay".to_owned()),
            mission: None,
            objective: None,
            parent: None,
            task: None,
            cwd: work.clone(),
            left_by: None,
            branch: None,
            ..LaunchRecord::default()
        })
        .await
        .unwrap();
    let cwd = work.to_string_lossy();
    post(
        addr,
        "Stop",
        "",
        &json!({"hook_event_name": "Stop", "session_id": "s-pay", "cwd": cwd}),
    )
    .await;
    let finished = until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-pay" && a.finished)
    })
    .await;
    assert!(finished.agents[0].alive);

    // Its session ends: the listing no longer has it.
    harness.set(vec![]);
    // Over at once, and its work is said finished once git was read again.
    let ended = until(&mut updates, |s| {
        let mut agents = s.agents.iter();
        agents.any(|a| a.session_id == "s-pay" && !a.alive && a.finished)
    })
    .await;
    let pay = ended
        .agents
        .iter()
        .find(|a| a.session_id == "s-pay")
        .unwrap();
    assert!(pay.finished, "its unmerged work is still to read");
    assert_eq!(pay.place, Place::Worker);
    assert_eq!(pay.name.as_deref(), Some("pay"));
    assert_eq!(pay.branch.as_deref(), Some("feat/pay"));
    assert_eq!(pay.changes.map(|c| c.ahead), Some(1));
}

/// The person links sessions: the roles go to `roles.json`, win over the
/// rest, and come back in the snapshot with where they come from.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn linking_a_session_records_its_role_and_unlinking_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let roles_file = paths.state_dir.join("roles.json");
    let work = root.join("shop");
    common::repository(&work);
    let listed = |id: &str, name: &str| ListedSession {
        alive: true,
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), &work, AgentState::Idle)
    };
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![
        listed("s-alpha", "alpha"),
        listed("s-beta", "beta"),
        listed("s-gamma", "gamma"),
    ]);
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        paths,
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
                roles_file: Some(roles_file.clone()),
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

    let link = |session: &str, role: Role| LinkParams {
        session: session.to_owned(),
        role,
        source: RoleSource::Linked,
        by: None,
    };
    let said = client
        .call::<RolesLink>(link("alpha", Role::Lead))
        .await
        .unwrap();
    assert_eq!(said.said, "lead");
    client
        .call::<RolesLink>(link(
            "s-beta",
            Role::Worker {
                mission: None,
                lead: Some("alpha".to_owned()),
            },
        ))
        .await
        .unwrap();
    let linked = until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-beta" && a.parent.as_deref() == Some("s-alpha"))
    })
    .await;
    let alpha = linked.agents.iter().find(|a| a.session_id == "s-alpha");
    assert_eq!(alpha.unwrap().place, Place::Lead);
    assert_eq!(alpha.unwrap().role_source, Some(RoleSource::Linked));
    let gamma = linked.agents.iter().find(|a| a.session_id == "s-gamma");
    assert_eq!(gamma.unwrap().place, Place::Own);
    assert!(
        std::fs::read_to_string(&roles_file)
            .unwrap()
            .contains("s-beta")
    );

    // A session becomes the coordinator of a mission that does not exist yet: the
    // mission comes with it, under the lead.
    client
        .call::<RolesLink>(link(
            "s-gamma",
            Role::Coordinator {
                mission: "refunds".to_owned(),
                objective: None,
                lead: Some("alpha".to_owned()),
            },
        ))
        .await
        .unwrap();
    let mission = until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-gamma" && a.place == Place::Mission)
    })
    .await;
    assert!(mission.missions.iter().any(|m| m.name == "refunds"));

    // Nobody is put under what it leads: neither would be on top.
    let worker = |mission: Option<&str>, lead: Option<&str>| Role::Worker {
        mission: mission.map(ToOwned::to_owned),
        lead: lead.map(ToOwned::to_owned),
    };
    for role in [worker(Some("refunds"), None), worker(None, Some("alpha"))] {
        let refused = client.call::<RolesLink>(link("alpha", role)).await;
        let why = refused.unwrap_err().to_string();
        assert!(why.contains("this session"), "{why}");
        assert!(!why.contains('\n'), "{why}");
    }
    client
        .call::<RolesLink>(link("s-gamma", Role::Alone))
        .await
        .unwrap();
    until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-gamma" && a.place == Place::Own)
    })
    .await;

    // What cannot be linked is refused, and says why.
    let refused = client
        .call::<RolesLink>(link("nobody", Role::Lead))
        .await
        .unwrap_err();
    assert!(refused.to_string().contains("nobody"), "{refused}");
    let no_lead = client
        .call::<RolesLink>(link(
            "gamma",
            Role::Worker {
                mission: None,
                lead: Some("beta".to_owned()),
            },
        ))
        .await
        .unwrap_err();
    assert!(no_lead.to_string().contains("not a lead"), "{no_lead}");

    client
        .call::<RolesLink>(link("beta", Role::Alone))
        .await
        .unwrap();
    let unlinked = until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-beta" && a.place == Place::Own)
    })
    .await;
    let beta = unlinked.agents.iter().find(|a| a.session_id == "s-beta");
    assert_eq!(
        (beta.unwrap().parent.clone(), beta.unwrap().role_source),
        (None, Some(RoleSource::Linked))
    );

    // A linked mission outlives the session of its coordinator: only closing
    // it takes it away.
    client
        .call::<RolesLink>(link(
            "s-gamma",
            Role::Coordinator {
                mission: "payouts".to_owned(),
                objective: Some("Pay people".to_owned()),
                lead: Some("alpha".to_owned()),
            },
        ))
        .await
        .unwrap();
    until(&mut updates, |s| {
        s.missions.iter().any(|m| m.name == "payouts")
    })
    .await;
    client
        .call::<RolesLink>(link(
            "s-beta",
            Role::Worker {
                mission: Some("payouts".to_owned()),
                lead: None,
            },
        ))
        .await
        .unwrap();
    // Their sessions end, the lead's too: all three keep their place.
    harness.set(vec![listed("s-beta", "beta")]);
    let gone = until(&mut updates, |s| {
        let stays = |id: &str| {
            let agent = s.agents.iter().find(|a| a.session_id == id);
            agent.is_some_and(|a| a.kept && !a.alive)
        };
        stays("s-gamma")
            && stays("s-alpha")
            && s.agents
                .iter()
                .any(|a| a.mission.as_deref() == Some("payouts"))
    })
    .await;
    let open = gone.missions.iter().find(|m| m.name == "payouts");
    assert_eq!(open.unwrap().closed_on, None);
    // The lead is back: what a closed mission left would not keep it.
    harness.set(vec![listed("s-alpha", "alpha"), listed("s-beta", "beta")]);
    until(&mut updates, |s| {
        s.agents
            .iter()
            .any(|a| a.session_id == "s-alpha" && a.alive)
    })
    .await;
    client
        .call::<RecordsCloseMission>(CloseMissionParams {
            name: "payouts".into(),
            summary: String::new(),
            by: None,
            keep: vec!["s-beta".into()],
            report: String::new(),
            frozen: false,
            undone: Vec::new(),
            leaves: None,
        })
        .await
        .unwrap();
    // Read right after the answer: it is closed, and says what it left.
    let now = Client::connect(&socket)
        .await
        .unwrap()
        .call::<UiSubscribe>(Empty {})
        .await
        .unwrap();
    let payouts: Vec<_> = now
        .missions
        .iter()
        .filter(|m| m.name == "payouts")
        .collect();
    assert_eq!(payouts.len(), 1);
    assert!(payouts[0].closed_on.is_some());
    assert_eq!(payouts[0].summary.as_deref(), Some("Pay people"));
    let beta = now
        .agents
        .iter()
        .find(|a| a.session_id == "s-beta")
        .unwrap();
    assert_eq!(beta.left_by.as_deref(), Some("payouts"));
    assert_eq!(beta.mission, None);
    assert_eq!(beta.parent.as_deref(), Some("s-alpha"));
    let kept = std::fs::read_to_string(&roles_file).unwrap();
    assert!(!kept.contains("payouts"), "{kept}");
}

/// An agent is told what it is for: the task of its launch goes to a model
/// (a fake `claude` here), and the line comes back in the snapshot, in the
/// language asked for. Without a model it is the first sentence.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn an_agent_is_described_from_its_launch_task() {
    use std::os::unix::fs::PermissionsExt;
    use volee_proto::ui::DescribedBy;

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let work = root.join("work");
    std::fs::create_dir_all(&work).unwrap();
    // A model that writes down what it was asked, and answers.
    let asked = root.join("asked.txt");
    let claude = root.join("claude");
    std::fs::write(
        &claude,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$2\" >> '{}'\nprintf '%s\\n' '{{\"result\":\"Fix the payment bug\\n\\\"Corrige le bug du paiement.\\\"\",\"is_error\":false}}'\n",
            asked.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut evidence = EvidenceSources {
        callers: common::typed,
        ..EvidenceSources::default()
    };
    evidence.settings.claude.command = claude.to_string_lossy().into_owned();
    evidence.settings.descriptions.language = Some("french".to_owned());

    let listed = |id: &str, name: &str| ListedSession {
        alive: true,
        name: Some(name.to_owned()),
        ..ListedSession::new(SessionKey::claude(id), &work, AgentState::Working)
    };
    let harness = Arc::new(FakeHarness::default());
    harness.set(vec![listed("s-pay", "pay"), listed("s-other", "scratch")]);
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence,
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
    client.call::<UiSubscribe>(Empty {}).await.unwrap();
    client
        .call::<RecordsPut>(LaunchRecord {
            id: "s-pay".to_owned(),
            kind: Place::Worker,
            name: "pay".to_owned(),
            session_id: Some("s-pay".to_owned()),
            task: Some("Fix the payment bug that charges a cart twice".to_owned()),
            cwd: work.clone(),
            ..LaunchRecord::default()
        })
        .await
        .unwrap();
    let described = until(&mut updates, |s| {
        let has = |id: &str| {
            s.agents
                .iter()
                .any(|a| a.session_id == id && a.description.is_some())
        };
        has("s-pay") && has("s-other")
    })
    .await;
    let line = described
        .agents
        .iter()
        .find(|a| a.session_id == "s-pay")
        .and_then(|a| a.description.clone())
        .unwrap();
    assert_eq!(line.text, "Corrige le bug du paiement");
    assert_eq!(line.by, DescribedBy::Model);
    // The model read the task and was told the language.
    let prompt = std::fs::read_to_string(&asked).unwrap();
    assert!(prompt.contains("Fix the payment bug"), "{prompt}");
    assert!(
        prompt.contains("Write it in the language named \"french\""),
        "{prompt}"
    );

    // An agent with only a name is not worth a call: its name is the line.
    let other = described.agents.iter().find(|a| a.session_id == "s-other");
    assert_eq!(other.unwrap().description.as_ref().unwrap().text, "scratch");
    assert_eq!(
        prompt.matches("<task>").count(),
        1,
        "one call, for the one agent with a task"
    );
}

/// What a fake agent started, stopped with the test whatever its end: on
/// success and on a panic by `drop`. A test that is killed drops nothing, so
/// the script also ends alone, once the test's process is gone or its own
/// deadline has passed.
struct Launched {
    agent: std::process::Child,
    stop: std::path::PathBuf,
    script: Option<String>,
}

fn runs(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

impl Drop for Launched {
    fn drop(&mut self) {
        // The script stops what it runs, then ends.
        std::fs::write(&self.stop, "").ok();
        if let Some(script) = &self.script {
            for _ in 0..50 {
                if !runs(script) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        self.agent.kill().ok();
        self.agent.wait().ok();
    }
}

/// What the journey does, without Claude: a fake agent (a process with the
/// launch record of its session) detaches a real `/bin/bash` script that runs
/// a copy of `sleep`, the only one to show the session. The daemon lists it under
/// the agent while it runs, also once the agent is gone, then says it ended.
#[tokio::test]
#[allow(clippy::too_many_lines)] // One story, told in order.
async fn a_detached_script_is_listed_under_its_agent_until_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let work = root.join("shop");
    common::repository(&work);
    let tag = format!("test-{}", std::process::id());
    // The script carries it: the same test, run elsewhere on this machine at
    // the same time, must not have the same.
    let pay = format!("s-pay-{}", std::process::id());
    // Under its own name: on some Linux systems one program is all of the
    // system's, and its name says which.
    let copy = root.join("sleep");
    std::fs::copy("/bin/sleep", &copy).unwrap();
    let mut launched = Launched {
        agent: std::process::Command::new(&copy)
            .arg("60")
            .env("VOLEE_LAUNCH", &tag)
            .spawn()
            .unwrap(),
        stop: root.join("stop"),
        script: None,
    };

    let harness = Arc::new(FakeHarness::default());
    let session = |alive: bool| ListedSession {
        alive,
        pid: alive.then_some(launched.agent.id()),
        name: Some("pay".to_owned()),
        ..ListedSession::new(SessionKey::claude(pay.as_str()), &work, AgentState::Working)
    };
    let (running, gone) = (session(true), session(false));
    harness.set(vec![running]);
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let socket = paths.socket.clone();
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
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
    };
    tokio::spawn(Daemon::serve(listener, config));
    let mut client = Client::connect(&socket).await.unwrap();
    let mut updates = client.take_notifications().unwrap();
    client
        .call::<RecordsPut>(LaunchRecord {
            id: tag.clone(),
            kind: Place::Worker,
            name: "pay".to_owned(),
            session_id: Some(pay.clone()),
            cwd: work.clone(),
            ..LaunchRecord::default()
        })
        .await
        .unwrap();
    let script = root.join("gate.sh");
    std::fs::write(
        &script,
        format!(
            "'{2}' 60 &\nwhile [ ! -f '{0}/stop' ] && kill -0 {1} 2>/dev/null \
             && [ $SECONDS -lt 60 ]; do\n  sleep 0.2\ndone\nkill $!\n",
            root.display(),
            std::process::id(),
            copy.display()
        ),
    )
    .unwrap();
    let started = std::process::Command::new("sh")
        .args(["-c", "nohup /bin/bash \"$0\" >/dev/null 2>&1 & echo $!"])
        .arg(&script)
        // The background service gave its session the record of another agent.
        .env("VOLEE_LAUNCH", "another-launch")
        .env("CLAUDE_CODE_SESSION_ID", &pay)
        .output()
        .unwrap();
    let id = String::from_utf8(started.stdout).unwrap().trim().to_owned();
    launched.script = Some(id.clone());
    // An interface that opens while everything rests: nothing but its opening
    // makes the daemon look at the programs. (The description of the agent is
    // written by then.)
    tokio::time::sleep(Duration::from_secs(4)).await;
    client.call::<UiSubscribe>(Empty {}).await.unwrap();

    let drones = |s: &Snapshot| -> Vec<Drone> {
        let agent = s.agents.iter().find(|a| a.session_id == pay);
        agent.map(|a| a.drones.clone()).unwrap_or_default()
    };
    let shown = tokio::time::timeout(
        Duration::from_secs(15),
        until(&mut updates, |s| !drones(s).is_empty()),
    )
    .await
    .expect("the script is listed soon after the interface opened");
    let only = &drones(&shown)[0];
    assert_eq!((&only.id, only.kind.as_str()), (&id, "gate.sh"));
    assert_eq!(only.source, DroneSource::Program);
    assert_eq!(only.ended_at, None);
    // It stays the only one, running, over two more readings of the table, the
    // agent's end included.
    let end = tokio::time::Instant::now() + Duration::from_secs(11);
    launched.agent.kill().unwrap();
    launched.agent.wait().unwrap();
    harness.set(vec![gone]);
    while tokio::time::Instant::now() < end {
        if let Ok(Some(n)) = tokio::time::timeout(Duration::from_secs(1), updates.recv()).await {
            let now = drones(&serde_json::from_value(n.params).unwrap());
            assert_eq!(now.len(), 1, "{now:?}");
            assert_eq!(now[0].ended_at, None, "{now:?}");
        }
    }
    std::fs::write(root.join("stop"), "").unwrap();
    until(&mut updates, |s| {
        drones(s).iter().all(|d| d.ended_at.is_some())
    })
    .await;
    assert!(!runs(&id), "the daemon says it ended while it runs");
}
