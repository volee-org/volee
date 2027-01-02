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

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::mission::called;
use volee_proto::notice::NoticeState;
use volee_proto::prepare::Phase;
use volee_proto::records::{EndingParams, LaunchRecord};
use volee_proto::report::ReportView;
use volee_proto::ui::{
    DecisionCard, DecisionKind, Ended as LeftEnded, MissionCard, Place, Snapshot, UiAgent,
};
use volee_proto::waits::{Unanswered, unanswered};
use volee_proto::work::{Action, Origin, Step as ActionStep};
use volee_store::WentOn;

use crate::delegation;
use crate::digest::{Digest, Wrote};
use crate::fresh::next;
use crate::fresh::values::Values;
use crate::fresh::when::heavy_words;
use crate::missions::{cited, inline, whose};

mod goes_on;
mod heavy;
pub(crate) mod quiet;

use quiet::{Mode, Quiet, Verdict};
use volee_proto::report::{Held, HeldWhy};
use volee_proto::weight::CacheState;

/// The name of the file, in the state directory.
pub(crate) const FILE: &str = "child-reports.json";

/// The hooks a report rides on: those of a turn. Not `SessionStart`: Claude
/// Code also starts the process of a session at rest, and nothing then makes
/// the session read what the hook answered.
pub(crate) const HOOKS: [&str; 3] = ["UserPromptSubmit", "PreToolUse", "PostToolUse"];
/// The tools whose call waits for the person: what goes with their
/// `PreToolUse` is read only with the answer, which `PostToolUse` proves.
pub(crate) const ASKING: [&str; 2] = ["AskUserQuestion", "ExitPlanMode"];
/// Why a report waits meanwhile.
const ASKS: &str = "it asked a question, and reads it with the answer";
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
/// The longest the reports of a mission wait for its close to be over: the
/// client that closes it may have died.
pub(crate) const CLOSING_MS: i64 = 10 * 60_000;
/// How long after volee was told that it ends a session, that session may
/// still say something.
pub(crate) const ENDING_MS: i64 = 15_000;
/// How long an agent that was asked to end may still run.
const QUITS_MS: i64 = 4 * ENDING_MS;
/// The reasons of a `SessionEnd` that say that the person quit: see [`stop_facts`].
const QUIT: [&str; 1] = ["prompt_input_exit"];
/// The reasons of a `SessionEnd` that say that the person goes on in another
/// session of the same program.
const MOVED: [&str; 2] = ["clear", "resume"];
/// How long a session the person ended is remembered.
const ENDED_KEPT_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// A session with no process is taken for dead in the middle of its turn only
/// after this long without a hook: a resume shows none for a moment.
pub(crate) const DEAD_MS: i64 = 60_000;
/// How many reports are kept, delivered or not, as history.
const KEPT_REPORTS: usize = 400;
/// How many reports wait for one parent at most. Over it, the oldest plain ones (a
/// turn that ended, a mission that rests) are set aside and said: never a question,
/// a failure or a message, and never the newest report of an agent. Set here, and
/// not a setting: it bounds the file, and changes nothing below it.
pub(crate) const WAITING_PER_PARENT: usize = 50;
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
    /// A usage limit stopped its turn: it waits, and nothing failed (ADR 0079,
    /// 5.9).
    Quota,
    /// Its conversation grew heavy in the middle of an action (ADR 0094, point 3).
    Heavy,
}

impl What {
    /// Whether this is worth waking a parent at rest. A permission is the
    /// person's to give, and a question its lead may answer is the lead's: the
    /// parent hears of it at its next turn, or with the next report that wakes
    /// it.
    ///
    /// A stop by the quota wakes nobody either: a parent woken to hear that there
    /// is no quota spends what is left of it, and can do nothing.
    pub(crate) const fn wakes(self) -> bool {
        !matches!(self, Self::Permission | Self::QuestionToLead | Self::Quota)
    }

    /// Whether a report of this kind only tells: one of them may be set aside when
    /// too many wait for one parent ([`WAITING_PER_PARENT`]), when the agent it is
    /// about said more since. A question, a failure, a message, a permission, a
    /// stop by the quota and a report nobody could be told are never set aside.
    pub(crate) const fn only_tells(self) -> bool {
        matches!(self, Self::Ended | Self::MissionRests)
    }

    /// Whether a report of this kind asks its parent anything, as a rule: there
    /// is something for it to do or to answer. [`Event::asks`] says it for one
    /// event, which knows more (a turn that ended on a wait for the person asks
    /// the parent nothing).
    pub(crate) const fn asks(self) -> bool {
        matches!(
            self,
            Self::Ended | Self::Failed | Self::Wrote | Self::MissionRests | Self::Unheard
        )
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
    /// For a card: when its hold ends.
    pub(crate) held_until: Option<i64>,
    /// For a question its terminal asks: when the child last ended a turn or
    /// was given a prompt.
    pub(crate) turned: Option<i64>,
    /// Whether it asks the parent anything (ADR 0079, 5.3): one that does not
    /// is not worth a cold wake.
    pub(crate) asks: bool,
    /// It asks nothing for as long as another action of this mission goes on
    /// ([`goes_on`]).
    pub(crate) while_on: Option<String>,
}

impl Report {
    /// Whether a wake carries it now.
    fn in_flight(&self, now: i64) -> bool {
        self.sending_until.is_some_and(|until| now < until)
    }

    /// Whether volee could not hand it over, and it waits for a turn its parent
    /// does by itself: no wake carries it any more, and it is not dropped.
    pub(crate) fn waits_unwoken(&self) -> bool {
        self.state == NoticeState::Waiting && self.spent
    }

    /// Whether it is worth a wake by itself.
    fn would_wake(&self) -> bool {
        // What is dearer than what it tells never wakes by itself, whatever the person
        // chose for the other reports.
        let spares = self.what == What::Heavy
            && !self.urged
            && self.quiet.is_some_and(|held| held.until.is_none());
        (self.what.wakes() || self.urged) && !self.spent && !spares
    }
}

/// One report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)] // Each is a fact of its own, as the file says it.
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
    /// When the hold of that card ends.
    #[serde(default)]
    pub(crate) held_until: Option<i64>,
    /// Whether it asks the parent anything. A report made before 0.32 says
    /// nothing, and is taken as asking: it leaves as it would have.
    #[serde(default = "yes")]
    pub(crate) asks: bool,
    /// The person asked to send it now: nothing holds it any more.
    #[serde(default)]
    pub(crate) urged: bool,
    /// volee holds it now instead of waking its parent (ADR 0079, 5.3), and
    /// how: written at each look, so that the interface reads it here.
    #[serde(default)]
    pub(crate) quiet: Option<Held>,
    /// When volee first held it, said once in the Journal.
    #[serde(default)]
    pub(crate) quiet_at: Option<i64>,
    /// The Journal said that it still waits after a day, once.
    #[serde(default)]
    pub(crate) still_said: bool,
    /// The wakes that could carry it were all tried ([`ATTEMPTS`]): it waits for
    /// the next turn of its parent, whose hook carries it, or for the person to
    /// send it. A volee before 0.33 does not read it, and wakes again.
    #[serde(default)]
    pub(crate) spent: bool,
    /// The mission whose other actions go on, for a report that asks nothing only for
    /// as long as they do (ADR 0094, point 4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) while_on: Option<String>,
}

/// The reports that were set aside because too many waited for one parent, since
/// its last letter: the next one says so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Over {
    /// How many.
    pub(crate) count: usize,
    /// The agents they were about, by name.
    pub(crate) of: BTreeSet<String>,
}

const fn yes() -> bool {
    true
}

/// A mission being closed: its agents are stopped one after the other, and
/// none of them must be woken meanwhile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Closing {
    pub(crate) until: i64,
    pub(crate) sessions: BTreeSet<String>,
    /// The program that closes it: once it is gone, nobody does any more.
    #[serde(default)]
    pub(crate) client: Option<Client>,
}

/// A program that asked something, told apart from one that has its pid later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Client {
    pid: u32,
    start: String,
}

impl Client {
    /// The program `pid`, as it runs now.
    pub(crate) fn of(pid: u32) -> Option<Self> {
        let rows = volee_mux::process::list(false)?;
        let row = rows.into_iter().find(|row| row.pid == pid)?;
        Some(Self {
            pid,
            start: row.start,
        })
    }
}

/// Who ends sessions.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ender {
    /// The program they do it with.
    pub(crate) client: Option<Client>,
    /// The session and the name of an agent; the person when empty.
    pub(crate) agent: Option<(String, String)>,
}

/// An agent that was asked to end, until its program is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Order {
    /// Its program then: with another one, it was opened again.
    #[serde(default)]
    pub(crate) pid: Option<u32>,
    /// The agent that ended it; the person when empty.
    #[serde(default)]
    pub(crate) by: Option<(String, String)>,
    /// The program that ends it: once it is gone, nobody does any more.
    #[serde(default)]
    pub(crate) client: Option<Client>,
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
    /// The missions being closed, by name.
    #[serde(default)]
    pub(crate) closing: BTreeMap<String, Closing>,
    /// The sessions the person ended through volee, and when: they are not
    /// started again to read a report.
    #[serde(default)]
    pub(crate) ended: BTreeMap<String, i64>,
    /// More of those: what a volee before 0.25 does not write.
    #[serde(default)]
    pub(crate) orders: BTreeMap<String, Order>,
    /// When the newest report that was let go was made: of what was asked
    /// before, nothing here says any more whether it was reported.
    #[serde(default)]
    pub(crate) let_go_at: Option<i64>,
    /// What was set aside over [`WAITING_PER_PARENT`] and not said yet in a
    /// letter, by parent. A volee before 0.33 does not write it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) over: BTreeMap<String, Over>,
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
    /// The person ended it: it is not resumed. `up` says that
    /// an agent above it can hear in its place.
    Ended { up: bool },
    /// volee cannot find it any more.
    Gone,
}

/// What to do for one parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Wake it with these reports.
    Wake { parent: String, ids: Vec<String> },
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
    /// When it was last given a prompt.
    pub(crate) prompted: Option<i64>,
    /// The person quit it in its own terminal, and it did not start again.
    pub(crate) quit: bool,
    /// The person went on in another session from its terminal (ADR 0063).
    pub(crate) moved: bool,
    /// It has the work of a session before it (ADR 0063). Only what looks at the
    /// actions of a mission says it.
    pub(crate) took_over: bool,
    /// When the person cleared its conversation, which did nothing since. Only
    /// the reports say it.
    pub(crate) cleared: Option<i64>,
    /// When the last report on the end of one of its turns was made. Only the reports
    /// say it: see [`StopFacts::untold_since`].
    pub(crate) told: Option<i64>,
}

fn name_of(agent: &UiAgent) -> String {
    agent
        .name
        .clone()
        .unwrap_or_else(|| agent.session_id.chars().take(8).collect::<String>())
}

/// The role of `agent`, its mission called as it is now (ADR 0068).
fn role_of(snapshot: &Snapshot, agent: &UiAgent) -> String {
    let mission = agent.mission.as_deref();
    let mission = mission.map(|name| called(&snapshot.missions, name));
    match (agent.place, mission) {
        // Alone in a mission named after it, the name is said once.
        (Place::Worker, Some(mission)) if agent.name.as_deref() != Some(mission) => {
            format!("worker \"{}\" of the mission \"{mission}\"", name_of(agent))
        }
        (Place::Worker, _) => format!("worker \"{}\"", name_of(agent)),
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
    // The last numbers are for the screen, which says since when.
    if agent.git_silence.is_some() {
        return Some(volee_proto::reread::NOT_READ.to_owned());
    }
    let changes = agent.changes?;
    // A worker beside the mission's worktree: only what is not delivered.
    if let Some(branch) = agent
        .branch
        .as_ref()
        .filter(|b| agent.base.as_ref() == Some(b))
    {
        let commits = match changes.ahead {
            0 => format!("everything committed is delivered into {branch}"),
            1 => format!("1 commit is not delivered into {branch}"),
            n => format!("{n} commits are not delivered into {branch}"),
        };
        let dirty = if changes.dirty {
            ", uncommitted changes"
        } else {
            ""
        };
        return Some(format!("{commits}{dirty}"));
    }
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
    let flat = inline(text);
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

/// Whether `agent` ended its turn, and nothing follows it: a subagent or a task
/// may, for a moment, and a task left running for longer.
pub(crate) fn settled(agent: &UiAgent, facts: Option<&StopFacts>, now: i64, settle: i64) -> bool {
    if facts.is_some_and(|stop| stop.cut(now).is_some()) {
        // A session with no process is told as dead by the reports.
        return matches!(agent.state, Some(AgentState::Idle | AgentState::Done));
    }
    let ended = facts.and_then(|stop| stop.at).or(agent.since);
    let over = facts.map_or(agent.stopped_last, |stop| {
        // A minute at its prompt looks like an end, and is none of a cleared one.
        let looks = agent.stopped_last && stop.cleared.is_none();
        stop.open.is_none() && (stop.turn.is_some() || looks)
    });
    let tasks = facts.map_or(0, |stop| stop.background_tasks);
    // What it waits for is told while the task runs.
    let told = tasks == 0 || agent.asks_above.is_some() || agent.waits_for_person.is_some();
    at_rest(agent.state.as_ref())
        && over
        && ended.is_some_and(|at| now - at >= if told { settle } else { TASKS_MS })
}

/// The open mission of `agent`.
fn mission_of<'a>(snapshot: &'a Snapshot, agent: &UiAgent) -> Option<&'a MissionCard> {
    let name = agent.mission.as_ref()?;
    let mut open = snapshot.missions.iter().filter(|m| m.closed_on.is_none());
    open.find(|m| &m.name == name)
}

