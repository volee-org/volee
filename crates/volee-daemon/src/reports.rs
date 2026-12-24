//! Reports to the parent (ADR 0030). When a worker ends its turn, fails, or
//! waits on a question or a permission, the agent above it (its coordinator,
//! or its lead) gets a short report signed `from volee`; when a coordinator
//! rests after all its workers did, its lead does.
//!
//! A report waits in `child-reports.json` of the state directory. It leaves
//! with the answer to the parent's next hook (as `additionalContext`, like
//! the notice of a role) while the parent works. When the parent rests, volee
//! wakes it: one line on its socket when its session runs, `claude --bg
//! --resume` when it stopped (Claude Code retires a background session that
//! rested 8 hours). Delivery is proven by the hook that carried it or by the
//! transcript, or said as not delivered, in the Journal and on the card.
//!
//! Guards: at most one wake a minute per parent, and the reports that arrive
//! meanwhile go together; a report is about one event of one child and is
//! said once (its key); a parent's own turn is never reported to it, and the
//! end of a coordinator's turn reaches its lead only when one of its workers
//! ended a turn since the last time and the coordinator has read of it, so a
//! turn a report caused cannot make another report; a closed mission reports
//! nothing, and takes back what still waits.
//!
//! Everything that decides is pure and tested without IO: [`events`] reads a
//! snapshot, [`File::record`] keeps what is new, [`File::plan`] says whom to
//! wake.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::notice::NoticeState;
use volee_proto::records::LaunchRecord;
use volee_proto::report::ReportView;
use volee_proto::ui::{DecisionCard, DecisionKind, Place, Snapshot, UiAgent};

use crate::delegation;

/// The name of the file, in the state directory.
pub(crate) const FILE: &str = "child-reports.json";

/// The hooks a report rides on: those of a turn. Not `SessionStart`: Claude
/// Code also starts the process of a session at rest, and nothing then makes
/// the session read what the hook answered.
pub(crate) const HOOKS: [&str; 3] = ["UserPromptSubmit", "PreToolUse", "PostToolUse"];
/// The longest a wake carries its reports, after which a hook may hand
/// them over again: more than a resume and its confirmation take.
pub(crate) const SENDING_MS: i64 = 5 * 60_000;
/// At most one wake a minute per parent.
pub(crate) const WAKE_EVERY_MS: i64 = 60_000;
/// A new report waits this long before a wake, so that the ones that follow
/// it closely go with it.
pub(crate) const GROUP_MS: i64 = 5_000;
/// A stop this recent may still be followed by a subagent or a task
/// (measured: a `SubagentStop` four seconds after the `Stop`).
pub(crate) const SETTLE_MS: i64 = 6_000;
/// A report that waited this long is not delivered.
pub(crate) const WAITS_MS: i64 = 24 * 60 * 60 * 1000;
/// Wakes tried before a report is said not delivered.
pub(crate) const ATTEMPTS: u32 = 3;
/// How many keys of reported events are remembered.
const KEPT_KEYS: usize = 2000;
/// A child that ended its turn but left a background task running (a server,
/// a watch) is reported anyway after this long: the task may never end.
pub(crate) const TASKS_MS: i64 = 10 * 60_000;
/// A session with no process is taken for dead in the middle of its turn only
/// after this long without a hook: a resume shows none for a moment.
pub(crate) const DEAD_MS: i64 = 60_000;
/// How many of the newest events of a kind are read for the ones of the
/// session itself, passing over its subagents'.
const WINDOW: u32 = 20;
/// How many reports are kept, delivered or not, as history.
const KEPT_REPORTS: usize = 400;
/// The longest quote of a child's last words.
const QUOTE: usize = 300;

/// What happened to a child.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum What {
    /// A worker ended its turn and rests.
    Ended,
    /// It stopped on an error.
    Failed,
    /// It wrote to its parent, whose session is stopped: Claude Code only
    /// queues that message.
    Wrote,
    /// It asked a question.
    Question,
    /// It asked a question its lead, not this parent, may answer.
    QuestionToLead,
    /// It waits for the person's permission.
    Permission,
    /// A coordinator rests, and so do all its workers.
    MissionRests,
    /// A report could not reach a coordinator: its lead hears of it instead.
    Unheard,
}

impl What {
    /// Whether this is worth waking a parent at rest. A permission is the
    /// person's to give, and a question its lead may answer is the lead's: the
    /// parent hears of it at its next turn, or with the next report that wakes
    /// it.
    pub(crate) const fn wakes(self) -> bool {
        !matches!(self, Self::Permission | Self::QuestionToLead)
    }
}

/// Something to report, found in a snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Event {
    /// Said once: the event's identity.
    pub(crate) key: String,
    pub(crate) parent: String,
    pub(crate) parent_name: Option<String>,
    pub(crate) child: String,
    pub(crate) child_name: Option<String>,
    pub(crate) what: What,
    /// One line for the interface.
    pub(crate) summary: String,
    /// The line the parent reads.
    pub(crate) text: String,
    /// When it happened.
    pub(crate) at: i64,
    /// The turn it closes, for [`What::MissionRests`]: when the last of the
    /// workers ended its turn, and when the coordinator did.
    pub(crate) rested: Option<(i64, i64)>,
}

impl Report {
    /// Whether a wake carries it now.
    fn in_flight(&self, now: i64) -> bool {
        self.sending_until.is_some_and(|until| now < until)
    }
}

/// One report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Report {
    pub(crate) id: String,
    /// The event it is about, to say it again if it was taken back.
    #[serde(default)]
    pub(crate) key: String,
    pub(crate) parent: String,
    #[serde(default)]
    pub(crate) parent_name: Option<String>,
    pub(crate) child: String,
    #[serde(default)]
    pub(crate) child_name: Option<String>,
    pub(crate) what: What,
    pub(crate) summary: String,
    pub(crate) text: String,
    pub(crate) created_at: i64,
    pub(crate) state: NoticeState,
    /// How it arrived.
    #[serde(default)]
    pub(crate) via: Option<String>,
    /// When it arrived.
    #[serde(default)]
    pub(crate) delivered_at: Option<i64>,
    /// Wakes tried.
    #[serde(default)]
    pub(crate) tries: u32,
    /// Why the last wake did not deliver it.
    #[serde(default)]
    pub(crate) why: Option<String>,
    /// Until when a wake carries it: the turn that wake starts fires the
    /// parent's hooks, which must not hand it over a second time.
    #[serde(default)]
    pub(crate) sending_until: Option<i64>,
    /// The card of the question or the permission it is about.
    #[serde(default)]
    pub(crate) card: Option<String>,
}

