//! What a session's stored hook events say beyond its state: its drones
//! (subagents, background commands and monitors), the tool in progress, its model and its pane variables.

use std::collections::BTreeMap;

use serde_json::Value;
use volee_proto::ui::{Drone, DroneEnd, DroneSource, Sent};
use volee_store::{HookEvent, Store};

/// How many of the newest subagent, prompt and start events are read.
const WINDOW: u32 = 200;
/// How many of the newest tool starts are read for the one in progress.
const TOOLS: u32 = 20;
/// How many of the newest messages sent are kept.
const SENDS: u32 = 5;
/// How many of the newest turn events are read to find a failed turn: more
/// than one, since a subagent's are passed over.
const TURNS: u32 = 10;
/// The longest line kept of a tool call or a task.
const LINE: usize = 160;

/// What the hook events of one session say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    pub(super) drones: Vec<Drone>,
    pub(super) doing: Option<String>,
    pub(super) model: Option<String>,
    pub(super) prompted_at: Option<i64>,
    pub(super) sent: Vec<Sent>,
    /// The turn that ended in an error, while nothing happened since.
    pub(super) failed: Option<Failure>,
}

/// A turn Claude Code ended with `StopFailure`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Failure {
    /// What Claude Code calls the error, such as `overloaded`.
    pub(super) kind: Option<String>,
    pub(super) at: i64,
}

pub(super) fn read(store: &Store, session: &str) -> Seen {
    let named = |events: &[&str], containing: &str, limit: u32| {
        store
            .hook_events_named(session, events, containing, limit)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, session, "cannot read the hook events of a session");
                Vec::new()
            })
    };
    let life = named(
        &[
            "SessionStart",
            "SessionEnd",
            "UserPromptSubmit",
            "SubagentStart",
            "SubagentStop",
        ],
        "",
        WINDOW,
    );
    // A subagent's task is in the tool call that started it.
    let tasks = if life.iter().any(|event| event.event == "SubagentStart") {
        let mut tasks = named(&["PreToolUse"], "\"tool_name\":\"Agent\"", WINDOW);
        tasks.extend(named(&["PreToolUse"], "\"tool_name\":\"Task\"", WINDOW));
        tasks.sort_by_key(|event| event.seq);
        tasks
    } else {
        Vec::new()
    };
    let tools = named(&["PreToolUse"], "", TOOLS);
    let sends = named(&["PreToolUse"], "\"tool_name\":\"SendMessage\"", SENDS);
    let turns = named(
        &[
            "SessionStart",
            "SessionEnd",
            "UserPromptSubmit",
            "Stop",
            "StopFailure",
        ],
        "",
        TURNS,
    );
    let mut seen = Seen {
        sent: sent(&sends),
        failed: failure(&turns, &tools),
        ..reduce(&life, &tasks, &tools)
    };
    // Background commands and monitors: started by a tool call, ended by a
    // notification Claude Code hands to the session, listed by each `Stop`.
    let mut starts = named(&["PostToolUse"], "\"backgroundTaskId\"", WINDOW);
    starts.extend(named(&["PostToolUse"], "\"taskId\"", WINDOW));
    starts.sort_by_key(|event| event.seq);
    if !starts.is_empty() {
        let notes = named(&["UserPromptSubmit"], "<task-notification>", WINDOW);
        let stops = named(&["Stop"], "\"background_tasks\"", 1);
        seen.drones
            .extend(background(&starts, &notes, stops.last()));
        seen.drones.sort_by_key(|drone| drone.started_at);
    }
    seen
}

/// What a `<task-notification>` prompt says: the task, whether it ended, how
/// and its last line.
#[derive(Debug, Default, PartialEq, Eq)]
struct Notice {
    id: String,
    /// The status Claude Code gives when the task ended.
    status: Option<String>,
    summary: Option<String>,
    /// One line a monitor emitted.
    event: Option<String>,
}

