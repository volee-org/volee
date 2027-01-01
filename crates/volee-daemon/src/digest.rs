//! What the hook events of a session say, kept as one summary per session.
//!
//! Every reader of the daemon (the agents view, the interface, the reports, the
//! descriptions) asks the same summary, which takes each event once, in the
//! order they were stored: reading a session costs what is new, not what is
//! there. Its state is what a full reading of the events gives, whatever
//! order they came in (a notification before the start it tells of, a stop
//! before a tool call): the tests compare the two.
//!
//! A summary lives in memory and is made again from the events after a
//! restart. When old events are erased ([`crate::history`]), it is stored
//! first with the number of the last event it took, so that a session that
//! has been idle for months still says what it said.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_core::finished::{Activity, HookKind, classify_hook};
use volee_proto::methods::HookFacts;
use volee_proto::ui::{Drone, DroneEnd, DroneSource, How, Sent};
use volee_store::{HookEvent, Store, StoreError};

use crate::waits::{self, Asked, Opener};

pub(crate) mod lately;
pub(crate) mod weight;
pub(crate) mod words;

/// How many of the newest messages sent are kept.
const SENDS: usize = 5;
/// How many subagents, background tasks, notifications of tasks not started
/// yet and calls not answered by a start are kept, the oldest forgotten first.
const KEPT: usize = 100;
/// The longest line kept of a tool call or a task.
const LINE: usize = 160;
/// How many of a session's first prompts are looked at for its first request.
const FIRST_PROMPTS: u32 = 8;
/// How much of a request is kept.
pub(crate) const REQUEST: usize = 8_000;

/// The newest event of a session.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Last {
    pub(crate) event: String,
    pub(crate) at: i64,
    pub(crate) cwd: Option<String>,
}

/// A turn Claude Code ended with `StopFailure`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Failure {
    /// What Claude Code calls the error, such as `overloaded`.
    pub(crate) kind: Option<String>,
    pub(crate) at: i64,
}

/// A message sent with `SendMessage`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Wrote {
    pub(crate) seq: i64,
    pub(crate) to: String,
    pub(crate) words: String,
    pub(crate) at: i64,
}

/// More directories than this are not noted.
const PLACES_MAX: usize = 50;

/// The end of a turn of the session itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Ended {
    pub(crate) seq: i64,
    pub(crate) at: i64,
    /// `last_assistant_message`.
    pub(crate) words: Option<String>,
    /// How many background tasks still ran.
    pub(crate) background: usize,
    /// The turn ended in an error, and which.
    pub(crate) error: Option<String>,
}

/// The end of a session's process.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Left {
    pub(crate) at: i64,
    /// Why, in Claude Code's words, such as `prompt_input_exit`.
    pub(crate) reason: Option<String>,
}

/// How many ends are kept.
const CUTS: usize = 8;

/// A subagent asked for and not started yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Call {
    kind: Option<String>,
    task: String,
}

/// A subagent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Subagent {
    id: String,
    kind: String,
    task: Option<String>,
    started_at: i64,
    ended_at: Option<i64>,
    /// How it ended. `None` in a summary an older volee kept: nothing noted it.
    #[serde(default)]
    how: Option<How>,
    #[serde(default)]
    code: Option<i32>,
}

/// A background command or a monitor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Task {
    id: String,
    monitor: bool,
    what: Option<String>,
    /// Its clear name. `None` in a summary an older volee kept.
    #[serde(default)]
    name: Option<String>,
    command: Option<String>,
    /// The file Claude Code said it writes to, as the event gave it (ADR 0074).
    /// `None` for a monitor, and in a summary an older volee kept.
    #[serde(default)]
    output: Option<String>,
    started_at: i64,
    /// The end of the first turn that did not list it, when none has listed it since.
    #[serde(default)]
    gone_at: Option<i64>,
}

/// What the notifications said of a background task so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Note {
    id: String,
    last: Option<String>,
    ended_at: Option<i64>,
    failed: bool,
    /// `None` in a summary an older volee kept.
    how: Option<How>,
    code: Option<i32>,
}

/// The newest list of what still ran when a turn ended.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct StillRunning {
    at: i64,
    ids: Vec<String>,
}

/// A setting a hook said, and when.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Said {
    pub(crate) value: String,
    pub(crate) at: i64,
}

/// The settings of a session, as its own hooks say them. Not every hook says
/// every one: a prompt says the permission mode only.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct RunsWith {
    /// The full name of its model.
    pub(crate) model: Option<Said>,
    pub(crate) effort: Option<Said>,
    /// The permission mode. Claude Code calls `manual` `default` there.
    pub(crate) mode: Option<Said>,
}

impl RunsWith {
    fn take(&mut self, event: &HookEvent, payload: &Value) {
        // A start says a model that no turn proved, and a failed turn proves none.
        if !matches!(
            event.event.as_str(),
            "UserPromptSubmit" | "PreToolUse" | "Stop"
        ) {
            return;
        }
        let at = event.received_at;
        let note = |said: &mut Option<Said>, value: Option<&str>| {
            if let Some(value) = value {
                let value = value.to_owned();
                *said = Some(Said { value, at });
            }
        };
        note(&mut self.model, text(payload, "model"));
        let effort = payload.pointer("/effort/level").and_then(Value::as_str);
        note(&mut self.effort, effort);
        let mode = text(payload, "permission_mode");
        let mode = mode.map(|mode| if mode == "default" { "manual" } else { mode });
        note(&mut self.mode, mode);
    }
}

