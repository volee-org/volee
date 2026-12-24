//! The way the daemon read a session before it kept a summary: every event
//! of it, at each question. It is what the summary must equal.

use super::*;

const WINDOW: usize = usize::MAX;
const TOOLS: usize = usize::MAX;
const TURNS: usize = usize::MAX;

/// What the interface showed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    pub(super) drones: Vec<Drone>,
    pub(super) doing: Option<String>,
    pub(super) model: Option<String>,
    pub(super) prompted_at: Option<i64>,
    pub(super) sent: Vec<Sent>,
    pub(super) failed: Option<Failure>,
}

/// What the events of one session say, read as a whole.
pub(super) fn read(events: &[HookEvent]) -> Seen {
    let named = |names: &[&str], containing: &str, limit: usize| {
        let mut found: Vec<HookEvent> = events
            .iter()
            .filter(|e| names.contains(&e.event.as_str()) && e.payload.contains(containing))
            .cloned()
            .collect();
        found.drain(..found.len().saturating_sub(limit));
        found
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

fn payload(event: &HookEvent) -> Value {
    serde_json::from_str(&event.payload).unwrap_or(Value::Null)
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

/// What the agents view read.
pub(super) fn facts(events: &[HookEvent]) -> HookFacts {
    let mut activity = Activity::default();
    for event in events {
        let payload = payload(event);
        match classify_hook(&event.event, text(&payload, "notification_type")) {
            HookKind::Activity => activity.last_activity_at = Some(event.received_at),
            HookKind::Completion => activity.last_stop_at = Some(event.received_at),
            HookKind::Other => {}
        }
    }
    HookFacts {
        events: events.len() as u64,
        last_event: events.last().map(|event| event.event.clone()),
        last_event_at: events.last().map(|event| event.received_at),
        activity,
    }
}

/// What the reports read: the last end of a turn, the newest sign of life, the
/// newest prompt and the newest message to another agent.
pub(super) type Turns = (
    Option<Ended>,
    Option<(i64, i64)>,
    Option<i64>,
    Option<Wrote>,
);

pub(super) fn turns(events: &[HookEvent]) -> Turns {
    let newest = |names: &[&str], tool: Option<&str>| {
        events.iter().rev().find_map(|event| {
            let value = payload(event);
            (names.contains(&event.event.as_str())
                && value.get("agent_id").is_none_or(Value::is_null)
                && tool.is_none_or(|tool| text(&value, "tool_name") == Some(tool)))
            .then_some((event, value))
        })
    };
    let ended = newest(&["Stop", "StopFailure"], None).map(|(event, value)| {
        let said = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Ended {
            seq: event.seq,
            at: event.received_at,
            words: said("last_assistant_message"),
            background: value
                .get("background_tasks")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
            error: (event.event == "StopFailure")
                .then(|| said("error").unwrap_or_else(|| "unknown".to_owned())),
        }
    });
    let active = newest(&["UserPromptSubmit", "PreToolUse", "PostToolUse"], None)
        .map(|(event, _)| (event.seq, event.received_at));
    let prompted = newest(&["UserPromptSubmit"], None).map(|(event, _)| event.received_at);
    let wrote = newest(&["PreToolUse"], Some("SendMessage")).and_then(|(event, value)| {
        let input = value.get("tool_input")?;
        let said = |key: &str| input.get(key).and_then(Value::as_str);
        Some(Wrote {
            seq: event.seq,
            to: said("to")?.to_owned(),
            words: said("message").or_else(|| said("summary"))?.to_owned(),
            at: event.received_at,
        })
    });
    (ended, active, prompted, wrote)
}
