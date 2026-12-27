//! The summary equals a full reading of the events, and keeps what it says
//! when they are gone.

use serde_json::json;
use volee_store::NewHookEvent;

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

fn of(events: &[HookEvent]) -> Digest {
    let mut digest = Digest::default();
    for event in events {
        digest.take(event);
    }
    digest
}

/// Numbers that look random and are the same at each run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn pick<'a>(&mut self, among: &[&'a str]) -> &'a str {
        among[usize::try_from(self.roll(among.len() as u64)).unwrap()]
    }
}

/// An event of any kind, about one of a few subagents and tasks, in an order
/// no session would have: a stop before its start, a clock that goes back.
fn any(dice: &mut Dice, seq: i64) -> HookEvent {
    let id = dice.pick(&["a", "b", "c", "d"]);
    let name = dice.pick(&[
        "SessionStart",
        "SessionEnd",
        "UserPromptSubmit",
        "UserPromptSubmit",
        "PreToolUse",
        "PreToolUse",
        "PreToolUse",
        "PostToolUse",
        "PostToolUse",
        "SubagentStart",
        "SubagentStop",
        "Stop",
        "StopFailure",
        "Notification",
        "PermissionRequest",
    ]);
    let mut payload = match name {
        "SessionStart" => match dice.roll(3) {
            0 => json!({"model": "claude-haiku-4-5", "source": "startup"}),
            1 => json!({"volee_pane": {"TMUX_PANE": format!("%{seq}")}}),
            _ => json!({"source": "compact"}),
        },
        "UserPromptSubmit" => match dice.roll(5) {
            0 => json!({"prompt": "go on"}),
            1 => {
                json!({"prompt": format!("Write the guide of part {seq}, {}", "in detail ".repeat(25))})
            }
            2 => json!({"prompt": format!("<task-notification><task-id>{id}</task-id>\
                <event>line {seq}</event></task-notification>")}),
            3 => json!({"prompt": format!("<task-notification><task-id>{id}</task-id>\
                <status>completed</status><summary>x (exit code {})</summary>\
                </task-notification>", dice.roll(2))}),
            _ => json!({"prompt": format!("<task-notification><task-id>{id}</task-id>\
                <status>killed</status></task-notification>")}),
        },
        "PreToolUse" => match dice.roll(5) {
            0 => {
                json!({"tool_name": "Agent", "tool_input": {"description": format!("task {seq}")}})
            }
            1 => json!({"tool_name": "Task", "tool_input":
                {"description": format!("task {seq}"), "subagent_type": "Explore"}}),
            2 => json!({"tool_name": "SendMessage", "tool_input":
                {"to": id, "message": format!("words {seq}")}}),
            3 => json!({"tool_name": "SendMessage", "tool_input": {"to": id}}),
            _ => json!({"tool_name": "Bash", "tool_input": {"command": format!("make {seq}")}}),
        },
        "PostToolUse" => match dice.roll(3) {
            0 => json!({"tool_name": "Bash", "tool_input": {"command": format!("run {seq}")},
                "tool_response": {"backgroundTaskId": id}}),
            1 => json!({"tool_name": "Monitor", "tool_input": {"description": "watch"},
                "tool_response": {"taskId": id}}),
            _ => json!({"tool_name": "Read", "tool_response": {"file": "words"}}),
        },
        "SubagentStart" => {
            json!({"agent_id": id, "agent_type": dice.pick(&["Explore", "general-purpose"])})
        }
        "SubagentStop" => json!({"agent_id": id}),
        "Stop" => match dice.roll(3) {
            0 => json!({"last_assistant_message": format!("said {seq}")}),
            1 => json!({"background_tasks": []}),
            _ => json!({"background_tasks": [{"id": id}], "last_assistant_message": "done"}),
        },
        "StopFailure" => json!({"error": "overloaded"}),
        "Notification" => {
            json!({"notification_type": dice.pick(&["idle_prompt", "permission_prompt", "other"])})
        }
        _ => json!({}),
    };
    if !name.starts_with("Subagent") && dice.roll(6) == 0 {
        payload["agent_id"] = json!(id);
    }
    HookEvent {
        received_at: 1_000_000 + seq * 1000 - i64::try_from(dice.roll(4000)).unwrap(),
        cwd: (dice.roll(3) > 0).then(|| format!("/work/{id}")),
        ..event(seq, name, &payload)
    }
}