/// The summary of one session. Its shape is stored: a field is only added,
/// with a default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)] // Independent facts of one session.
pub(crate) struct Digest {
    /// While an event is taken: whether the daemon proved that the request
    /// it carries was relayed for the person ([`Digest::take_proven`]). Never
    /// stored, and false between two events.
    #[serde(skip)]
    relay_proven: bool,
    /// The number of the last event it took.
    pub(crate) upto: i64,
    /// How many events it took.
    pub(crate) events: u64,
    /// When the first event was received.
    pub(crate) first_at: Option<i64>,
    pub(crate) last: Option<Last>,
    /// Where the session was at its last event other than a start: one that
    /// is resumed from elsewhere starts there, and works where it worked.
    pub(crate) worked_in: Option<String>,
    /// Every directory it was at then. `None` when that is not known: a
    /// summary stored before this was noted, or too many of them.
    pub(crate) worked_at: Option<BTreeSet<String>>,
    pub(crate) activity: Activity,
    /// The pane variables of the last start that sent some.
    pub(crate) pane: BTreeMap<String, String>,
    /// When that start was: its program, `PPID` there, ran by then.
    pub(crate) pane_at: Option<i64>,
    /// The folder Claude Code gave it for its temporary files, as its last start
    /// said it; `None` when that start said none.
    pub(crate) job_dir: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) prompted_at: Option<i64>,
    /// The newest tool call of the main thread.
    pub(crate) doing: Option<String>,
    /// What the agent says that call is for, when it is a command.
    pub(crate) doing_for: Option<String>,
    /// Its last tool calls, the commands it waits for and what failed.
    pub(crate) lately: lately::Lately,
    /// The turn that ended in an error, while nothing happened since.
    pub(crate) failed: Option<Failure>,
    pub(crate) sent: Vec<Sent>,
    /// The last turn that ended.
    pub(crate) ended: Option<Ended>,
    /// What the newest of its last turns that said something said, for a card.
    pub(crate) told: Option<String>,
    /// How many turns ended since without saying anything.
    told_ago: u32,
    /// The `SessionEnd` it said, while it did not start again.
    pub(crate) left: Option<Left>,
    /// Whether an end of its last start would be in `left`: not in a summary
    /// an older volee kept, which does not say it.
    pub(crate) tells_ends: bool,
    /// When its last ends that were not the person's word were, the newest
    /// last: they still tell of the others that ended then once it runs again.
    pub(crate) cuts: Vec<i64>,
    /// Where its last start was.
    pub(crate) started_in: Option<String>,
    /// Where its first start volee knows of was: started again elsewhere, it may
    /// have left work there.
    pub(crate) first_started_in: Option<String>,
    /// The effort of its last turn.
    pub(crate) effort: Option<String>,
    /// What its last hook said it runs with.
    pub(crate) runs_with: RunsWith,
    /// The newest prompt or tool call: its number and time.
    pub(crate) active: Option<(i64, i64)>,
    /// The newest prompt of the session itself, not of a subagent.
    pub(crate) prompted: Option<i64>,
    /// Its newest message to another agent.
    pub(crate) wrote: Option<Wrote>,
    /// The first request among its first prompts.
    pub(crate) first_request: Option<String>,
    /// Nobody knows who wrote that first request: a text that starts with a
    /// tag volee does not list, or a relay nothing proved.
    pub(crate) first_request_unknown: bool,
    /// Its newest request long enough to be a brief.
    pub(crate) brief: Option<String>,
    /// It asked to edit a file, itself or a subagent of it.
    pub(crate) edits: bool,
    /// When the person last spoke to it: a prompt of theirs, or an answer to a
    /// question of its question tool.
    pub(crate) person_at: Option<i64>,
    /// Its last words say that it waits for the person (ADR 0065).
    pub(crate) waits: Option<waits::Said>,
    /// The question of its question tool that nothing answered.
    pub(crate) asked: Option<Asked>,
    /// What its hooks say of the weight of its conversation (ADR 0079).
    pub(crate) weight: weight::Weight,
    /// Who started the turn that runs, or the last one.
    opened_by: Opener,
    /// Whether that turn runs.
    in_turn: bool,
    /// When it was heard, and the name of the agent when one started it.
    turn_at: i64,
    turn_of: Option<String>,
    /// The person spoke, and no turn ended since.
    spoke: Option<Opener>,
    /// Somebody else spoke after that: the person cut the turn that answered them,
    /// or it failed. The one that runs speaks to them too.
    owed: Option<Opener>,
    /// The questions that turn sent to other agents.
    asked_agents: Vec<String>,
    /// When the last turn each agent started began, once it ended.
    heeded: BTreeMap<String, i64>,
    prompts: u32,
    calls: Vec<Call>,
    subagents: Vec<Subagent>,
    tasks: Vec<Task>,
    notes: Vec<Note>,
    running: Option<StillRunning>,
}

