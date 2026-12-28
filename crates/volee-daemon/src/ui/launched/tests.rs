use serde_json::{Value, json};
use volee_proto::ui::Earlier;
use volee_store::HookEvent;

use super::*;

fn event(seq: i64, name: &str, payload: &Value) -> HookEvent {
    HookEvent {
        seq,
        received_at: seq * 1000,
        event: name.to_owned(),
        session_id: Some("s".to_owned()),
        cwd: None,
        payload: payload.to_string(),
    }
}

fn of(events: &[HookEvent]) -> Arc<Digest> {
    let mut digest = Digest::default();
    for event in events {
        digest.take(event);
    }
    Arc::new(digest)
}

fn serve(seq: i64, id: &str) -> HookEvent {
    event(
        seq,
        "PostToolUse",
        &json!({"tool_name": "Bash", "tool_input": {"command": "npm run dev"},
            "tool_response": {"backgroundTaskId": id}}),
    )
}

fn told(seq: i64, id: &str, status: &str, code: i32) -> HookEvent {
    let prompt = format!(
        "<task-notification><task-id>{id}</task-id><status>{status}</status>\
         <summary>x (exit code {code})</summary></task-notification>"
    );
    event(seq, "UserPromptSubmit", &json!({"prompt": prompt}))
}

/// The agent of session `now`, which had the session `before` in the program `pid`.
fn after(pid: Option<u32>, before: &Arc<Digest>, now: &Arc<Digest>) -> Vec<Drone> {
    let earlier = Earlier {
        session: "before".to_owned(),
        pid,
    };
    let mut agents = [UiAgent {
        session_id: "now".to_owned(),
        alive: true,
        drones: now.drones(),
        earlier: vec![earlier],
        ..UiAgent::default()
    }];
    follow(&mut agents, &|session| {
        Arc::clone(if session == "now" { now } else { before })
    });
    std::mem::take(&mut agents[0].drones)
}

#[test]
fn after_a_clear_or_the_left_arrow_what_runs_is_still_its_own() {
    let before = of(&[
        serve(1, "over"),
        serve(2, "web"),
        event(3, "SubagentStart", &json!({"agent_id": "sub"})),
        told(4, "over", "completed", 0),
        event(5, "SessionEnd", &json!({"reason": "clear"})),
    ]);
    let started = event(6, "SessionStart", &json!({"source": "clear"}));
    let now = of(std::slice::from_ref(&started));
    let drones = after(Some(7), &before, &now);
    let ids: Vec<&str> = drones.iter().map(|d| d.id.as_str()).collect();
    assert_eq!(ids, ["web"], "what had ended does not follow");
    assert_eq!(drones[0].name.as_deref(), Some("npm run dev"));
    assert_eq!((drones[0].started_at, drones[0].ended_at), (2000, None));
    // How it ends is told to the session the agent has now.
    let now = of(&[started.clone(), told(9, "web", "failed", 3)]);
    let drones = after(Some(7), &before, &now);
    assert_eq!(drones[0].ended_at, Some(9000));
    assert_eq!(
        (drones[0].how, drones[0].code),
        (Some(How::Failed), Some(3))
    );
    assert!(drones[0].stays);
    // The new session does not speak of it: it still runs.
    let stop = event(9, "Stop", &json!({"background_tasks": []}));
    let drones = after(Some(7), &before, &of(&[started, stop]));
    assert_eq!((drones[0].ended_at, drones[0].how), (None, None));
}

#[test]
fn what_a_terminal_that_is_gone_ran_does_not_follow() {
    let before = of(&[serve(1, "web")]);
    assert_eq!(after(None, &before, &of(&[])), []);
    // Told of by both, it is listed once.
    assert_eq!(after(Some(7), &before, &of(&[serve(1, "web")])).len(), 1);
}

#[test]
fn what_ends_with_its_agent_is_not_said_to_have_ended_well() {
    let mut drones = of(&[
        serve(1, "web"),
        serve(2, "bad"),
        told(3, "bad", "failed", 1),
    ])
    .drones();
    assert!(drones[1].stays);
    cut(&mut drones);
    assert_eq!(
        (drones[0].ended_at, drones[0].how),
        (Some(1000), Some(How::Unknown))
    );
    assert_eq!(
        (drones[1].ended_at, drones[1].how),
        (Some(3000), Some(How::Failed))
    );
    assert!(!drones[1].stays, "nobody is there to go on from it");
}

