//! What a user interface reads from the daemon: one [`Snapshot`] of
//! everything it shows, pushed whole at each change, and where an agent's
//! terminal is ([`PaneInfo`]).
//!
//! `ui.subscribe` answers with the current snapshot, then sends a
//! `ui.snapshot` notification at each new one. A snapshot is never a diff: it
//! is small (tens of agents) and cannot drift.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use volee_core::state::AgentState;

use crate::methods::{Empty, Method};
pub use crate::plumage::{Hue, Plumage};

/// The notification that carries a new [`Snapshot`].
pub const UI_SNAPSHOT: &str = "ui.snapshot";

/// Sends the current [`Snapshot`], then one [`UI_SNAPSHOT`] notification at
/// each change, until the connection closes.
#[derive(Debug, Clone, Copy)]
pub struct UiSubscribe;

impl Method for UiSubscribe {
    const NAME: &'static str = "ui.subscribe";
    type Params = Empty;
    type Output = Snapshot;
}

/// Where one agent's terminal is, as far as the daemon knows.
#[derive(Debug, Clone, Copy)]
pub struct AgentPanes;

impl Method for AgentPanes {
    const NAME: &'static str = "agents.panes";
    type Params = PaneParams;
    type Output = PaneInfo;
}

/// Parameters of [`AgentPanes`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneParams {
    /// The Claude Code session id.
    pub session_id: String,
}

/// The variables a session's `SessionStart` hook sends about its terminal.
/// Each is also the name of the header that carries it, after `X-Volee-`.
pub const PANE_VARIABLES: &[&str] = &[
    "TMUX",
    "TMUX_PANE",
    "REX_BLOCK",
    "REX_SERVER",
    "ZELLIJ_SESSION_NAME",
    "ZELLIJ_PANE_ID",
    "HERDR_PANE_ID",
    "HERDR_SOCKET_PATH",
    "TUIOS_PANE_ID",
    "TUIOS_SERVER",
    "TUIOS_SESSION",
    "TUIOS_SOCKET",
    "PPID",
];

/// The header of one of the [`PANE_VARIABLES`]: `x-volee-tmux-pane`.
pub fn pane_header(variable: &str) -> String {
    format!(
        "x-volee-{}",
        variable.to_ascii_lowercase().replace('_', "-")
    )
}

/// What the daemon knows of where an agent runs. The client turns it into a
/// pane: the daemon never talks to a multiplexer for a client.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneInfo {
    /// The agent's process id, when Claude Code lists one.
    pub pid: Option<u32>,
    /// The parent of the process that ran the `SessionStart` hook.
    pub parent_pid: Option<u32>,
    /// Its working directory.
    pub cwd: PathBuf,
    /// The pane variables of the session, without `PPID`.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Whether it runs in Claude Code's background supervisor.
    pub background: bool,
    /// What `claude attach` calls it there; `None` from an older daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
}

impl PaneInfo {
    /// What `claude attach` calls `session`, which runs in the background: the
    /// start of the id it was started with, even once a `/clear` gave it another.
    #[must_use]
    pub fn attach_id(&self, session: &str) -> String {
        let short = || session.chars().take(8).collect();
        self.handle.clone().unwrap_or_else(short)
    }
}