impl Digest {
    /// The ids the newest `Stop` that gave a list said still ran (ADR 0080).
    pub(crate) fn left_running(&self) -> Option<&[String]> {
        self.running.as_ref().map(|running| running.ids.as_slice())
    }

    /// What it said last, for a card. A summary an older volee kept has only its
    /// last words.
    pub(crate) fn last_said(&self) -> Option<String> {
        let words = || self.ended.as_ref()?.words.as_deref();
        self.told.clone().or_else(|| crate::said::said(words()?))
    }

    /// The program its last start ran in, when its hook said it.
    pub(crate) fn program(&self) -> Option<u32> {
        self.pane.get("PPID")?.parse().ok()
    }

    /// When the last turn that the agent `name` started, and that ended, began.
    pub(crate) fn heeded(&self, name: &str) -> Option<i64> {
        self.heeded.get(name).copied()
    }

    /// When the turn that runs, or the last one, began.
    pub(crate) fn turn_began(&self) -> i64 {
        self.turn_at
    }

    /// Whether the session only started: no turn is its own yet.
    pub(crate) fn is_untouched(&self) -> bool {
        self.prompts == 0
            && self.ended.is_none()
            && self.active.is_none()
            && self.asked.is_none()
            && self.person_at.is_none()
    }

    fn note_place(&mut self, cwd: Option<&str>) {
        let known = self.worked_at.take().zip(cwd);
        self.worked_at = known.and_then(|(mut places, cwd)| {
            if !places.contains(cwd) {
                places.insert(cwd.to_owned());
            }
            (places.len() <= PLACES_MAX).then_some(places)
        });
    }

    /// Takes the next event of the session, a prompt that is a request volee
    /// relayed for the person included: `proven` says that the daemon stored
    /// that message for this session ([`crate::spoken`]).
    pub(crate) fn take_proven(&mut self, event: &HookEvent, proven: bool) {
        self.relay_proven = proven;
        self.take(event);
        self.relay_proven = false;
    }