fn between(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let from = text.find(&open)? + open.len();
    let to = text[from..].find(&format!("</{tag}>"))? + from;
    Some(text[from..to].trim().to_owned()).filter(|found| !found.is_empty())
}

fn notice(prompt: &str) -> Option<Notice> {
    let body = &prompt[prompt.find("<task-notification>")?..];
    Some(Notice {
        id: between(body, "task-id")?,
        status: between(body, "status"),
        summary: between(body, "summary"),
        event: between(body, "event"),
    })
}

/// The exit code a summary names, as in `completed (exit code 2)`.
fn exit_code(summary: &str) -> Option<i64> {
    let after = &summary[summary.rfind("exit code ")? + "exit code ".len()..];
    let digits: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse().ok()
}

/// The background commands and monitors the tool calls in `starts` started,
/// and where each stands. `notes` are the task notifications, `stop` the
/// newest `Stop`, which lists what still ran when the turn ended; all oldest
/// first.
fn background(starts: &[HookEvent], notes: &[HookEvent], stop: Option<&HookEvent>) -> Vec<Drone> {
    let mut drones: Vec<Drone> = Vec::new();
    for event in starts {
        let payload = payload(event);
        // A subagent's own commands are its, not the agent's.
        if payload.get("agent_id").is_some() {
            continue;
        }
        let (Some(input), Some(response)) =
            (payload.get("tool_input"), payload.get("tool_response"))
        else {
            continue;
        };
        let (id, source, kind) = match text(&payload, "tool_name") {
            Some("Bash") => (
                text(response, "backgroundTaskId"),
                DroneSource::Command,
                "bash",
            ),
            Some("Monitor") => (text(response, "taskId"), DroneSource::Monitor, "monitor"),
            _ => continue,
        };
        let Some(id) = id else { continue };
        let what = text(input, "description").or_else(|| text(input, "command"));
        drones.retain(|drone| drone.id != id);
        drones.push(Drone {
            id: id.to_owned(),
            kind: kind.to_owned(),
            task: what.map(line),
            source,
            command: text(input, "command").map(str::to_owned),
            started_at: event.received_at,
            ..Drone::default()
        });
    }
    for event in notes {
        let Some(note) = text(&payload(event), "prompt").and_then(notice) else {
            continue;
        };
        let Some(drone) = drones.iter_mut().find(|drone| drone.id == note.id) else {
            continue;
        };
        if let Some(said) = note.event.as_deref() {
            drone.last = Some(line(said));
        }
        if let Some(status) = note.status.as_deref() {
            let failed = status != "completed"
                || note
                    .summary
                    .as_deref()
                    .and_then(exit_code)
                    .is_some_and(|code| code != 0);
            drone.ended_at = Some(event.received_at);
            drone.end = if failed {
                DroneEnd::Failed
            } else {
                DroneEnd::Done
            };
            if note.event.is_none() && drone.last.is_none() {
                drone.last = note.summary.as_deref().map(line);
            }
        }
    }
    // A turn that ended lists what still runs: a task it does not list and
    // that began before is over, whatever the notification says.
    if let Some(stop) = stop {
        let listed: Vec<String> = payload(stop)
            .get("background_tasks")
            .and_then(Value::as_array)
            .map(|tasks| {
                tasks
                    .iter()
                    .filter_map(|task| text(task, "id").map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        for drone in &mut drones {
            if drone.ended_at.is_none()
                && drone.started_at < stop.received_at
                && !listed.contains(&drone.id)
            {
                drone.ended_at = Some(stop.received_at);
            }
        }
    }
    drones
}

/// The failure the session is stopped on: its newest turn event is a
/// `StopFailure` and no tool ran after it. A new prompt, another turn or a
/// restart clears it. `turns` and `tools` are oldest first.
fn failure(turns: &[HookEvent], tools: &[HookEvent]) -> Option<Failure> {
    let main = |event: &&HookEvent| payload(event).get("agent_id").is_none();
    let last = turns.iter().rev().find(main)?;
    if last.event != "StopFailure" || tools.iter().filter(main).any(|tool| tool.seq > last.seq) {
        return None;
    }
    Some(Failure {
        kind: text(&payload(last), "error").map(line),
        at: last.received_at,
    })
}

fn sent(sends: &[HookEvent]) -> Vec<Sent> {
    sends
        .iter()
        .filter_map(|event| {
            let payload = payload(event);
            Some(Sent {
                to: line(text(payload.get("tool_input")?, "to")?),
                at: event.received_at,
            })
        })
        .collect()
}

pub(super) fn pane_variables(store: &Store, session: &str) -> BTreeMap<String, String> {
    let starts = store
        .hook_events_named(session, &["SessionStart"], "\"volee_pane\"", 1)
        .unwrap_or_default();
    starts
        .last()
        .and_then(|event| serde_json::from_str::<Value>(&event.payload).ok())
        .and_then(|payload| serde_json::from_value(payload.get("volee_pane")?.clone()).ok())
        .unwrap_or_default()
}

fn payload(event: &HookEvent) -> Value {
    serde_json::from_str(&event.payload).unwrap_or(Value::Null)
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
}

fn line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    line.chars()
        .filter(|c| !c.is_control())
        .take(LINE)
        .collect()
}

/// `life` are the session's start, prompt and subagent events, `tasks` the
/// calls that start subagents, `tools` its newest tool calls; all oldest
/// first.
fn reduce(life: &[HookEvent], tasks: &[HookEvent], tools: &[HookEvent]) -> Seen {
    let mut seen = Seen::default();
    let mut asked: Vec<(i64, Option<String>, String)> = tasks
        .iter()
        .filter_map(|event| {
            let payload = payload(event);
            let input = payload.get("tool_input")?;
            Some((
                event.seq,
                text(input, "subagent_type").map(str::to_owned),
                line(text(input, "description")?),
            ))
        })
        .collect();
    for event in life {
        let payload = payload(event);
        match event.event.as_str() {
            "SessionStart" => {
                if let Some(model) = text(&payload, "model") {
                    seen.model = Some(model.to_owned());
                }
            }
            "UserPromptSubmit" => seen.prompted_at = Some(event.received_at),
            "SessionEnd" => {
                for subagent in &mut seen.drones {
                    subagent.ended_at.get_or_insert(event.received_at);
                }
            }
            "SubagentStart" => {
                let Some(id) = text(&payload, "agent_id") else {
                    continue;
                };
                let kind = text(&payload, "agent_type").unwrap_or("agent").to_owned();
                // The oldest call before this start, of the same type when
                // the call said one.
                let call = asked
                    .iter()
                    .position(|(seq, wanted, _)| {
                        *seq < event.seq && wanted.as_ref().is_none_or(|w| *w == kind)
                    })
                    .map(|index| asked.remove(index).2);
                seen.drones.retain(|subagent| subagent.id != id);
                seen.drones.push(Drone {
                    id: id.to_owned(),
                    kind,
                    task: call,
                    started_at: event.received_at,
                    ended_at: None,
                    ..Drone::default()
                });
            }
            "SubagentStop" => {
                let Some(id) = text(&payload, "agent_id") else {
                    continue;
                };
                // A stop without a start is one of Claude Code's own agents.
                if let Some(subagent) = seen.drones.iter_mut().find(|s| s.id == id) {
                    subagent.ended_at = Some(event.received_at);
                }
            }
            _ => {}
        }
    }
    // The newest tool call of the main thread.
    seen.doing = tools.iter().rev().find_map(|event| {
        let payload = payload(event);
        if payload.get("agent_id").is_some() {
            return None;
        }
        let tool = text(&payload, "tool_name")?;
        let input = payload.get("tool_input");
        let what = input.and_then(|input| {
            ["command", "file_path", "description", "pattern", "url"]
                .iter()
                .find_map(|key| text(input, key))
        });
        Some(what.map_or_else(|| tool.to_owned(), |what| format!("{tool}: {}", line(what))))
    });
    seen
}

#[cfg(test)]
mod tests {
    use serde_json::json;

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

    #[test]
    fn a_subagent_starts_with_its_task_and_ends() {
        let tasks = [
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
        ];
        let life = [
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
        ];
        let seen = reduce(&life, &tasks, &[]);
        let got: Vec<_> = seen
            .drones
            .iter()
            .map(|s| (s.id.as_str(), s.task.as_deref(), s.ended_at))
            .collect();
        assert_eq!(
            got,
            [
                ("a", Some("cart totals"), Some(5000)),
                ("b", Some("run tests"), None)
            ]
        );
    }

    fn started(seq: i64, tool: &str, input: &Value, response: &Value) -> HookEvent {
        let mut event = event(
            seq,
            "PostToolUse",
            &json!({"tool_name": tool, "tool_input": input, "tool_response": response}),
        );
        event.received_at = seq * 1000;
        event
    }

    fn told(seq: i64, body: &str) -> HookEvent {
        let mut event = event(
            seq,
            "UserPromptSubmit",
            &json!({"prompt": format!("<task-notification>\n{body}\n</task-notification>")}),
        );
        event.received_at = seq * 1000;
        event
    }

    #[test]
    fn a_background_command_runs_until_its_notification_and_keeps_its_summary() {
        let start = started(
            1,
            "Bash",
            &json!({"command": "sleep 45; echo bgdone", "description": "Sleep then echo", "run_in_background": true}),
            &json!({"backgroundTaskId": "bi8svvtqk"}),
        );
        let running = background(std::slice::from_ref(&start), &[], None);
        assert_eq!(running.len(), 1);
        assert_eq!(running[0].source, DroneSource::Command);
        assert_eq!(running[0].task.as_deref(), Some("Sleep then echo"));
        assert_eq!(running[0].ended_at, None);

        let done = told(
            9,
            "<task-id>bi8svvtqk</task-id>\n<status>completed</status>\n<summary>Background command \"Sleep then echo\" completed (exit code 0)</summary>",
        );
        let ended = background(std::slice::from_ref(&start), &[done], None);
        assert_eq!(ended[0].ended_at, Some(9000));
        assert_eq!(ended[0].end, DroneEnd::Done);
        assert!(ended[0].last.as_deref().unwrap().contains("exit code 0"));

        let failed = told(
            9,
            "<task-id>bi8svvtqk</task-id>\n<status>completed</status>\n<summary>Background command \"x\" completed (exit code 2)</summary>",
        );
        assert_eq!(
            background(&[start], &[failed], None)[0].end,
            DroneEnd::Failed
        );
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
        let seen = background(
            std::slice::from_ref(&start),
            std::slice::from_ref(&tick),
            None,
        );
        assert_eq!(seen[0].source, DroneSource::Monitor);
        assert_eq!(seen[0].last.as_deref(), Some("mon-tick-2"));
        assert_eq!(seen[0].ended_at, None);
        let end = told(
            5,
            "<task-id>b2ogmzppt</task-id>\n<status>completed</status>\n<summary>Monitor \"Watch\" stream ended</summary>",
        );
        let seen = background(&[start], &[tick, end], None);
        assert_eq!(seen[0].ended_at, Some(5000));
        assert_eq!(seen[0].last.as_deref(), Some("mon-tick-2"));
    }

    #[test]
    fn a_stop_that_does_not_list_a_task_ends_it_and_a_subagents_commands_are_not_the_agents() {
        let start = started(
            1,
            "Bash",
            &json!({"command": "sleep 9", "run_in_background": true}),
            &json!({"backgroundTaskId": "t1"}),
        );
        let mut own = started(
            2,
            "Bash",
            &json!({"command": "sleep 9", "run_in_background": true}),
            &json!({"backgroundTaskId": "t2"}),
        );
        own.payload = own
            .payload
            .replace("{\"tool_name", "{\"agent_id\":\"a\",\"tool_name");
        let mut stop = event(
            5,
            "Stop",
            &json!({"background_tasks": [{"id": "t1", "status": "running"}]}),
        );
        stop.received_at = 5000;
        let seen = background(&[start.clone(), own.clone()], &[], Some(&stop));
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert_eq!(seen[0].ended_at, None);
        stop.payload = json!({"background_tasks": []}).to_string();
        let seen = background(&[start, own], &[], Some(&stop));
        assert_eq!(seen[0].ended_at, Some(5000));
    }

    #[test]
    fn a_failed_turn_holds_until_something_else_happens() {
        let failed = |seq| event(seq, "StopFailure", &json!({"error":"overloaded"}));
        let tool = |seq, payload| event(seq, "PreToolUse", &payload);
        let found = failure(&[event(1, "UserPromptSubmit", &json!({})), failed(2)], &[]);
        assert_eq!(
            found,
            Some(Failure {
                kind: Some("overloaded".to_owned()),
                at: 2000
            })
        );
        // A tool before it, or one of a subagent after it, changes nothing.
        let around = [
            tool(1, json!({"tool_name":"Bash"})),
            tool(3, json!({"tool_name":"Read","agent_id":"a"})),
        ];
        assert!(failure(&[failed(2)], &around).is_some());
        // A new prompt, a turn that ends well, a restart or a tool clear it.
        for after in ["UserPromptSubmit", "Stop", "SessionStart", "SessionEnd"] {
            let turns = [failed(1), event(2, after, &json!({}))];
            assert_eq!(failure(&turns, &[]), None, "{after}");
        }
        let after = [tool(3, json!({"tool_name":"Bash"}))];
        assert_eq!(failure(&[failed(2)], &after), None);
        // A subagent's failed turn is not the session's.
        let subagents = event(1, "StopFailure", &json!({"agent_id":"a"}));
        assert_eq!(failure(&[subagents], &[]), None);
    }

    #[test]
    fn the_tool_in_progress_is_the_main_threads_newest() {
        let tools = [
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
        ];
        assert_eq!(
            reduce(&[], &[], &tools).doing.as_deref(),
            Some("Bash: cargo test")
        );
    }

    #[test]
    fn the_model_and_the_last_prompt_are_kept() {
        let life = [
            event(1, "SessionStart", &json!({"model":"claude-haiku-4-5"})),
            event(2, "UserPromptSubmit", &json!({})),
        ];
        let seen = reduce(&life, &[], &[]);
        assert_eq!(seen.model.as_deref(), Some("claude-haiku-4-5"));
        assert_eq!(seen.prompted_at, Some(2000));
    }

    #[test]
    fn a_message_sent_says_to_whom_and_when_but_not_what() {
        let sends = [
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
        ];
        assert_eq!(
            sent(&sends),
            [Sent {
                to: "coord".to_owned(),
                at: 1000
            }]
        );
    }

    #[test]
    fn pane_variables_come_from_the_last_start_that_sent_them() {
        let store = Store::open_in_memory().unwrap();
        for (at, payload) in [
            (1, json!({"volee_pane":{"TMUX_PANE":"%1"}})),
            (2, json!({"volee_pane":{"REX_BLOCK":"block:2","PPID":"42"}})),
            (3, json!({"source":"compact"})),
        ] {
            store
                .append_hook_event(&volee_store::NewHookEvent {
                    received_at: at,
                    event: "SessionStart".into(),
                    session_id: Some("s".into()),
                    cwd: None,
                    payload: payload.to_string(),
                })
                .unwrap();
        }
        let variables = pane_variables(&store, "s");
        assert_eq!(
            variables.get("REX_BLOCK").map(String::as_str),
            Some("block:2")
        );
        assert_eq!(variables.get("PPID").map(String::as_str), Some("42"));
        assert_eq!(variables.len(), 2);
    }
}
