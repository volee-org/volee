//! The way the daemon read a session before it kept a summary: every event
//! of it, at each question. It is what the summary must equal.

use std::collections::BTreeMap;

use serde_json::json;
use volee_proto::ui::Did;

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
    pub(super) did: Vec<Did>,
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
    let ended = named(&["PostToolUse"], "\"TaskStop\"", WINDOW);
    let mut life = life;
    life.extend(ended.iter().cloned());
    life.sort_by_key(|event| event.seq);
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
        let mut notes = named(&["UserPromptSubmit"], "<task-notification>", WINDOW);
        notes.extend(ended);
        notes.sort_by_key(|event| event.seq);
        let stops = named(&["Stop"], "\"background_tasks\"", WINDOW);
        seen.drones.extend(background(&starts, &notes, &stops));
    }
    seen.did = did(events);
    seen.drones.extend(in_front(events));
    seen.drones.sort_by_key(|drone| drone.started_at);
    // What failed, unless the agent launched something or ended its turn since.
    for drone in &mut seen.drones {
        let told = events.iter().rposition(|event| {
            let failed = event.event == "PostToolUseFailure" && id_of(event) == drone.id;
            let noted = text(&payload(event), "prompt").and_then(notice);
            failed || noted.is_some_and(|note| note.id == drone.id && note.status.is_some())
        });
        let since = |at: usize| {
            events[at + 1..].iter().any(|event| {
                let tool = payload(event);
                let tool = text(&tool, "tool_name");
                let launch = matches!(tool, Some("Bash" | "Agent" | "Task" | "Monitor"));
                let again = event.event == "SubagentStart"
                    && text(&payload(event), "agent_id") == Some(&drone.id);
                of_main(event) && (event.event == "PreToolUse" && launch || settles(event)) || again
            })
        };
        drone.stays = drone.how == Some(How::Failed) && told.is_some_and(|at| !since(at));
    }
    seen
}

fn of_main(event: &HookEvent) -> bool {
    payload(event).get("agent_id").is_none()
}

fn id_of(event: &HookEvent) -> String {
    text(&payload(event), "tool_use_id")
        .unwrap_or_default()
        .to_owned()
}

/// Whether nothing runs in front after `event`.
fn settles(event: &HookEvent) -> bool {
    let payload = payload(event);
    match event.event.as_str() {
        "Stop" | "StopFailure" | "SessionEnd" => true,
        "SessionStart" => text(&payload, "source") != Some("compact"),
        "Notification" => text(&payload, "notification_type") == Some("idle_prompt"),
        _ => false,
    }
}

fn did(events: &[HookEvent]) -> Vec<Did> {
    let calls = events
        .iter()
        .filter(|event| event.event == "PreToolUse" && of_main(event));
    let mut all: Vec<Did> = calls
        .map(|event| {
            let payload = payload(event);
            let broke = events.iter().rfind(|end| {
                end.seq > event.seq
                    && end.event == "PostToolUseFailure"
                    && of_main(end)
                    && !id_of(event).is_empty()
                    && id_of(end) == id_of(event)
            });
            let cut = broke.is_some_and(tests::cut);
            Did {
                at: event.received_at,
                what: words::did(
                    text(&payload, "tool_name").unwrap(),
                    payload.get("tool_input"),
                ),
                failed: broke.is_some() && !cut,
                code: broke.filter(|_| !cut).map(|_| 7),
            }
        })
        .collect();
    all.drain(..all.len().saturating_sub(5));
    all
}

/// The commands in front that ended and were long enough to be shown, or failed: each looks for
/// the first event after it that ends it.
fn in_front(events: &[HookEvent]) -> Vec<Drone> {
    let mut found = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let start = payload(event);
        let id = id_of(event);
        let input = start.get("tool_input");
        let behind = input.and_then(|input| input.get("run_in_background")?.as_bool());
        if event.event != "PreToolUse"
            || !of_main(event)
            || text(&start, "tool_name") != Some("Bash")
            || behind == Some(true)
        {
            continue;
        }
        let command = input.and_then(|input| text(input, "command"));
        let mut asked = false;
        for end in &events[index + 1..] {
            let said = payload(end);
            let same = said
                .get("tool_input")
                .and_then(|input| text(input, "command"))
                == command;
            let ours = id_of(end) == id;
            if end.event == "PermissionRequest" && of_main(end) {
                asked |= same;
                continue;
            }
            if end.event == "PermissionDenied" && of_main(end) && same {
                break;
            }
            let (how, code) = match end.event.as_str() {
                "PostToolUse"
                    if ours && end.payload.contains("backgroundTaskId") && of_main(end) =>
                {
                    break;
                }
                "PostToolUse" if ours => {
                    let cut = said.pointer("/tool_response/interrupted") == Some(&json!(true));
                    (if cut { How::Stopped } else { How::Done }, None)
                }
                "PostToolUseFailure" if ours && of_main(end) => {
                    if tests::cut(end) {
                        (How::Stopped, None)
                    } else {
                        (How::Failed, Some(7))
                    }
                }
                // Nobody told its end: only the process table knows of it.
                _ if of_main(end) && settles(end) => break,
                _ => continue,
            };
            let lasted = said.get("duration_ms").and_then(Value::as_i64);
            let began = lasted.map(|lasted| end.received_at - lasted);
            let began = began.or((!asked).then_some(event.received_at));
            // When the person was asked first, when it began is not known.
            let began = began.unwrap_or(end.received_at);
            if end.received_at - began < 3000 && how != How::Failed {
                break;
            }
            let name = command.map(str::to_owned);
            found.push(Drone {
                id,
                kind: "bash".to_owned(),
                task: name.clone(),
                name,
                source: DroneSource::Command,
                front: true,
                started_at: began,
                ended_at: Some(end.received_at),
                how: Some(how),
                code,
                end: if how == How::Failed {
                    DroneEnd::Failed
                } else {
                    DroneEnd::Done
                },
                ..Drone::default()
            });
            break;
        }
    }
    found
}