    /// Takes the next event of the session. A request that says volee
    /// relayed it for the person is nobody's here: see [`Self::take_proven`].
    pub(crate) fn take(&mut self, event: &HookEvent) {
        if self.events == 0 {
            self.worked_at = Some(BTreeSet::new());
            self.tells_ends = true;
        }
        self.upto = event.seq;
        self.events += 1;
        let at = event.received_at;
        self.first_at = Some(self.first_at.map_or(at, |first| first.min(at)));
        self.last = Some(Last {
            event: event.event.clone(),
            at,
            cwd: event.cwd.clone(),
        });
        if event.event != "SessionStart" {
            self.worked_in.clone_from(&event.cwd);
            self.note_place(event.cwd.as_deref());
        }
        let payload = if worth_reading(event) {
            serde_json::from_str(&event.payload).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let notification = text(&payload, "notification_type");
        match classify_hook(&event.event, notification) {
            HookKind::Activity => self.activity.last_activity_at = Some(at),
            HookKind::Completion => self.activity.last_stop_at = Some(at),
            HookKind::Other => {}
        }
        // A subagent's hooks carry the session's id and its own.
        let main = payload.get("agent_id").is_none_or(Value::is_null);
        if matches!(
            event.event.as_str(),
            "SessionStart" | "UserPromptSubmit" | "PreToolUse"
        ) {
            self.left = None;
            self.tells_ends = true;
        }
        match event.event.as_str() {
            "SessionStart" => {
                // Woken by Claude Code's background service, a session of a
                // worktree says that it starts in its repository.
                let inside = self.started_in.as_deref().zip(event.cwd.as_deref());
                let inside = inside.is_some_and(|(was, now)| Path::new(was).starts_with(now));
                let source = text(&payload, "source");
                // The same conversation goes on, wherever its last command was.
                let goes_on =
                    self.started_in.is_some() && matches!(source, Some("compact" | "clear"));
                if self.first_started_in.is_none() {
                    let first = self.started_in.as_ref().or(event.cwd.as_ref());
                    self.first_started_in = first.cloned();
                }
                if !(goes_on || inside && source == Some("resume")) {
                    self.started_in.clone_from(&event.cwd);
                }
                self.start(&payload, at);
            }
            "SessionEnd" => {
                let reason = text(&payload, "reason").map(str::to_owned);
                if !crate::again::on_purpose(reason.as_deref()) {
                    self.cuts.push(at);
                    let old = self.cuts.len().saturating_sub(CUTS);
                    self.cuts.drain(..old);
                }
                self.left = Some(Left { at, reason });
                for subagent in &mut self.subagents {
                    if subagent.ended_at.is_none() {
                        (subagent.ended_at, subagent.how) = (Some(at), Some(How::Unknown));
                    }
                }
            }
            "UserPromptSubmit" => self.prompt(&payload, main, at),
            "PreToolUse" => self.tool(&payload, main, event.seq, at),
            "PostToolUse" => self.answered(&payload, main, at),
            "SubagentStart" => self.subagent(&payload, at),
            "SubagentStop" => {
                // A stop without a start is one of Claude Code's own agents.
                if let Some(id) = text(&payload, "agent_id")
                    && let Some(subagent) = self.subagents.iter_mut().find(|s| s.id == id)
                {
                    subagent.ended_at = Some(at);
                    // A notification says more.
                    if matches!(subagent.how, None | Some(How::Unknown)) {
                        subagent.how = Some(How::Done);
                    }
                }
            }
            "Stop" | "StopFailure" => self.stop(&event.event, &payload, main, event.seq, at),
            _ => {}
        }
        if event.event == "PostToolUse" {
            self.lately.finished(&event.payload, at);
        }
        if !main {
            return;
        }
        self.note_lately(&event.event, &payload, at);
        self.weight.take(&event.event, &payload, at);
        self.runs_with.take(event, &payload);
        self.note_waits(&event.event, &payload, event.seq, at);
        self.note_failure(&event.event, &payload, at);
        if matches!(
            event.event.as_str(),
            "UserPromptSubmit" | "PreToolUse" | "PostToolUse"
        ) {
            self.active = Some((event.seq, at));
        }
    }

    /// What the main thread did last.
    fn note_lately(&mut self, event: &str, payload: &Value, at: i64) {
        let id = text(payload, "tool_use_id");
        let input = payload.get("tool_input");
        let command = input.and_then(|input| text(input, "command"));
        match event {
            "PreToolUse" => {
                if let Some(tool) = text(payload, "tool_name") {
                    self.lately.called(tool, input, id, at);
                }
            }
            "PostToolUseFailure" => self.lately.failed(payload, at),
            "PermissionRequest" => self.lately.asked(command),
            "PermissionDenied" => self.lately.denied(id, command),
            "Stop" | "StopFailure" | "SessionEnd" => self.lately.settle(at),
            // In the middle of a turn, the conversation is only made shorter.
            "SessionStart" if text(payload, "source") != Some("compact") => self.lately.settle(at),
            "Notification" if text(payload, "notification_type") == Some("idle_prompt") => {
                self.lately.settle(at);
            }
            _ => {}
        }
    }

    /// Whether the last turn failed.
    fn note_failure(&mut self, event: &str, payload: &Value, at: i64) {
        match event {
            // A usage limit stopped it: it waits for the quota, and did not fail
            // (ADR 0079, 5.9). `weight` keeps that wait.
            "StopFailure" if text(payload, "error") == Some("rate_limit") => self.failed = None,
            "StopFailure" => {
                self.failed = Some(Failure {
                    kind: text(payload, "error").map(line),
                    at,
                });
            }
            "SessionStart" | "SessionEnd" | "UserPromptSubmit" | "Stop" | "PreToolUse" => {
                self.failed = None;
            }
            _ => {}
        }
    }

    /// Whether the main thread waits for the person, in words or with a question.
    fn note_waits(&mut self, event: &str, payload: &Value, seq: i64, at: i64) {
        let question = text(payload, "tool_name") == Some("AskUserQuestion");
        match event {
            "UserPromptSubmit" => {
                let prompt = payload.get("prompt").and_then(Value::as_str);
                self.note_prompt(prompt.unwrap_or_default(), at);
            }
            "PermissionRequest" if question => {
                self.asked = payload.get("tool_input").map(|input| Asked {
                    seq,
                    at,
                    input: input.clone(),
                    cut: false,
                });
            }
            "PostToolUse" if question => {
                self.asked = None;
                self.person_at = Some(at);
                self.spoke = Some(Opener::Person);
                self.waits = None;
            }
            "PreToolUse" | "PostToolUseFailure" | "PermissionDenied" => self.close_dialog(),
            "Stop" => {
                self.close_dialog();
                self.in_turn = false;
                if let Some(name) = &self.turn_of {
                    if self.heeded.len() >= KEPT {
                        self.heeded.pop_first();
                    }
                    self.heeded.insert(name.clone(), self.turn_at);
                }
                let words = payload
                    .get("last_assistant_message")
                    .and_then(Value::as_str);
                self.spoke = None;
                let sent = std::mem::take(&mut self.asked_agents);
                let turn = waits::Turn {
                    opener: self.owed.unwrap_or(self.opened_by),
                    writer: self.turn_of.as_deref(),
                    sent: &sent,
                };
                let found = words.and_then(|words| waits::Said::read(words, &turn, at));
                // Until the person speaks, or a turn asks nothing more.
                self.owed = self.owed.filter(|_| found.is_some());
                // Only its last message counts. The same sentence, after a word
                // that was not the person's, is the same wait.
                let old = self.waits.take();
                self.waits = found.map(|new| match old {
                    Some(old) if old.why == new.why => new.since(old.at),
                    _ => new,
                });
            }
            "StopFailure" => {
                self.close_dialog();
                self.in_turn = false;
            }
            // It has been at its prompt for a minute. After a turn the person cut with
            // `esc`, which has no `Stop`, 2.1.358 does not send it.
            // It is not sent while a dialog is open (none came in 59 minutes, on 2.1.358).
            "Notification" if text(payload, "notification_type") == Some("idle_prompt") => {
                self.close_dialog();
                self.in_turn = false;
            }
            "SessionEnd" => self.in_turn = false,
            "SessionStart" => match text(payload, "source") {
                // The person wiped the conversation.
                Some("clear") => {
                    self.waits = None;
                    self.asked = None;
                    (self.spoke, self.owed) = (None, None);
                    self.in_turn = false;
                    self.person_at = Some(at);
                }
                // In the middle of a turn.
                Some("compact") => {}
                _ => {
                    self.in_turn = false;
                    if let Some(asked) = &mut self.asked {
                        asked.cut = true;
                    }
                }
            },
            _ => {}
        }
    }

    /// The dialog of a question is behind it. One that its session's end cut has
    /// none: only an answer, or the person's word, ends it.
    fn close_dialog(&mut self) {
        if self.asked.as_ref().is_some_and(|asked| !asked.cut) {
            self.asked = None;
        }
    }

    /// Whether the person spoke in a turn that did not end.
    pub(crate) fn owes_the_person(&self) -> bool {
        self.spoke.is_some()
    }

    fn note_prompt(&mut self, prompt: &str, at: i64) {
        let proven = self.relay_proven;
        let by = Opener::of(prompt, self.prompts <= 1, &|_| proven);
        if by.is_the_person() {
            self.person_at = Some(at);
            self.asked = None;
            (self.spoke, self.owed) = (Some(by), None);
        } else if self.spoke.is_some() {
            self.owed = self.spoke;
        }
        // What volee or Claude Code says answers nothing.
        if by != Opener::Machine {
            self.waits = None;
        }
        // Written to in the middle of a turn, it answers the person first.
        if !self.in_turn || self.opened_by.yields_to(by) {
            self.opened_by = by;
            self.turn_at = at;
            let by_an_agent = by == Opener::Agent;
            self.turn_of = by_an_agent.then(|| waits::writer(prompt)).flatten();
            self.asked_agents.clear();
        }
        self.in_turn = true;
    }

    fn start(&mut self, payload: &Value, at: i64) {
        if let Some(model) = text(payload, "model") {
            self.model = Some(model.to_owned());
        }
        if let Some(pane) = payload.get("volee_pane") {
            self.pane = serde_json::from_value(pane.clone()).unwrap_or_default();
            self.pane_at = Some(at);
        }
        // Each start says its own: the one of an earlier start is not this one's.
        self.job_dir = text(payload, "volee_job_dir").map(str::to_owned);
    }

    fn prompt(&mut self, payload: &Value, main: bool, at: i64) {
        self.prompted_at = Some(at);
        if main {
            self.prompted = Some(at);
        }
        self.prompts = self.prompts.saturating_add(1);
        let Some(prompt) = payload.get("prompt").and_then(Value::as_str) else {
            return;
        };
        if let Some(request) = crate::describe::request_text(prompt.trim()) {
            let kept = || request.chars().take(REQUEST).collect::<String>();
            if self.first_request.is_none() && self.prompts <= FIRST_PROMPTS {
                self.first_request = Some(kept());
                let proven = self.relay_proven;
                let by = crate::spoken::read(prompt, &|_| proven).sender;
                self.first_request_unknown = by == crate::spoken::Sender::Unknown;
            }
            if crate::describe::is_brief(&request) {
                self.brief = Some(kept());
            }
        }
        if let Some(notice) = notice(prompt) {
            self.note(&notice, at);
        }
    }

    fn note(&mut self, notice: &Notice, at: i64) {
        let index = self.notes.iter().position(|note| note.id == notice.id);
        let index = index.unwrap_or_else(|| {
            if self.notes.len() >= 2 * KEPT {
                let tasks = &self.tasks;
                let orphan = self
                    .notes
                    .iter()
                    .position(|note| !tasks.iter().any(|task| task.id == note.id));
                self.notes.remove(orphan.unwrap_or(0));
            }
            self.notes.push(Note {
                id: notice.id.clone(),
                ..Note::default()
            });
            self.notes.len() - 1
        });
        if notice.status.is_some() {
            let (how, code) = notice.how();
            self.lately.told(&notice.id, how);
            // One that ran in the background says how it ended, or was stopped.
            if let Some(subagent) = self.subagents.iter_mut().find(|s| s.id == notice.id) {
                subagent.ended_at.get_or_insert(at);
                (subagent.how, subagent.code) = (Some(how), code);
            }
        }
        let note = &mut self.notes[index];
        if let Some(said) = notice.event.as_deref() {
            note.last = Some(line(said));
        }
        if notice.status.is_some() {
            let (how, code) = notice.how();
            (note.how, note.code) = (Some(how), code);
            note.failed = how != How::Done;
            note.ended_at = Some(at);
            if notice.event.is_none() && note.last.is_none() {
                note.last = notice.summary.as_deref().map(line);
            }
        }
    }

    fn tool(&mut self, payload: &Value, main: bool, seq: i64, at: i64) {
        let Some(tool) = text(payload, "tool_name") else {
            return;
        };
        let input = payload.get("tool_input");
        if main {
            self.doing = Some(doing(tool, input));
            self.doing_for = input
                .filter(|_| tool == "Bash")
                .and_then(|input| text(input, "description"))
                .map(line)
                .filter(|what| !what.is_empty());
        }
        match (tool, input) {
            ("Edit" | "MultiEdit" | "Write" | "NotebookEdit", _) => self.edits = true,
            ("Agent" | "Task", Some(input)) => {
                if let Some(task) = text(input, "description") {
                    make_room(&mut self.calls);
                    self.calls.push(Call {
                        kind: text(input, "subagent_type").map(str::to_owned),
                        task: line(task),
                    });
                }
            }
            ("SendMessage", input) => {
                let said = |key: &str| {
                    input
                        .and_then(|input| input.get(key))
                        .and_then(Value::as_str)
                };
                if let Some(to) = said("to").filter(|to| !to.trim().is_empty()) {
                    if self.sent.len() >= SENDS {
                        self.sent.remove(0);
                    }
                    self.sent.push(Sent { to: line(to), at });
                }
                if main {
                    let words = said("message").unwrap_or_default();
                    self.asked_agents.extend(waits::words::questions(words));
                    let old = self.asked_agents.len().saturating_sub(KEPT);
                    self.asked_agents.drain(..old);
                    self.wrote = said("to")
                        .zip(said("message").or_else(|| said("summary")))
                        .map(|(to, words)| Wrote {
                            seq,
                            to: to.to_owned(),
                            words: words.to_owned(),
                            at,
                        });
                }
            }
            _ => {}
        }
    }

    /// A tool answered: it may have started what runs in the background, or stopped it.
    fn answered(&mut self, payload: &Value, main: bool, at: i64) {
        if let Some(stopped) = stopped(payload) {
            self.note(&stopped, at);
        } else if main {
            self.background(payload, at);
        }
    }

    /// A tool call that started a background command or a monitor.
    fn background(&mut self, payload: &Value, at: i64) {
        let (Some(input), Some(response)) =
            (payload.get("tool_input"), payload.get("tool_response"))
        else {
            return;
        };
        let (id, monitor) = match text(payload, "tool_name") {
            Some("Bash") => (text(response, "backgroundTaskId"), false),
            Some("Monitor") => (text(response, "taskId"), true),
            _ => return,
        };
        let Some(id) = id else { return };
        self.lately.left_behind(text(payload, "tool_use_id"));
        self.tasks.retain(|task| task.id != id);
        if self.tasks.len() >= KEPT {
            let ended = self
                .tasks
                .iter()
                .position(|task| self.end_of(task).is_some())
                .unwrap_or(0);
            let gone = self.tasks.remove(ended);
            self.notes.retain(|note| note.id != gone.id);
        }
        self.tasks.push(Task {
            id: id.to_owned(),
            monitor,
            what: text(input, "description")
                .or_else(|| text(input, "command"))
                .map(line),
            name: Some(words::name_of(input)),
            command: text(input, "command").map(str::to_owned),
            output: text(response, "backgroundOutputPath")
                .filter(|_| !monitor)
                .map(str::to_owned),
            started_at: at,
            gone_at: self.unlisted(id, at),
        });
    }

    fn subagent(&mut self, payload: &Value, at: i64) {
        let Some(id) = text(payload, "agent_id") else {
            return;
        };
        let kind = text(payload, "agent_type").unwrap_or("agent").to_owned();
        // The oldest call before this start, of the same type when the call
        // said one.
        let call = self
            .calls
            .iter()
            .position(|call| call.kind.as_ref().is_none_or(|wanted| *wanted == kind))
            .map(|index| self.calls.remove(index).task);
        self.lately.starts(id);
        self.subagents.retain(|subagent| subagent.id != id);
        if self.subagents.len() >= KEPT {
            let ended = self.subagents.iter().position(|s| s.ended_at.is_some());
            self.subagents.remove(ended.unwrap_or(0));
        }
        self.subagents.push(Subagent {
            id: id.to_owned(),
            kind,
            task: call,
            started_at: at,
            ended_at: None,
            how: None,
            code: None,
        });
    }

    fn stop(&mut self, event: &str, payload: &Value, main: bool, seq: i64, at: i64) {
        let tasks = payload.get("background_tasks");
        if event == "Stop" && tasks.is_some() {
            self.running = Some(StillRunning {
                at,
                ids: tasks
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|task| text(task, "id").map(str::to_owned))
                    .collect(),
            });
            // The first turn that does not list a task is the nearest to its end.
            for index in 0..self.tasks.len() {
                let task = &self.tasks[index];
                let gone = self.unlisted(&task.id, task.started_at);
                self.tasks[index].gone_at = gone.map(|at| task.gone_at.unwrap_or(at));
            }
        }
        if !main {
            return;
        }
        if let Some(level) = payload.pointer("/effort/level").and_then(Value::as_str) {
            self.effort = Some(level.to_owned());
        }
        let said = |key: &str| payload.get(key).and_then(Value::as_str).map(str::to_owned);
        let words = said("last_assistant_message");
        if let Some(told) = words.as_deref().and_then(crate::said::said) {
            (self.told, self.told_ago) = (Some(told), 0);
        } else {
            self.told_ago = self.told_ago.saturating_add(1);
            if self.told_ago >= crate::said::TURNS {
                self.told = None;
            }
        }
        self.ended = Some(Ended {
            seq,
            at,
            words,
            background: tasks.and_then(Value::as_array).map_or(0, Vec::len),
            error: (event == "StopFailure")
                .then(|| said("error").unwrap_or_else(|| "unknown".to_owned())),
        });
    }