fn assert_equals_a_reading(digest: &Digest, events: &[HookEvent], what: &str) {
    let mut read = reread::read(events);
    // It sorted them only when there was a background task among them.
    read.drones.sort_by_key(|drone| drone.started_at);
    let seen = reread::Seen {
        drones: digest.drones(),
        doing: digest.doing.clone(),
        model: digest.model.clone(),
        prompted_at: digest.prompted_at,
        sent: digest.sent.clone(),
        failed: digest.failed.clone(),
    };
    assert_eq!(seen, read, "{what}");
    assert_eq!(digest.facts(), reread::facts(events), "{what}");
    let turns = (
        digest.ended.clone(),
        digest.active,
        digest.prompted,
        digest.wrote.clone(),
    );
    assert_eq!(turns, reread::turns(events), "{what}");
    assert_eq!(
        digest.first_at,
        events.iter().map(|e| e.received_at).min(),
        "{what}"
    );
    let worked = events.iter().rfind(|e| e.event != "SessionStart");
    assert_eq!(
        digest.worked_in,
        worked.and_then(|e| e.cwd.clone()),
        "{what}"
    );
}

#[test]
fn a_summary_made_event_by_event_equals_a_full_reading_in_any_order() {
    for seed in 1..=300 {
        let mut dice = Dice(seed * 7919);
        let events: Vec<HookEvent> = (1..=90).map(|seq| any(&mut dice, seq)).collect();
        let mut digest = Digest::default();
        for (index, event) in events.iter().enumerate() {
            digest.take(event);
            // Stored and read back at any moment, as when old events go and
            // the daemon starts again.
            if dice.roll(10) == 0 {
                let body = serde_json::to_string(&digest).unwrap();
                digest = serde_json::from_str(&body).unwrap();
            }
            if index % 9 == 0 || index + 1 == events.len() {
                let what = format!("seed {seed}, {} events", index + 1);
                assert_equals_a_reading(&digest, &events[..=index], &what);
            }
        }
    }
}

fn stored(store: &Store, event: &HookEvent) {
    store
        .append_hook_event(&NewHookEvent {
            received_at: event.received_at,
            event: event.event.clone(),
            session_id: event.session_id.clone(),
            cwd: event.cwd.clone(),
            payload: event.payload.clone(),
        })
        .unwrap();
}

#[test]
fn a_daemon_that_starts_again_says_the_same_and_takes_each_event_once() {
    let store = Store::open_in_memory().unwrap();
    let mut dice = Dice(4242);
    let running = Digests::default();
    for seq in 1..=200 {
        stored(&store, &any(&mut dice, seq));
        if dice.roll(3) == 0 {
            let restarted = Digests::default();
            assert_eq!(running.of(&store, "s"), restarted.of(&store, "s"), "{seq}");
        }
    }
    assert_eq!(running.of(&store, "s").events, 200);
    assert_eq!(running.of(&store, "s").upto, 200);
    // Another session is another summary.
    assert_eq!(*running.of(&store, "other"), Digest::default());
}

#[test]
fn a_summary_stays_small_and_keeps_what_still_runs() {
    let mut digest = Digest::default();
    digest.take(&event(
        1,
        "PostToolUse",
        &json!({"tool_name": "Bash", "tool_input": {"command": "serve"},
            "tool_response": {"backgroundTaskId": "serve"}}),
    ));
    digest.take(&event(2, "SubagentStart", &json!({"agent_id": "long"})));
    let mut seq = 3;
    for n in 0..1000 {
        let id = format!("t{n}");
        for (name, payload) in [
            ("SubagentStart", json!({"agent_id": id})),
            ("SubagentStop", json!({"agent_id": id})),
            (
                "PostToolUse",
                json!({"tool_name": "Bash", "tool_input": {"command": "x"},
                    "tool_response": {"backgroundTaskId": id}}),
            ),
            (
                "UserPromptSubmit",
                json!({"prompt": format!("<task-notification><task-id>{id}</task-id>\
                    <status>completed</status></task-notification>")}),
            ),
        ] {
            digest.take(&event(seq, name, &payload));
            seq += 1;
        }
    }
    let drones = digest.drones();
    assert_eq!(drones.len(), 2 * KEPT);
    let running: Vec<&str> = drones
        .iter()
        .filter(|drone| drone.ended_at.is_none())
        .map(|drone| drone.id.as_str())
        .collect();
    assert_eq!(running, ["serve", "long"]);
    assert!(digest.notes.len() <= 2 * KEPT);
}