fn drone(n: i64, ended_at: Option<i64>, stays: bool) -> Drone {
    Drone {
        id: n.to_string(),
        started_at: n,
        ended_at,
        stays,
        ..Drone::default()
    }
}

#[test]
fn what_runs_what_failed_and_the_last_five_ends_are_sent_and_the_others_counted() {
    let kept = |drones: Vec<Drone>| {
        let mut agents = [UiAgent {
            drones,
            ..UiAgent::default()
        }];
        bound(&mut agents);
        let ids: Vec<String> = agents[0].drones.iter().map(|d| d.id.clone()).collect();
        (ids.join(" "), agents[0].more_ended)
    };
    let mut drones: Vec<Drone> = (1..=9).map(|n| drone(n, Some(100 - n), false)).collect();
    drones.push(drone(10, None, false));
    drones.push(drone(11, Some(1), true));
    // The first started ended last here.
    assert_eq!(kept(drones), ("1 2 3 4 5 10 11".to_owned(), 4));
    let together = (1..=8).map(|n| drone(n, Some(50), false)).collect();
    assert_eq!(kept(together), ("1 2 3 4 5".to_owned(), 3));
    let few = (1..=5).map(|n| drone(n, Some(n), false)).collect();
    assert_eq!(kept(few), ("1 2 3 4 5".to_owned(), 0));
    assert_eq!(kept(Vec::new()), (String::new(), 0));
}

/// The bytes thirty agents are sent in, before 0.31.0 and since: each made `calls` calls,
/// started `ended` background commands that ended and `running` that run.
fn weights(calls: i64, running: i64, ended: i64) -> (usize, usize) {
    let mut events: Vec<HookEvent> = Vec::new();
    for n in 0..running + ended {
        let id = format!("b{n:08x}");
        let input = json!({"command": "cargo nextest run --workspace --all-features --locked",
            "description": "Run the tests of the workspace"});
        events.push(event(
            n,
            "PostToolUse",
            &json!({"tool_name": "Bash", "tool_input": input,
                "tool_response": {"backgroundTaskId": id}}),
        ));
        if n >= running {
            events.push(told(n + 1, &id, "completed", 0));
        }
    }
    for n in 0..calls {
        events.push(event(
            1000 + n,
            "PreToolUse",
            &json!({"tool_name": "Edit", "tool_use_id": format!("toolu_{n:024}"),
                "tool_input": {"file_path": format!("/work/shop/src/orders/query_{n}.rs")}}),
        ));
    }
    let digest = of(&events);
    let agent = UiAgent {
        session_id: "0b6a3f0e-7a51-4a52-9a43-5f2f8f6f8a11".to_owned(),
        name: Some("orders".to_owned()),
        cwd: "/work/shop/.claude/worktrees/orders".into(),
        doing: digest.doing.clone(),
        drones: digest.drones(),
        did: digest.lately.did(),
        ..UiAgent::default()
    };
    let mut before = serde_json::to_value(&agent).unwrap();
    before.as_object_mut().unwrap().remove("did");
    // The socket keeps the old name.
    for drone in before["subagents"].as_array_mut().unwrap() {
        for new in ["name", "how", "code", "stays", "front"] {
            drone.as_object_mut().unwrap().remove(new);
        }
    }
    let mut after = vec![agent; 30];
    bound(&mut after);
    let bytes = |agents: Value| agents.to_string().len();
    (
        bytes(json!(vec![before; 30])),
        bytes(serde_json::to_value(&after).unwrap()),
    )
}

#[test]
fn thirty_agents_never_weigh_more_after_a_long_day() {
    let (_, quiet) = weights(5, 0, 0);
    let (_, day) = weights(5, 2, 60);
    let (before, long) = weights(40, 2, 180);
    assert!(long < before / 3, "{before} then {long}");
    // Only the count of what is left out grows.
    assert!(long < day + 30 * 20, "{day} then {long}");
    assert!(long < quiet + 30 * 7 * 400, "{quiet} then {long}");
}