    /// When a background task ended. A turn that ended lists what still
    /// runs: a task it does not list and that began before is over, whatever
    /// the notification says.
    fn end_of(&self, task: &Task) -> Option<i64> {
        let note = self.notes.iter().find(|note| note.id == task.id);
        note.and_then(|note| note.ended_at)
            .or_else(|| self.gone(task))
    }

    /// The same, when nothing told it. A summary an older volee kept has no moment.
    fn gone(&self, task: &Task) -> Option<i64> {
        task.gone_at
            .or_else(|| self.unlisted(&task.id, task.started_at))
    }

    fn unlisted(&self, id: &str, started_at: i64) -> Option<i64> {
        let running = self.running.as_ref()?;
        let listed = running.ids.iter().any(|one| one == id);
        (started_at < running.at && !listed).then_some(running.at)
    }

    /// Says of a background task, started here or in the session before (ADR 0063),
    /// what the notifications of this one told.
    pub(crate) fn settle(&self, task: &mut Drone) {
        let note = self.notes.iter().find(|note| note.id == task.id);
        if let Some(said) = note.and_then(|note| note.last.as_deref()) {
            task.last = Some(said.to_owned());
        }
        if let Some(note) = note.filter(|note| note.ended_at.is_some()) {
            let before = if note.failed { How::Failed } else { How::Done };
            task.ended_at = note.ended_at;
            (task.how, task.code) = (note.how.or(Some(before)), note.code);
            task.end = if note.failed {
                DroneEnd::Failed
            } else {
                DroneEnd::Done
            };
            task.stays = self.lately.stays(&task.id);
        }
    }