/// The background commands and monitors the tool calls in `starts` started,
/// and where each stands. `notes` are the task notifications, `stop` the
/// newest `Stop`, which lists what still ran when the turn ended; all oldest
/// first.
/// What an event says of a task: a notification, or the agent that stops it.
fn said_of(event: &HookEvent) -> Option<Notice> {
    let payload = payload(event);
    text(&payload, "prompt")
        .and_then(notice)
        .or_else(|| stopped(&payload))
}

fn background(starts: &[HookEvent], notes: &[HookEvent], stops: &[HookEvent]) -> Vec<Drone> {
    let mut began: BTreeMap<String, i64> = BTreeMap::new();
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
        began.insert(id.to_owned(), event.seq);
        drones.push(Drone {
            id: id.to_owned(),
            kind: kind.to_owned(),
            task: what.map(line),
            name: Some(words::name_of(input)),
            source,
            command: text(input, "command").map(str::to_owned),
            started_at: event.received_at,
            ..Drone::default()
        });
    }
    for event in notes {
        let Some(note) = said_of(event) else {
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
            (drone.how, drone.code) = (Some(told(&note)), code_of(&note));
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
    // A turn that ended lists what still runs: a task it does not list and that began
    // before is over, since the first of the last turns that all leave it out.
    for drone in drones.iter_mut().filter(|drone| drone.ended_at.is_none()) {
        for stop in stops.iter().rev() {
            let payload = payload(stop);
            let listed = payload.get("background_tasks").and_then(Value::as_array);
            let mut listed = listed.into_iter().flatten();
            if drone.started_at >= stop.received_at
                || listed.any(|task| text(task, "id") == Some(&drone.id))
            {
                break;
            }
            (drone.ended_at, drone.how) = (Some(stop.received_at), Some(How::Unknown));
            // Those before the last one heard of when it began do not count.
            if stop.seq < began[&drone.id] {
                break;
            }
        }
    }
    drones
}

fn code_of(note: &Notice) -> Option<i32> {
    let code = note.summary.as_deref().and_then(exit_code);
    code.filter(|code| *code >= 0 || note.status.as_deref() != Some("completed"))
}

fn told(note: &Notice) -> How {
    match note.status.as_deref() {
        Some("completed") if note.summary.as_deref().and_then(exit_code) == Some(-1) => {
            How::Unknown
        }
        Some("completed") if matches!(code_of(note), None | Some(0)) => How::Done,
        Some("completed") => How::Failed,
        _ => How::Stopped,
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
            "UserPromptSubmit" | "PostToolUse" => {
                if event.event == "UserPromptSubmit" {
                    seen.prompted_at = Some(event.received_at);
                }
                let note = said_of(event);
                let note = note.filter(|note| note.status.is_some());
                if let Some(note) = note
                    && let Some(one) = seen.drones.iter_mut().find(|s| s.id == note.id)
                {
                    one.ended_at.get_or_insert(event.received_at);
                    (one.how, one.code) = (Some(told(&note)), code_of(&note));
                    one.end = if one.how == Some(How::Failed) {
                        DroneEnd::Failed
                    } else {
                        DroneEnd::Done
                    };
                }
            }
            "SessionEnd" => {
                for subagent in &mut seen.drones {
                    if subagent.ended_at.is_none() {
                        subagent.ended_at = Some(event.received_at);
                        subagent.how = Some(How::Unknown);
                    }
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
                    name: call.clone(),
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
                    if subagent.how.is_none_or(|how| how == How::Unknown) {
                        subagent.how = Some(How::Done);
                    }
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
        Some(doing(tool, input))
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
