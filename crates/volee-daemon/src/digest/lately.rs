//! What the main thread of a session did last: its last tool calls, the commands it
//! waits for, and the failures it has not gone on from.
//!
//! A command in front has two witnesses. The hooks say which one was asked and how it
//! ended; only the process table proves that it runs ([`crate::ui::programs`]), because
//! nothing tells when the person answered the question that held it.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_proto::ui::{CALLS, Did, Drone, DroneEnd, DroneSource, How};

use super::{exit_code, text, words};

/// A command in front that ended well sooner than this is not listed: it was never shown.
pub(super) const SHOWN_MS: i64 = 3_000;

/// A tool call of the main thread.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Called {
    /// Its `tool_use_id`.
    id: Option<String>,
    at: i64,
    what: String,
    failed: bool,
    code: Option<i32>,
}

/// A command the agent waits for, or waited for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Front {
    /// Its `tool_use_id`.
    pub(crate) id: String,
    pub(crate) name: String,
    /// The whole command, while it may run: its process is known by it.
    pub(crate) command: Option<String>,
    pub(crate) at: i64,
    /// Whether the person was asked first: when it began is not known then.
    asked: bool,
    ended_at: Option<i64>,
    how: Option<How>,
    code: Option<i32>,
}

/// Part of [`super::Digest`], and stored with it: a field is only added.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Lately {
    calls: Vec<Called>,
    fronts: Vec<Front>,
    /// What failed since the agent last launched something, or ended a turn.
    stays: Vec<String>,
}

/// Whether a call launches something: what failed before it is behind the agent.
fn launches(tool: &str) -> bool {
    matches!(tool, "Bash" | "PowerShell" | "Agent" | "Task" | "Monitor")
}

/// The number after `"duration_ms":`, which Claude Code gives without the time the
/// person took to answer.
fn lasted(payload: &str) -> Option<i64> {
    let (_, after) = payload.rsplit_once("\"duration_ms\":")?;
    let digits = after.trim_start();
    let end = digits.find(|c: char| !c.is_ascii_digit());
    digits[..end.unwrap_or(digits.len())].parse().ok()
}

impl Lately {
    /// Its last tool calls, the oldest first.
    pub(crate) fn did(&self) -> Vec<Did> {
        let calls = self.calls.iter().map(|call| Did {
            at: call.at,
            what: call.what.clone(),
            failed: call.failed,
            code: call.code,
        });
        calls.collect()
    }

    /// The commands in front that nothing ended yet: one may still be held by a
    /// question, or never have run.
    pub(crate) fn open(&self) -> impl Iterator<Item = &Front> {
        self.fronts.iter().filter(|front| front.ended_at.is_none())
    }

    /// Whether `id` is a command in front whose end nobody told: it is open, or the turn
    /// went on without it. `esc` sends no hook (measured with Claude Code 2.1.358).
    pub(crate) fn nobody_said(&self, id: &str) -> bool {
        let of_id = self.fronts.iter().find(|front| front.id == id);
        of_id.is_some_and(|front| front.how.is_none_or(|how| how == How::Unknown))
    }

    /// Whether `id` failed and the agent has not gone on since.
    pub(super) fn stays(&self, id: &str) -> bool {
        self.stays.iter().any(|one| one == id)
    }

    /// The commands in front that ended and lasted long enough to be shown, and those
    /// that failed. When one
    /// nobody told the end of stopped is not known here: only the process table saw it
    /// ([`crate::ui::programs::wait`]).
    pub(super) fn ended(&self) -> impl Iterator<Item = Drone> {
        let over = self
            .fronts
            .iter()
            .filter(|front| front.how != Some(How::Unknown))
            // A failure is listed however short it was: it is what the person looks for.
            .filter(|front| {
                let shown = |end: i64| end - front.at >= SHOWN_MS;
                front.ended_at.is_some_and(shown) || front.how == Some(How::Failed)
            });
        over.map(|front| Drone {
            ended_at: front.ended_at,
            how: front.how,
            code: front.code,
            end: match front.how {
                Some(How::Failed) => DroneEnd::Failed,
                _ => DroneEnd::Done,
            },
            stays: self.stays(&front.id),
            ..front.drone()
        })
    }