    /// What the session launched, the oldest first. A command in front is among them
    /// once it ended: before, only its process proves that it runs.
    pub(crate) fn drones(&self) -> Vec<Drone> {
        let subagents = self.subagents.iter().map(|subagent| Drone {
            id: subagent.id.clone(),
            kind: line(&subagent.kind),
            task: subagent.task.clone(),
            name: subagent.task.clone().filter(|task| !task.is_empty()),
            started_at: subagent.started_at,
            ended_at: subagent.ended_at,
            how: subagent
                .ended_at
                .map(|_| subagent.how.unwrap_or(How::Unknown)),
            code: subagent.code,
            end: if subagent.how == Some(How::Failed) {
                DroneEnd::Failed
            } else {
                DroneEnd::Done
            },
            stays: subagent.ended_at.is_some() && self.lately.stays(&subagent.id),
            ..Drone::default()
        });
        let tasks = self.tasks.iter().map(|task| {
            let mut drone = Drone {
                id: task.id.clone(),
                kind: if task.monitor { "monitor" } else { "bash" }.to_owned(),
                task: task.what.clone(),
                name: task.name.clone(),
                source: if task.monitor {
                    DroneSource::Monitor
                } else {
                    DroneSource::Command
                },
                command: task.command.clone(),
                output: task.output.clone(),
                started_at: task.started_at,
                ..Drone::default()
            };
            self.settle(&mut drone);
            // An end that nothing told is not called a good one.
            if drone.ended_at.is_none()
                && let Some(at) = self.gone(task)
            {
                (drone.ended_at, drone.how) = (Some(at), Some(How::Unknown));
            }
            drone
        });
        let mut drones: Vec<Drone> = subagents.chain(tasks).chain(self.lately.ended()).collect();
        drones.sort_by_key(|drone| drone.started_at);
        drones
    }