#[test]
fn a_subagent_starts_with_its_task_and_ends() {
    let digest = of(&[
        event(
            1,
            "PreToolUse",
            &json!({"tool_name":"Agent","tool_input":{"subagent_type":"Explore","description":"cart totals"}}),
        ),
        event(
            2,
            "PreToolUse",
            &json!({"tool_name":"Agent","tool_input":{"description":"run tests"}}),
        ),
        event(
            3,
            "SubagentStart",
            &json!({"agent_id":"a","agent_type":"Explore"}),
        ),
        event(
            4,
            "SubagentStart",
            &json!({"agent_id":"b","agent_type":"general-purpose"}),
        ),
        event(5, "SubagentStop", &json!({"agent_id":"a"})),
        event(6, "SubagentStop", &json!({"agent_id":"never-started"})),
    ]);
    let got: Vec<_> = digest
        .drones()
        .into_iter()
        .map(|s| (s.id, s.task, s.ended_at))
        .collect();
    assert_eq!(
        got,
        [
            ("a".to_owned(), Some("cart totals".to_owned()), Some(5000)),
            ("b".to_owned(), Some("run tests".to_owned()), None)
        ]
    );
}

fn started(seq: i64, tool: &str, input: &Value, response: &Value) -> HookEvent {
    event(
        seq,
        "PostToolUse",
        &json!({"tool_name": tool, "tool_input": input, "tool_response": response}),
    )
}

fn told(seq: i64, body: &str) -> HookEvent {
    event(
        seq,
        "UserPromptSubmit",
        &json!({"prompt": format!("<task-notification>\n{body}\n</task-notification>")}),
    )
}

#[test]
fn a_background_command_runs_until_its_notification_and_keeps_its_summary() {
    let start = started(
        1,
        "Bash",
        &json!({"command": "sleep 45; echo bgdone", "description": "Sleep then echo", "run_in_background": true}),
        &json!({"backgroundTaskId": "bi8svvtqk"}),
    );
    let running = of(std::slice::from_ref(&start)).drones();
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].source, DroneSource::Command);
    assert_eq!(running[0].task.as_deref(), Some("Sleep then echo"));
    assert_eq!(running[0].command.as_deref(), Some("sleep 45; echo bgdone"));
    assert_eq!(running[0].ended_at, None);

    let done = told(
        9,
        "<task-id>bi8svvtqk</task-id>\n<status>completed</status>\n<summary>Background command \"Sleep then echo\" completed (exit code 0)</summary>",
    );
    let ended = of(&[start.clone(), done]).drones();
    assert_eq!(ended[0].ended_at, Some(9000));
    assert_eq!(ended[0].end, DroneEnd::Done);
    assert!(ended[0].last.as_deref().unwrap().contains("exit code 0"));

    let failed = told(
        9,
        "<task-id>bi8svvtqk</task-id>\n<status>completed</status>\n<summary>Background command \"x\" completed (exit code 2)</summary>",
    );
    assert_eq!(of(&[start, failed]).drones()[0].end, DroneEnd::Failed);
}

#[test]
fn a_monitor_says_its_last_line_and_ends_with_its_stream() {
    let start = started(
        1,
        "Monitor",
        &json!({"description": "Watch the build", "command": "tail -f log"}),
        &json!({"taskId": "b2ogmzppt", "persistent": false}),
    );
    let tick = told(
        2,
        "<task-id>b2ogmzppt</task-id>\n<summary>Monitor event: \"Watch\"</summary>\n<event>mon-tick-2</event>",
    );
    let seen = of(&[start.clone(), tick.clone()]).drones();
    assert_eq!(seen[0].source, DroneSource::Monitor);
    assert_eq!(seen[0].last.as_deref(), Some("mon-tick-2"));
    assert_eq!(seen[0].ended_at, None);
    let end = told(
        5,
        "<task-id>b2ogmzppt</task-id>\n<status>completed</status>\n<summary>Monitor \"Watch\" stream ended</summary>",
    );
    let seen = of(&[start, tick, end]).drones();
    assert_eq!(seen[0].ended_at, Some(5000));
    assert_eq!(seen[0].last.as_deref(), Some("mon-tick-2"));
}