    pub(super) fn called(&mut self, tool: &str, input: Option<&Value>, id: Option<&str>, at: i64) {
        let known = |id: &str| {
            let of_call = self.calls.iter().any(|call| call.id.as_deref() == Some(id));
            of_call || self.fronts.iter().any(|front| front.id == id)
        };
        // The same event, sent twice.
        if id.is_some_and(known) {
            return;
        }
        if launches(tool) {
            self.stays.clear();
        }
        self.calls.push(Called {
            id: id.map(str::to_owned),
            at,
            what: words::did(tool, input),
            ..Called::default()
        });
        let old = self.calls.len().saturating_sub(CALLS);
        self.calls.drain(..old);
        let (Some(id), Some(input), "Bash") = (id, input, tool) else {
            return;
        };
        let behind = input.get("run_in_background").and_then(Value::as_bool) == Some(true);
        if let Some(command) = text(input, "command").filter(|_| !behind) {
            super::make_room(&mut self.fronts);
            self.fronts.push(Front {
                id: id.to_owned(),
                name: words::name_of(input),
                command: Some(command.to_owned()),
                at,
                ..Front::default()
            });
        }
    }

    /// The person is asked whether `command` may run.
    pub(super) fn asked(&mut self, command: Option<&str>) {
        for front in &mut self.fronts {
            front.asked |= front.command.is_some() && front.command.as_deref() == command;
        }
    }

    /// A call was refused: it never ran.
    pub(super) fn denied(&mut self, id: Option<&str>, command: Option<&str>) {
        self.fronts.retain(|front| {
            let same = match id {
                Some(id) => front.id == id,
                None => front.command.as_deref() == command,
            };
            front.ended_at.is_some() || !same
        });
    }

    /// A tool ended. Its answer can be long: it is only searched for the ids of the
    /// commands in front that still run, there is seldom one.
    pub(super) fn finished(&mut self, payload: &str, at: i64) {
        let open = self.fronts.iter_mut().filter(|f| f.ended_at.is_none());
        let mut ours = open.filter(|front| payload.contains(&format!("\"{}\"", front.id)));
        if let Some(front) = ours.next() {
            // In a text of the answer, the quotes would be escaped.
            let cut = payload.contains("\"interrupted\":true");
            let how = if cut { How::Stopped } else { How::Done };
            front.end(at, how, None, lasted(payload));
        }
    }

    /// The command goes on in the background, under another id.
    pub(super) fn left_behind(&mut self, id: Option<&str>) {
        self.fronts.retain(|front| Some(front.id.as_str()) != id);
    }

    /// A tool failed, or the person cut it.
    pub(super) fn failed(&mut self, payload: &Value, at: i64) {
        let Some(id) = text(payload, "tool_use_id") else {
            return;
        };
        let cut = payload.get("is_interrupt").and_then(Value::as_bool) == Some(true);
        let first = text(payload, "error").and_then(|error| error.trim().lines().next());
        let code = first
            .filter(|_| !cut)
            .and_then(|line| exit_code(&line.to_lowercase()));
        let calls = self.calls.iter_mut();
        for call in calls.filter(|call| call.id.as_deref() == Some(id)) {
            (call.failed, call.code) = (!cut, code);
        }
        let mut open = self.fronts.iter_mut().filter(|f| f.ended_at.is_none());
        if let Some(front) = open.find(|front| front.id == id) {
            let how = if cut { How::Stopped } else { How::Failed };
            let lasted = payload.get("duration_ms").and_then(Value::as_i64);
            front.end(at, how, code, lasted);
            self.told(id, how);
        }
    }

    /// Something said how `id` ended.
    pub(super) fn told(&mut self, id: &str, how: How) {
        self.stays.retain(|one| one != id);
        if how == How::Failed {
            super::make_room(&mut self.stays);
            self.stays.push(id.to_owned());
        }
    }

    /// `id` starts, perhaps again.
    pub(super) fn starts(&mut self, id: &str) {
        self.stays.retain(|one| one != id);
    }

    /// The turn is over: nothing runs in front any more, and what failed was seen.
    pub(super) fn settle(&mut self, at: i64) {
        self.stays.clear();
        for front in &mut self.fronts {
            if front.ended_at.is_none() {
                front.end(at, How::Unknown, None, None);
            }
        }
    }
}

impl Front {
    fn end(&mut self, at: i64, how: How, code: Option<i32>, lasted: Option<i64>) {
        self.ended_at = Some(at);
        (self.how, self.code) = (Some(how), code);
        match lasted {
            Some(lasted) => self.at = at - lasted,
            // The time the person took would be counted: it is left out.
            None if self.asked => self.at = at,
            None => {}
        }
        // It may hold a secret, and nobody needs it any more.
        self.command = None;
    }

    /// Its line under the agent, while it runs.
    pub(crate) fn drone(&self) -> Drone {
        Drone {
            id: self.id.clone(),
            kind: "bash".to_owned(),
            // An older interface shows only this.
            task: Some(self.name.clone()),
            name: Some(self.name.clone()),
            source: DroneSource::Command,
            front: true,
            started_at: self.at,
            ..Drone::default()
        }
    }
}