    /// The facts of the session's card.
    pub(crate) fn facts(&self) -> HookFacts {
        HookFacts {
            events: self.events,
            last_event: self.last.as_ref().map(|last| last.event.clone()),
            last_event_at: self.last.as_ref().map(|last| last.at),
            activity: self.activity,
        }
    }
}

fn make_room<T>(kept: &mut Vec<T>) {
    if kept.len() >= KEPT {
        kept.remove(0);
    }
}

/// Whether the payload says more than the name of the event does. The answer
/// of a tool can be long and most say nothing the summary keeps.
fn worth_reading(event: &HookEvent) -> bool {
    event.event != "PostToolUse"
        || [
            "\"backgroundTaskId\"",
            "\"taskId\"",
            "\"agent_id\"",
            "\"AskUserQuestion\"",
            "\"TaskStop\"",
        ]
        .iter()
        .any(|key| event.payload.contains(key))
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

impl Notice {
    /// How the task ended, as far as its status and its exit code say it.
    fn how(&self) -> (How, Option<i32>) {
        let code = self.summary.as_deref().and_then(exit_code);
        let how = match self.status.as_deref() {
            // The left arrow gives a command to another program, which is not told its
            // code: `completed (exit code -1)` (measured with Claude Code 2.1.358).
            Some("completed") if code.is_some_and(|code| code < 0) => return (How::Unknown, None),
            Some("completed") if code.is_none_or(|code| code == 0) => How::Done,
            Some("completed" | "failed") => How::Failed,
            Some("killed" | "stopped" | "cancelled") => How::Stopped,
            _ => How::Unknown,
        };
        (how, code)
    }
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

/// What the agent stopped itself: for a command, no notification tells it (measured
/// with Claude Code 2.1.358).
fn stopped(payload: &Value) -> Option<Notice> {
    text(payload, "tool_name").filter(|tool| *tool == "TaskStop")?;
    let id = text(payload.get("tool_response")?, "task_id")?;
    Some(Notice {
        id: id.to_owned(),
        status: Some("stopped".to_owned()),
        ..Notice::default()
    })
}

/// The exit code a summary names, as in `completed (exit code 2)`.
fn exit_code(summary: &str) -> Option<i32> {
    let after = &summary[summary.rfind("exit code ")? + "exit code ".len()..];
    let digits: String = after
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse().ok()
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
}

/// What a tool call of the main thread does, on one line: the command itself, for
/// whoever judges it.
fn doing(tool: &str, input: Option<&Value>) -> String {
    let told = |key: &str| input.and_then(|input| text(input, key)).map(line);
    ["command", "file_path", "description", "pattern", "url"]
        .iter()
        .find_map(|key| told(key))
        .map_or_else(|| tool.to_owned(), |what| format!("{tool}: {what}"))
}

fn line(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    line.chars()
        .filter(|c| !words::hides(*c))
        .take(LINE)
        .collect()
}

/// The summaries of the sessions asked for, shared by every reader.
#[derive(Debug, Default)]
pub(crate) struct Digests {
    held: Mutex<HashMap<String, Arc<Digest>>>,
}

impl Digests {
    /// The summary of `session`, with every event stored so far. What cannot
    /// be read is said in the log and leaves the summary as it was.
    pub(crate) fn of(&self, store: &Store, session: &str) -> Arc<Digest> {
        self.advance(store, session).unwrap_or_else(|error| {
            tracing::warn!(%error, session, "cannot read the hook events of a session");
            self.held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(session)
                .cloned()
                .unwrap_or_default()
        })
    }

    /// Forgets a session whose stored summary was.
    pub(crate) fn forget(&self, session: &str) {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(session);
    }

    /// [`Digests::of`], for whoever must know that it could not be read.
    pub(crate) fn advance(&self, store: &Store, session: &str) -> Result<Arc<Digest>, StoreError> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let mut digest = match held.get(session) {
            Some(known) => Arc::clone(known),
            None => Arc::new(stored(store, session)?),
        };
        store.each_hook_event(session, digest.upto, |event| {
            let proven = relayed_for_the_person(store, session, &event);
            Arc::make_mut(&mut digest).take_proven(&event, proven);
        })?;
        held.insert(session.to_owned(), Arc::clone(&digest));
        Ok(digest)
    }
}

/// Whether `event` is a prompt that says volee relayed it for the person, and
/// the daemon did store those very words as a message of the person, for
/// `session` or for a session it is proven to go on from (ADR 0063). The store
/// is asked only for a prompt that makes the claim. Judged when the event is
/// taken: a message forgotten before that proves nothing, and in doubt the
/// words are nobody's.
fn relayed_for_the_person(store: &Store, session: &str, event: &HookEvent) -> bool {
    if event.event != "UserPromptSubmit" || !event.payload.contains(crate::actions::fix::MARK) {
        return false;
    }
    let payload = serde_json::from_str::<Value>(&event.payload).unwrap_or_default();
    let Some(prompt) = payload.get("prompt").and_then(Value::as_str) else {
        return false;
    };
    let Some(claim) = crate::spoken::read_unproven(prompt).claims else {
        return false;
    };
    if claim.id.is_empty() {
        return false;
    }
    let doubt = |error: StoreError| {
        tracing::warn!(%error, session, "cannot prove a relayed request");
    };
    let letters = store
        .letters_of_the_person_signed(&claim.id)
        .map_err(doubt)
        .unwrap_or_default();
    let mut steps = None;
    letters.iter().any(|(to, words)| {
        crate::spoken::same_words(&claim.words, words)
            && (to == session || {
                let steps =
                    steps.get_or_insert_with(|| store.went_on().map_err(doubt).unwrap_or_default());
                goes_on_in(steps, to, session)
            })
    })
}

/// Whether the work of `from` went on in `session`, by the steps volee proved
/// (`follow::go_on` writes them, and nothing weaker does). The store keeps
/// each session leading to the one that has the work now.
fn goes_on_in(steps: &[volee_store::WentOn], from: &str, session: &str) -> bool {
    let mut at = from;
    // A session has one row at most (it is the key of the table), so there is
    // one way to follow. One step for each row at most, should they turn round.
    for _ in 0..steps.len() {
        let Some(step) = steps.iter().find(|step| step.session_id == at) else {
            return false;
        };
        at = &step.into;
        if at == session {
            return true;
        }
    }
    false
}

/// What was kept of `session` when its old events were erased.
fn stored(store: &Store, session: &str) -> Result<Digest, StoreError> {
    let Some(kept) = store.stored_digest(session)? else {
        return Ok(Digest::default());
    };
    Ok(serde_json::from_str(&kept.body).unwrap_or_else(|error| {
        tracing::warn!(%error, session, "cannot read the stored summary of a session");
        Digest::default()
    }))
}

#[cfg(test)]
mod reread;
#[cfg(test)]
mod tests;