/// Everything an interface shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// Grows with each snapshot that differs from the one before.
    pub revision: u64,
    /// When the sessions were last listed successfully, in milliseconds since
    /// the Unix epoch.
    pub updated_at: Option<i64>,
    /// Why the last listing failed, when it did.
    pub error: Option<String>,
    /// Whether git was not read yet since the daemon started. Never sent.
    #[serde(skip)]
    pub unread: bool,
    /// The sessions.
    pub agents: Vec<UiAgent>,
    /// Held permission requests and questions, oldest first.
    pub decisions: Vec<DecisionCard>,
    /// The questions whose hold ended with no answer, oldest first (ADR 0065).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lapsed: Vec<crate::waits::Lapsed>,
    /// What agents would like the person's opinion on, oldest first (ADR 0072). They
    /// go on without it: never among what waits, which an older interface would show
    /// as such.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opinions: Vec<crate::questions::FeedbackCard>,
    /// The missions volee launched: the open ones by name, then the closed
    /// ones, the newest first.
    #[serde(default)]
    pub missions: Vec<MissionCard>,
    /// The last requests that stopped waiting, and how, the oldest first.
    #[serde(default)]
    pub settled: Vec<Settled>,
    /// Whether the person lets a lead answer their questions for them now
    /// (`lead.answers`, ADR 0031).
    #[serde(default)]
    pub lead_answers: bool,
    /// The settings of volee (ADR 0066): each interface follows them at once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<crate::settings::Setting>,
    /// The held questions their lead has first (ADR 0031), by id, and until
    /// when: before that they do not call the person.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lead_first: BTreeMap<String, i64>,
    /// The daemon looks for the agents that ended: a daemon that does not know
    /// how says nothing, and none in `again` proves nothing then.
    #[serde(default)]
    pub looks_again: bool,
    /// The agents whose session ended and that the person can start again
    /// where they were (ADR 0052).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub again: Vec<crate::again::Again>,
    /// Those that ended with nothing left to do: a worker with no commit whose
    /// last turn ended and that nothing waits for. Not proposed, and started
    /// again when the person names one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rested: Vec<crate::again::Again>,
    /// How many GB are free on the fullest disk a repository is on, when it is
    /// fewer than the person wants (`disk.warn_below`, ADR 0053).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk_low: Option<u64>,
    /// The settings of the sound that cannot be read, on one line: the file, the
    /// key and what it cuts (ADR 0065).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<String>,
}

/// What the right of the lead does not change (ADR 0031): Claude Code has permissions of
/// its own. Said wherever that right is shown.
const STILL_ASKED: &str = "your lead can answer, but Claude Code may still ask you before a merge";

impl Snapshot {
    /// What to say of the lead that answers for the person: only while it counts, and
    /// there is a lead.
    pub fn still_asked(&self) -> Option<&'static str> {
        let lead = |agent: &UiAgent| agent.alive && agent.place == Place::Lead;
        (self.lead_answers && self.agents.iter().any(lead)).then_some(STILL_ASKED)
    }
}

/// A held request that no longer waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settled {
    /// The id its card had.
    pub id: String,
    /// The session that asked.
    pub session_id: String,
    /// What it was: a permission or a question.
    pub kind: DecisionKind,
    /// How it ended, after "it was": `answered by the lead boss`.
    pub how: String,
}

/// A mission volee launched.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionCard {
    /// The name it was opened with: what tells it apart, whatever it is called
    /// since (ADR 0068). Its branch and its folder have it.
    pub name: String,
    /// The name somebody gave it since, when it is another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// The other names it was given in between: whoever says one means it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
    /// What it is for.
    pub objective: Option<String>,
    /// The day it was closed, as `YYYY-MM-DD`; `None` while it is open.
    pub closed_on: Option<String>,
    /// That moment, in milliseconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<i64>,
    /// The line left when it was closed.
    pub summary: Option<String>,
    /// What it has to do, in order (ADR 0061). Empty for a mission opened before
    /// missions had actions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<crate::work::Action>,
    /// The version it prepares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<crate::work::VersionCard>,
    /// Its branch in each repository.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trees: Vec<crate::work::TreeCard>,
    /// The launch it is written on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<String>,
    /// The session of the lead that asked for it; `None` for the person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Whoever asked for it coordinates it: no agent was started for that.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_session: bool,
}

/// Where an agent stands in the tree of work.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    /// The agent that hands out the work.
    Lead,
    /// The coordinator of a mission.
    Mission,
    /// One task in one repository.
    Worker,
    /// A session nobody launched as part of that tree.
    #[default]
    Own,
}

/// Who went on with a work (ADR 0058). It is not said to be the same work.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakenOver {
    /// The agent or the branch that did.
    pub by: String,
    /// The person or the coordinator of its mission said so. Otherwise volee
    /// deduced it from the commits.
    #[serde(default)]
    pub noted: bool,
}

impl TakenOver {
    /// `taken over (noted) by orders-2`: a name cut at the end of a line hides
    /// nothing of how it is known.
    #[must_use]
    pub fn words(&self) -> String {
        let how = if self.noted { "noted" } else { "deduced" };
        format!("taken over ({how}) by {}", self.by)
    }
}