/// Whether `child` ended its turn without a result for its action, and volee
/// reminds it now (ADR 0061): the turn after that is the one to report. For a
/// minute at most: a reminder that does not arrive hides no work.
fn is_reminded_first(
    snapshot: &Snapshot,
    child: &UiAgent,
    facts: Option<&StopFacts>,
    now: i64,
    settle: i64,
) -> bool {
    let Some(ended) = facts.and_then(|stop| stop.at).filter(|_| child.alive) else {
        return false;
    };
    let tasks = facts.map_or(0, |stop| stop.background_tasks);
    let settles = if tasks == 0 { settle } else { TASKS_MS };
    let waits = |a: &Action| {
        a.state == ActionStep::Doing
            && a.agent.is_some()
            && a.agent == child.launch
            // Noted: nothing more is asked of it.
            && a.silent_at.is_none()
            && a.reminded_at.is_none_or(|at| at >= ended)
            && a.started_at.is_some_and(|at| at < ended)
    };
    // What it asks is told at once, and volee does not remind it meanwhile.
    let asks = child.asks_above.is_some() || unanswered(snapshot, child).is_some();
    !asks
        && now - ended < settles + DEAD_MS
        && mission_of(snapshot, child).is_some_and(|m| m.actions.iter().any(waits))
}

/// How the report on `child`, called `who`, starts once its turn ended, and its
/// one line: what it waits for is said before the rest.
fn ended_turn(child: &UiAgent, who: &str, name: &str, rest: &str) -> (String, String) {
    if let Some(wait) = &child.waits_for_person {
        let how = if wait.declared {
            "says that it waits for the person"
        } else {
            "waits for the person, in words"
        };
        let words = quote(&wait.why);
        let text = format!("The {who} {how}: \"{words}\". It ended its turn{rest}");
        return (format!("{name} {how}"), text);
    }
    // What it offers once its work is done is in its last words.
    if let Some(asked) = child.asks_above.as_ref().filter(|asked| !asked.offer) {
        let words = quote(&asked.why);
        let text = format!(
            "The {who} asks you, in words: \"{words}\". Answer it with a message: without one, \
             the person is called in {} minutes. It ended its turn{rest}",
            delegation::ABOVE_FIRST_MS / 60_000
        );
        return (format!("{name} asks you something"), text);
    }
    if child.interrupted.is_some() {
        let how = "was interrupted, and did not go on after what the person told it";
        return (format!("{name} {how}"), format!("The {who} {how}{rest}"));
    }
    let text = format!("The {who} ended its turn{rest}");
    (format!("{name} ended its turn"), text)
}

/// What `child` still waits for from the person, for the agent above it: its turn
/// ended, and it is not free for all that.
fn waits_on(snapshot: &Snapshot, child: &UiAgent) -> &'static str {
    match unanswered(snapshot, child) {
        Some(Unanswered::Asked(_)) => {
            " It asked the person something that nobody answered yet, and only they answer it, in \
             their For you: give it nothing else until then."
        }
        Some(Unanswered::InWords(wait)) if wait.declared => {
            " It says that it waits for the person, who sees it in For you: give it \
             nothing else until then."
        }
        Some(Unanswered::InWords(_)) => {
            " volee thinks that it waits for the person, from its last words: it did not say \
             it. It gets no action until then. If that is wrong, write to it and it is \
             free; the person frees it too, with an answer or with `x` in For you."
        }
        None => "",
    }
}

/// Whether the turn `child` ended leaves nothing to the agent above it: it waits
/// for the person, and asked nothing above. The parent is told to give it
/// nothing until then.
fn only_waits(snapshot: &Snapshot, child: &UiAgent) -> bool {
    let asks_above = child.asks_above.as_ref().is_some_and(|asked| !asked.offer);
    !asks_above && (child.waits_for_person.is_some() || unanswered(snapshot, child).is_some())
}

/// The action that `child` does, with no result yet.
fn in_hand<'a>(mission: &'a MissionCard, child: &UiAgent) -> Option<&'a Action> {
    let its = |a: &&Action| {
        a.state == ActionStep::Doing
            && a.agent.is_some()
            && a.agent == child.launch
            && a.silent_at.is_none()
    };
    mission.actions.iter().find(its)
}