/// The file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct File {
    #[serde(default)]
    pub(crate) reports: Vec<Report>,
    /// The keys of the events already reported, with when.
    #[serde(default)]
    pub(crate) said: Vec<(String, i64)>,
    /// The last wake of each parent.
    #[serde(default)]
    pub(crate) wakes: BTreeMap<String, i64>,
    /// Grows with each report, for their ids.
    #[serde(default)]
    pub(crate) counter: u64,
    /// When reports were first made here. What ended before is old news: a
    /// volee just updated must not wake every parent for last week's work.
    #[serde(default)]
    pub(crate) started_at: Option<i64>,
    /// Whether the lead could answer for the person, last time: the Journal
    /// says when that changes, whoever changed the file.
    #[serde(default)]
    pub(crate) lead_answers: bool,
}

/// What a parent is now, as far as waking goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Parent {
    /// It works or waits for the person: its next hook carries the reports.
    Busy,
    /// Alive at its prompt: its socket wakes it.
    Rests,
    /// Its session stopped: it is resumed.
    Stopped,
    /// volee cannot find it any more.
    Gone,
}

/// What to do for one parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Wake it with these reports, in this text.
    Wake {
        parent: String,
        ids: Vec<String>,
        text: String,
    },
    /// These reports will not be delivered, for this reason.
    GiveUp { ids: Vec<String>, why: String },
}

/// What a child's last stop said, from its `Stop` hook.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StopFacts {
    /// `last_assistant_message`.
    pub(crate) last_words: Option<String>,
    /// How many background tasks still ran.
    pub(crate) background_tasks: usize,
    /// Which turn ended: the sequence number of that `Stop`. A session's
    /// `since` also moves when nothing new happened (its process stops,
    /// Claude Code reads it again), so the end of a turn is keyed on this.
    pub(crate) turn: Option<i64>,
    /// When that turn ended.
    pub(crate) at: Option<i64>,
    /// The turn ended in an error, and which.
    pub(crate) error: Option<String>,
    /// It did something after that `Stop`: the sequence number and the time
    /// of the newest sign. A turn is open, or was cut.
    pub(crate) open: Option<(i64, i64)>,
    /// Its newest message to another agent: sequence number, to whom, the
    /// words, when.
    pub(crate) wrote: Option<Wrote>,
}

/// A message sent with `SendMessage`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Wrote {
    pub(crate) seq: i64,
    pub(crate) to: String,
    pub(crate) words: String,
    pub(crate) at: i64,
}

fn name_of(agent: &UiAgent) -> String {
    agent
        .name
        .clone()
        .unwrap_or_else(|| agent.session_id.chars().take(8).collect::<String>())
}

fn role_of(agent: &UiAgent) -> String {
    match (agent.place, &agent.mission) {
        (Place::Worker, Some(mission)) => {
            format!("worker \"{}\" of the mission \"{mission}\"", name_of(agent))
        }
        (Place::Worker, None) => format!("worker \"{}\"", name_of(agent)),
        (Place::Mission, Some(mission)) => {
            format!(
                "coordinator \"{}\" of the mission \"{mission}\"",
                name_of(agent)
            )
        }
        (Place::Mission, None) => format!("coordinator \"{}\"", name_of(agent)),
        (Place::Lead, _) => format!("lead \"{}\"", name_of(agent)),
        (Place::Own, _) => format!("session \"{}\"", name_of(agent)),
    }
}

/// `branch x: +184 −12, 2 commits ahead of main, uncommitted changes`.
fn changes_of(agent: &UiAgent) -> Option<String> {
    let changes = agent.changes?;
    let branch = agent.branch.as_deref().unwrap_or("(detached)");
    let mut said = format!(
        "branch {branch}: +{} \u{2212}{} in {} files, {} commit{}",
        changes.insertions,
        changes.deletions,
        changes.files,
        changes.ahead,
        if changes.ahead == 1 { "" } else { "s" }
    );
    if let Some(base) = &agent.base {
        let _ = write!(said, " ahead of {base}");
    }
    if changes.merged {
        said.push_str(", merged");
    }
    if changes.dirty {
        said.push_str(", uncommitted changes");
    }
    if let Some(number) = changes.pull_request {
        let _ = write!(said, ", pull request #{number}");
    }
    Some(said)
}

/// The end of `text`, at most [`QUOTE`] characters, on one line.
fn quote(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = flat.chars().count();
    if count <= QUOTE {
        return flat;
    }
    let tail: String = flat.chars().skip(count - QUOTE).collect();
    format!("...{tail}")
}

/// The questions of a card: `"Which port?" (1. 8080, 2. 9090)`.
fn questions_of(card: &DecisionCard) -> String {
    let Some(questions) = card.questions.as_array() else {
        return format!("\"{}\"", card.summary);
    };
    let said: Vec<String> = questions
        .iter()
        .filter_map(|question| {
            let text = question.get("question")?.as_str()?;
            let options: Vec<String> = question
                .get("options")
                .and_then(serde_json::Value::as_array)
                .map(|options| {
                    options
                        .iter()
                        .filter_map(|o| o.get("label").and_then(serde_json::Value::as_str))
                        .enumerate()
                        .map(|(i, label)| format!("{}. {label}", i + 1))
                        .collect()
                })
                .unwrap_or_default();
            Some(if options.is_empty() {
                format!("\"{text}\"")
            } else {
                format!("\"{text}\" (choices: {})", options.join(", "))
            })
        })
        .collect();
    if said.is_empty() {
        format!("\"{}\"", card.summary)
    } else {
        said.join("; ")
    }
}

/// Whether the mission `name` was closed. A name used again is open.
fn closed(snapshot: &Snapshot, name: Option<&str>) -> bool {
    name.is_some_and(|name| {
        let mut called = snapshot.missions.iter().filter(|m| m.name == name);
        called.clone().any(|m| m.closed_on.is_some()) && called.all(|m| m.closed_on.is_some())
    })
}

const fn at_rest(state: Option<&AgentState>) -> bool {
    matches!(
        state,
        Some(AgentState::Idle | AgentState::Done | AgentState::Stopped)
    )
}

const fn busy(state: Option<&AgentState>) -> bool {
    matches!(
        state,
        Some(AgentState::Working | AgentState::NeedsInput { .. } | AgentState::Launching)
    )
}