/// One Claude Code session, ready to draw.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
// Independent facts of one session, sent as they are.
#[allow(clippy::struct_excessive_bools)]
pub struct UiAgent {
    /// The Claude Code session id.
    pub session_id: String,
    /// The name it was launched with; without a launch, the session's name, as
    /// `claude agents --json` gives it.
    pub name: Option<String>,
    /// The name `claude agents --json` gives its session, when it is another one
    /// than the one it was launched with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_name: Option<String>,
    /// Its place in the tree of work.
    pub place: Place,
    /// The session above it, when there is one.
    pub parent: Option<String>,
    /// The mission it leads or works for.
    pub mission: Option<String>,
    /// What its mission is for.
    pub objective: Option<String>,
    /// The closed mission that left it behind, with its worktree: closing
    /// that mission again takes it up.
    #[serde(default)]
    pub left_by: Option<String>,
    /// It stopped, it had no mission, and the lead that asked for it is no
    /// longer listed: the name of that lead, or the start of its session id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub former_lead: Option<String>,
    /// Who went on with the work it left, when somebody did and nothing proves
    /// that it landed (ADR 0058).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_over: Option<TakenOver>,
    /// How many of the lines it left the default branch has, in percent, when
    /// nothing proves that they landed: a hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines_landed: Option<u8>,
    /// The id of the launch volee started it with: the value of
    /// `VOLEE_LAUNCH` in what it runs.
    #[serde(default)]
    pub launch: Option<String>,
    /// A launch whose session volee does not know, when this one has its name
    /// and its folder. That proves nothing, so it has no role from it: the
    /// person says whether it is that agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub may_be: Option<MayBe>,
    /// What it does now, as Claude Code reports it.
    pub state: Option<AgentState>,
    /// What it waits for, in words, when it waits.
    pub waiting_for: Option<String>,
    /// It ended its turn and only the person's word unblocks it, though it
    /// asked nothing volee holds (ADR 0065).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for_person: Option<WaitsForPerson>,
    /// Its turn ended with a question that the agent above it reads first, in the
    /// report on it. With no answer it becomes [`Self::waits_for_person`] (ADR 0065).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks_above: Option<AsksAbove>,
    /// Since when it has been in this state, in milliseconds since the Unix
    /// epoch, when known.
    pub since: Option<i64>,
    /// Whether it runs in Claude Code's background supervisor.
    pub background: bool,
    /// Whether its process is alive.
    pub alive: bool,
    /// Its process id.
    pub pid: Option<u32>,
    /// Its working directory.
    pub cwd: PathBuf,
    /// The worktree it was given or started in, when `cwd` is another folder:
    /// its last hook may name the main checkout, or somebody else's worktree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked_in: Option<PathBuf>,
    /// Where that place really is, when a link leads there: git names a worktree by
    /// its real path. Absent until the disk said it, and from an older daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub real_folder: Option<PathBuf>,
    /// Only its last hook says that it works in `cwd`: it was given no
    /// worktree, and started in another checkout. Nothing is removed there on
    /// its account.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub place_guessed: bool,
    /// The repository's name.
    pub repo: Option<String>,
    /// The checked-out branch.
    pub branch: Option<String>,
    /// The branch the work goes into.
    pub base: Option<String>,
    /// How `base` is known: `config`, `upstream`, `reflog`,
    /// `main-checkout`, `remote-default` or `guess`.
    #[serde(default)]
    pub base_source: Option<String>,
    /// What git says of the branch against its base.
    pub changes: Option<Changes>,
    /// The commit that was merged into `base`, when the branch is merged and
    /// still points at it.
    #[serde(default)]
    pub merged_commit: Option<String>,
    /// The branch it was merged into, when that is not `base`.
    #[serde(default)]
    pub merged_into: Option<String>,
    /// It stopped and left commits its base does not have.
    pub finished: bool,
    /// Whether it moved since git was read: its numbers are of before. Never sent:
    /// what the daemon does by itself waits for them.
    #[serde(skip)]
    pub unread: bool,
    /// The model's short name, such as `Opus 5.5`.
    pub model: Option<String>,
    /// How much of the context window the last reply used, estimated.
    pub context_percent: Option<u8>,
    /// The tokens the last reply read: its whole conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    /// What it launched and that runs or just ended, oldest first: its
    /// subagents, background commands, monitors and programs. The name on the
    /// socket is the older one: a window older than the daemon reads it too.
    #[serde(rename = "subagents")]
    pub drones: Vec<Drone>,
    /// The newest hook volee received from it is a stop: it ended its turn
    /// and nothing it did came after.
    #[serde(default)]
    pub stopped_last: bool,
    /// The last tool call it started, in one line: a command as it is.
    pub doing: Option<String>,
    /// What it says the command in `doing` is for, in its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing_for: Option<String>,
    /// The last messages it sent to other agents, oldest first.
    #[serde(default)]
    pub sent: Vec<Sent>,
    /// It is part of an open mission, or leads to one: it stays listed after
    /// its session ended.
    #[serde(default)]
    pub kept: bool,
    /// Where its role comes from, when it has one. A session on its own has
    /// none.
    #[serde(default)]
    pub role_source: Option<crate::roles::RoleSource>,
    /// What it was told of its role, and whether that arrived.
    #[serde(default)]
    pub role_notice: Option<crate::notice::NoticeView>,
    /// The newest report volee made for it about the agents under it, and
    /// whether it arrived (ADR 0030).
    #[serde(default)]
    pub report: Option<crate::report::ReportView>,
    /// How its work reaches the branch of its mission, when that mission has
    /// one (ADR 0050).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_mission: Option<OnMission>,
    /// The newest message written to it in volee, and how far it got
    /// (ADR 0051).
    #[serde(default)]
    pub letter: Option<crate::letters::Letter>,
    /// Nothing but who ended it, or the person, starts it again or gives it work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
    /// It waits and volee has received no hook from it: why, when the
    /// settings of its project say, with the command that fixes it.
    #[serde(default)]
    pub hooks_lead: Option<String>,
    /// One short sentence on what the agent is for, when volee has one.
    #[serde(default)]
    pub description: Option<Description>,
    /// Its worktree is being prepared, or could not be: it has not started yet
    /// (ADR 0053).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preparation: Option<crate::prepare::Preparation>,
    /// Nothing proves whether it goes on in another session (ADR 0063). It is
    /// taken for ended meanwhile: only the person starts it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doubt: Option<Doubt>,
    /// The sessions its conversation had before this one, as far as that is
    /// proven: what it started then is its own too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<Earlier>,
    /// It wrote code since it was launched: it is a worker, and only an agent
    /// before (ADR 0061).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wrote: bool,
    /// The effort of its last turn, or the one it was last given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Its permission mode, known the same way (ADR 0067).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
    /// Whether its lead answers for it, when the person said it of this agent;
    /// `None` follows [`Snapshot::lead_answers`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead_answers: Option<bool>,
    /// The newest change of its settings, while it is not old news.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<crate::tune::Change>,
    /// The number of the action of its mission it does now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<u32>,
    /// volee launched it before every launch was part of a mission, and it is in
    /// none: volee never puts it in one by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub before_missions: bool,
    /// The first sentence or two of its newest message that teaches something,
    /// in plain words: what an interface says of an agent whose tool call says
    /// nothing. It may quote anything: never logged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_said: Option<String>,
    /// With a branch of its own beside that of its mission: how many commits it
    /// delivered there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered: Option<u32>,
    /// How it looks, the same everywhere and for as long as its mission is open
    /// (ADR 0062). `None` from an older daemon, or in colours this client does
    /// not know: the interface falls back to its own rule.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::plumage::known"
    )]
    pub plumage: Option<Plumage>,
}