#[test]
fn a_stop_that_does_not_list_a_task_ends_it_and_a_subagents_commands_are_not_the_agents() {
    let input = json!({"command": "sleep 9", "run_in_background": true});
    let start = started(1, "Bash", &input, &json!({"backgroundTaskId": "t1"}));
    let own = event(
        2,
        "PostToolUse",
        &json!({"agent_id": "a", "tool_name": "Bash", "tool_input": input,
            "tool_response": {"backgroundTaskId": "t2"}}),
    );
    let stop = |tasks: &Value| event(5, "Stop", &json!({"background_tasks": tasks}));
    let listed = stop(&json!([{"id": "t1", "status": "running"}]));
    let seen = of(&[start.clone(), own.clone(), listed]).drones();
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0].ended_at, None);
    let seen = of(&[start, own, stop(&json!([]))]).drones();
    assert_eq!(seen[0].ended_at, Some(5000));
}

#[test]
fn a_failed_turn_holds_until_something_else_happens() {
    let failed = |seq| event(seq, "StopFailure", &json!({"error":"overloaded"}));
    let tool = |seq, payload| event(seq, "PreToolUse", &payload);
    assert_eq!(
        of(&[event(1, "UserPromptSubmit", &json!({})), failed(2)]).failed,
        Some(Failure {
            kind: Some("overloaded".to_owned()),
            at: 2000
        })
    );
    // A tool before it, or one of a subagent after it, changes nothing.
    let around = [
        tool(1, json!({"tool_name":"Bash"})),
        failed(2),
        tool(3, json!({"tool_name":"Read","agent_id":"a"})),
    ];
    assert!(of(&around).failed.is_some());
    // A new prompt, a turn that ends well, a restart or a tool clear it.
    for after in [
        "UserPromptSubmit",
        "Stop",
        "SessionStart",
        "SessionEnd",
        "PreToolUse",
    ] {
        let turns = [failed(1), event(2, after, &json!({"tool_name":"Bash"}))];
        assert_eq!(of(&turns).failed, None, "{after}");
    }
    // A subagent's failed turn is not the session's.
    let subagents = event(1, "StopFailure", &json!({"agent_id":"a"}));
    assert_eq!(of(&[subagents]).failed, None);
}

#[test]
fn the_tool_in_progress_is_the_main_threads_newest() {
    let digest = of(&[
        event(
            1,
            "PreToolUse",
            &json!({"tool_name":"Bash","tool_input":{"command":"cargo test\nsecond line"}}),
        ),
        event(
            2,
            "PreToolUse",
            &json!({"tool_name":"Read","agent_id":"a","tool_input":{"file_path":"/x"}}),
        ),
    ]);
    assert_eq!(digest.doing.as_deref(), Some("Bash: cargo test"));
    assert_eq!(digest.doing_for, None);
    // What a command is for is beside it, never in its place.
    let digest = of(&[event(
        1,
        "PreToolUse",
        &json!({"tool_name":"Bash","tool_input":{"command":"cd $J; make","description":"Build the guide"}}),
    )]);
    assert_eq!(digest.doing.as_deref(), Some("Bash: cd $J; make"));
    assert_eq!(digest.doing_for.as_deref(), Some("Build the guide"));
}

#[test]
fn an_empty_answer_gives_way_to_what_was_said_before_for_some_turns() {
    let stop =
        |seq: i64, words: &str| event(seq, "Stop", &json!({"last_assistant_message": words}));
    let told = "The cart reads its products in one query.";
    let mut events = vec![stop(1, told)];
    for seq in 2..=5 {
        events.push(stop(seq, "Received."));
        assert_eq!(of(&events).last_said().as_deref(), Some(told), "{seq}");
    }
    events.push(stop(6, "Nothing new."));
    assert_eq!(of(&events).last_said(), None, "too long ago");
    // A summary an older volee kept.
    let mut digest = of(&[stop(1, told)]);
    digest.told = None;
    assert_eq!(digest.last_said().as_deref(), Some(told));
}

#[test]
fn a_message_sent_says_to_whom_and_when_but_not_what() {
    let digest = of(&[
        event(
            1,
            "PreToolUse",
            &json!({"tool_name":"SendMessage","tool_input":{"to":"coord","message":"secret"}}),
        ),
        event(
            2,
            "PreToolUse",
            &json!({"tool_name":"SendMessage","tool_input":{}}),
        ),
    ]);
    assert_eq!(
        digest.sent,
        [Sent {
            to: "coord".to_owned(),
            at: 1000
        }]
    );
}