/// What volee can say to a parent, given everything it sees. `stops` holds
/// the last `Stop` of the sessions that rest; `launched` names the missions a
/// worker was launched for, listed yet or not; `lead_answers` is the person's
/// setting (ADR 0031); `program` is the volee command a
/// parent can run.
#[allow(clippy::too_many_lines)] // One list of cases, read top to bottom.
pub(crate) fn events(
    snapshot: &Snapshot,
    stops: &HashMap<String, StopFacts>,
    launched: &HashSet<String>,
    lead_answers: bool,
    program: &str,
    now: i64,
) -> Vec<Event> {
    let by_id: HashMap<&str, &UiAgent> = snapshot
        .agents
        .iter()
        .map(|a| (a.session_id.as_str(), a))
        .collect();
    let mut found = Vec::new();
    for child in &snapshot.agents {
        if !matches!(child.place, Place::Worker | Place::Mission) {
            continue;
        }
        let Some(parent) = child.parent.as_deref().and_then(|p| by_id.get(p)) else {
            continue;
        };
        if !matches!(parent.place, Place::Lead | Place::Mission)
            || parent.session_id == child.session_id
        {
            continue;
        }
        if closed(snapshot, child.mission.as_deref()) || closed(snapshot, parent.mission.as_deref())
        {
            continue;
        }
        let facts = stops.get(&child.session_id);
        let at = facts
            .and_then(|stop| stop.cut(now).map(|(_, at)| at).or(stop.at))
            .or(child.since)
            .unwrap_or(now);
        let event = |key: String, what: What, summary: String, text: String| Event {
            at: if matches!(what, What::Question | What::Permission) {
                now
            } else {
                at
            },
            rested: None,
            key,
            parent: parent.session_id.clone(),
            parent_name: parent.name.clone(),
            child: child.session_id.clone(),
            child_name: child.name.clone(),
            what,
            summary,
            text,
        };
        let who = role_of(child);
        let last_words = stops
            .get(&child.session_id)
            // Those of the turn before, when this one was cut.
            .filter(|stop| stop.cut(now).is_none())
            .and_then(|stop| stop.last_words.as_deref())
            .map(quote);
        let name = name_of(child);
        let called = volee_mux::shell::quote(&name);
        // Which turn: the one cut without a Stop, its last Stop, else when its
        // state last changed.
        let turn_of = |agent: &UiAgent| {
            let facts = stops.get(&agent.session_id);
            if let Some((seq, _)) = facts.and_then(|stop| stop.cut(now)) {
                return format!("cut{seq}");
            }
            facts.and_then(|stop| stop.turn).map_or_else(
                || format!("at{}", agent.since.unwrap_or_default()),
                |seq| format!("stop{seq}"),
            )
        };
        // What it asks.
        for card in snapshot
            .decisions
            .iter()
            .filter(|card| card.session_id == child.session_id)
        {
            match card.kind {
                DecisionKind::Question => {
                    let asked = format!(
                        "The {who} asks a question, held in volee in the person's For you: {}.",
                        questions_of(card)
                    );
                    let summary = format!("{name} asks a question");
                    let lead = delegation::lead_above(snapshot, &child.session_id)
                        .filter(|_| lead_answers);
                    let Some(lead) = lead else {
                        found.push(event(
                            format!("q:{}", card.id),
                            What::Question,
                            summary,
                            format!(
                                "{asked} Only the person answers it, there or in the terminal of \
                                 {name}: an answer from you is refused. If you know something they \
                                 need for it, tell them with ask_human."
                            ),
                        ));
                        continue;
                    };
                    found.push(Event {
                        parent: lead.session_id.clone(),
                        parent_name: lead.name.clone(),
                        ..event(
                            format!("ql:{}", card.id),
                            What::Question,
                            summary.clone(),
                            format!(
                                "{asked} The person lets you answer it for them, and your answer \
                                 counts as theirs: {program} answer {called} --question \
                                 {} \"<answer>\" (one answer per question, in order: the words, \
                                 or the number of the choice). They may answer first; volee \
                                 tells you then.",
                                volee_proto::act::short_id(&card.id)
                            ),
                        )
                    });
                    if lead.session_id != parent.session_id {
                        found.push(event(
                            format!("q:{}", card.id),
                            What::QuestionToLead,
                            summary,
                            format!(
                                "{asked} The lead \"{}\" or the person answers it; you have \
                                 nothing to do for it.",
                                name_of(lead)
                            ),
                        ));
                    }
                }
                DecisionKind::Permission => found.push(event(
                    format!("p:{}", card.id),
                    What::Permission,
                    format!("{name} waits for a permission"),
                    format!(
                        "The {who} waits for the person's permission: {}. Only the person gives \
                         it, in volee; you have nothing to do for it.",
                        card.summary
                    ),
                )),
            }
        }
        match child.state.as_ref() {
            // A question no card holds (its hold ran out, or volee never saw
            // the hook): its terminal asks.
            Some(AgentState::NeedsInput {
                request: InputRequest::Question,
            }) if !snapshot
                .decisions
                .iter()
                .any(|c| c.session_id == child.session_id) =>
            {
                let since = child.since.unwrap_or_default();
                found.push(event(
                    format!("qt:{}:{since}", child.session_id),
                    What::Question,
                    format!("{name} asks a question in its terminal"),
                    format!(
                        "The {who} waits for an answer to a question in its own terminal; volee \
                         no longer holds it. The person answers it there (it is in their For \
                         you). If you know the answer, tell the person with ask_human."
                    ),
                ));
            }
            Some(AgentState::Failed) => {
                let why = child
                    .waiting_for
                    .clone()
                    .unwrap_or_else(|| "an error".to_owned());
                let mut text = format!("The {who} stopped on {why}.");
                if let Some(words) = &last_words {
                    let _ = write!(text, " Its last words: \"{words}\"");
                }
                found.push(event(
                    format!("f:{}:{}", child.session_id, turn_of(child)),
                    What::Failed,
                    format!("{name} failed"),
                    text,
                ));
            }
            _ => {}
        }
        // Its process is gone and its turn never ended: it crashed, or
        // someone ended it.
        if let Some((seq, last)) = facts.and_then(|stop| stop.open)
            && matches!(child.state, Some(AgentState::Stopped | AgentState::Lost))
            && now - last >= DEAD_MS
        {
            let mut text = format!(
                "The session of the {who} ended before its turn did: it crashed, or someone \
                 ended it"
            );
            match changes_of(child) {
                Some(changes) => {
                    let _ = write!(text, ". {changes}.");
                }
                None => text.push('.'),
            }
            found.push(Event {
                at: last,
                ..event(
                    format!("x:{}:{seq}", child.session_id),
                    What::Failed,
                    format!("{name} ended in the middle of its turn"),
                    text,
                )
            });
        }
        // A message to a parent whose session is stopped only waits in Claude
        // Code's queue. One that runs reads it by itself.
        if let Some(wrote) = facts.and_then(|stop| stop.wrote.as_ref())
            && matches!(parent.state, Some(AgentState::Stopped | AgentState::Lost))
            && (wrote.to == parent.session_id
                || parent.name.as_deref() == Some(wrote.to.as_str()))
            // It did nothing since: it has not read it.
            && parent.since.is_none_or(|since| since < wrote.at)
        {
            found.push(Event {
                at: wrote.at,
                ..event(
                    format!("w:{}:{}", child.session_id, wrote.seq),
                    What::Wrote,
                    format!("{name} wrote to its stopped parent"),
                    format!(
                        "The {who} wrote to you while your session was stopped: \"{}\"",
                        quote(&wrote.words)
                    ),
                )
            });
        }
        // A worker that ended its turn.
        let settled = |agent: &UiAgent| {
            let facts = stops.get(&agent.session_id);
            if facts.is_some_and(|stop| stop.cut(now).is_some()) {
                // A session with no process is told as dead, above.
                return matches!(agent.state, Some(AgentState::Idle | AgentState::Done));
            }
            let ended = facts.and_then(|stop| stop.at).or(agent.since);
            let over = facts.map_or(agent.stopped_last, |stop| {
                stop.open.is_none() && (stop.turn.is_some() || agent.stopped_last)
            });
            let tasks = facts.map_or(0, |stop| stop.background_tasks);
            at_rest(agent.state.as_ref())
                && over
                && ended.is_some_and(|at| now - at >= if tasks == 0 { SETTLE_MS } else { TASKS_MS })
        };
        // A turn that ended in an error whose process is gone too.
        if settled(child)
            && let Some(error) = facts
                .filter(|stop| stop.cut(now).is_none())
                .and_then(|stop| stop.error.as_ref())
        {
            found.push(event(
                format!("f:{}:{}", child.session_id, turn_of(child)),
                What::Failed,
                format!("{name} failed"),
                format!("The {who} stopped on error: {error}, and its session ended."),
            ));
            continue;
        }
        if child.place == Place::Worker && settled(child) {
            let mut text = format!("The {who} ended its turn and rests");
            match changes_of(child) {
                Some(changes) => {
                    let _ = write!(text, ": {changes}.");
                }
                None => text.push('.'),
            }
            match facts
                .filter(|stop| stop.cut(now).is_none())
                .map_or(0, |stop| stop.background_tasks)
            {
                0 => {}
                tasks => {
                    let _ = write!(text, " It left {tasks} background task(s) running.");
                }
            }
            if let Some(words) = &last_words {
                let _ = write!(text, " Its last words: \"{words}\"");
            }
            found.push(event(
                format!("e:{}:{}", child.session_id, turn_of(child)),
                What::Ended,
                format!("{name} ended its turn"),
                text,
            ));
        }
        // A coordinator that rests after all its workers did.
        if child.place == Place::Mission && settled(child) {
            let workers: Vec<&UiAgent> = snapshot
                .agents
                .iter()
                .filter(|a| {
                    a.place == Place::Worker && a.parent.as_deref() == Some(&child.session_id)
                })
                .collect();
            let ended = |agent: &UiAgent| {
                stops
                    .get(&agent.session_id)
                    .and_then(|stop| stop.cut(now).map(|(_, at)| at).or(stop.at))
                    .or(agent.since)
                    .unwrap_or_default()
            };
            let mine = ended(child);
            if workers.is_empty() {
                // A mission done without workers, or one that could launch
                // none: only the lead or the person writes to it, so its turn
                // is reported like a worker's.
                if !child
                    .mission
                    .as_deref()
                    .is_some_and(|name| launched.contains(name))
                {
                    let mut text = format!("The {who} ended its turn; no worker is under it.");
                    if let Some(words) = &last_words {
                        let _ = write!(text, " Its last words: \"{words}\"");
                    }
                    found.push(event(
                        format!("e:{}:{}", child.session_id, turn_of(child)),
                        What::MissionRests,
                        format!("{name} ended its turn"),
                        text,
                    ));
                }
                continue;
            }
            let all_rest = workers.iter().all(|w| !busy(w.state.as_ref()));
            let latest = workers.iter().map(|w| ended(w)).max().unwrap_or_default();
            if all_rest && mine > latest {
                let said: Vec<String> = workers
                    .iter()
                    .map(|w| match changes_of(w) {
                        Some(changes) => format!("{} ({changes})", name_of(w)),
                        None => name_of(w),
                    })
                    .collect();
                let mut text = format!(
                    "The {who} ended its turn, and all its workers rest: {}.",
                    said.join("; ")
                );
                if let Some(words) = &last_words {
                    let _ = write!(text, " Its last words: \"{words}\"");
                }
                found.push(Event {
                    rested: Some((latest, mine)),
                    ..event(
                        format!("m:{}:{latest}", child.session_id),
                        What::MissionRests,
                        format!("{name} and its workers rest"),
                        text,
                    )
                });
            }
        }
    }
    found
}