impl UiAgent {
    /// Where its work is: the worktree it was given or started in when volee
    /// knows another one than its last directory. By its real path, to be compared
    /// with those of git, and not with `cwd`.
    #[must_use]
    pub fn folder(&self) -> &Path {
        let given = self.worked_in.as_ref().unwrap_or(&self.cwd);
        self.real_folder.as_ref().unwrap_or(given)
    }

    /// Whether it is listed apart, as launched before the missions. An older
    /// daemon says so of one linked to a mission since: the mission wins.
    #[must_use]
    pub fn outside_missions(&self) -> bool {
        self.before_missions && self.place == Place::Worker && self.mission.is_none()
    }
}

impl UiAgent {
    /// Whether a subagent of it is at work. What else it launched (a command,
    /// a program) may run for ever and says nothing of its own work.
    #[must_use]
    pub fn runs_a_subagent(&self) -> bool {
        self.drones
            .iter()
            .any(|d| d.source == DroneSource::Subagent && d.ended_at.is_none())
    }
}

/// An agent that waits for the person outside of any question or permission
/// (ADR 0065).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitsForPerson {
    /// Since when, in milliseconds since the Unix epoch.
    pub since: i64,
    /// What it waits for, in its own words, on one line.
    pub why: String,
    /// The agent said so. Otherwise volee deduced it from its last message, and
    /// an interface says that it only seems so.
    #[serde(default)]
    pub declared: bool,
}