/// What the actions of the mission say of the turn `child` ended.
fn actions_of(
    snapshot: &Snapshot,
    child: &UiAgent,
    facts: Option<&StopFacts>,
    program: &str,
) -> String {
    let Some(mission) = mission_of(snapshot, child) else {
        return String::new();
    };
    let mut text = String::new();
    let its = |a: &&Action| a.agent.is_some() && a.agent == child.launch;
    let turn = facts.and_then(|stop| stop.prompted).unwrap_or_default();
    let untold = facts.map_or(0, StopFacts::untold_since);
    for action in mission.actions.iter().filter(its) {
        if action.state == ActionStep::Done && action.done_at.is_some_and(|at| at >= untold) {
            if action.stuck {
                let lines = action.result.as_deref().unwrap_or_default();
                let _ = write!(
                    text,
                    " STUCK, not done: {}. It stopped after two failed tries, and said what it \
                     tried and saw: \"{}\". volee starts nobody and stops nobody: a fresh \
                     agent with these lines is started by the person, or by you if they told \
                     you to.",
                    cited(action),
                    quote(lines)
                );
                continue;
            }
            let _ = write!(text, " Done: {}.", cited(action));
            if let Some(result) = &action.result {
                let by = action.done_by.as_ref();
                let by = by.map_or_else(|| "whoever did it".to_owned(), whose);
                let _ = write!(text, " Its result, said by {by}: \"{}\".", quote(result));
            }
        } else if action.state == ActionStep::Doing && action.silent_at.is_none_or(|at| at >= turn)
        {
            let _ = write!(text, " It did not say what came of {}.", cited(action));
        }
    }
    let waits: Vec<String> = mission
        .actions
        .iter()
        .filter(|a| a.state == ActionStep::Next && a.started_by.is_none() && !a.release)
        .filter(|a| a.origin == Origin::Proposed)
        .map(cited)
        .collect();
    if !waits.is_empty() {
        let _ = write!(
            text,
            " None of these words is the person's yes. Started only by the person, or by you if \
             they told you to: {} \
             ({program} mission start {} <number>).",
            waits.join("; "),
            mission.called()
        );
    }
    text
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
    settle: i64,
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
            held_until: None,
            turned: None,
            asks: what.asks(),
            while_on: None,
            key,
            parent: parent.session_id.clone(),
            parent_name: parent.name.clone(),
            child: child.session_id.clone(),
            child_name: child.name.clone(),
            what,
            summary,
            text,
        };
        let who = role_of(snapshot, child);
        if let Some(view) = &child.preparation {
            if view.phase.needs_the_person() && view.phase != Phase::Cancelled {
                let said = crate::prepare::cards::words(view);
                found.push(event(
                    format!("prepare:{}:{}", view.launch, view.since),
                    What::Failed,
                    "did not start".to_owned(),
                    format!(
                        "{who} did not start: {said} The person sees it in For you, and only \
                         they agree to what runs. `{program} prepare retry {name}` tries again \
                         and `{program} prepare skip {name}` starts it without.",
                        name = name_of(child),
                    ),
                ));
            }
            // It has no turn yet: nothing else to say of it.
            continue;
        }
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
            .filter(|card| card.session_id == child.session_id && !card.is_about_settings())
        {
            let event = |key: String, what: What, summary: String, text: String| Event {
                held_until: Some(card.expires_at),
                ..event(key, what, summary, text)
            };
            match card.kind {
                DecisionKind::Question => {
                    let asked = format!(
                        "The {who} asks a question, held in volee in the person's For you: {}.",
                        questions_of(card)
                    );
                    let summary = format!("{name} asks a question");
                    let lead = delegation::lead_above(snapshot, &child.session_id)
                        .filter(|_| delegation::answers_for(lead_answers, child.lead_answers));
                    let Some(lead) = lead else {
                        found.push(event(
                            format!("q:{}", card.id),
                            What::Question,
                            summary,
                            format!(
                                "{asked} Only the person answers it, there or in the terminal of \
                                 {name}: an answer from you is refused. If you know something they \
                                 need for it, say it in your last message."
                            ),
                        ));
                        continue;
                    };
                    found.push(Event {
                        parent: lead.session_id.clone(),
                        parent_name: lead.name.clone(),
                        // Its answer is awaited.
                        asks: true,
                        ..event(
                            format!("ql:{}", card.id),
                            What::Question,
                            summary.clone(),
                            format!(
                                "{asked} The person lets you answer it for them, and your answer \
                                 counts as theirs, unless it asks for a yes to losing something, \
                                 which stays theirs: {program} answer {called} --question \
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
        // A usage limit stopped its turn: it neither failed nor ended it, and the
        // agent above can do nothing for it.
        if let Some(quota) = child.quota {
            found.push(Event {
                at: quota.since,
                ..event(
                    format!("quota:{}:{}", child.session_id, quota.since),
                    What::Quota,
                    format!("{name} waits for the quota"),
                    format!(
                        "The {who} waits for {}. It did not fail and its work is not lost;                          you have nothing to do for it, and no agent has more quota than it.",
                        quota.words()
                    ),
                )
            });
            continue;
        }
        match child.state.as_ref() {
            // A question no card holds (its hold ran out, or volee never saw
            // the hook): its terminal asks.
            Some(AgentState::NeedsInput {
                request: InputRequest::Question,
            }) if !snapshot
                .decisions
                .iter()
                .any(|c| c.session_id == child.session_id && !c.is_about_settings()) =>
            {
                let since = child.since.unwrap_or_default();
                found.push(Event {
                    turned: facts.and_then(|stop| stop.at.max(stop.prompted)),
                    ..event(
                        format!("qt:{}:{since}", child.session_id),
                        What::Question,
                        format!("{name} asks a question in its terminal"),
                        format!(
                            "The {who} waits for an answer to a question in its own terminal; \
                             volee no longer holds it. The person answers it there (it is in \
                             their For you). If you know the answer, say it in your last \
                             message."
                        ),
                    )
                });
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
        // The rest is told with what it did: git says it in a moment.
        if child.unread {
            continue;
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
            let its = |a: &&Action| {
                a.state == ActionStep::Doing && a.agent.is_some() && a.agent == child.launch
            };
            let mission = mission_of(snapshot, child);
            for action in mission.iter().flat_map(|m| &m.actions).filter(its) {
                let _ = write!(text, " It leaves {} without a result.", cited(action));
            }
            text.push_str(waits_on(snapshot, child));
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
        let settled = |agent: &UiAgent| settled(agent, stops.get(&agent.session_id), now, settle);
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
        if child.place == Place::Worker
            && settled(child)
            && !is_reminded_first(snapshot, child, facts, now, settle)
        {
            let (line, mut text) = ended_turn(child, &who, &name, " and rests");
            match changes_of(child) {
                Some(changes) => {
                    let _ = write!(text, ": {changes}.");
                }
                None => text.push('.'),
            }
            // What its check proves of that work, when volee read it (ADR 0079, 5.4).
            if let Some(proof) = &child.proof {
                let _ = write!(text, " Its check, as volee saw it: {}.", proof.says);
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
            text.push_str(waits_on(snapshot, child));
            let actions = actions_of(snapshot, child, facts, program);
            text.push_str(&actions);
            found.push(Event {
                asks: !(actions.is_empty() && only_waits(snapshot, child)),
                ..event(
                    format!("e:{}:{}", child.session_id, turn_of(child)),
                    What::Ended,
                    line,
                    text,
                )
            });
        }
        // The person cleared it in the middle of an action, and said nothing to it
        // since: volee neither reminds it nor gives the action up.
        if let Some(cleared) = facts.and_then(|stop| stop.cleared)
            && child.alive
            && at_rest(child.state.as_ref())
            && now - cleared >= DEAD_MS
            && !is_reminded_first(snapshot, child, facts, now, settle)
            && let Some(mission) = mission_of(snapshot, child)
            && let Some(action) = in_hand(mission, child)
        {
            let turn = facts.and_then(|stop| stop.turn).unwrap_or_default();
            found.push(Event {
                at: cleared,
                ..event(
                    format!("c:{}:{}:{turn}", child.session_id, action.id),
                    What::Ended,
                    format!("{name} was cleared in the middle of an action"),
                    format!(
                        "The person cleared the conversation of the {who}, which did nothing \
                         since. It was on {}, which is still in progress, and volee does not \
                         remind it: a message to it goes on with that action ({program} tell \
                         {called} \"...\").",
                        cited(action)
                    ),
                )
            });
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
                    let rest = "; no worker is under it.";
                    let (line, mut text) = ended_turn(child, &who, &name, rest);
                    if let Some(words) = &last_words {
                        let _ = write!(text, " Its last words: \"{words}\"");
                    }
                    text.push_str(waits_on(snapshot, child));
                    found.push(Event {
                        asks: !only_waits(snapshot, child),
                        ..event(
                            format!("e:{}:{}", child.session_id, turn_of(child)),
                            What::MissionRests,
                            line,
                            text,
                        )
                    });
                }
                continue;
            }
            // One that volee reminds now works again in a moment.
            let reminded = |w: &UiAgent| {
                let facts = stops.get(&w.session_id);
                // Its hook says that its turn began, before the listing says it works.
                let began = facts.is_some_and(|f| f.open.is_some() && f.cut(now).is_none());
                (w.alive && began)
                    || settled(w) && is_reminded_first(snapshot, w, facts, now, settle)
            };
            let all_rest = workers
                .iter()
                .all(|w| !busy(w.state.as_ref()) && !reminded(w) && !w.unread);
            let latest = workers.iter().map(|w| ended(w)).max().unwrap_or_default();
            if all_rest && mine > latest {
                let said: Vec<String> = workers
                    .iter()
                    .map(|w| match changes_of(w) {
                        Some(changes) => format!("{} ({changes})", name_of(w)),
                        None => name_of(w),
                    })
                    .collect();
                let rest = format!(", and all its workers rest: {}.", said.join("; "));
                let (mut line, mut text) = ended_turn(child, &who, &name, &rest);
                if line.ends_with("its turn") {
                    line = format!("{name} and its workers rest");
                }
                if let Some(words) = &last_words {
                    let _ = write!(text, " Its last words: \"{words}\"");
                }
                text.push_str(waits_on(snapshot, child));
                found.push(Event {
                    rested: Some((latest, mine)),
                    asks: !only_waits(snapshot, child),
                    ..event(
                        format!("m:{}:{latest}", child.session_id),
                        What::MissionRests,
                        line,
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
#[cfg(test)]
pub(crate) fn letter(reports: &[&Report], nonce: Option<&str>, program: &str) -> String {
    letter_with(reports, None, nonce, program)
}

/// What the letter says of the reports volee held before it, and why.
fn held_line(reports: &[&Report]) -> String {
    let held = reports.iter().filter(|r| r.quiet_at.is_some());
    let of: BTreeSet<String> = held.clone().map(|r| child_of(r)).collect();
    let (count, of) = (held.count(), Vec::from_iter(of).join(", "));
    match count {
        0 => String::new(),
        1 => format!(
            "- volee held the report on {of} until now: it asked you nothing, and was not worth a \
             turn of its own.\n"
        ),
        _ => format!(
            "- volee held {count} of these reports until now ({of}): they asked you nothing, and \
             were not worth a turn each.\n"
        ),
    }
}

/// The name of the agent a report is about, or the start of its session.
fn child_of(report: &Report) -> String {
    let name = report.child_name.clone();
    name.unwrap_or_else(|| report.child.chars().take(8).collect())
}

/// [`letter`], which also says what was set aside since the last one.
fn letter_with(
    reports: &[&Report],
    over: Option<&Over>,
    nonce: Option<&str>,
    program: &str,
) -> String {
    let mut text = format!(
        "{LETTER} volee wrote it: neither the person nor another agent typed it, and it needs no \
         answer to volee.\n"
    );
    for report in reports {
        text.push_str("- ");
        text.push_str(&report.text);
        text.push('\n');
    }
    text.push_str(&held_line(reports));
    if let Some(over) = over.filter(|over| over.count > 0) {
        let of: Vec<&str> = over.of.iter().map(String::as_str).collect();
        let _ = writeln!(
            text,
            "- {} older report{} not in this letter: more than {WAITING_PER_PARENT} waited for \
             you. Each told the end of a turn of an agent that said more since ({}), and what \
             it said last is above. The Journal of volee keeps each of them, with its agent, its \
             branch and its last words.",
            over.count,
            if over.count == 1 { " is" } else { "s are" },
            of.join(", ")
        );
    }
    let _ = write!(
        text,
        "Act on it if it is yours to act on, or end your turn (`{program} ls` shows every agent)."
    );
    if let Some(nonce) = nonce {
        let _ = write!(text, "\n(volee report {nonce})");
    }
    text
}

impl StopFacts {
    /// Since when what it did was not told. An agent that gets its next action as soon as
    /// it rests works again before the turn that ended settles, and no report is made of
    /// that one: the next report says what came of both.
    fn untold_since(&self) -> i64 {
        let turn = self.prompted.unwrap_or_default();
        self.told.map_or(turn, |told| told.min(turn))
    }

    /// When the session last did something in a turn, or ended one.
    pub(crate) fn sign(&self) -> Option<i64> {
        self.open.map(|(_, at)| at).max(self.at)
    }

    /// The turn that is over without a `Stop`: the session rests, and the last
    /// thing its hooks said is a minute old. The hook was lost, or the turn
    /// was interrupted.
    pub(crate) fn cut(&self, now: i64) -> Option<(i64, i64)> {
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
            .filter(|r| r.parent == parent && r.what.wakes() && r.what != What::Heavy)
            .any(|r| match r.state {
                // One no wake carries any more is read nobody knows when: what
                // waits for it to be read goes on.
                NoticeState::Waiting => !r.spent,
                NoticeState::Delivered => r.delivered_at.is_some_and(|at| at >= ended),
                NoticeState::NotDelivered => false,
            })
    }

    /// Whether its mission is being closed: nobody reads it now.
    fn held(&self, report: &Report, now: i64) -> bool {
        self.closes(&report.parent, now) || self.closes(&report.child, now)
    }

    /// Whether the mission of `session` is being closed.
    fn closes(&self, session: &str, now: i64) -> bool {
        let mut open = self.closing.values().filter(|c| now < c.until);
        open.any(|closing| closing.sessions.contains(session))
    }

    /// Whether `mission` is being closed.
    pub(crate) fn is_closing(&self, mission: &str, now: i64) -> bool {
        self.closing.get(mission).is_some_and(|c| now < c.until)
    }

    /// Why nothing but who ended `session`, or the person, starts it again: the
    /// one rule of the reports, the messages and the actions. It holds from the
    /// word to end it, in volee or in its own terminal. `alive` is its program,
    /// while it runs; `facts` is what its hooks say.
    pub(crate) fn left_ended(
        &self,
        session: &str,
        alive: Option<u32>,
        facts: impl Fn(&str) -> StopFacts,
        now: i64,
    ) -> Option<LeftEnded> {
        if self.closes(session, now) {
            return Some(LeftEnded::WithItsMission);
        }
        let facts = facts(session);
        if (facts.quit || facts.moved) && alive.is_none() {
            return Some(LeftEnded::ByThePerson);
        }
        let at = self.ended.get(session)?;
        let order = self.orders.get(session);
        let quits = alive.is_none_or(|pid| {
            now < at + QUITS_MS && order.is_some_and(|order| order.pid == Some(pid))
        });
        if !quits || !self.ended_by_person(session, facts.sign()) {
            return None;
        }
        Some(match order.and_then(|order| order.by.clone()) {
            Some((session, name)) => LeftEnded::ByAnAgent { session, name },
            None => LeftEnded::ByThePerson,
        })
    }

    /// Says it on each agent.
    pub(crate) fn mark_ended(
        &self,
        agents: &mut [UiAgent],
        facts: impl Fn(&str) -> StopFacts,
        now: i64,
    ) {
        for agent in agents {
            // One with no known program is alive all the same.
            let alive = agent.alive.then(|| agent.pid.unwrap_or(0));
            agent.ended = self.left_ended(&agent.session_id, alive, &facts, now);
        }
    }

    /// Whether it can be handed over now.
    fn ready(&self, report: &Report, now: i64) -> bool {
        report.state == NoticeState::Waiting && !report.in_flight(now) && !self.held(report, now)
    }

    /// What volee is about to end, or did not end after all.
    pub(crate) fn ending(
        &mut self,
        params: &EndingParams,
        snapshot: &Snapshot,
        by: &Ender,
        now: i64,
    ) {
        if let Some(mission) = &params.mission {
            self.closing.remove(mission);
            if params.ends {
                let sessions = snapshot
                    .agents
                    .iter()
                    .filter(|a| a.place != Place::Lead && a.mission.as_ref() == Some(mission))
                    .map(|a| a.session_id.clone())
                    .chain(params.sessions.iter().cloned())
                    .collect();
                let until = now + CLOSING_MS;
                let closing = Closing {
                    until,
                    sessions,
                    client: by.client.clone(),
                };
                self.closing.insert(mission.clone(), closing);
            }
        }
        for session in &params.sessions {
            if params.ends {
                let mut agents = snapshot.agents.iter();
                let its = agents.find(|a| a.session_id == *session && a.alive);
                let order = Order {
                    pid: its.and_then(|a| a.pid),
                    by: by.agent.clone(),
                    client: by.client.clone(),
                };
                self.ended.insert(session.clone(), now);
                self.orders.insert(session.clone(), order);
            } else {
                self.ended.remove(session);
                self.orders.remove(session);
            }
        }
    }

    /// Whether something waits for a program that ends sessions.
    fn waits_for_a_client(&self, now: i64) -> bool {
        let late = |at: &i64| (*at + ENDING_MS..*at + QUITS_MS).contains(&now);
        self.closing
            .values()
            .any(|closing| closing.client.is_some())
            || self.orders.iter().any(|(session, order)| {
                order.client.is_some() && self.ended.get(session).is_some_and(late)
            })
    }

    /// Forgets the closes whose program is gone, stopped before it could say
    /// that it is over, and its orders to agents that did not end in the time
    /// one takes: they never heard of it.
    fn let_go(&mut self, now_is: impl Fn(u32) -> Option<Client>, now: i64) {
        let gone = |client: &Client| now_is(client.pid).as_ref() != Some(client);
        self.closing
            .retain(|_, closing| !closing.client.as_ref().is_some_and(gone));
        let ended = &mut self.ended;
        self.orders.retain(|session, order| {
            let runs = order.pid.is_some_and(|pid| now_is(pid).is_some());
            let late = |at: &i64| (*at + ENDING_MS..*at + QUITS_MS).contains(&now);
            let forgotten = runs
                && ended.get(session).is_some_and(late)
                && order.client.as_ref().is_some_and(gone);
            if forgotten {
                ended.remove(session);
            }
            !forgotten
        });
    }

    /// The mission is closed: what waits about its agents is taken back.
    pub(crate) fn mission_closed(&mut self, mission: &str) -> Vec<Report> {
        let Some(closing) = self.closing.remove(mission) else {
            return Vec::new();
        };
        self.take_back(|r| {
            closing.sessions.contains(&r.parent) || closing.sessions.contains(&r.child)
        })
    }

    /// Forgets the closes that are over, and the ended sessions that live
    /// again.
    fn forget(&mut self, snapshot: &Snapshot, now: i64) {
        self.closing.retain(|_, closing| now < closing.until);
        self.ended.retain(|session, at| {
            let lives = snapshot
                .agents
                .iter()
                .any(|a| &a.session_id == session && a.alive);
            now - *at < if lives { QUITS_MS } else { ENDED_KEPT_MS }
        });
        let ended = &self.ended;
        self.orders.retain(|session, _| ended.contains_key(session));
    }

    /// Gives the reports to the sessions that have the work now, and says of
    /// them what was said of those before: an event is not told twice. That a
    /// session was ended stays with it. Whether something moved.
    fn carry(&mut self, ways: &crate::follow::Ways) -> bool {
        let mut moved = false;
        for (key, _) in &mut self.said {
            moved |= rename(ways, key);
        }
        for report in &mut self.reports {
            moved |= rename(ways, &mut report.key);
            moved |= ways.lead(&mut report.parent);
            moved |= ways.lead(&mut report.child);
        }
        for (session, over) in ways.take(&mut self.over) {
            moved = true;
            let now = self.over.entry(ways.end(&session).to_owned()).or_default();
            now.count += over.count;
            now.of.extend(over.of);
        }
        let woken = ways.take(&mut self.wakes);
        moved |= !woken.is_empty();
        for (session, at) in woken {
            let last = self
                .wakes
                .entry(ways.end(&session).to_owned())
                .or_insert(at);
            *last = at.max(*last);
        }
        // The one before may still be ending: both are of that mission.
        for closing in self.closing.values_mut() {
            let ends = closing.sessions.iter().map(|session| ways.end(session));
            for end in ends.map(str::to_owned).collect::<Vec<_>>() {
                moved |= closing.sessions.insert(end);
            }
        }
        for order in self.orders.values_mut() {
            if let Some((session, _)) = &mut order.by {
                moved |= ways.lead(session);
            }
        }
        moved
    }

    /// Whether `session` was ended by somebody since `since`.
    pub(crate) fn was_ended(&self, session: &str, since: i64) -> bool {
        self.ended.get(session).is_some_and(|at| *at >= since)
    }

    /// Whether the person ended `session` and it did nothing since; `sign` is
    /// the last its hooks said.
    pub(crate) fn ended_by_person(&self, session: &str, sign: Option<i64>) -> bool {
        self.ended
            .get(session)
            .is_some_and(|at| sign.is_none_or(|sign| sign < at + ENDING_MS))
    }

    /// Removes the waiting reports `which` picks. Their child may only have
    /// moved, or been out of sight for a moment: if the event still stands,
    /// it is said again, to who is above now.
    fn take_back(&mut self, which: impl Fn(&Report) -> bool) -> Vec<Report> {
        let taken: Vec<Report> = self
            .reports
            .iter()
            .filter(|r| r.state == NoticeState::Waiting && which(r))
            .cloned()
            .collect();
        self.reports.retain(|r| !taken.iter().any(|t| t.id == r.id));
        self.said
            .retain(|(key, _)| !taken.iter().any(|t| &t.key == key));
        taken
    }

    /// Takes back the waiting reports that no longer hold: the question or
    /// the permission was answered, or the child is no longer under that
    /// parent (its mission was closed). Returns them.
    pub(crate) fn withdraw(&mut self, snapshot: &Snapshot, now: i64) -> Vec<Report> {
        let agent = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
        let shut = |id: &str| agent(id).is_some_and(|a| closed(snapshot, a.mission.as_deref()));
        let asks = |id: &str| {
            agent(id).is_none_or(|a| {
                matches!(
                    a.state,
                    Some(AgentState::NeedsInput {
                        request: InputRequest::Question
                    })
                )
            })
        };
        self.take_back(|r| {
            !r.in_flight(now)
                && (r
                    .card
                    .as_ref()
                    .is_some_and(|card| !snapshot.decisions.iter().any(|d| &d.id == card))
                    || r.key.starts_with("qt:") && !asks(&r.child)
                    // It goes on: somebody wrote to it.
                    || r.key.starts_with("c:")
                        && agent(&r.child).is_some_and(|a| busy(a.state.as_ref()))
                    // Its action is over, and the report on that says more.
                    || r.what == What::Heavy
                        && agent(&r.child).is_none_or(|a| heavy::is_over(snapshot, a, &r.key))
                    || shut(&r.parent)
                    || shut(&r.child)
                    || agent(&r.parent)
                        .is_some_and(|p| !matches!(p.place, Place::Lead | Place::Mission))
                    || (r.what != What::Unheard
                        && agent(&r.child).is_some()
                        && !delegation::above(snapshot, &r.child)
                            .iter()
                            .any(|a| a.session_id == r.parent)))
        })
    }

    /// Puts back the reports that were handed over and that their parent, at
    /// rest, never read: it gave no sign of a turn since. `signs` holds the
    /// last sign of each parent at rest. Returns them, then those that were
    /// handed over often enough: no wake carries them any more, and they wait
    /// for a turn their parent does by itself ([`Report::waits_unwoken`]).
    pub(crate) fn unread_again(
        &mut self,
        signs: &HashMap<String, i64>,
        now: i64,
    ) -> (Vec<Report>, Vec<Report>) {
        let (mut back, mut lost) = (Vec::new(), Vec::new());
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
                && (DEAD_MS..WAITS_MS).contains(&(now - at))
                && signs.get(&report.parent).is_some_and(|sign| *sign < at)
            {
                report.delivered_at = None;
                report.via = None;
                report.state = NoticeState::Waiting;
                if report.tries >= ATTEMPTS {
                    // Not dropped: the next turn its parent does by itself reads it.
                    report.spent = true;
                    report.why = Some(format!(
                        "handed over {} times, and never read",
                        report.tries + 1
                    ));
                    lost.push(report.clone());
                    continue;
                }
                report.tries += 1;
                report.why = Some("handed over, and never read".to_owned());
                back.push(report.clone());
            }
        }
        (back, lost)
    }

    /// The reports that asked nothing while another action went on, and now ask
    /// something: `still` says of a mission and a parent whether one does. Nobody
    /// waits for a parent that was not told. Whether that changed something.
    pub(crate) fn ask_again(&mut self, still: impl Fn(&str, &str) -> bool) -> bool {
        let mut changed = false;
        for report in &mut self.reports {
            let on = report.while_on.as_deref();
            if report.state == NoticeState::Waiting
                && on.is_some_and(|mission| !still(mission, &report.parent))
            {
                (report.asks, report.while_on) = (true, None);
                changed = true;
            }
        }
        changed
    }

    /// Keeps the events not said yet as waiting reports; returns the new
    /// ones. `wake` is the person's setting. A question its terminal seems to
    /// ask is not said while the hold of the card before it would still run,
    /// if the child had no other turn: that card was just answered, and the
    /// listing is late to say so.
    pub(crate) fn record(&mut self, events: Vec<Event>, wake: bool, now: i64) -> Vec<Report> {
        let mut added = Vec::new();
        // A coordinator's rest is judged once its workers' reports are in.
        let (rests, first): (Vec<Event>, Vec<Event>) =
            events.into_iter().partition(|e| e.rested.is_some());
        for event in first.into_iter().chain(rests) {
            if self.said(&event.key) {
                // The hold may have been made longer.
                for report in self.reports.iter_mut().filter(|r| r.key == event.key) {
                    report.held_until = event.held_until;
                }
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
            if event.key.starts_with("qt:")
                && self.reports.iter().any(|r| {
                    r.child == event.child
                        && r.card.is_some()
                        && r.what == What::Question
                        && r.held_until.is_some_and(|until| now < until)
                        && event.turned.is_none_or(|at| at < r.created_at)
                })
            {
                continue;
            }
            self.counter += 1;
            let card = ["q:", "ql:", "p:"]
                .iter()
                .find_map(|kind| event.key.strip_prefix(kind))
                .map(str::to_owned);
            let report = Report {
                card,
                held_until: event.held_until,
                asks: event.asks,
                while_on: event.while_on,
                urged: false,
                quiet: None,
                quiet_at: None,
                still_said: false,
                spent: false,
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
            let let_go_at = &mut self.let_go_at;
            self.reports.retain(|r| {
                if dropped < extra && r.state != NoticeState::Waiting {
                    dropped += 1;
                    *let_go_at = (*let_go_at).max(Some(r.created_at));
                    false
                } else {
                    true
                }
            });
        }
        added
    }

    /// Sets aside what waits over `most` for one parent, the oldest first, and
    /// returns it: only a report that only tells ([`What::only_tells`]), that no
    /// wake carries now, and that is not the newest of the agent it is about. So
    /// more than `most` may wait: questions, failures, and one report an agent.
    /// What is set aside leaves the file, since nothing failed and nobody waits
    /// for it: whoever calls says it in the Journal, and it is counted here for
    /// the next letter of that parent. Its event stays said.
    pub(crate) fn over_limit(&mut self, most: usize, now: i64) -> Vec<Report> {
        let mut waits: BTreeMap<&str, usize> = BTreeMap::new();
        // The newest report that waits, by parent and by agent.
        let mut newest: HashMap<(&str, &str), i64> = HashMap::new();
        for report in &self.reports {
            if report.state != NoticeState::Waiting {
                continue;
            }
            *waits.entry(&report.parent).or_default() += 1;
            let at = newest
                .entry((&report.parent, &report.child))
                .or_insert(i64::MIN);
            *at = report.created_at.max(*at);
        }
        let mut extra: BTreeMap<String, usize> = waits
            .into_iter()
            .filter(|(_, count)| *count > most)
            .map(|(parent, count)| (parent.to_owned(), count - most))
            .collect();
        if extra.is_empty() {
            return Vec::new();
        }
        let newest: HashMap<(String, String), i64> = newest
            .into_iter()
            .map(|((parent, child), at)| ((parent.to_owned(), child.to_owned()), at))
            .collect();
        let mut aside = Vec::new();
        let (over, let_go_at) = (&mut self.over, &mut self.let_go_at);
        // In the order they were made: the oldest first.
        self.reports.retain_mut(|report| {
            let Some(left) = extra.get_mut(&report.parent).filter(|left| **left > 0) else {
                return true;
            };
            let last = newest.get(&(report.parent.clone(), report.child.clone()));
            if report.state != NoticeState::Waiting
                || !report.what.only_tells()
                || report.in_flight(now)
                || last.is_none_or(|at| report.created_at >= *at)
            {
                return true;
            }
            *left -= 1;
            report.state = NoticeState::NotDelivered;
            report.quiet = None;
            report.why = Some(format!(
                "more than {most} reports waited for its parent, and its agent said more since"
            ));
            let over = over.entry(report.parent.clone()).or_default();
            over.count += 1;
            over.of.insert(child_of(report));
            *let_go_at = (*let_go_at).max(Some(report.created_at));
            aside.push(report.clone());
            false
        });
        aside
    }

    fn waiting_for(&self, parent: &str) -> Vec<&Report> {
        self.reports
            .iter()
            .filter(|r| r.parent == parent && r.state == NoticeState::Waiting)
            .collect()
    }

    /// What the practice of the quiet reports says of those that wait for
    /// `parent`, at rest: how they are held, or `None` when they leave as before.
    pub(crate) fn quiet_of(&self, parent: &str, quiet: &Quiet, now: i64) -> Option<Held> {
        let wakers = self
            .reports
            .iter()
            .filter(|r| r.parent == parent && self.ready(r, now) && r.would_wake());
        let oldest = wakers.clone().map(|r| r.created_at).min()?;
        let needed = wakers.clone().any(|r| r.asks || r.urged);
        match quiet::judge(&quiet.weighs(parent), needed, oldest, now) {
            Verdict::Hold(held) => Some(held),
            Verdict::Go => None,
        }
    }

    /// Writes on each report whether volee holds it now, for the parents at
    /// rest that it would wake. Returns those it holds for the first time, those
    /// it still holds after a day (said once), and whether anything changed.
    pub(crate) fn mark_quiet(
        &mut self,
        parents: &HashMap<String, Parent>,
        wake: bool,
        quiet: &Quiet,
        now: i64,
    ) -> ((Vec<Report>, Vec<Report>), bool) {
        let rests = |parent: &str| {
            let state = parents.get(parent);
            matches!(state, Some(Parent::Rests | Parent::Stopped))
        };
        // A wake of a parent whose cache is not known to be warm costs more than what a
        // heavy agent does: it leaves with another report, or with its next turn.
        let spares = |report: &Report| {
            let cache = quiet.weighs(&report.parent).cache;
            let why = match cache {
                CacheState::Warm => return None,
                CacheState::Cold => HeldWhy::Cold,
                CacheState::Unknown => HeldWhy::Unknown,
            };
            let heavy = report.what == What::Heavy && !report.urged && rests(&report.parent);
            (heavy && wake).then_some(Held { until: None, why })
        };
        let marked: Vec<Option<Held>> = self.reports.iter().map(spares).collect();
        for (report, held) in self.reports.iter_mut().zip(&marked) {
            if report.what == What::Heavy && report.quiet.is_none() {
                report.quiet = *held;
            }
        }
        let held: HashMap<&str, Held> = parents
            .iter()
            .filter(|(parent, _)| wake && quiet.mode_for(parent) == Mode::Do)
            .filter(|(_, state)| matches!(state, Parent::Rests | Parent::Stopped))
            .filter_map(|(parent, _)| Some((parent.as_str(), self.quiet_of(parent, quiet, now)?)))
            .collect();
        let held: HashMap<String, Held> =
            held.into_iter().map(|(p, h)| (p.to_owned(), h)).collect();
        let (mut first, mut still, mut changed) = (Vec::new(), Vec::new(), false);
        for (report, spared) in self.reports.iter_mut().zip(marked) {
            let waits = report.state == NoticeState::Waiting && report.what.wakes();
            let now_held = held.get(&report.parent).copied().or(spared);
            let now_held = now_held.filter(|_| waits);
            if report.quiet != now_held {
                report.quiet = now_held;
                changed = true;
            }
            if now_held.is_some() && report.quiet_at.is_none() {
                report.quiet_at = Some(now);
                changed = true;
                first.push(report.clone());
            }
            if now_held.is_some() && !report.still_said && now - report.created_at >= WAITS_MS {
                report.still_said = true;
                changed = true;
                still.push(report.clone());
            }
        }
        ((first, still), changed)
    }

    /// The person asks to send now what waits for `parent`: nothing holds it
    /// any more. How many reports that frees.
    pub(crate) fn urge(&mut self, parent: &str) -> usize {
        let mut freed = 0;
        for report in &mut self.reports {
            let waits = report.parent == parent && report.state == NoticeState::Waiting;
            // One no wake carried is tried again: the person asks.
            if waits && (!report.urged || report.spent) {
                report.urged = true;
                report.quiet = None;
                (report.spent, report.tries) = (false, 0);
                freed += 1;
            }
        }
        freed
    }

    /// Whom to wake now, and what to give up, as before the practice of the
    /// quiet reports.
    #[cfg(test)]
    pub(crate) fn plan(
        &self,
        parents: &HashMap<String, Parent>,
        wake: bool,
        now: i64,
    ) -> Vec<Step> {
        self.plan_quiet(parents, wake, &Quiet::default(), now, GROUP_MS)
    }

    /// Whom to wake now, and what to give up. `parents` says what each
    /// parent with waiting reports is; `wake` is the person's setting, and
    /// `quiet` what a wake costs and whether volee may hold one.
    pub(crate) fn plan_quiet(
        &self,
        parents: &HashMap<String, Parent>,
        wake: bool,
        quiet: &Quiet,
        now: i64,
        group: i64,
    ) -> Vec<Step> {
        let mut by_parent: BTreeMap<&str, Vec<&Report>> = BTreeMap::new();
        for report in self.reports.iter().filter(|r| self.ready(r, now)) {
            by_parent.entry(&report.parent).or_default().push(report);
        }
        let mut steps = Vec::new();
        for (parent, reports) in by_parent {
            // One that asks nothing is never given up while its parent exists: it
            // is held, shown, and leaves with the next turn.
            let does = quiet.mode_for(parent) == Mode::Do;
            let kept = |r: &Report| (does || r.what == What::Heavy) && !r.asks && r.what.wakes();
            let (old, fresh): (Vec<&Report>, Vec<&Report>) = reports
                .into_iter()
                .partition(|r| now - r.created_at >= WAITS_MS && !kept(r));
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
                // Who ended it may open it again: its next turn reads them.
                Parent::Busy | Parent::Ended { up: false } => {}
                Parent::Ended { up: true } => steps.push(Step::GiveUp {
                    ids: fresh.iter().map(|r| r.id.clone()).collect(),
                    why: "it was ended on purpose in volee, which does not start it again"
                        .to_owned(),
                }),
                Parent::Rests | Parent::Stopped => {
                    // One that no wake could carry leaves with the others, never alone.
                    if !wake || !fresh.iter().any(|r| r.would_wake()) {
                        continue;
                    }
                    if does && self.quiet_of(parent, quiet, now).is_some() {
                        continue;
                    }
                    let newest = fresh.iter().map(|r| r.created_at).max().unwrap_or(now);
                    let last = self.wakes.get(parent).copied().unwrap_or(i64::MIN);
                    if now - newest < group || now.saturating_sub(last) < WAKE_EVERY_MS {
                        continue;
                    }
                    steps.push(Step::Wake {
                        parent: parent.to_owned(),
                        ids: fresh.iter().map(|r| r.id.clone()).collect(),
                    });
                }
            }
        }
        steps
    }

    /// Starts a wake of `parent` with these reports: only those that still
    /// wait, since a hook may have taken some meanwhile. Empty when nothing is
    /// left that is worth a wake.
    pub(crate) fn depart(&mut self, parent: &str, ids: &[String], now: i64) -> Vec<Report> {
        let left: Vec<Report> = self
            .reports
            .iter()
            .filter(|r| ids.contains(&r.id) && self.ready(r, now))
            .cloned()
            .collect();
        if !left.iter().any(Report::would_wake) {
            return Vec::new();
        }
        self.wakes.insert(parent.to_owned(), now);
        let ids: Vec<String> = left.iter().map(|r| r.id.clone()).collect();
        self.sending(&ids, now);
        left
    }

    /// Marks these reports as carried by a wake that starts now.
    pub(crate) fn sending(&mut self, ids: &[String], now: i64) {
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.sending_until = Some(now + SENDING_MS);
            }
        }
    }

    /// Marks these reports delivered: the letter that carried them also said what
    /// was set aside for their parent.
    pub(crate) fn delivered(&mut self, ids: &[String], via: &str, now: i64) {
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.state = NoticeState::Delivered;
                report.via = Some(via.to_owned());
                report.delivered_at = Some(now);
                report.why = None;
                report.sending_until = None;
                report.quiet = None;
                self.over.remove(&report.parent);
            }
        }
    }

    /// A wake that did not deliver: tried again in a minute, [`ATTEMPTS`] times.
    /// Then no wake carries it any more, and it is not dropped: it waits for a
    /// turn its parent does by itself ([`Report::waits_unwoken`]). Returns those
    /// this was the last try of.
    pub(crate) fn missed(&mut self, ids: &[String], why: &str) -> Vec<Report> {
        let mut last = Vec::new();
        for report in &mut self.reports {
            if ids.contains(&report.id) && report.state == NoticeState::Waiting {
                report.tries += 1;
                report.why = Some(why.to_owned());
                report.sending_until = None;
                if report.tries >= ATTEMPTS && !report.spent {
                    report.spent = true;
                    last.push(report.clone());
                }
            }
        }
        last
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

    /// `parent` starts a call that waits for an answer: nothing handed over
    /// now would be read before it comes. Its reports wait for the hook of
    /// the call's result, and say so. Whether that changed something.
    pub(crate) fn hold_back(&mut self, parent: &str, now: i64) -> bool {
        let mut changed = false;
        for report in &mut self.reports {
            if report.parent == parent
                && report.state == NoticeState::Waiting
                && !report.in_flight(now)
                && report.why.as_deref() != Some(ASKS)
            {
                report.why = Some(ASKS.to_owned());
                changed = true;
            }
        }
        changed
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
            .filter(|r| self.ready(r, now))
            .cloned()
            .collect();
        if waiting.is_empty() {
            return None;
        }
        let refs: Vec<&Report> = waiting.iter().collect();
        let text = letter_with(&refs, self.over.get(parent), None, program);
        let ids: Vec<String> = waiting.iter().map(|r| r.id.clone()).collect();
        self.delivered(&ids, &format!("hook {hook}"), now);
        Some((text, waiting))
    }

    /// When the last report on the end of a turn of `child` was made; before the first,
    /// when reports were first made here.
    fn told_of(&self, child: &str) -> Option<i64> {
        let of = |r: &&Report| r.child == child && r.key.starts_with("e:");
        let last = self.reports.iter().filter(of).map(|r| r.created_at).max();
        last.or(self.started_at)
    }

    /// Whether the report on what `child` was asked at `asked` is here, or
    /// may have been let go. A volee before 0.23 let the oldest go once the
    /// file was full, without a word.
    pub(crate) fn may_have_told(&self, child: &str, asked: i64) -> bool {
        let full = self.reports.len() >= KEPT_REPORTS;
        let oldest = self.reports.iter().map(|r| r.created_at).min();
        let gone = self.let_go_at.max(oldest.filter(|_| full));
        gone.is_some_and(|at| asked <= at)
            || self
                .reports
                .iter()
                .any(|r| r.child == child && r.created_at >= asked)
    }

    /// The interface's view of the reports made for `parent`.
    pub(crate) fn view(&self, parent: &str, now: i64) -> Option<ReportView> {
        let newest = self.reports.iter().rev().find(|r| r.parent == parent)?;
        let waiting = self.waiting_for(parent).len();
        let late = now - newest.created_at >= WAITS_MS && newest.quiet.is_none();
        // One volee could not hand over did not reach its parent, though it is
        // kept for its next turn: whoever counts on that parent must know.
        let late = late || newest.spent;
        let state = if newest.state == NoticeState::Waiting && late {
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
            held: self.waiting_for(parent).iter().find_map(|r| r.quiet),
        })
    }
}

/// What tells that a file is still the one volee read or wrote last: nobody else
/// wrote it since.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    modified: Option<std::time::SystemTime>,
    len: u64,
    /// Each write of volee makes a new file (written beside, then renamed).
    inode: u64,
}

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        let found = std::fs::metadata(path).ok()?;
        #[cfg(unix)]
        let inode = std::os::unix::fs::MetadataExt::ino(&found);
        #[cfg(not(unix))]
        let inode = 0;
        Some(Self {
            modified: found.modified().ok(),
            len: found.len(),
            inode,
        })
    }
}

/// The reports of one file, as volee holds them: read and parsed once, then again
/// only when somebody else wrote the file.
struct InMemory {
    /// The file these were read from or written to; `None` when there is none yet.
    stamp: Option<Stamp>,
    file: File,
    /// Changed by a round, and not written yet: [`flush`] writes it.
    unwritten: bool,
}

/// The files held, by path, and the lock of every reading and change: one path in
/// a daemon.
static HELD: Mutex<BTreeMap<PathBuf, InMemory>> = Mutex::new(BTreeMap::new());

/// How often each file was read and parsed, and written, by this process: what a
/// test counts.
#[cfg(test)]
static COUNTED: Mutex<BTreeMap<PathBuf, (usize, usize)>> = Mutex::new(BTreeMap::new());

#[cfg(test)]
fn counted(path: &Path) -> (usize, usize) {
    let all = COUNTED.lock().unwrap_or_else(PoisonError::into_inner);
    all.get(path).copied().unwrap_or_default()
}

#[cfg(test)]
fn count(path: &Path, add: impl FnOnce(&mut (usize, usize))) {
    let mut all = COUNTED.lock().unwrap_or_else(PoisonError::into_inner);
    add(all.entry(path.to_owned()).or_default());
}

fn parse(path: &Path) -> File {
    #[cfg(test)]
    count(path, |(reads, _)| *reads += 1);
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The reports of `path` as they are now: those held when the file did not change
/// since, else the file read again. What a round changed and did not write yet
/// yields to a file somebody else wrote meanwhile, which only a test does.
fn held<'a>(all: &'a mut BTreeMap<PathBuf, InMemory>, path: &Path) -> &'a mut InMemory {
    // Before it is read: one written right after is seen at the next look.
    let stamp = Stamp::of(path);
    let known = all.get(path).is_some_and(|kept| kept.stamp == stamp);
    if !known {
        if all.get(path).is_some_and(|kept| kept.unwritten) {
            tracing::warn!("the reports file was written by another: what waited is read again");
        }
        let fresh = InMemory {
            stamp,
            file: parse(path),
            unwritten: false,
        };
        all.insert(path.to_owned(), fresh);
    }
    let kept = all.entry(path.to_owned()).or_insert_with(|| InMemory {
        stamp: None,
        file: File::default(),
        unwritten: false,
    });
    let now = now_ms();
    // The programs are read only while something is being closed.
    if kept.file.waits_for_a_client(now)
        && let Some(rows) = volee_mux::process::list(false)
    {
        let now_is = |pid| {
            let row = rows.iter().find(|row| row.pid == pid)?;
            Some(Client {
                pid,
                start: row.start.clone(),
            })
        };
        kept.file.let_go(now_is, now);
    }
    kept
}

fn write_file(path: &Path, file: &File) -> std::io::Result<()> {
    #[cfg(test)]
    count(path, |(_, writes)| *writes += 1);
    let temporary = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(file).map_err(std::io::Error::other)?;
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

/// Whether the last write failed: said once, not at each round on a full disk.
static FAILING: AtomicBool = AtomicBool::new(false);

/// Writes what is held of `path`, whole, and remembers the file it made.
fn write_held(path: &Path, kept: &mut InMemory) -> std::io::Result<()> {
    if let Err(error) = write_file(path, &kept.file) {
        if !FAILING.swap(true, Ordering::Relaxed) {
            tracing::warn!(%error, "cannot write the reports to parents: none leaves");
        }
        return Err(error);
    }
    FAILING.store(false, Ordering::Relaxed);
    kept.stamp = Stamp::of(path);
    kept.unwritten = false;
    Ok(())
}

/// Lets `change` change the reports, and writes the file when it says so, under
/// the lock, before it returns: what a hook hands over is marked first. The file
/// is written whole, with what a round had not written yet.
///
/// # Errors
///
/// When it could not be written: nothing changed, the file is read again at the
/// next look, and nothing that depends on the change may be done.
pub(crate) fn update<T>(
    path: &Path,
    change: impl FnOnce(&mut File) -> (T, bool),
) -> std::io::Result<T> {
    let mut all = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = held(&mut all, path);
    let (out, changed) = change(&mut kept.file);
    if changed && let Err(error) = write_held(path, kept) {
        all.remove(path);
        return Err(error);
    }
    Ok(out)
}

/// As [`update`], for a round of the watcher: what it changes is held, and
/// written once by [`flush`], at the end of the round or before a wake leaves.
fn update_later<T>(path: &Path, change: impl FnOnce(&mut File) -> (T, bool)) -> T {
    let mut all = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = held(&mut all, path);
    let (out, changed) = change(&mut kept.file);
    kept.unwritten |= changed;
    out
}

/// Writes what a round changed, when it changed something: one write, of the
/// whole file. Nothing is written when nothing changed.
///
/// # Errors
///
/// When it could not be written: it stays held, and the next round tries again.
fn flush(path: &Path) -> std::io::Result<()> {
    let mut all = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    match all.get_mut(path) {
        Some(kept) if kept.unwritten => write_held(path, kept),
        _ => Ok(()),
    }
}

/// Writes what a round changed when the round is over, however it ends.
struct Written<'a>(&'a Path);

impl Drop for Written<'_> {
    fn drop(&mut self) {
        // Said once by `write_held`, and tried again by the next round.
        let _ = flush(self.0);
    }
}

/// Puts in the key of an event, which names its sessions between colons, those
/// that have the work now.
fn rename(ways: &crate::follow::Ways, key: &mut String) -> bool {
    let names = key.split(':').any(|part| ways.left(part));
    if names {
        let parts: Vec<&str> = key.split(':').map(|part| ways.end(part)).collect();
        *key = parts.join(":");
    }
    names
}

/// Gives the reports to the sessions that have the work now (ADR 0063). Whether
/// something moved.
///
/// # Errors
///
/// When the file cannot be written.
pub(crate) fn carry(path: &Path, ways: &crate::follow::Ways) -> std::io::Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    update(path, |file| {
        let moved = file.carry(ways);
        (moved, moved)
    })
}

/// Forgets the settled reports made before `before`, but the newest of each
/// parent: the interface shows it. What a report quotes is kept no longer than
/// the events it was made from (ADR 0044).
pub(crate) fn forget_old(path: &Path, before: i64) -> std::io::Result<usize> {
    if !path.exists() {
        return Ok(0);
    }
    update(path, |file| {
        let mut newest: BTreeMap<String, i64> = BTreeMap::new();
        for report in &file.reports {
            let at = newest.entry(report.parent.clone()).or_default();
            *at = report.created_at.max(*at);
        }
        let had = file.reports.len();
        let let_go_at = &mut file.let_go_at;
        file.reports.retain(|r| {
            let kept = r.state == NoticeState::Waiting
                || r.created_at >= before
                || newest.get(&r.parent) == Some(&r.created_at);
            if !kept {
                *let_go_at = (*let_go_at).max(Some(r.created_at));
            }
            kept
        });
        let gone = had - file.reports.len();
        (gone, gone > 0)
    })
}

/// The reports as they are now, under the lock: with what a round changed and
/// has not written yet.
pub(crate) fn read(path: &Path) -> File {
    let mut all = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    held(&mut all, path).file.clone()
}

/// Whether a report waits for `parent`; `None` when the file is there and cannot be
/// read, which [`read`] takes for an empty one.
pub(crate) fn waits_for(path: &Path, parent: &str) -> Option<bool> {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return None,
        Ok(text) => {
            serde_json::from_str::<File>(&text).ok()?;
        }
    }
    Some(!read(path).waiting_for(parent).is_empty())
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

/// What the hooks of a session say of its last turn.
///
/// [`QUIT`] holds the reasons of a `SessionEnd` that only the person gives, and that
/// end the conversation. Measured on Claude Code 2.1.358: `/exit`, ctrl+c twice and
/// ctrl+d in the session's own terminal. In `claude attach` they only detach, and
/// nothing is said; a closed terminal, a signal and `claude stop` say `other`.
/// [`MOVED`] holds those of `/clear` and `/resume`, which go on in another session.
pub(crate) fn stop_facts(digest: &Digest) -> StopFacts {
    let ended = digest.ended.clone();
    let after = ended.as_ref().map(|ended| ended.seq);
    let left_by = |reasons: &[&str]| {
        let reason = digest.left.as_ref().and_then(|left| left.reason.as_deref());
        reason.is_some_and(|reason| reasons.contains(&reason))
    };
    let facts = StopFacts {
        open: digest
            .active
            .filter(|(seq, _)| after.is_none_or(|ended| *seq > ended)),
        wrote: digest.wrote.clone(),
        prompted: digest.prompted,
        quit: left_by(&QUIT),
        moved: left_by(&MOVED),
        ..StopFacts::default()
    };
    let Some(ended) = ended else {
        return facts;
    };
    StopFacts {
        last_words: ended.words,
        background_tasks: ended.background,
        turn: Some(ended.seq),
        at: Some(ended.at),
        error: ended.error,
        ..facts
    }
}

/// What the hooks say of the last turn of the agent of `session`. It may have ended
/// in the one before, a moment before the person went on in this one (ADR 0063):
/// nobody else says it. `read` gives those of one session.
fn last_turn(session: &str, went_on: &[WentOn], read: impl Fn(&str) -> StopFacts) -> StopFacts {
    let own = read(session);
    let before = went_on.iter().filter(|row| row.into == session);
    let before = before.map(|row| {
        let mut facts = read(&row.session_id);
        // What was open there is over; the left arrow takes it along.
        if facts.moved || matches!(row.via.as_str(), "clear" | "resume") {
            facts.open = None;
        }
        (row, facts)
    });
    let Some((row, before)) = before.max_by_key(|(_, facts)| facts.sign()) else {
        return own;
    };
    if own.sign().is_some() && own.sign() >= before.sign() {
        return own;
    }
    StopFacts {
        quit: own.quit,
        moved: own.moved,
        cleared: (row.via == "clear").then_some(row.at),
        ..before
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
    // A listing that failed proves nothing, and what one did is read with git.
    if snapshot.updated_at.is_none() || snapshot.error.is_some() || snapshot.unread {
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
    pub(crate) live: Arc<crate::settings::Live>,
    pub(crate) delegation: Arc<delegation::Setting>,
    pub(crate) practices: Arc<crate::practice::Practices>,
    pub(crate) actions: Arc<crate::actions::Actions>,
    pub(crate) agents: Arc<crate::agents_view::Agents>,
    pub(crate) snapshots: watch::Receiver<Option<Arc<Snapshot>>>,
    /// The delays, which only a test shortens.
    pub(crate) pace: crate::pace::Pace,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

/// Where the agent above stands for the setting. One volee does not list, or
/// whose project it cannot name, is not "everything": nothing is then held by
/// itself.
fn stands_of(agent: Option<&UiAgent>) -> crate::practice::stands::Stands {
    use crate::practice::stands::Stands;
    match agent {
        // A lead that works in no repository is in no project: what the person
        // said for everything is what holds for it.
        Some(lead) if lead.place == Place::Lead && lead.repo.is_none() => Stands::nowhere(),
        _ => Stands::of(
            agent.and_then(|a| a.repo.as_deref()),
            agent.and_then(|a| a.mission.as_deref()),
        ),
    }
}

/// What the person chose for the quiet reports where `parent` works (ADR 0079):
/// volee holds them, only says what it would have held, or leaves them as before.
/// An advice refused twice for this agent is not said again.
fn mode_of(practices: &crate::practice::Practices, snapshot: &Snapshot, parent: &str) -> Mode {
    use volee_core::practice::{Part, QUIET_REPORTS, Subject, Verdict, find};
    let Some(practice) = find(QUIET_REPORTS) else {
        return Mode::Off;
    };
    let agent = snapshot.agents.iter().find(|a| a.session_id == parent);
    let stands = stands_of(agent);
    let place = stands.place();
    let subject = Subject::Agent(parent.to_owned());
    match practices
        .stance(practice, Part::Act, &place, Some(&subject))
        .verdict
    {
        Verdict::Do => Mode::Do,
        Verdict::Propose => Mode::Propose,
        Verdict::Nothing => Mode::Off,
    }
}

/// The advice of the quiet reports (ADR 0079, 5.3 and section 4): the wake of
/// `parent` by `report` asked it nothing and was dear. It is said once the
/// parent rests again. The wake left already, so nothing is left to do for
/// this one: "always" holds the next ones.
fn advice_of(
    parent: &str,
    held: &Held,
    report: &Report,
    snapshot: &Snapshot,
    quiet: &Quiet,
) -> crate::practice::Offer {
    use volee_core::practice::{QUIET_REPORTS, Subject};
    let agent = snapshot.agents.iter().find(|a| a.session_id == parent);
    let about = (report.parent_name.clone()).unwrap_or_else(|| parent.chars().take(8).collect());
    let tokens = quiet.weighs(parent).tokens;
    let size = tokens.map_or_else(String::new, |tokens| format!(": {}k tokens", tokens / 1000));
    let cache = match held.why {
        HeldWhy::Cold => "its cache was cold",
        _ => "its cache could not be read",
    };
    let project = agent.and_then(|a| a.repo.clone());
    crate::practice::Offer {
        practice: QUIET_REPORTS,
        part: volee_core::practice::Part::Act,
        subject: Subject::Agent(parent.to_owned()),
        about: about.clone(),
        event: report.id.clone(),
        agent: Some(parent.to_owned()),
        always: stands_of(agent).always(),
        projects: stands_of(agent).unsure(),
        project,
        mission: agent.and_then(|a| a.mission.clone()),
        seen: format!("a report woke {about} for nothing{size}"),
        why: format!(
            "{cache}, so its whole conversation was written again. Held, such a report rides \
             on its next turn"
        ),
        cost: tokens.unwrap_or(0),
        yes: None,
    }
}

/// How often the advice of the quiet reports is said for one parent.
const ADVICE_EVERY_MS: i64 = 24 * 60 * 60 * 1000;

/// What the watcher remembers beside the file, for when it cannot be written.
#[derive(Default)]
struct Memory {
    /// The last wake of each parent.
    wakes: HashMap<String, i64>,
    /// When the advice of the quiet reports was last said, by parent.
    advised: HashMap<String, i64>,
    /// The actions whose agent was said heavy to the person.
    heavy: HashSet<String>,
    /// From which size an agent is heavy.
    values: Option<Values>,
}

/// How a wake ended.
struct Ended {
    ids: Vec<String>,
    /// How it arrived, or why it did not.
    done: Result<String, String>,
    /// When it began.
    at: i64,
}

impl Ended {
    /// Keeps it with the reports, which the round writes; returns those no wake
    /// carries any more.
    fn save(&self, path: &Path) -> Vec<Report> {
        update_later(path, |file| {
            let unwoken = match &self.done {
                // The turn it started may already have ended: its beginning
                // counts.
                Ok(via) => {
                    file.delivered(&self.ids, via, self.at);
                    Vec::new()
                }
                Err(why) => file.missed(&self.ids, why),
            };
            (unwoken, true)
        })
    }
}

/// `records.ending`: sessions the person ends, a mission being closed.
pub(crate) async fn ending(
    path: PathBuf,
    params: EndingParams,
    snapshot: Arc<Snapshot>,
    by: Ender,
) -> std::io::Result<()> {
    tokio::task::spawn_blocking(move || {
        update(&path, |file| {
            file.ending(&params, &snapshot, &by, now_ms());
            ((), true)
        })
    })
    .await
    .map_err(std::io::Error::other)?
}

/// `reports.send_now`: the person sends now what volee holds for one agent. The
/// reports are only freed here: the round that follows wakes their parent as it
/// does for any report, once, with its proof.
pub(crate) async fn send_now(
    shared: &Arc<crate::server::Shared>,
    params: volee_proto::report::SendNowParams,
) -> Result<volee_proto::report::SendNow, crate::error::DaemonError> {
    use crate::error::DaemonError;
    let Some(path) = crate::ui::reports_file(shared) else {
        return Err(DaemonError::Unavailable(
            "the reports are not kept here".to_owned(),
        ));
    };
    let ui = shared.ui.get();
    let snapshot = ui.and_then(|ui| ui.with_roles()).unwrap_or_default();
    let said = params.agent.trim();
    let mut found = snapshot.agents.iter().filter(|a| {
        a.session_id == said
            || a.name.as_deref() == Some(said)
            || (said.len() >= 4 && a.session_id.starts_with(said))
    });
    let (Some(agent), None) = (found.next(), found.next()) else {
        return Err(DaemonError::InvalidParams(format!(
            "no agent, or more than one, is called \"{said}\""
        )));
    };
    let (session, name) = (agent.session_id.clone(), name_of(agent));
    let freed = tokio::task::spawn_blocking(move || {
        update(&path, |file| {
            let freed = file.urge(&session);
            (freed, freed > 0)
        })
    })
    .await
    .map_err(|error| DaemonError::Unavailable(error.to_string()))?
    .map_err(|error| DaemonError::Unavailable(format!("cannot note it: {error}")))?;
    if let Some(ui) = ui {
        ui.look_again();
    }
    let message = match freed {
        0 => format!("No report waits for {name}."),
        1 => format!("1 report leaves for {name} now."),
        n => format!("{n} reports leave for {name} now."),
    };
    Ok(volee_proto::report::SendNow {
        reports: freed,
        message,
    })
}

/// Takes back what waits about the agents of a mission now closed.
pub(crate) async fn mission_closed(path: PathBuf, mission: String) -> Vec<Report> {
    tokio::task::spawn_blocking(move || {
        update(&path, |file| {
            let known = file.closing.contains_key(&mission);
            (file.mission_closed(&mission), known)
        })
    })
    .await
    .ok()
    .and_then(Result::ok)
    .unwrap_or_default()
}

/// Makes the reports and wakes the parents, each time the snapshot changes
/// and every ten seconds (a stop settles, a minute passes).
pub(crate) async fn watch(mut watcher: Watcher, mut stop: watch::Receiver<bool>) {
    let store = match volee_store::Store::open(&watcher.database) {
        Ok(store) => Arc::new(Mutex::new(store)),
        Err(error) => {
            tracing::warn!(%error, "reports to parents are off: the hook database cannot be read");
            return;
        }
    };
    let program = program();
    let memory = Arc::new(Mutex::new(Memory::default()));
    let mut were_off = false;
    loop {
        let snapshot = watcher.snapshots.borrow_and_update().clone();
        let settings = match watcher.live.now().await {
            Ok(now) => now.reports(),
            // Not known is not off: what happens meanwhile is still told.
            Err(error) => {
                tracing::warn!(%error, "the settings of the reports cannot be read now");
                tokio::select! {
                    () = tokio::time::sleep(Duration::from_secs(1)) => continue,
                    _ = stop.changed() => return,
                }
            }
        };
        if settings.enabled && std::mem::take(&mut were_off) {
            // What happened while they were off is not told now.
            let written = update(&watcher.path, |file| {
                file.started_at = Some(now_ms());
                ((), true)
            });
            were_off = written.is_err();
        }
        were_off |= !settings.enabled;
        if let Some(snapshot) = snapshot.filter(|_| !were_off) {
            let practices = Arc::clone(&watcher.practices);
            let (path, store, actions, agents, program, wake, delegation) = (
                watcher.path.clone(),
                Arc::clone(&store),
                Arc::clone(&watcher.actions),
                Arc::clone(&watcher.agents),
                program.clone(),
                settings.wake,
                Arc::clone(&watcher.delegation),
            );
            let handle = tokio::runtime::Handle::current();
            let (memory, latest) = (Arc::clone(&memory), watcher.snapshots.clone());
            let (stopping, pace) = (stop.clone(), watcher.pace);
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
                    &practices,
                    &latest,
                    &stopping,
                    pace,
                    &mut memory.lock().unwrap_or_else(PoisonError::into_inner),
                );
            })
            .await;
        }
        tokio::select! {
            changed = watcher.snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(watcher.pace.reports) => {}
            _ = stop.changed() => return,
        }
    }
}

fn ways_of(store: &Mutex<volee_store::Store>) -> crate::follow::Ways {
    crate::follow::Ways::read(&store.lock().unwrap_or_else(PoisonError::into_inner))
}

/// The events, as they are for the sessions that have the work now.
fn on_their_way(ways: &crate::follow::Ways, mut events: Vec<Event>) -> Vec<Event> {
    for event in &mut events {
        rename(ways, &mut event.key);
        ways.lead(&mut event.parent);
        ways.lead(&mut event.child);
    }
    events
}

/// What a look at the machine changed in the reports.
struct Kept {
    added: Vec<Report>,
    taken: Vec<Report>,
    /// Handed over, and read by nobody.
    back: Vec<Report>,
    /// Handed over too often: no wake carries them any more.
    unwoken: Vec<Report>,
    /// Set aside: too many waited for their parent.
    over: Vec<Report>,
}

/// Keeps what was found in `whole`, for the round to write. An agent may have
/// gone on in another session since (ADR 0063), with its reports: where it is now
/// is read with the reports held, so that nothing is kept for the one before.
/// `store` is the one of the reports: nobody waits for the file with it.
fn keep(
    path: &Path,
    store: &Mutex<volee_store::Store>,
    whole: &mut Snapshot,
    signs: HashMap<String, i64>,
    found: Vec<Event>,
    wake: bool,
    now: i64,
) -> Kept {
    update_later(path, |file| {
        let ways = ways_of(store);
        ways.on(whole);
        let signs = signs.into_iter().map(|(mut session, at)| {
            ways.lead(&mut session);
            (session, at)
        });
        let before = file.clone();
        let (back, unwoken) = file.unread_again(&signs.collect(), now);
        file.started_at.get_or_insert(now);
        file.forget(whole, now);
        let taken = file.withdraw(whole, now);
        let added = file.record(on_their_way(&ways, found), wake, now);
        let over = file.over_limit(WAITING_PER_PARENT, now);
        let changed = *file != before;
        let kept = Kept {
            added,
            taken,
            back,
            unwoken,
            over,
        };
        (kept, changed)
    })
}

/// The workers that are heavy in the middle of an action: what the agent above each is
/// told, and the advice of those the person leads themself. Git is read for what was not
/// said yet.
fn during(
    path: &Path,
    whole: &Snapshot,
    launches: &[LaunchRecord],
    program: &str,
    practices: &crate::practice::Practices,
    memory: &mut Memory,
    now: i64,
) -> Vec<Event> {
    use volee_core::practice::{HEAVY_SESSION, Verdict};
    let values =
        *(memory.values).get_or_insert_with(|| Values::read(|name| std::env::var(name).ok()));
    let weighs = |agent: &UiAgent| {
        let (tokens, moment) = next::heavy(agent, &values, now)?;
        let (verdict, _) = next::stance(practices, agent);
        (verdict != Verdict::Nothing).then(|| (tokens, heavy_words(tokens, moment)))
    };
    let all = heavy::found(whole, weighs);
    let still: HashSet<&str> = all.iter().map(|one| one.key.as_str()).collect();
    practices.withdraw_unless(HEAVY_SESSION, |_, event| {
        !event.starts_with(heavy::KEY) || still.contains(event)
    });
    let file = read(path);
    let git = volee_git::GitCli::new();
    let mut events = Vec::new();
    for one in all {
        if file.said(&one.key) || memory.heavy.contains(&one.key) {
            continue;
        }
        let mut its = launches.iter();
        let launch = its.find(|launch| Some(&launch.id) == one.child.launch.as_ref());
        let seat = launch.and_then(|launch| launch.seat.as_ref());
        let folder = seat.map_or(one.child.cwd.as_path(), |seat| seat.folder.as_path());
        let work = heavy::work_of(&git, folder, now);
        events.extend(one.event(whole, &work, program, now));
        if let Some(offer) = one.offer(&work) {
            memory.heavy.insert(one.key.clone());
            practices.offer(offer);
        }
    }
    events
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
    practices: &crate::practice::Practices,
    latest: &watch::Receiver<Option<Arc<Snapshot>>>,
    stop: &watch::Receiver<bool>,
    pace: crate::pace::Pace,
    memory: &mut Memory,
) {
    let now = now_ms();
    // One that went on in another session (ADR 0063) is it from now on, whatever
    // was seen before.
    let as_now = |snapshot: &Snapshot| {
        let mut snapshot = snapshot.clone();
        ways_of(store).on(&mut snapshot);
        snapshot
    };
    let snapshot = &as_now(snapshot);
    // What the round before could not write comes first: how its wakes ended is
    // in it, and without it they would go again.
    if flush(path).is_err() {
        return;
    }
    // One write for the round, and none when it changes nothing; a wake adds one,
    // of its mark, before it leaves.
    let _written = Written(path);
    let mut unheard: Vec<Report> = Vec::new();
    let (mut whole, mut stops, with_workers, launches) = {
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        let launches: Vec<LaunchRecord> = store
            .open_launches()
            .unwrap_or_default()
            .iter()
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect();
        let went_on = store.went_on().unwrap_or_default();
        let last = |session: &str| {
            let last = agents.digests().of(&store, session).last.clone()?;
            Some((last.event, last.at))
        };
        let mut whole = snapshot.clone();
        whole
            .agents
            .extend(delisted(&launches, snapshot, last, now));
        let stops: HashMap<String, StopFacts> = whole
            .agents
            .iter()
            // Everyone who has a place: one with nobody above it is a parent too.
            .filter(|a| a.parent.is_some() || a.place != Place::Own)
            .map(|a| {
                let read = |session: &str| stop_facts(&agents.digests().of(&store, session));
                (a.session_id.clone(), last_turn(&a.session_id, &went_on, read))
            })
            .collect();
        let with_workers: HashSet<String> = launches
            .iter()
            .filter(|r| r.kind == Place::Worker)
            .filter_map(|r| r.mission.clone())
            .collect();
        (whole, stops, with_workers, launches)
    };
    let before = read(path);
    for (session, facts) in &mut stops {
        facts.told = before.told_of(session);
    }
    let stops = stops;
    let mut found = events(
        &whole,
        &stops,
        &with_workers,
        lead_answers,
        program,
        now,
        pace.settle_ms(),
    );
    for event in found.iter_mut().filter(|e| e.what == What::Ended) {
        let child = whole.agents.iter().find(|a| a.session_id == event.child);
        let Some(mission) = child.and_then(|a| a.mission.as_deref()) else {
            continue;
        };
        let waits = crate::missions::wait_for_an_agent(&whole, &launches, mission);
        if !waits.is_empty() {
            event.asks = true;
            let _ = write!(
                event.text,
                " Waiting for a new agent, which volee does not start alone: {} ({program} mission \
                 start {} <number>).",
                waits.join("; "),
                called(&whole.missions, mission)
            );
        } else if event.asks
            && event.key.starts_with("e:")
            && !before.said(&event.key)
            && let Some(child) = child
        {
            let facts = stops.get(&child.session_id);
            event.while_on = goes_on::of(&whole, &launches, child, facts, now)
                .filter(|_| !goes_on::check_failed(actions, agents, child));
            event.asks = event.while_on.is_none();
        }
    }
    found.extend(during(
        path, &whole, &launches, program, practices, memory, now,
    ));
    // A stopped parent that a wake resumed shows a turn, or its report goes
    // again; one that works will read it.
    let signs: HashMap<String, i64> = whole
        .agents
        .iter()
        .filter(|a| at_rest(a.state.as_ref()))
        .filter_map(|a| Some((a.session_id.clone(), stops.get(&a.session_id)?.sign()?)))
        .collect();
    let Kept {
        added,
        taken,
        back,
        unwoken,
        over,
    } = keep(path, store, &mut whole, signs, found, wake, now);
    for report in &unwoken {
        note(actions, report, now, false, &unwoken_words(report));
    }
    unheard.extend(unwoken);
    for report in &over {
        // Nothing failed: its agent said more since, and that waits.
        note(actions, report, now, true, &over_words(report));
    }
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
    let said = |parent: &str| stops.get(parent).cloned().unwrap_or_default();
    let file = read(path);
    let parents: HashMap<String, Parent> = file
        .reports
        .iter()
        .filter(|r| r.state == NoticeState::Waiting)
        .map(|r| {
            let state = subject_of(&r.parent, agents, snapshot, &file, &said(&r.parent))
                .map_or(Parent::Gone, |(_, state, _)| state);
            (r.parent.clone(), state)
        })
        .collect();
    let mut quiet = Quiet::of(Mode::Off, snapshot, now);
    quiet.modes = parents
        .keys()
        .map(|parent| (parent.clone(), mode_of(practices, snapshot, parent)))
        .collect();
    let goes_on = |mission: &str, parent: &str| {
        goes_on::still(&whole, &launches, |id| stops.get(id), mission, parent, now)
    };
    let (held, still) = update_later(path, |file| {
        let asked = file.ask_again(goes_on);
        let (marked, changed) = file.mark_quiet(&parents, wake, &quiet, now);
        (marked, changed || asked)
    });
    for report in &still {
        let parent = report.parent_name.as_deref().unwrap_or(&report.parent);
        let said = format!(
            "still held after a day: it asks nothing, and leaves with the next turn of its \
             parent. To send it now: {program} report now {}",
            volee_mux::shell::quote(parent)
        );
        note(actions, report, now, true, &said);
    }
    for report in &held {
        let Some(how) = report.quiet else { continue };
        let parent = report.parent_name.as_deref().unwrap_or(&report.parent);
        let said = format!(
            "held: {}. To send it now: {program} report now {}",
            how.words(now),
            volee_mux::shell::quote(parent)
        );
        note(actions, report, now, true, &said);
    }
    let file = read(path);
    for step in file.plan_quiet(&parents, wake, &quiet, now, pace.group_ms()) {
        match step {
            Step::GiveUp { ids, why } => {
                let gone = update_later(path, |file| {
                    file.give_up(&ids, &why);
                    let gone: Vec<Report> = file
                        .reports
                        .iter()
                        .filter(|r| ids.contains(&r.id) && r.state == NoticeState::NotDelivered)
                        .cloned()
                        .collect();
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
            // The next daemon wakes it.
            Step::Wake { .. } if *stop.borrow() => break,
            Step::Wake { parent, ids } => {
                // The wakes before this one took time: everything is looked
                // at again, right before it leaves.
                let now = now_ms();
                let fresh = latest.borrow().clone();
                let fresh = &as_now(fresh.as_deref().unwrap_or(snapshot));
                let Some((subject, state, working)) =
                    subject_of(&parent, agents, fresh, &read(path), &said(&parent))
                else {
                    continue;
                };
                let woken = memory.wakes.get(&parent).copied().unwrap_or(i64::MIN);
                if !matches!(state, Parent::Rests | Parent::Stopped)
                    || now.saturating_sub(woken) < WAKE_EVERY_MS
                    // Held for something else: it waits, and is no failed try.
                    || actions.claimed(&parent)
                {
                    continue;
                }
                // Under "volee proposes" nothing is held: the wake leaves as before,
                // and what holding it would have spared is offered as an advice.
                let spared = (quiet.mode_for(&parent) == Mode::Propose)
                    .then(|| read(path).quiet_of(&parent, &quiet, now))
                    .flatten()
                    .filter(|held| held.until.is_none())
                    .filter(|_| {
                        let last = memory.advised.get(&parent).copied().unwrap_or(i64::MIN);
                        now.saturating_sub(last) >= ADVICE_EVERY_MS
                    });
                // Written before it returns, with what the round kept so far: no
                // wake without its mark on the disk, or a daemon that stops while
                // the wake is on its way would send it again.
                let Ok((taken, reports, over)) = update(path, |file| {
                    let mut fresh = fresh.clone();
                    ways_of(store).on(&mut fresh);
                    let taken = file.withdraw(&fresh, now);
                    let reports = file.depart(&parent, &ids, now);
                    let changed = !taken.is_empty() || !reports.is_empty();
                    let over = file.over.get(&parent).cloned();
                    ((taken, reports, over), changed)
                }) else {
                    break;
                };
                for report in &taken {
                    note(actions, report, now, true, "taken back: it no longer holds");
                }
                if reports.is_empty() {
                    continue;
                }
                if let (Some(held), Some(report)) = (spared, reports.first()) {
                    memory.advised.insert(parent.clone(), now);
                    practices.offer(advice_of(&parent, &held, report, fresh, &quiet));
                }
                memory.wakes.insert(parent, now);
                let ended = Ended {
                    ids: reports.iter().map(|r| r.id.clone()).collect(),
                    done: actions.deliver_report(handle, &subject, working, |nonce| {
                        let reports: Vec<&Report> = reports.iter().collect();
                        letter_with(&reports, over.as_ref(), Some(nonce), program)
                    }),
                    at: now,
                };
                let after = now_ms();
                for report in &reports {
                    let (ok, said) = match &ended.done {
                        Ok(via) => (true, format!("delivered, its parent woken ({via})")),
                        Err(why) => (false, format!("wake failed: {why}")),
                    };
                    note(actions, report, after, ok, &said);
                }
                let unwoken = ended.save(path);
                for report in &unwoken {
                    note(actions, report, after, false, &unwoken_words(report));
                }
                unheard.extend(unwoken);
            }
        }
    }
    let up = escalate(&unheard, &whole, now);
    let added = update_later(path, |file| {
        let added = file.record(on_their_way(&ways_of(store), up), wake, now);
        let changed = !added.is_empty();
        (added, changed)
    });
    for report in &added {
        note(actions, report, now, true, "waits for a turn of its parent");
    }
}

/// What the Journal says of a report set aside over [`WAITING_PER_PARENT`]: all
/// of it, since its agent, its branch and its last words are read there only.
fn over_words(report: &Report) -> String {
    format!(
        "set aside, and not handed over: more than {WAITING_PER_PARENT} reports waited for its \
         parent, and its agent said more since. It said: {}",
        report.text
    )
}

/// What the Journal says of a report no wake carries any more.
fn unwoken_words(report: &Report) -> String {
    let why = report.why.as_deref().unwrap_or("never read");
    format!(
        "not handed over after {ATTEMPTS} tries ({why}): no wake carries it any more, and its \
         parent reads it at its next turn"
    )
}

/// What a parent whose session does not run is. `seen` is the snapshot's word on
/// it, `left` why it is left ended, `moved` that the person moved to something
/// else in its program, and `up` that a lead hears in its place.
fn once_stopped(seen: Option<&UiAgent>, left: Option<&LeftEnded>, moved: bool, up: bool) -> Parent {
    // In doubt, whatever its hooks said: started again, there would be two of it.
    let doubt = seen.is_some_and(|a| a.doubt.is_some());
    let held = left.is_none() && seen.is_some_and(|a| a.ended.is_some());
    if doubt || held || left.is_some() && moved {
        Parent::Ended { up: false }
    } else if left.is_some_and(|left| *left != LeftEnded::WithItsMission) {
        Parent::Ended { up }
    } else {
        Parent::Stopped
    }
}

/// Who `parent` is now, what it is, and whether it works: Claude Code's
/// listing first, else the snapshot, which keeps a session volee launched
/// after Claude Code stopped listing it. `said` is what its hooks said.
fn subject_of(
    parent: &str,
    agents: &crate::agents_view::Agents,
    snapshot: &Snapshot,
    file: &File,
    said: &StopFacts,
) -> Option<(crate::actions::fix::Subject, Parent, bool)> {
    let stopped = || {
        let left = file.left_ended(parent, None, |_| said.clone(), now_ms());
        // The person went on elsewhere, and nothing proves where (ADR 0063): what
        // waits for it stays in sight, and starts nothing.
        let seen = snapshot.agents.iter().find(|a| a.session_id == parent);
        let up = lead_of(snapshot, parent).is_some();
        once_stopped(seen, left.as_ref(), said.moved, up)
    };
    let now = agents.known();
    if let Some((card, unread)) = now.as_ref().and_then(|now| {
        let mut cards = now.view.agents.iter();
        let card = cards.find(|card| card.session_id == parent)?;
        Some((card, now.unread.contains(parent)))
    }) {
        let state = if busy(Some(&card.state)) {
            Parent::Busy
        } else if card.state == AgentState::Lost {
            Parent::Gone
        } else if card.alive && card.pid.is_some() {
            Parent::Rests
        } else if !card.alive
            && (unread
                || snapshot
                    .agents
                    .iter()
                    .any(|a| a.session_id == parent && a.alive))
        {
            // It ended a moment ago, and what that means is not read yet.
            Parent::Busy
        } else {
            stopped()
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
    } else if kept.alive {
        // It just went on in another session, which is not listed yet.
        Parent::Busy
    } else {
        stopped()
    };
    Some((subject, state, false))
}

/// The coordinator `id` and the lead above it, who hears in its place.
fn lead_of<'a>(snapshot: &'a Snapshot, id: &str) -> Option<(&'a UiAgent, &'a UiAgent)> {
    let agent = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let coordinator = agent(id).filter(|a| a.place == Place::Mission)?;
    let lead = agent(coordinator.parent.as_deref()?).filter(|a| a.place == Place::Lead)?;
    Some((coordinator, lead))
}

/// The reports a coordinator will never read, for the lead above it.
fn escalate(unheard: &[Report], snapshot: &Snapshot, now: i64) -> Vec<Event> {
    unheard
        .iter()
        .filter_map(|report| {
            let (coordinator, lead) = lead_of(snapshot, &report.parent)?;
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
                    role_of(snapshot, coordinator),
                    report.why.as_deref().unwrap_or("no reason known"),
                    report.text
                ),
                at: now,
                rested: None,
                held_until: None,
                turned: None,
                asks: true,
                while_on: None,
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
    let (agent, message) = journal_line(report, said);
    actions.note(&volee_store::NewJournalEntry {
        at,
        repo: "",
        branch: agent,
        tip: "",
        kind: "report",
        ok,
        automatic: true,
        message: &message,
    });
}

/// The Journal line of a report: the agent it is about, where the Journal names
/// a branch, and its words.
fn journal_line<'a>(report: &'a Report, said: &str) -> (&'a str, String) {
    let parent = report
        .parent_name
        .clone()
        .unwrap_or_else(|| report.parent.chars().take(8).collect());
    let message = format!("report to {parent}: {}, {said}", report.summary);
    let agent = report.child_name.as_deref().unwrap_or(&report.child);
    (agent, message)
}

#[cfg(test)]
mod tests;
