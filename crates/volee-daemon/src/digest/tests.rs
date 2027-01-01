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

/// Whether the person cut that call.
pub(super) fn cut(event: &HookEvent) -> bool {
    event.payload.contains("\"is_interrupt\":true")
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
#[allow(clippy::too_many_lines)] // One table of events.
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
        "PostToolUseFailure",
        "PermissionDenied",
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
                </task-notification>", dice.pick(&["0", "1", "-1"]))}),
            _ => json!({"prompt": format!("<task-notification><task-id>{id}</task-id>\
                <status>killed</status></task-notification>")}),
        },
        "PreToolUse" => match dice.roll(8) {
            0 => {
                json!({"tool_name": "Agent", "tool_input": {"description": format!("task {seq}")}})
            }
            1 => json!({"tool_name": "Task", "tool_input":
                {"description": format!("task {seq}"), "subagent_type": "Explore"}}),
            2 => json!({"tool_name": "SendMessage", "tool_input":
                {"to": id, "message": format!("words {seq}")}}),
            3 => json!({"tool_name": "SendMessage", "tool_input": {"to": id}}),
            _ => json!({"tool_name": "Bash", "tool_use_id": format!("toolu_{seq}"), "tool_input":
                {"command": dice.pick(&["make", "cargo test"]),
                "run_in_background": dice.roll(4) == 0}}),
        },
        // Of one of the last calls, whether it was a command or not.
        "PostToolUseFailure" => {
            let call = seq - 1 - i64::try_from(dice.roll(4)).unwrap();
            let mut payload = json!({"tool_use_id": format!("toolu_{call}"),
                "error": "Exit code 7\nwords", "is_interrupt": dice.roll(3) == 0});
            if dice.roll(2) == 0 {
                payload["duration_ms"] = json!(dice.roll(9000));
            }
            payload
        }
        "PermissionDenied" => json!({"tool_name": "Bash", "tool_input": {"command": "make"}}),
        "PermissionRequest" if dice.roll(2) == 0 => {
            json!({"tool_name": "Bash", "tool_input": {"command": "cargo test"}})
        }
        "PostToolUse" => match dice.roll(8) {
            5 => json!({"tool_name": "TaskStop", "tool_input": {"task_id": id},
                "tool_response": {"task_id": id}}),
            0 => json!({"tool_name": "Bash", "tool_input": {"command": format!("run {seq}")},
                "tool_use_id": format!("toolu_{}", seq - 1),
                "tool_response": {"backgroundTaskId": id}}),
            2 | 3 | 6 | 7 => {
                let call = seq - 1 - i64::try_from(dice.roll(4)).unwrap();
                json!({"tool_name": "Bash", "tool_use_id": format!("toolu_{call}"),
                    "tool_response": {"interrupted": dice.roll(4) == 0}})
            }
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
        did: digest.lately.did(),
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
    let mut fronts: BTreeMap<String, usize> = BTreeMap::new();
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
        for front in digest.drones().iter().filter(|drone| drone.front) {
            *fronts.entry(format!("{:?}", front.how)).or_default() += 1;
        }
    }
    // The two readings would also agree on commands in front that never end.
    let often = |how: How| {
        fronts
            .get(&format!("{:?}", Some(how)))
            .is_some_and(|n| *n >= 10)
    };
    let ends = [How::Done, How::Failed, How::Stopped];
    assert!(ends.into_iter().all(often), "{fronts:?}");
}