/// The question that ended the turn of an agent, while the one above it has it
/// (ADR 0065).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsksAbove {
    /// Since when, in milliseconds since the Unix epoch.
    pub since: i64,
    /// The question, on one line.
    pub why: String,
    /// It said in the same turn what came of its action: it offers something more,
    /// and nothing waits for the answer.
    #[serde(default)]
    pub offer: bool,
}

/// Where an agent may go on, when nothing proves it (ADR 0063).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doubt {
    /// The session that may be it, when one is listed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Its program, when it runs and shows something else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

/// A session an agent had before the one it has now (ADR 0063).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Earlier {
    /// That session.
    pub session: String,
    /// The program it ran in, while that one runs: the agent's own after a
    /// `/clear`; after the left arrow, the one left in its first terminal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

/// Why an agent is left as it is (ADR 0030).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ended {
    /// The person ended it in volee or quit it in its terminal, or is ending it, and
    /// did not open it again.
    ByThePerson,
    /// The same, by an agent above it.
    ByAnAgent {
        /// The session of that agent.
        session: String,
        /// Its name.
        name: String,
    },
    /// Its mission is being closed.
    WithItsMission,
}

/// What an agent is for, in a line, and where that line comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Description {
    /// The sentence, in the person's language.
    pub text: String,
    /// Who wrote it.
    pub by: DescribedBy,
}

/// Who wrote a [`Description`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DescribedBy {
    /// A small model, from the agent's task.
    Model,
    /// No model was used: the first sentence of the task, cut cleanly.
    Excerpt,
}

/// A message an agent sent with `SendMessage`: to whom and when, not what.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    /// The name or session id the agent wrote.
    pub to: String,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// What a branch changes against its base.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changes {
    /// Commits the branch has and its base does not.
    pub ahead: u32,
    /// Files changed.
    pub files: u32,
    /// Lines added.
    pub insertions: u32,
    /// Lines removed.
    pub deletions: u32,
    /// Uncommitted changes in the worktree.
    pub dirty: bool,
    /// The branch is merged into its base.
    pub merged: bool,
    /// The number of its pull request.
    pub pull_request: Option<u64>,
}

/// How the work of a worker reaches the branch of its mission (ADR 0050).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnMission {
    /// It works right on that branch: the numbers are the mission's.
    Shared,
    /// Everything it did is on that branch, and it rests: it can be ended.
    Delivered,
    /// It has something to deliver, or works.
    #[serde(other)]
    Beside,
}

/// What a drone is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DroneSource {
    /// A subagent, which Claude Code ran inside the session.
    #[default]
    Subagent,
    /// A command the agent ran in the background.
    Command,
    /// A monitor the agent started: a command whose lines wake it.
    Monitor,
    /// A program the agent launched that still runs, found in the process
    /// tree (or by the launch tag), for any agent.
    Program,
}

/// How a drone ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DroneEnd {
    /// It ended well, or volee cannot say it did not.
    #[default]
    Done,
    /// It ended in error, was killed or was stopped.
    Failed,
}

/// The launch a session may be of, when nothing proves it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MayBe {
    /// The launch.
    pub launch: String,
    /// What it started.
    pub place: Place,
    /// The mission it leads or works for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
    /// The session that agent had, when it may go on in this one (ADR 0063).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went_from: Option<String>,
    /// The other launches it may be of as well: two missions may each have an agent of
    /// one name in one repository.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Self>,
}

impl MayBe {
    /// Every launch it may be of, the likeliest first.
    pub fn all(&self) -> impl Iterator<Item = &Self> {
        std::iter::once(self).chain(&self.others)
    }

    /// What it would be: `the worker of checkout`.
    pub fn what(&self) -> String {
        let place = match self.place {
            Place::Lead => "the lead",
            Place::Mission => "the coordinator",
            _ => "the worker",
        };
        match &self.mission {
            Some(mission) => format!("{place} of {mission}"),
            None => place.to_owned(),
        }
    }