#[test]
fn pane_variables_come_from_the_last_start_that_sent_them() {
    let digest = of(&[
        event(
            1,
            "SessionStart",
            &json!({"volee_pane":{"TMUX_PANE":"%1"},"model":"claude-haiku-4-5"}),
        ),
        event(
            2,
            "SessionStart",
            &json!({"volee_pane":{"REX_BLOCK":"block:2","PPID":"42"}}),
        ),
        event(3, "SessionStart", &json!({"source":"compact"})),
    ]);
    assert_eq!(digest.pane.get("REX_BLOCK").unwrap(), "block:2");
    assert_eq!(digest.pane.get("PPID").unwrap(), "42");
    assert_eq!(digest.pane.len(), 2);
    assert_eq!(digest.model.as_deref(), Some("claude-haiku-4-5"));
}

#[test]
fn the_first_request_is_the_first_prompt_that_asks_something_and_a_brief_is_long() {
    let prompt = |seq, text: &str| event(seq, "UserPromptSubmit", &json!({"prompt": text}));
    let brief = format!("Now also rewrite the whole {}", "documentation ".repeat(20));
    let digest = of(&[
        prompt(1, "<task-notification>done</task-notification>"),
        prompt(2, "hi"),
        prompt(3, "Write the migration guide for the new socket protocol"),
        prompt(4, &brief),
        prompt(5, "go on with the second part please"),
    ]);
    assert!(
        digest
            .first_request
            .unwrap()
            .starts_with("Write the migration")
    );
    assert_eq!(digest.brief.as_deref(), Some(brief.trim()));
    // A request that comes after eight prompts that say nothing is not first.
    let mut events: Vec<HookEvent> = (1..=8).map(|seq| prompt(seq, "hi")).collect();
    events.push(prompt(9, "Write the migration guide"));
    assert_eq!(of(&events).first_request, None);
}

/// What it does not know of the past, a summary never makes up.
#[test]
fn a_summary_says_every_place_or_none() {
    let at = |seq, name: &str, cwd: &str| {
        let mut event = event(seq, name, &json!({}));
        event.cwd = Some(cwd.to_owned());
        event
    };
    let events = [
        at(1, "SessionStart", "/elsewhere"),
        at(2, "UserPromptSubmit", "/repo"),
        at(3, "Stop", "/repo/w"),
    ];
    let digest = of(&events);
    let places: Vec<&str> = digest
        .worked_at
        .iter()
        .flatten()
        .map(String::as_str)
        .collect();
    assert_eq!(places, ["/repo", "/repo/w"]);
    // Stored by a version that did not note them.
    let mut stored = serde_json::to_value(&digest).unwrap();
    stored.as_object_mut().unwrap().remove("worked_at");
    let mut old: Digest = serde_json::from_value(stored).unwrap();
    old.take(&at(4, "Stop", "/repo/w"));
    assert_eq!(old.worked_at, None);
    // Too many to note.
    let many: Vec<_> = (1..60).map(|n| at(n, "Stop", &format!("/{n}"))).collect();
    assert_eq!(of(&many).worked_at, None);
}

/// Measured on 2.1.358: Claude Code's background service wakes a session of a
/// worktree from its repository, and only the hooks after say the worktree.
#[test]
fn a_session_woken_in_the_background_is_still_of_its_worktree() {
    let at = |seq, name, source, cwd: &str| HookEvent {
        cwd: Some(cwd.to_owned()),
        ..event(seq, name, &json!({ "source": source, "reason": "other" }))
    };
    let tree = "/w/shop/.claude/worktrees/api";
    let mut events = vec![
        at(1, "SessionStart", "startup", tree),
        at(2, "SessionEnd", "", tree),
        at(3, "SessionStart", "resume", "/w/shop"),
    ];
    let digest = of(&events);
    assert_eq!(digest.started_in.as_deref(), Some(tree));
    assert_eq!((digest.left, digest.cuts), (None, vec![2000]));
    // Compacted after a `cd`, it did not move.
    events.push(at(4, "SessionStart", "compact", "/w/other"));
    assert_eq!(of(&events).started_in.as_deref(), Some(tree));
    // Resumed elsewhere by the person, it is there.
    events.push(at(5, "SessionStart", "resume", "/w/web"));
    assert_eq!(of(&events).started_in.as_deref(), Some("/w/web"));
}
