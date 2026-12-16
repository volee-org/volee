//! What a session's stored hook events say beyond its state: its subagents,
//! the tool in progress, its model and its pane variables.

use std::collections::BTreeMap;

use serde_json::Value;
use volee_proto::ui::{Sent, Subagent};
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
    pub(super) subagents: Vec<Subagent>,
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
    Seen {
        sent: sent(&sends),
        failed: failure(&turns, &tools),
        ..reduce(&life, &tasks, &tools)
    }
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
                for subagent in &mut seen.subagents {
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
                seen.subagents.retain(|subagent| subagent.id != id);
                seen.subagents.push(Subagent {
                    id: id.to_owned(),
                    kind,
                    task: call,
                    started_at: event.received_at,
                    ended_at: None,
                });
            }
            "SubagentStop" => {
                let Some(id) = text(&payload, "agent_id") else {
                    continue;
                };
                // A stop without a start is one of Claude Code's own agents.
                if let Some(subagent) = seen.subagents.iter_mut().find(|s| s.id == id) {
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
            .subagents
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