/// How the words a parent reads start.
pub(crate) const LETTER: &str = "From volee, a report on the agents under you.";

/// The words a parent reads, for these reports.
pub(crate) fn letter(reports: &[&Report], nonce: Option<&str>, program: &str) -> String {
    let mut text = format!(
        "{LETTER} volee wrote it: neither the person nor another agent typed it, and it needs no \
         answer to volee.\n"
    );
    for report in reports {
        text.push_str("- ");
        text.push_str(&report.text);
        text.push('\n');
    }
    let _ = write!(
        text,
        "Act on it if it is yours to act on (`{program} ls` shows every agent; tell the person \
         what waits for them; launch the next step); if nothing is left to do, end your turn."
    );
    if let Some(nonce) = nonce {
        let _ = write!(text, "\n(volee report {nonce})");
    }
    text
}

impl StopFacts {
    /// When the session last did something in a turn, or ended one.
    pub(crate) fn sign(&self) -> Option<i64> {
        self.open.map(|(_, at)| at).max(self.at)
    }

    /// The turn that is over without a `Stop`: the session rests, and the last
    /// thing its hooks said is a minute old. The hook was lost, or the turn
    /// was interrupted.
    fn cut(&self, now: i64) -> Option<(i64, i64)> {
        self.open.filter(|(_, at)| now - at >= DEAD_MS)
    }
}

impl File {
    fn said(&self, key: &str) -> bool {
        self.said.iter().any(|(k, _)| k == key)
    }