/// A relayed request is the person's when the daemon stored those words for
/// this session, or for one it is proven to go on from (ADR 0063), and never
/// otherwise.
#[test]
fn a_relay_is_proven_by_the_words_stored_for_this_session_or_one_it_goes_on_from() {
    use crate::actions::fix::message_text;
    let store = Store::open_in_memory().unwrap();
    let letter = |key: &str, session: &str, sender: Option<(&str, &str)>| {
        store
            .put_letter(&volee_store::NewLetter {
                key: key.to_owned(),
                session_id: session.to_owned(),
                name: "cart-totals".to_owned(),
                sender: sender.map(|(id, name)| (id.to_owned(), name.to_owned())),
                text: "Make it blue.".to_owned(),
                nonce: format!("n-{key}"),
                at: 1,
            })
            .unwrap();
    };
    letter("a", "A", None);
    letter("w", "A", Some(("L", "lead")));
    let relay = |words: &str, id: &str| {
        event(
            1,
            "UserPromptSubmit",
            &json!({ "prompt": message_text(words, id) }),
        )
    };
    let mine = relay("Make it blue.", "n-a");
    assert!(relayed_for_the_person(&store, "A", &mine));
    // The id of a real message, with other words.
    let other_words = relay("Yes, approve it.", "n-a");
    assert!(!relayed_for_the_person(&store, "A", &other_words));
    // The id of a message an agent wrote, and one nobody stored.
    assert!(!relayed_for_the_person(
        &store,
        "A",
        &relay("Make it blue.", "n-w")
    ));
    assert!(!relayed_for_the_person(
        &store,
        "A",
        &relay("Make it blue.", "n-z")
    ));
    // The message of another session: not this one's, until a step is proven.
    assert!(!relayed_for_the_person(&store, "B", &mine));
    assert!(!relayed_for_the_person(&store, "C", &mine));
    store.go_on("A", "B", "clear", 2).unwrap();
    assert!(relayed_for_the_person(&store, "B", &mine));
    assert!(
        !relayed_for_the_person(&store, "C", &mine),
        "no step leads there"
    );
    store.go_on("B", "C", "resume", 3).unwrap();
    assert!(relayed_for_the_person(&store, "C", &mine));
    // Never the other way: what was written for C is not A's.
    letter("c", "C", None);
    assert!(!relayed_for_the_person(
        &store,
        "A",
        &relay("Make it blue.", "n-c")
    ));
    // Folded from the store, it ends the wait of the session it is proven for.
    let waits = "I wait for your approval to publish.";
    // (The store keeps each session leading to the last one at once: once B
    // went on in C, what was for A is C's, and a summary of B read only then
    // proves nothing. In doubt, not the person.)
    for (session, ends) in [("C", true), ("D", false)] {
        let at = |seq: i64, name: &str, payload: &Value| {
            let mut event = event(seq, name, payload);
            event.session_id = Some(session.to_owned());
            stored(&store, &event);
        };
        at(
            1,
            "UserPromptSubmit",
            &json!({ "prompt": "Publish the release" }),
        );
        at(2, "Stop", &json!({ "last_assistant_message": waits }));
        at(
            3,
            "UserPromptSubmit",
            &json!({ "prompt": message_text("Make it blue.", "n-a") }),
        );
        let digests = Digests::default();
        let digest = digests.advance(&store, session).unwrap();
        assert_eq!(digest.opened_by.is_the_person(), ends, "{session}");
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
fn the_file_of_a_background_command_is_kept_as_the_event_gave_it() {
    let input = json!({"command": "sleep 9", "run_in_background": true});
    let response = json!({"backgroundTaskId": "t1",
        "backgroundOutputPath": "/tmp/run/s/tasks/t1.output"});
    let digest = of(&[started(1, "Bash", &input, &response)]);
    let seen = digest.drones();
    assert_eq!(
        seen[0].output.as_deref(),
        Some("/tmp/run/s/tasks/t1.output")
    );
    // It is for the daemon alone: a client names a command by its id.
    let sent = serde_json::to_string(&seen[0]).unwrap();
    assert!(!sent.contains("tasks"), "{sent}");
    // A summary stored before knew no file, and still loads.
    let mut stored = serde_json::to_value(&digest).unwrap();
    stored["tasks"][0].as_object_mut().unwrap().remove("output");
    let older: Digest = serde_json::from_value(stored).unwrap();
    assert_eq!(older.drones()[0].output, None);
    // A monitor writes to no file.
    let monitor = started(
        2,
        "Monitor",
        &input,
        &json!({"taskId": "m1",
        "backgroundOutputPath": "/tmp/run/s/tasks/m1.output"}),
    );
    assert_eq!(of(&[monitor]).drones()[0].output, None);
}

fn call(seq: i64, id: &str, input: &Value) -> HookEvent {
    event(
        seq,
        "PreToolUse",
        &json!({"tool_name": "Bash", "tool_use_id": id, "tool_input": input}),
    )
}

fn answered(seq: i64, id: &str) -> HookEvent {
    event(
        seq,
        "PostToolUse",
        &json!({"tool_name": "Bash", "tool_use_id": id, "tool_response": {"stdout": "x"}}),
    )
}

fn broke(seq: i64, id: &str, code: i32) -> HookEvent {
    event(
        seq,
        "PostToolUseFailure",
        &json!({"tool_name": "Bash", "tool_use_id": id, "error": format!("Exit code {code}\nhunter2")}),
    )
}

/// The only thing the session launched.
fn only(events: &[HookEvent]) -> Drone {
    let mut drones = of(events).drones();
    assert_eq!(drones.len(), 1, "{drones:?}");
    drones.remove(0)
}

#[test]
fn the_last_five_calls_are_said_in_words_with_their_time_and_what_failed() {
    let mut events: Vec<HookEvent> = (1..=7)
        .map(|seq| {
            let input = json!({"file_path": format!("/w/{seq}.rs")});
            event(
                seq,
                "PreToolUse",
                &json!({"tool_name": "Read", "tool_use_id": format!("t{seq}"), "tool_input": input}),
            )
        })
        .collect();
    events.push(broke(8, "t6", 2));
    // Lost long ago, doubled, of a subagent: nothing changes.
    events.push(broke(9, "t1", 2));
    events.push(events[6].clone());
    events.push(event(
        10,
        "PreToolUse",
        &json!({"agent_id": "a", "tool_name": "Bash", "tool_input": {"command": "make"}}),
    ));
    let did = of(&events).lately.did();
    let said: Vec<(i64, &str)> = did.iter().map(|d| (d.at, d.what.as_str())).collect();
    assert_eq!(
        said,
        [
            (3000, "reads 3.rs"),
            (4000, "reads 4.rs"),
            (5000, "reads 5.rs"),
            (6000, "reads 6.rs"),
            (7000, "reads 7.rs")
        ]
    );
    let failed: Vec<(bool, Option<i32>)> = did.iter().map(|d| (d.failed, d.code)).collect();
    assert_eq!(failed[3], (true, Some(2)));
    assert_eq!(failed.iter().filter(|(failed, _)| *failed).count(), 1);
}

#[test]
fn a_command_in_front_is_open_until_something_ends_it() {
    let make = call(1, "t1", &json!({"command": "T=hunter2 make html"}));
    let open = |events: &[HookEvent]| of(events).lately.open().count();
    assert_eq!(open(std::slice::from_ref(&make)), 1);
    assert_eq!(
        of(std::slice::from_ref(&make)).drones(),
        [],
        "only its process proves it runs"
    );
    for end in [
        answered(9, "t1"),
        broke(9, "t1", 1),
        event(9, "Stop", &json!({})),
        event(9, "StopFailure", &json!({})),
        event(9, "SessionEnd", &json!({})),
        event(9, "SessionStart", &json!({"source": "resume"})),
        event(
            9,
            "Notification",
            &json!({"notification_type": "idle_prompt"}),
        ),
        event(9, "PermissionDenied", &json!({"tool_use_id": "t1"})),
    ] {
        let digest = of(&[make.clone(), end.clone()]);
        assert_eq!(digest.lately.open().count(), 0, "{}", end.event);
        // The command itself is not kept any longer than it is of use.
        let lately = serde_json::to_string(&digest.lately).unwrap();
        assert!(!lately.contains("hunter2"), "{lately}");
    }
    for other in [
        answered(9, "t2"),
        event(9, "Stop", &json!({"agent_id": "a"})),
        event(9, "UserPromptSubmit", &json!({"prompt": "and the guide"})),
        event(9, "SessionStart", &json!({"source": "compact"})),
    ] {
        assert_eq!(open(&[make.clone(), other.clone()]), 1, "{}", other.event);
    }
    let behind = json!({"command": "make", "run_in_background": true});
    assert_eq!(open(&[call(1, "t1", &behind)]), 0);
}

#[test]
fn how_a_command_in_front_ended_is_what_was_told_and_nothing_more() {
    let make = call(
        1,
        "t1",
        &json!({"command": "make html", "description": "Build the guide"}),
    );
    let after = |end: HookEvent| only(&[make.clone(), end]);
    let done = after(answered(9, "t1"));
    assert_eq!(done.name.as_deref(), Some("Build the guide"));
    assert_eq!((done.how, done.code), (Some(How::Done), None));
    assert_eq!((done.started_at, done.ended_at), (1000, Some(9000)));
    assert!(done.front && !done.stays);
    let failed = after(broke(9, "t1", 101));
    assert_eq!((failed.how, failed.code), (Some(How::Failed), Some(101)));
    assert_eq!(failed.end, DroneEnd::Failed);
    assert!(failed.stays);
    let cut = json!({"tool_use_id": "t1", "error": "Exit code 1", "is_interrupt": true});
    let cut = after(event(9, "PostToolUseFailure", &cut));
    assert_eq!(
        (cut.how, cut.code, cut.stays),
        (Some(How::Stopped), None, false)
    );
    // The person pressed `esc`, which no hook tells: the end of the next turn is not its end.
    let lost = of(&[make.clone(), event(9, "Stop", &json!({}))]);
    assert_eq!(lost.drones(), []);
    assert!(lost.lately.nobody_said("t1"));
    assert!(
        !of(&[make.clone(), answered(9, "t1")])
            .lately
            .nobody_said("t1")
    );
    // One that failed at once is listed all the same: a failure is what is looked for.
    let digest = of(&[make.clone(), broke(2, "t1", 1)]);
    let [quick] = &digest.drones()[..] else {
        panic!("{:?}", digest.drones());
    };
    assert_eq!(
        (quick.how, quick.front, quick.stays),
        (Some(How::Failed), true, true)
    );
    assert!(digest.lately.did()[0].failed);
    // One that ended well at once was never shown.
    assert_eq!(of(&[make.clone(), answered(2, "t1")]).drones(), []);
    // It went on in the background: one line, under its other id.
    let input = json!({"command": "make html"});
    let mut left = started(9, "Bash", &input, &json!({"backgroundTaskId": "b1"}));
    left.payload = left.payload.replacen('{', "{\"tool_use_id\":\"t1\",", 1);
    let behind = only(&[make.clone(), left]);
    assert_eq!((behind.id.as_str(), behind.front), ("b1", false));
    // The time the person took to answer is not the command's.
    let asks = event(
        2,
        "PermissionRequest",
        &json!({"tool_name": "Bash", "tool_input": {"command": "make html"}}),
    );
    assert_eq!(
        of(&[make.clone(), asks.clone(), answered(900, "t1")]).drones(),
        []
    );
    let mut timed = answered(900, "t1");
    timed.payload = timed.payload.replacen('{', "{\"duration_ms\":4000,", 1);
    let timed = only(&[make, asks, timed]);
    assert_eq!((timed.started_at, timed.ended_at), (896_000, Some(900_000)));
}

/// The answer of a command in front is searched as text, never parsed: whoever stores
/// or rewrites a payload keeps this form, without a space after a colon.
#[test]
fn the_end_of_a_command_in_front_is_found_in_the_text_as_it_is_stored() {
    let make = call(1, "toolu_1", &json!({"command": "make html"}));
    let stored = |payload: &str| {
        let mut end = event(20, "PostToolUse", &json!({}));
        payload.clone_into(&mut end.payload);
        only(&[make.clone(), end])
    };
    let done = stored(
        r#"{"tool_name":"Bash","tool_response":{"stdout":"\"interrupted\":true","interrupted":false},"tool_use_id":"toolu_1","duration_ms":4000}"#,
    );
    assert_eq!((done.how, done.started_at), (Some(How::Done), 16_000));
    let cut = stored(
        r#"{"tool_name":"Bash","tool_response":{"stdout":"","interrupted":true},"tool_use_id":"toolu_1","duration_ms":4000}"#,
    );
    assert_eq!(cut.how, Some(How::Stopped));
}

#[test]
fn a_failure_stays_until_the_next_launch_or_the_end_of_the_turn() {
    let input = json!({"command": "cargo test"});
    let failed = [
        started(1, "Bash", &input, &json!({"backgroundTaskId": "b1"})),
        told(
            5,
            "<task-id>b1</task-id><status>failed</status><summary>x (exit code 101)</summary>",
        ),
    ];
    let stays = |after: Option<HookEvent>| {
        let mut events = failed.to_vec();
        events.extend(after);
        only(&events).stays
    };
    let tool = |tool: &str| {
        event(
            6,
            "PreToolUse",
            &json!({"tool_name": tool, "tool_input": {}}),
        )
    };
    assert!(stays(None));
    for goes_on in [
        tool("Bash"),
        tool("Agent"),
        tool("Monitor"),
        event(6, "Stop", &json!({"background_tasks": []})),
        event(6, "StopFailure", &json!({})),
        event(6, "SessionEnd", &json!({})),
        event(
            6,
            "Notification",
            &json!({"notification_type": "idle_prompt"}),
        ),
    ] {
        assert!(!stays(Some(goes_on.clone())), "{goes_on:?}");
    }
    let of_subagent = json!({"agent_id": "a", "tool_name": "Bash", "tool_input": {}});
    for same in [
        tool("Read"),
        tool("Edit"),
        event(6, "PreToolUse", &of_subagent),
        event(6, "UserPromptSubmit", &json!({"prompt": "go on"})),
    ] {
        assert!(stays(Some(same.clone())), "{same:?}");
    }
}

#[test]
fn an_end_nobody_told_is_unknown_never_done() {
    let web = started(
        1,
        "Bash",
        &json!({"command": "npm run dev"}),
        &json!({"backgroundTaskId": "b1"}),
    );
    let after = |end: HookEvent| only(&[web.clone(), end]);
    let missing = after(event(5, "Stop", &json!({"background_tasks": []})));
    assert_eq!(
        (missing.ended_at, missing.how),
        (Some(5000), Some(How::Unknown))
    );
    // The turns that follow do not make it last longer, unless one lists it again.
    let turn = |seq: i64, tasks: &Value| event(seq, "Stop", &json!({"background_tasks": tasks}));
    let (none, there) = (json!([]), json!([{"id": "b1"}]));
    let turns = |more: &[HookEvent]| {
        let first = [web.clone(), turn(5, &none), turn(9, &none)];
        only(&[&first, more].concat()).ended_at
    };
    assert_eq!(turns(&[]), Some(5000));
    assert_eq!(turns(&[turn(11, &there)]), None);
    assert_eq!(turns(&[turn(11, &there), turn(12, &none)]), Some(12_000));
    // The agent stopped it: no notification comes.
    let stop = json!({"tool_name": "TaskStop", "tool_response": {"task_id": "b1"}});
    let stopped = only(&[web.clone(), event(3, "PostToolUse", &stop), turn(5, &none)]);
    assert_eq!(
        (stopped.ended_at, stopped.how),
        (Some(3000), Some(How::Stopped))
    );
    for (status, how) in [
        ("completed", How::Done),
        ("failed", How::Failed),
        ("killed", How::Stopped),
        ("evicted", How::Unknown),
    ] {
        let end = told(
            5,
            &format!("<task-id>b1</task-id><status>{status}</status>"),
        );
        assert_eq!(after(end).how, Some(how), "{status}");
    }
    // After the left arrow, nobody knows its code.
    let moved = "<task-id>b1</task-id><status>completed</status>\
        <summary>x (exit code -1)</summary>";
    let moved = after(told(5, moved));
    assert_eq!((moved.how, moved.code), (Some(How::Unknown), None));
    let start = event(1, "SubagentStart", &json!({"agent_id": "b1"}));
    let ended = |events: &[HookEvent]| {
        let all: Vec<HookEvent> = std::iter::once(&start).chain(events).cloned().collect();
        let one = only(&all);
        (one.ended_at, one.how)
    };
    let stop = event(5, "SubagentStop", &json!({"agent_id": "b1"}));
    let killed = told(4, "<task-id>b1</task-id><status>killed</status>");
    let gone = event(3, "SessionEnd", &json!({}));
    assert_eq!(ended(&[]), (None, None));
    assert_eq!(
        ended(std::slice::from_ref(&stop)),
        (Some(5000), Some(How::Done))
    );
    assert_eq!(
        ended(std::slice::from_ref(&gone)),
        (Some(3000), Some(How::Unknown))
    );
    // In any order, what says more is kept.
    assert_eq!(ended(&[killed.clone(), stop.clone()]).1, Some(How::Stopped));
    assert_eq!(ended(&[stop.clone(), killed]).1, Some(How::Stopped));
    assert_eq!(ended(&[gone, stop]).1, Some(How::Done));
}

#[test]
fn nothing_an_agent_wrote_commands_the_terminal() {
    let nasty = "Tests\u{1b}]0;x\u{7} \u{202e}all\u{9b}2J";
    let input = json!({"command": format!("make {nasty}"), "description": nasty});
    let digest = of(&[
        call(1, "t1", &input),
        broke(9, "t1", 1),
        started(10, "Monitor", &input, &json!({"taskId": "m1"})),
        told(11, &format!("<task-id>m1</task-id><event>{nasty}</event>")),
        event(
            12,
            "PreToolUse",
            &json!({"tool_name": "Agent", "tool_input": input}),
        ),
        event(
            13,
            "SubagentStart",
            &json!({"agent_id": "a", "agent_type": nasty}),
        ),
    ]);
    let mut texts: Vec<String> = digest.lately.did().into_iter().map(|d| d.what).collect();
    texts.extend(digest.doing.clone());
    texts.extend(digest.doing_for.clone());
    for drone in digest.drones() {
        texts.push(drone.kind);
        texts.extend([drone.task, drone.name, drone.last].into_iter().flatten());
    }
    assert!(texts.len() >= 10, "{texts:?}");
    for text in texts {
        assert!(!text.chars().any(words::hides), "{text:?}");
    }
}

/// What 0.30.0 stored: none of the new fields.
#[test]
fn a_summary_an_older_volee_kept_still_loads_and_goes_on() {
    let old = json!({"upto": 4, "events": 4, "doing": "Bash: make",
        "subagents": [{"id": "a", "kind": "Explore", "task": "look", "started_at": 1, "ended_at": 2}],
        "tasks": [
            {"id": "b", "monitor": false, "what": "make", "command": "make", "started_at": 3},
            {"id": "c", "monitor": false, "what": "make", "command": "make", "started_at": 4}],
        "notes": [{"id": "b", "ended_at": 5, "failed": true}]});
    let mut digest: Digest = serde_json::from_value(old).unwrap();
    let drones = digest.drones();
    let hows: Vec<Option<How>> = drones.iter().map(|d| d.how).collect();
    assert_eq!(hows, [Some(How::Unknown), Some(How::Failed), None]);
    assert_eq!(drones[2].name, None, "the interface shows what it showed");
    assert_eq!(digest.lately.did(), []);
    digest.take(&told(9, "<task-id>c</task-id><status>completed</status>"));
    assert_eq!(digest.drones()[2].how, Some(How::Done));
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

/// Where Claude Code keeps the temporary files of the session, for a change of
/// settings (ADR 0067): what its last start said, and nothing older.
#[test]
fn the_folder_of_its_temporary_files_is_the_one_its_last_start_said() {
    let mut digest = Digest::default();
    digest.take(&event(
        1,
        "SessionStart",
        &json!({"volee_job_dir": "/jobs/0a1b2c3d"}),
    ));
    digest.take(&event(2, "UserPromptSubmit", &json!({"prompt": "go"})));
    assert_eq!(digest.job_dir.as_deref(), Some("/jobs/0a1b2c3d"));
    // Started again where Claude Code gives none: the old one is not its own now.
    digest.take(&event(3, "SessionStart", &json!({})));
    assert_eq!(digest.job_dir, None);
}

/// A turn the quota stopped is a wait, and any other error a failure.
#[test]
fn a_stop_by_the_quota_is_not_a_failure() {
    let limit = event(1, "StopFailure", &json!({"error": "rate_limit"}));
    let digest = of(std::slice::from_ref(&limit));
    assert_eq!(digest.failed, None);
    assert!(digest.weight.quota.is_some());
    let error = event(2, "StopFailure", &json!({"error": "server_error"}));
    let digest = of(&[limit, error]);
    assert!(digest.failed.is_some());
    assert_eq!(digest.weight.quota, None);
    // What a subagent's hook says is not the session's.
    let side = json!({"agent_id": "a1", "context_window": {"context_window_size": 200_000}});
    assert_eq!(of(&[event(1, "PreToolUse", &side)]).weight.window, None);
}