    /// Why volee does nothing to it as that agent, after "it" and before a full
    /// stop, and what the person can do.
    pub fn why(&self) -> String {
        if let Some(from) = &self.went_from {
            let short: String = from.chars().take(8).collect();
            return format!(
                "{} volee launched may go on in it after its session {short}, and nothing proves \
                 it. The person says what it is with L in volee",
                self.what()
            );
        }
        format!(
            "it may be {} volee launched, and nothing proves that it is that one. The person \
             says what it is with L in volee",
            self.what()
        )
    }
}

/// Something an agent launched, below it in the tree: a subagent, a command
/// in the background, a monitor or a program that still runs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drone {
    /// Claude Code's id for it, or the process id of a program.
    pub id: String,
    /// What it is called: a subagent's type such as `Explore`, `bash`,
    /// `monitor` or the program's name.
    pub kind: String,
    /// What it was asked to do, or its command shortened, when known.
    pub task: Option<String>,
    /// What it is.
    #[serde(default)]
    pub source: DroneSource,
    /// No program above it is the agent: only a mark it carries says whose it
    /// is, and a mark can come from another agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncertain: bool,
    /// When it started, in milliseconds since the Unix epoch.
    pub started_at: i64,
    /// When it ended; `None` while it runs.
    pub ended_at: Option<i64>,
    /// How it ended, once it has.
    #[serde(default)]
    pub end: DroneEnd,
    /// Its last line, when volee can know it without reading a file Claude
    /// Code keeps for itself.
    #[serde(default)]
    pub last: Option<String>,
    /// The whole command of a command or a monitor, for the daemon itself: it
    /// tells its process apart from what else runs. Never sent.
    #[serde(skip)]
    pub command: Option<String>,
}

/// What a held request asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DecisionKind {
    /// A tool wants permission.
    Permission,
    /// The agent asks the person to choose or write.
    Question,
}

/// A permission rule Claude Code suggests ("always allow ...").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    /// Its position among Claude Code's suggestions.
    pub index: usize,
    /// What it would allow, in words.
    pub label: String,
}

/// A held request as an interface shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecisionCard {
    /// What `decisions.decide` takes.
    pub id: String,
    /// Permission or question.
    pub kind: DecisionKind,
    /// The session that asks.
    pub session_id: String,
    /// The tool.
    pub tool_name: String,
    /// One line that says what is asked (the command, the file).
    pub summary: String,
    /// The tool's input, as Claude Code sent it.
    pub tool_input: Value,
    /// The rules Claude Code suggests.
    pub suggestions: Vec<Suggestion>,
    /// For a question, the questions as the agent wrote them.
    pub questions: Value,
    /// When the request arrived, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// When the hold ends and the terminal takes over; 0 for a question
    /// that waits as long as it takes.
    pub expires_at: i64,
    /// Who asked through volee's `ask_human`, when the request is not a hook
    /// of a Claude Code session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
}

impl DecisionCard {
    /// Whether volee asks it, about the settings of the agent: the agent itself
    /// waits for nothing.
    #[must_use]
    pub fn is_about_settings(&self) -> bool {
        self.id.starts_with(crate::tune::CARD_PREFIX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_claude_code_still_asks_is_said_only_with_a_lead_that_may_answer() {
        let lead = |place, alive| UiAgent {
            place,
            alive,
            ..UiAgent::default()
        };
        let of = |lead_answers, agents| Snapshot {
            agents,
            lead_answers,
            ..Snapshot::default()
        };
        let said = of(
            true,
            vec![lead(Place::Worker, true), lead(Place::Lead, true)],
        );
        assert_eq!(said.still_asked(), Some(STILL_ASKED));
        for none in [
            of(false, vec![lead(Place::Lead, true)]),
            of(true, vec![]),
            of(true, vec![lead(Place::Mission, true)]),
            of(true, vec![lead(Place::Lead, false)]),
        ] {
            assert_eq!(none.still_asked(), None);
        }
    }

    #[test]
    fn pane_headers_are_named_after_their_variable() {
        assert_eq!(pane_header("TMUX_PANE"), "x-volee-tmux-pane");
        assert_eq!(pane_header("PPID"), "x-volee-ppid");
    }

    #[test]
    fn a_snapshot_survives_the_wire() {
        let snapshot = Snapshot {
            revision: 3,
            agents: vec![UiAgent {
                session_id: "s1".into(),
                state: Some(AgentState::Working),
                place: Place::Worker,
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        let line = serde_json::to_string(&snapshot).unwrap();
        assert_eq!(serde_json::from_str::<Snapshot>(&line).unwrap(), snapshot);
    }
}