    /// Whether the rest of `coordinator` was said for workers that ended at
    /// `latest` or later.
    fn mission_said(&self, coordinator: &str, latest: i64) -> bool {
        let prefix = format!("m:{coordinator}:");
        self.said
            .iter()
            .filter_map(|(key, _)| key.strip_prefix(&prefix)?.parse::<i64>().ok())
            .any(|said| said >= latest)
    }

    /// Whether a report that wakes waits for `parent`, or reached it after
    /// the turn it ended at `ended`.
    fn unread(&self, parent: &str, ended: i64) -> bool {
        self.reports
            .iter()
            .filter(|r| r.parent == parent && r.what.wakes())
            .any(|r| match r.state {
                NoticeState::Waiting => true,
                NoticeState::Delivered => r.delivered_at.is_some_and(|at| at >= ended),
                NoticeState::NotDelivered => false,
            })
    }

    /// Takes back the waiting reports that no longer hold: the question or
    /// the permission was answered, or the child is no longer under that
    /// parent (its mission was closed). Returns them.
    pub(crate) fn withdraw(&mut self, snapshot: &Snapshot, now: i64) -> Vec<Report> {
        let agent = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
        let stale = |r: &Report| {
            r.state == NoticeState::Waiting
                && !r.in_flight(now)
                && (r
                    .card
                    .as_ref()
                    .is_some_and(|card| !snapshot.decisions.iter().any(|d| &d.id == card))
                    || agent(&r.parent)
                        .is_some_and(|p| !matches!(p.place, Place::Lead | Place::Mission))
                    || (r.what != What::Unheard
                        && agent(&r.child).is_some()
                        && !delegation::above(snapshot, &r.child)
                            .iter()
                            .any(|a| a.session_id == r.parent)))
        };
        let taken: Vec<Report> = self.reports.iter().filter(|r| stale(r)).cloned().collect();
        self.reports.retain(|r| !taken.iter().any(|t| t.id == r.id));
        // Its child may only have moved, or been out of sight for a moment:
        // if the event still stands, it is said again, to who is above now.
        self.said
            .retain(|(key, _)| !taken.iter().any(|t| &t.key == key));
        taken
    }

    /// Puts back the reports that were handed over and that their parent, at
    /// rest, never read: it gave no sign of a turn since. `signs` holds the
    /// last sign of each parent at rest. Returns them.
    pub(crate) fn unread_again(&mut self, signs: &HashMap<String, i64>, now: i64) -> Vec<Report> {
        let mut back = Vec::new();
        for report in &mut self.reports {
            let Some(at) = report.delivered_at else {
                continue;
            };
            // A hook of a turn carried it: the turn read it, even one the
            // person interrupted after.
            let by_hook = report
                .via
                .as_deref()
                .is_some_and(|via| HOOKS.iter().any(|hook| via == format!("hook {hook}")));
            if report.state == NoticeState::Delivered
                && !by_hook
                && report.tries < ATTEMPTS
                && (DEAD_MS..WAITS_MS).contains(&(now - at))
                && signs.get(&report.parent).is_some_and(|sign| *sign < at)
            {
                report.state = NoticeState::Waiting;
                report.delivered_at = None;
                report.via = None;
                report.tries += 1;
                report.why = Some("handed over, and never read".to_owned());
                back.push(report.clone());
            }
        }
        back
    }

    /// Keeps the events not said yet as waiting reports; returns the new
    /// ones. `wake` is the person's setting. A question its terminal asks is not said again when a card held
    /// the same question moments before.
    pub(crate) fn record(&mut self, events: Vec<Event>, wake: bool, now: i64) -> Vec<Report> {
        let mut added = Vec::new();
        // A coordinator's rest is judged once its workers' reports are in.
        let (rests, first): (Vec<Event>, Vec<Event>) =
            events.into_iter().partition(|e| e.rested.is_some());
        for event in first.into_iter().chain(rests) {
            if self.said(&event.key) {
                continue;
            }
            // Old news: from before volee reported here, or a day old.
            if self.started_at.is_some_and(|start| event.at < start) || now - event.at >= WAITS_MS {
                self.said.push((event.key, now));
                continue;
            }
            if let Some((latest, mine)) = event.rested {
                // Said already, even if the worker that ended last is no
                // longer listed.
                if self.mission_said(&event.child, latest) {
                    continue;
                }
                // The coordinator has yet to read of its worker, or read of
                // it after this turn: it is not done.
                if wake && self.unread(&event.child, mine) {
                    continue;
                }
            }
            if event.key.starts_with("qt:") {
                let card_before = self.reports.iter().any(|r| {
                    r.child == event.child
                        && r.what == What::Question
                        && now - r.created_at < 2 * 60 * 60 * 1000
                });
                if card_before {
                    self.said.push((event.key, now));
                    continue;
                }
            }
            self.counter += 1;
            let card = ["q:", "ql:", "p:"]
                .iter()
                .find_map(|kind| event.key.strip_prefix(kind))
                .map(str::to_owned);
            let report = Report {
                card,
                id: format!("r{}", self.counter),
                key: event.key.clone(),
                parent: event.parent,
                parent_name: event.parent_name,
                child: event.child,
                child_name: event.child_name,
                what: event.what,
                summary: event.summary,
                text: event.text,
                created_at: now,
                state: NoticeState::Waiting,
                via: None,
                delivered_at: None,
                tries: 0,
                why: None,
                sending_until: None,
            };
            self.said.push((event.key, now));
            self.reports.push(report.clone());
            added.push(report);
        }
        if self.said.len() > KEPT_KEYS {
            let extra = self.said.len() - KEPT_KEYS;
            self.said.drain(..extra);
        }
        if self.reports.len() > KEPT_REPORTS {
            let extra = self.reports.len() - KEPT_REPORTS;
            // The oldest that are settled go first; a waiting one stays.
            let mut dropped = 0;
            self.reports.retain(|r| {
                if dropped < extra && r.state != NoticeState::Waiting {
                    dropped += 1;
                    false
                } else {
                    true
                }
            });
        }
        added
    }

    fn waiting_for(&self, parent: &str) -> Vec<&Report> {
        self.reports
            .iter()
            .filter(|r| r.parent == parent && r.state == NoticeState::Waiting)
            .collect()
    }

    /// Whom to wake now, and what to give up. `parents` says what each
    /// parent with waiting reports is; `wake` is the person's setting.
    pub(crate) fn plan(
        &self,
        parents: &HashMap<String, Parent>,
        wake: bool,
        program: &str,
        now: i64,
    ) -> Vec<Step> {
        let mut by_parent: BTreeMap<&str, Vec<&Report>> = BTreeMap::new();
        for report in self
            .reports
            .iter()
            .filter(|r| r.state == NoticeState::Waiting && !r.in_flight(now))
        {
            by_parent.entry(&report.parent).or_default().push(report);
        }
        let mut steps = Vec::new();
        for (parent, reports) in by_parent {
            let (old, fresh): (Vec<&Report>, Vec<&Report>) = reports
                .into_iter()
                .partition(|r| now - r.created_at >= WAITS_MS);
            if !old.is_empty() {
                steps.push(Step::GiveUp {
                    ids: old.iter().map(|r| r.id.clone()).collect(),
                    why: "it waited 24 hours for a turn of its parent".to_owned(),
                });
            }
            if fresh.is_empty() {
                continue;
            }
            match parents.get(parent).unwrap_or(&Parent::Gone) {
                Parent::Gone => steps.push(Step::GiveUp {
                    ids: fresh.iter().map(|r| r.id.clone()).collect(),
                    why: "its parent is no longer listed by Claude Code".to_owned(),
                }),
                Parent::Busy => {}
                Parent::Rests | Parent::Stopped => {
                    if !wake || !fresh.iter().any(|r| r.what.wakes()) {
                        continue;
                    }
                    let newest = fresh.iter().map(|r| r.created_at).max().unwrap_or(now);
                    let last = self.wakes.get(parent).copied().unwrap_or(i64::MIN);
                    if now - newest < GROUP_MS || now.saturating_sub(last) < WAKE_EVERY_MS {
                        continue;
                    }
                    steps.push(Step::Wake {
                        parent: parent.to_owned(),
                        ids: fresh.iter().map(|r| r.id.clone()).collect(),
                        text: letter(&fresh, None, program),
                    });
                }
            }
        }
        steps
    }

    /// Marks these reports as carried by a wake that starts now.
    pub(crate) fn sending(&mut self, ids: &[String], now: i64) {
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.sending_until = Some(now + SENDING_MS);
            }
        }
    }

    /// Marks these reports delivered.
    pub(crate) fn delivered(&mut self, ids: &[String], via: &str, now: i64) {
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.state = NoticeState::Delivered;
                report.via = Some(via.to_owned());
                report.delivered_at = Some(now);
                report.why = None;
                report.sending_until = None;
            }
        }
    }

    /// A wake that did not deliver: tried again in a minute, given up after
    /// [`ATTEMPTS`].
    pub(crate) fn missed(&mut self, ids: &[String], why: &str) {
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.tries += 1;
                report.why = Some(why.to_owned());
                report.sending_until = None;
                if report.tries >= ATTEMPTS {
                    report.state = NoticeState::NotDelivered;
                }
            }
        }
    }

    /// Marks these reports as never delivered.
    pub(crate) fn give_up(&mut self, ids: &[String], why: &str) {
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.state = NoticeState::NotDelivered;
                report.why = Some(why.to_owned());
            }
        }
    }

    /// What a hook of `parent` carries: every report that waits for it.
    pub(crate) fn take(
        &mut self,
        parent: &str,
        hook: &str,
        program: &str,
        now: i64,
    ) -> Option<(String, Vec<Report>)> {
        // A report a wake carries now is in the turn that fired this hook.
        let waiting: Vec<Report> = self
            .waiting_for(parent)
            .into_iter()
            .filter(|r| !r.in_flight(now))
            .cloned()
            .collect();
        if waiting.is_empty() {
            return None;
        }
        let refs: Vec<&Report> = waiting.iter().collect();
        let text = letter(&refs, None, program);
        let ids: Vec<String> = waiting.iter().map(|r| r.id.clone()).collect();
        self.delivered(&ids, &format!("hook {hook}"), now);
        Some((text, waiting))
    }

    /// The interface's view of the reports made for `parent`.
    pub(crate) fn view(&self, parent: &str, now: i64) -> Option<ReportView> {
        let newest = self.reports.iter().rev().find(|r| r.parent == parent)?;
        let waiting = self.waiting_for(parent).len();
        let state = if newest.state == NoticeState::Waiting && now - newest.created_at >= WAITS_MS {
            NoticeState::NotDelivered
        } else {
            newest.state
        };
        Some(ReportView {
            state,
            summary: newest.summary.clone(),
            created_at: newest.created_at,
            via: newest.via.clone(),
            why: newest.why.clone(),
            waiting,
        })
    }
}

static LOCK: Mutex<()> = Mutex::new(());

fn read_file(path: &Path) -> File {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write_file(path: &Path, file: &File) -> std::io::Result<()> {
    let temporary = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(file).map_err(std::io::Error::other)?;
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

/// Reads the file, lets `change` change it, and writes it back when it says
/// so, under the lock.
pub(crate) fn update<T>(path: &Path, change: impl FnOnce(&mut File) -> (T, bool)) -> T {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read_file(path);
    let (out, changed) = change(&mut file);
    if changed && let Err(error) = write_file(path, &file) {
        tracing::warn!(%error, "cannot write the reports to parents");
    }
    out
}

/// The file, read under the lock.
pub(crate) fn read(path: &Path) -> File {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    read_file(path)
}

/// The volee command a parent can run: the one the person named
/// (`VOLEE_COMMAND`), else this program when it is called volee, else
/// `volee`.
pub(crate) fn program() -> String {
    if std::env::var_os(volee_proto::paths::COMMAND_ENV).is_some_and(|v| !v.is_empty()) {
        return volee_proto::command_name();
    }
    std::env::current_exe()
        .ok()
        .filter(|path| path.file_name().is_some_and(|name| name == "volee"))
        .map_or_else(volee_proto::command_name, |path| {
            volee_mux::shell::quote(&path.display().to_string())
        })
}

/// What the hooks of `session` say of its last turn. A subagent's are passed
/// over: they carry its `agent_id`.
fn stop_facts(store: &volee_store::Store, session: &str) -> StopFacts {
    let newest = |events: &[&str], containing: &str| {
        store
            .hook_events_named(session, events, containing, WINDOW)
            .unwrap_or_default()
            .into_iter()
            .rev()
            .find_map(|event| {
                let value: serde_json::Value =
                    serde_json::from_str(&event.payload).unwrap_or_default();
                value
                    .get("agent_id")
                    .is_none_or(serde_json::Value::is_null)
                    .then_some((event, value))
            })
    };
    let stop = newest(&["Stop", "StopFailure"], "");
    let active = newest(&["UserPromptSubmit", "PreToolUse", "PostToolUse"], "");
    let wrote =
        newest(&["PreToolUse"], "\"tool_name\":\"SendMessage\"").and_then(|(event, value)| {
            let input = value.get("tool_input")?;
            let text = |key: &str| input.get(key).and_then(serde_json::Value::as_str);
            Some(Wrote {
                seq: event.seq,
                to: text("to")?.to_owned(),
                words: text("message").or_else(|| text("summary"))?.to_owned(),
                at: event.received_at,
            })
        });
    let ended = stop.as_ref().map(|(event, _)| event.seq);
    let open = active
        .map(|(event, _)| (event.seq, event.received_at))
        .filter(|(seq, _)| ended.is_none_or(|ended| *seq > ended));
    let Some((stop, value)) = stop else {
        return StopFacts {
            open,
            wrote,
            ..StopFacts::default()
        };
    };
    let text = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    StopFacts {
        last_words: text("last_assistant_message"),
        background_tasks: value
            .get("background_tasks")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len),
        turn: Some(stop.seq),
        at: Some(stop.received_at),
        error: (stop.event == "StopFailure")
            .then(|| text("error").unwrap_or_else(|| "unknown".to_owned())),
        open,
        wrote,
    }
}

/// The workers volee launched straight under a lead whose session Claude Code
/// no longer lists: nothing else shows them, and their lead must still hear
/// how they ended.
fn delisted(
    launches: &[LaunchRecord],
    snapshot: &Snapshot,
    last: impl Fn(&str) -> Option<(String, i64)>,
    now: i64,
) -> Vec<UiAgent> {
    // A listing that failed proves nothing.
    if snapshot.updated_at.is_none() || snapshot.error.is_some() {
        return Vec::new();
    }
    let shown = |id: &str| snapshot.agents.iter().any(|a| a.session_id == id);
    launches
        .iter()
        .filter(|r| r.kind == Place::Worker && r.mission.is_none())
        .filter_map(|record| {
            let session = record.session_id.as_deref().filter(|id| !shown(id))?;
            let parent = record.parent.as_deref().filter(|id| shown(id))?;
            let (event, at) = last(session)?;
            (event == "SessionEnd" || now - at >= DEAD_MS).then(|| UiAgent {
                session_id: session.to_owned(),
                name: Some(record.name.clone()),
                place: Place::Worker,
                parent: Some(parent.to_owned()),
                state: Some(AgentState::Stopped),
                since: Some(at),
                cwd: record.cwd.clone(),
                ..UiAgent::default()
            })
        })
        .collect()
}

/// What the watcher needs.
pub(crate) struct Watcher {
    pub(crate) path: PathBuf,
    pub(crate) database: PathBuf,
    pub(crate) settings: volee_config::Reports,
    pub(crate) delegation: Arc<delegation::Setting>,
    pub(crate) actions: Arc<crate::actions::Actions>,
    pub(crate) agents: Arc<crate::agents_view::Agents>,
    pub(crate) snapshots: watch::Receiver<Option<Arc<Snapshot>>>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

/// Makes the reports and wakes the parents, each time the snapshot changes
/// and every ten seconds (a stop settles, a minute passes).
pub(crate) async fn watch(mut watcher: Watcher, mut stop: watch::Receiver<bool>) {
    if !watcher.settings.enabled {
        return;
    }
    let store = match volee_store::Store::open(&watcher.database) {
        Ok(store) => Arc::new(Mutex::new(store)),
        Err(error) => {
            tracing::warn!(%error, "reports to parents are off: the hook database cannot be read");
            return;
        }
    };
    let program = program();
    loop {
        let snapshot = watcher.snapshots.borrow_and_update().clone();
        if let Some(snapshot) = snapshot {
            let (path, store, actions, agents, program, wake, delegation) = (
                watcher.path.clone(),
                Arc::clone(&store),
                Arc::clone(&watcher.actions),
                Arc::clone(&watcher.agents),
                program.clone(),
                watcher.settings.wake,
                Arc::clone(&watcher.delegation),
            );
            let handle = tokio::runtime::Handle::current();
            let _ = tokio::task::spawn_blocking(move || {
                round(
                    &path,
                    &snapshot,
                    &store,
                    &actions,
                    &agents,
                    &handle,
                    &program,
                    wake,
                    delegation.on(),
                );
            })
            .await;
        }
        tokio::select! {
            changed = watcher.snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(Duration::from_secs(10)) => {}
            _ = stop.changed() => return,
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn round(
    path: &Path,
    snapshot: &Snapshot,
    store: &Mutex<volee_store::Store>,
    actions: &crate::actions::Actions,
    agents: &crate::agents_view::Agents,
    handle: &tokio::runtime::Handle,
    program: &str,
    wake: bool,
    lead_answers: bool,
) {
    let now = now_ms();
    if read(path).lead_answers != lead_answers {
        update(path, |file| {
            file.lead_answers = lead_answers;
            ((), true)
        });
        actions.note(&volee_store::NewJournalEntry {
            at: now,
            repo: "",
            branch: "config.lua",
            tip: "",
            kind: "setting",
            ok: true,
            automatic: false,
            message: if lead_answers {
                "The lead may answer the questions of its agents for you (lead.answers = true)"
            } else {
                "Only you answer the questions of the agents (lead.answers = false)"
            },
        });
    }
    let (whole, stops, with_workers) = {
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        let launches: Vec<LaunchRecord> = store
            .open_launches()
            .unwrap_or_default()
            .iter()
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect();
        let last = |session: &str| {
            store
                .hook_events(&volee_store::HookFilter {
                    session_id: Some(session.to_owned()),
                    limit: Some(1),
                })
                .ok()?
                .pop()
                .map(|event| (event.event, event.received_at))
        };
        let mut whole = snapshot.clone();
        whole
            .agents
            .extend(delisted(&launches, snapshot, last, now));
        let stops: HashMap<String, StopFacts> = whole
            .agents
            .iter()
            .filter(|a| a.parent.is_some() || a.place == Place::Lead)
            .map(|a| (a.session_id.clone(), stop_facts(&store, &a.session_id)))
            .collect();
        let with_workers: HashSet<String> = launches
            .into_iter()
            .filter(|r| r.kind == Place::Worker)
            .filter_map(|r| r.mission)
            .collect();
        (whole, stops, with_workers)
    };
    let found = events(&whole, &stops, &with_workers, lead_answers, program, now);
    // A stopped parent that a wake resumed shows a turn, or its report goes
    // again; one that works will read it.
    let signs: HashMap<String, i64> = whole
        .agents
        .iter()
        .filter(|a| at_rest(a.state.as_ref()))
        .filter_map(|a| Some((a.session_id.clone(), stops.get(&a.session_id)?.sign()?)))
        .collect();
    let (added, taken, back) = update(path, |file| {
        let back = file.unread_again(&signs, now);
        let first = file.started_at.is_none();
        file.started_at.get_or_insert(now);
        let taken = file.withdraw(&whole, now);
        let said = file.said.len();
        let added = file.record(found, wake, now);
        let changed = first
            || !added.is_empty()
            || !taken.is_empty()
            || !back.is_empty()
            || file.said.len() != said;
        ((added, taken, back), changed)
    });
    for report in &back {
        note(
            actions,
            report,
            now,
            false,
            "handed over, but its parent did no turn since: it goes again",
        );
    }
    for report in &taken {
        note(actions, report, now, true, "taken back: it no longer holds");
    }
    for report in &added {
        note(actions, report, now, true, "waits for a turn of its parent");
    }
    // Who each parent with waiting reports is now: Claude Code's listing
    // first, else the snapshot, which keeps a session volee launched after
    // Claude Code stopped listing it.
    let view = agents.peek();
    let subject_of = |parent: &str| -> Option<(crate::actions::fix::Subject, Parent, bool)> {
        if let Some(card) = view
            .as_ref()
            .and_then(|v| v.agents.iter().find(|c| c.session_id == parent))
        {
            let state = if busy(Some(&card.state)) {
                Parent::Busy
            } else if card.state == AgentState::Lost {
                Parent::Gone
            } else if card.alive && card.pid.is_some() {
                Parent::Rests
            } else {
                Parent::Stopped
            };
            let subject = crate::actions::fix::Subject {
                session_id: card.session_id.clone(),
                cwd: card.cwd.clone(),
                pid: card.pid,
                alive: card.alive,
            };
            return Some((subject, state, card.state == AgentState::Working));
        }
        let kept = snapshot.agents.iter().find(|a| a.session_id == parent)?;
        let subject = crate::actions::fix::Subject {
            session_id: kept.session_id.clone(),
            cwd: kept.cwd.clone(),
            pid: None,
            alive: false,
        };
        let state = if kept.cwd.as_os_str().is_empty() {
            Parent::Gone
        } else {
            Parent::Stopped
        };
        Some((subject, state, false))
    };
    let parents: HashMap<String, Parent> = read(path)
        .reports
        .iter()
        .filter(|r| r.state == NoticeState::Waiting)
        .map(|r| {
            let state = subject_of(&r.parent).map_or(Parent::Gone, |(_, state, _)| state);
            (r.parent.clone(), state)
        })
        .collect();
    let todo = read(path).plan(&parents, wake, program, now);
    let mut unheard: Vec<Report> = Vec::new();
    for step in todo {
        match step {
            Step::GiveUp { ids, why } => {
                let gone = update(path, |file| {
                    let gone: Vec<Report> = file
                        .reports
                        .iter()
                        .filter(|r| ids.contains(&r.id))
                        .cloned()
                        .collect();
                    file.give_up(&ids, &why);
                    (gone, true)
                });
                for report in &gone {
                    note(
                        actions,
                        report,
                        now,
                        false,
                        &format!("not delivered: {why}"),
                    );
                }
                unheard.extend(gone);
            }
            Step::Wake { parent, ids, .. } => {
                let Some((subject, _, working)) = subject_of(&parent) else {
                    continue;
                };
                update(path, |file| {
                    file.wakes.insert(parent.clone(), now);
                    file.sending(&ids, now);
                    ((), true)
                });
                let reports: Vec<Report> = read(path)
                    .reports
                    .into_iter()
                    .filter(|r| ids.contains(&r.id))
                    .collect();
                let done = actions.deliver_report(handle, &subject, working, |nonce| {
                    letter(&reports.iter().collect::<Vec<_>>(), Some(nonce), program)
                });
                let after = now_ms();
                unheard.extend(update(path, |file| {
                    match &done {
                        // The wake began at `now`: the turn it started may
                        // already have ended.
                        Ok(via) => file.delivered(&ids, via, now),
                        Err(why) => file.missed(&ids, why),
                    }
                    let lost: Vec<Report> = file
                        .reports
                        .iter()
                        .filter(|r| ids.contains(&r.id) && r.state == NoticeState::NotDelivered)
                        .cloned()
                        .collect();
                    (lost, true)
                }));
                for report in &reports {
                    let (ok, said) = match &done {
                        Ok(via) => (true, format!("delivered, its parent woken ({via})")),
                        Err(why) => (false, format!("wake failed: {why}")),
                    };
                    note(actions, report, after, ok, &said);
                }
            }
        }
    }
    let up = escalate(&unheard, &whole, now);
    let added = update(path, |file| {
        let added = file.record(up, wake, now);
        let changed = !added.is_empty();
        (added, changed)
    });
    for report in &added {
        note(actions, report, now, true, "waits for a turn of its parent");
    }
}

/// The reports a coordinator will never read, for the lead above it.
fn escalate(unheard: &[Report], snapshot: &Snapshot, now: i64) -> Vec<Event> {
    unheard
        .iter()
        .filter_map(|report| {
            let agent = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
            let coordinator = agent(&report.parent).filter(|a| a.place == Place::Mission)?;
            let lead = agent(coordinator.parent.as_deref()?).filter(|a| a.place == Place::Lead)?;
            Some(Event {
                key: format!("u:{}", report.id),
                parent: lead.session_id.clone(),
                parent_name: lead.name.clone(),
                child: coordinator.session_id.clone(),
                child_name: coordinator.name.clone(),
                what: What::Unheard,
                summary: format!(
                    "{} could not be told: {}",
                    name_of(coordinator),
                    report.summary
                ),
                text: format!(
                    "volee could not reach the {} ({}). It was to hear: {}",
                    role_of(coordinator),
                    report.why.as_deref().unwrap_or("no reason known"),
                    report.text
                ),
                at: now,
                rested: None,
            })
        })
        .collect()
}

/// Writes the Journal line of a report.
pub(crate) fn note(
    actions: &crate::actions::Actions,
    report: &Report,
    at: i64,
    ok: bool,
    said: &str,
) {
    let parent = report
        .parent_name
        .clone()
        .unwrap_or_else(|| report.parent.chars().take(8).collect());
    let message = format!("report to {parent}: {}, {said}", report.summary);
    actions.note(&volee_store::NewJournalEntry {
        at,
        repo: "",
        branch: report.child_name.as_deref().unwrap_or(&report.child),
        tip: "",
        kind: "report",
        ok,
        automatic: true,
        message: &message,
    });
}

#[cfg(test)]
mod tests;
