//! What the person does from the interface (stage 3): decide permissions and
//! questions, read and act on finished work, open a diff or an editor, read
//! the journal, tidy a worktree. State and keys only, no IO: what has to
//! happen outside is an [`crate::app::Effect`].

mod again;
pub(crate) mod builds;
pub(crate) mod diff;
pub(crate) mod draw;
mod history;
mod journal;
pub(crate) mod lists;
pub(crate) mod over;
pub(crate) mod shades;
pub(crate) mod trees;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;
use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::Value;
use volee_proto::act::{
    Acted, Decision, EditorParams, JournalLine, ReviewView, Settings, WorkView, WorktreeList,
};
use volee_proto::letters::LetterSent;
use volee_proto::ui::{AsksAbove, DecisionCard, DecisionKind, UiAgent, WaitsForPerson};

pub(crate) use again::Named;

use crate::app::{App, Effect, Overlay, Report, Status};
use crate::can::Do;
use crate::drawer::Drawer;
use crate::end::Target;

/// How often the open work is read again while its agent moves.
const WORK_PACE_MS: i64 = 5_000;

/// No key decides anything this long after a request appears or changes
/// under the cursor: it was meant for what was there before.
pub(crate) const GUARD_MS: i64 = 500;
/// How long a wait set aside stays out of what the daemon sends: longer than its
/// call may take, so that the answer always finds it.
const QUIET_MS: i64 = 12_000;
/// In Worktrees: removes the builds of the one under the cursor.
const BUILDS: char = 'z';
/// The same, of all those no agent is in.
const ALL_BUILDS: char = 'Z';

/// Whether `c` is a key of Worktrees that acts on one of them or on all.
fn is_tree_key(c: char) -> bool {
    matches!(
        c,
        'd' | 'c' | 's' | 'C' | 'e' | 'E' | 'p' | BUILDS | ALL_BUILDS
    )
}

/// How often typing an answer asks for more time.
pub(crate) const EXTEND_EVERY_MS: i64 = 30_000;
/// What is said to one's own words about the settings of an agent.
pub(crate) const ONLY_ITS_ANSWERS: &str =
    "volee asks this one: choose an answer, it takes no text.";

/// A request of the daemon, answered later by a [`Reply`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// Allow, deny, answer.
    Decide(String, Decision),
    /// More time for a question.
    Extend(String),
    /// What the person thinks, for the agent that asked and went on.
    Opinion(volee_proto::questions::FeedbackAnswer),
    /// No opinion will come: the agent is told nothing.
    OpinionAside(i64),
    /// An agent's finished work.
    Work(String),
    /// The same read, asked by `m`: the merge confirmation is built from its
    /// reply and from nothing held earlier.
    MergeRead(String),
    /// Ask for the pre-review.
    Review(String),
    /// Merge the tip that was read.
    Merge(String, String, Option<String>),
    /// Send a fix request.
    Fix(String, String),
    /// Set the risk by hand.
    Risk(String, Option<String>),
    /// The journal.
    Journal,
    /// All that was kept of a closed mission: its name, and when it was closed.
    Past(String, i64),
    /// The last messages between agents.
    Between(u32),
    /// The last lines of several of them, for the zoom.
    Tails(volee_proto::output::TailsParams),
    /// What a command an agent launched writes, since the last reading.
    Output(volee_proto::output::OutputParams),
    /// The tree of the change of an agent, for the review window.
    ChangeTree(volee_proto::change::TreeParams),
    /// The diff of one file of that change.
    ChangeFile(Box<volee_proto::change::FileParams>),
    /// What the work of this session is: asked, done, to know (`change.summary`).
    Summary(String),
    /// The person read this commit and has nothing to report (`change.approve`).
    Approve(Box<volee_proto::change::ApproveParams>),
    /// Take that approval back (`change.approve_back`).
    ApproveBack(String),
    /// What volee holds of the explanation of this work (`explain.get`).
    Explain(String),
    /// Ask the review session for it (`explain.request`): only on `↵`.
    ExplainAsk(Box<volee_proto::explain::ExplainAsk>),
    /// Stop the session that writes it (`explain.stop`).
    ExplainStop(String),
    /// Read it again every second while the session writes.
    ExplainFollow(String),
    /// The parts a change touches (`change.parts`).
    Parts(Box<volee_proto::change::PartsParams>),
    /// Mark a file of a change read, or take that mark away (`change.mark`).
    ChangeMark(Box<volee_proto::change::MarkParams>),
    /// The remarks of the person on a change: read them, write a draft, or
    /// send the drafts (`change.remarks`, `change.remark`, `change.send`).
    Remarks(Box<crate::review::Asked>),
    /// One message between agents, by its id.
    Message(String),
    /// What happened since a moment, for the film of the birds.
    Film(i64),
    /// The worktrees.
    Worktrees,
    /// Remove a delivered worktree.
    Tidy(PathBuf, PathBuf, bool),
    /// What would be set aside, or with a tip, set it aside.
    Aside(volee_proto::act::SetAside),
    /// What the worktrees weigh, until they are all weighed.
    Disk,
    /// Removes these builds, one worktree after the other.
    Clean(volee_proto::disk::CleanParams),
    /// The settings of an agent today.
    Tuning(String),
    /// Change them.
    Tune(Box<volee_proto::tune::AskParams>),
    /// Let go of the change that waits for it.
    TuneCancel(String),
    /// Give a heavy lead a fresh conversation, or (`true`) send it back to its
    /// earlier one (ADR 0080).
    Fresh(String, bool),
    /// Record the role of a session.
    Link(String, volee_proto::roles::Role, Option<String>),
    /// Tell a session the role that waits for it, now.
    TellRole(String),
    /// Send now the reports volee holds for a session.
    SendReports(String),
    /// The session does not wait for the person: the wait that began then.
    NotWaiting(String, i64),
    /// Write to a session: the words, and the key of this message.
    Write(String, String, String),
    /// Leave a session ended: it is no longer proposed.
    LeaveEnded(String),
    /// Take back a message volee holds: the session, its number, its words.
    TakeBack(String, i64, String),
    /// Whether an open mission has the subject of what is typed in the dialog.
    Judge(volee_proto::subject::JudgeParams),
    /// Join a launch that waits to a mission, or drop it (ADR 0093).
    Beside(volee_proto::subject::AnswerParams),
    /// The projects, ignored and with sessions.
    Projects,
    /// Ignore the project of a directory.
    Ignore(PathBuf),
    /// Take an ignored project back.
    Restore(PathBuf),
    /// Change what a mission has to do.
    Act(Box<volee_proto::work::ActParams>),
    /// Give a mission another name.
    Rename(Box<volee_proto::work::RenameParams>),
    /// Give a lead another name.
    RenameLead(Box<volee_proto::work::LeadRenameParams>),
}

/// A text on its way, given back if it is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sent {
    /// The action, and what it is about: they tell its answer from that of
    /// another text.
    pub(crate) title: &'static str,
    pub(crate) about: String,
    pub(crate) text: String,
}

/// What the daemon answered.
#[derive(Clone, Debug)]
pub enum Reply {
    /// What came of an action that may have taken a text with it.
    Sent {
        /// The action.
        title: &'static str,
        /// The request, the fix request itself or the mission.
        about: String,
        /// The outcome.
        acted: Acted,
    },
    /// An action ran; `title` names it.
    Acted {
        /// What was done.
        title: &'static str,
        /// The outcome.
        acted: Acted,
    },
    /// A setting was changed, or why it was not.
    Setting(Acted),
    /// What volee does of good practice was changed, or why it was not.
    Practice(Acted),
    /// What the daemon said of the question of the language, passed.
    Language(Acted),
    /// What came of preparing a worktree, or of reading what prepares it.
    Prepare(Result<crate::prepare::Said, String>),
    /// The settings of an agent, or why they are not read.
    Tuning(String, Result<volee_proto::tune::Tuning, String>),
    /// What came of a change of them, or of a cancel.
    Tuned(String, Acted),
    /// Whether volee holds a message: the session, its key, the answer.
    Letter(String, String, Result<LetterSent, String>),
    /// A message was taken back, or not: the session, its words.
    LetterBack(String, String, Acted),
    /// Finished work.
    Work(Box<WorkView>),
    /// The read `m` asked for, which the merge confirmation is built from.
    MergeWork(Box<WorkView>),
    /// The review of an agent.
    Review(String, ReviewView),
    /// The journal.
    Journal(Vec<JournalLine>),
    /// All that was kept of the closed mission of this name, closed then, or
    /// why it is not read.
    Past(String, i64, Result<volee_proto::history::Closed, String>),
    /// The messages between agents, or why there are none.
    Between(Result<crate::talk::Page, String>),
    /// The last lines of what runs, or why they are not read.
    Tails(Result<volee_proto::output::Tails, String>),
    /// What a command writes: the session, its id, and what was read or why not.
    Output(String, String, Result<volee_proto::output::Output, String>),
    /// The tree of the change of this session, or why it is not read.
    ChangeTree(String, Result<Box<volee_proto::change::ChangeTree>, String>),
    /// The explanation of the work of this session, as the daemon holds it.
    Explained(
        String,
        Result<Box<volee_proto::explain::ExplainView>, String>,
    ),
    /// The parts the work of this session touches.
    Parts(String, Result<Box<volee_proto::change::Parts>, String>),
    /// What came of an approval of the work of this session, or of taking it back.
    Approved(String, Result<volee_proto::change::Approving, String>),
    /// What the work of this session is, or why it is not read.
    Summary(
        String,
        Result<Box<volee_proto::change::WorkSummary>, String>,
    ),
    /// The diff of the file that was asked, or why it is not read.
    ChangeFile(
        Box<volee_proto::change::FileParams>,
        Result<Box<volee_proto::change::FileDiff>, String>,
    ),
    /// What came of the mark that was asked, or why the daemon did not answer.
    ChangeMark(
        Box<volee_proto::change::MarkParams>,
        Result<volee_proto::change::Marked, String>,
    ),
    /// What the daemon answered about the remarks of a change.
    Remarks(Box<crate::review::Asked>, Box<crate::review::Answer>),
    /// The message of this id, alone on its page, or why it is not read.
    Message(String, Result<crate::talk::Page, String>),
    /// The film of the birds, or why there is none.
    Film(Result<crate::aviary::Reel, String>),
    /// The worktrees.
    Worktrees(WorktreeList),
    /// What the worktrees weigh, as far as it is known.
    Disk(volee_proto::disk::DiskView),
    /// What can be set aside, or why not.
    Aside(volee_proto::act::Aside),
    /// The projects.
    Projects(volee_proto::act::ProjectList),
    /// Editors and diff tool.
    Settings(Settings),
    /// What came of a change to a mission.
    Changed(
        Box<volee_proto::work::ActParams>,
        Box<volee_proto::work::Answer>,
    ),
    /// What was found of the subject of what was typed: nothing when nobody answers.
    Judged(
        volee_proto::subject::JudgeParams,
        volee_proto::subject::Judged,
    ),
    /// What became of a launch that waited for the person.
    Beside(Box<volee_proto::work::Answer>),
    /// What came of another name for a mission, with that name.
    Renamed(
        Box<volee_proto::work::RenameParams>,
        Box<volee_proto::work::Answer>,
    ),
    /// What came of another name for a lead, with that name.
    LeadRenamed(
        Box<volee_proto::work::LeadRenameParams>,
        Box<volee_proto::work::Answer>,
    ),
    /// A call failed.
    Failed(String),
}

/// A program to open: resolved through the daemon, then run here or in a
/// floating pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    /// An editor on a file or a worktree.
    Editor(EditorParams),
    /// The diff tool on a worktree.
    Diff {
        /// The worktree.
        dir: PathBuf,
        /// The branch it is compared with.
        base: String,
        /// The branch, for finished work; `None` includes what is not
        /// committed.
        branch: Option<String>,
        /// Whose changes: the agent's name or the worktree's branch.
        name: String,
    },
}

/// What the keys act on, over the views.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    None,
    /// The word that filters the Journal or Worktrees is typed; `was` is the
    /// one `esc` gives back.
    Find { was: String },
    /// A line of one of the two, in full.
    Entry(lists::Entry),
    /// The person writes an answer in their own words, to the request in front
    /// of them; the words are with what they chose for it.
    Words(String),
    /// The whole of a message between agents, as read, and when it left.
    Message {
        message: Box<volee_proto::between::AgentMessage>,
        when: String,
    },
    /// What was being written about went away. The text stays, for the person
    /// to copy or to read again, and goes nowhere; only `esc` closes.
    Gone {
        title: String,
        lines: Vec<String>,
        text: String,
        since: i64,
        /// The finished work to go back to.
        back: Option<String>,
    },
    /// What came of an action and what can come next, in the view area.
    Next(crate::missions::window::Next),
    /// The words of one more action, or the number of a version.
    Ask(crate::missions::window::Ask),
    /// `y` starts the release of the version this mission prepares.
    Release(String),
    /// The finished work of a session, in the view area.
    Work(String),
    /// `y` merges.
    Merge {
        session: String,
        tip: String,
        /// The base the confirmation names.
        base: Option<String>,
    },
    /// The text of a fix request.
    Fix { session: String, text: String },
    /// A message to an agent; its text is the draft of the session. `back` is
    /// what was open.
    Write { session: String, back: Box<Mode> },
    /// What prepares a worktree, or the agent that waits for it.
    Prepare(crate::prepare::Window),
    /// `y` removes the worktree.
    Tidy {
        repo: PathBuf,
        path: PathBuf,
        branch: String,
        /// Why its work landed, when volee did not note that it made it.
        agreed: Option<String>,
    },
    /// `y` sets this work aside.
    Aside(Box<volee_proto::act::Aside>),
    /// `y` removes these worktrees; the others stay, with the reason.
    TidyAll {
        go: Vec<trees::Going>,
        stay: Vec<(String, String)>,
    },
    /// The agents that can be resumed; `ask` are those a yes resumes.
    Again { on: Option<String>, ask: Vec<Named> },
    /// `y` removes the builds of these worktrees.
    Clean(Vec<builds::Heavy>),
    /// `y` ignores the project; `back` returns to the projects window.
    Ignore {
        path: PathBuf,
        name: String,
        sessions: usize,
        back: bool,
    },
    /// The projects window: `Z` ignores one, `z` takes one back.
    Projects,
    /// Which editor.
    Editors(EditorParams),
    /// `↵` closes the mission, with the line being typed. `plan` is what
    /// closing will do, once the machine was looked at (ADR 0028).
    CloseMission {
        name: String,
        text: String,
        plan: Option<Box<crate::close::Plan>>,
    },
    /// `y` closes the missions that are over and lose nothing; `looked` is what
    /// closing each would do, once the machine was looked at.
    CloseOver {
        names: Vec<String>,
        looked: Option<Vec<over::Looked>>,
    },
    /// `y` ends the session. The window comes when the look answers, so a
    /// key already on its way must not answer it: see [`GUARD_MS`].
    End {
        session: String,
        target: Target,
        since: i64,
    },
}

/// What the keys acted on, put aside while something else takes them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kept {
    mode: Mode,
    scroll: u16,
    cursor: usize,
}

/// Whether closing as planned stops agents at rest and removes worktrees, and
/// nothing stays, is given up or needs a word of the person.
fn loses_nothing(plan: &crate::close::Plan) -> bool {
    plan.kept.is_empty()
        && plan.untouched.is_empty()
        && plan.frozen.is_empty()
        && plan.undone.is_empty()
        && plan.unanswered == 0
        && !plan.resumed
        && !plan.tidy.iter().any(|tidy| tidy.consented)
        && !plan.programs.iter().any(|program| !program.proven)
}

impl Act {
    /// Puts aside what the keys act on.
    pub(crate) fn put_aside(&mut self) -> Kept {
        Kept {
            mode: std::mem::take(&mut self.mode),
            scroll: std::mem::take(&mut self.scroll),
            cursor: std::mem::take(&mut self.cursor),
        }
    }

    /// Gives it back.
    pub(crate) fn take_back(&mut self, kept: Kept) {
        self.mode = kept.mode;
        self.scroll = kept.scroll;
        self.cursor = kept.cursor;
    }
}

/// The missions closed just now, kept behind one pointer, and whether the
/// worktrees were asked for since their close was over: only that read says
/// what they left.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ClosedNow {
    pub(crate) names: Vec<String>,
    pub(crate) asked: bool,
}

/// The state of stage 3.
#[derive(Clone, Debug, Default)]
// Independent facts of the screen.
#[allow(clippy::struct_excessive_bools)]
pub struct Act {
    pub(crate) mode: Mode,
    /// What a key answers, a request or a line without one, and since when.
    pub(crate) armed: Option<(String, i64)>,
    /// Editors and diff tool.
    pub(crate) settings: Settings,
    /// The diff opened last, offered first.
    pub(crate) shown: diff::Shown,
    /// The finished work on screen.
    pub(crate) work: Option<WorkView>,
    /// What the finished work under the cursor of To review is, in three parts.
    pub(crate) summary: Option<Box<crate::messages::summary::Known>>,
    /// The texts sent, until the answer to each comes.
    pub(crate) sent: Vec<Sent>,
    /// When the window that closes a mission said what closing does.
    pub(crate) planned_at: i64,
    /// Which look at the missions that are over was asked last.
    pub(crate) look: u32,
    /// The mission that closes without a window when nothing would be lost.
    pub(crate) at_once: Option<String>,
    /// The mission the last word is about, and that word.
    pub(crate) said_of: Option<(String, String)>,
    /// The action it is about.
    pub(crate) said_at: Option<u32>,
    /// A change to a mission was asked, and its answer did not come yet.
    pub(crate) asking: bool,
    /// Its agent moved since it was read.
    pub(crate) work_moved: bool,
    /// When it was last read again for that.
    pub(crate) work_read_at: i64,
    pub(crate) journal: Vec<JournalLine>,
    /// All that was kept of the closed mission that is open in History.
    pub(crate) past: Option<(history::Key, Result<volee_proto::history::Closed, String>)>,
    pub(crate) worktrees: WorktreeList,
    pub(crate) worktrees_read: bool,
    /// The projects window's rows.
    pub(crate) projects: volee_proto::act::ProjectList,
    /// The row of the projects window.
    pub(crate) project_row: usize,
    /// The row of the window of `A`, for when the one it is on leaves.
    pub(crate) again_row: usize,
    /// The worktrees are being read; `again` when what they depend on moved
    /// since that read was asked.
    reading: bool,
    again: bool,
    /// The missions closed just now: what each left is said once the worktrees
    /// were read after its close, never before. Boxed: the application is at
    /// the size the lint of large arrays allows.
    pub(crate) closed_now: Option<Box<ClosedNow>>,
    /// The groups of worktrees the person folded or unfolded.
    pub(crate) folds: BTreeMap<trees::Group, bool>,
    /// The worktrees `C` removes, until the last one is judged.
    pub(crate) tidying: Option<trees::Tidying>,
    /// The builds `f` or `F` removes, one after the other.
    pub(crate) cleaning: Option<builds::Cleaning>,
    /// The person was told what quitting now leaves undone.
    pub(crate) leaving: bool,
    /// What is free and what the worktrees weigh.
    pub(crate) disk: volee_proto::disk::DiskView,
    /// It is being asked.
    pub(crate) weighing: bool,
    /// The worktree being removed, until the daemon answers.
    pub(crate) removing: Option<PathBuf>,
    /// Agents are being resumed.
    pub(crate) resuming: bool,
    /// A worktree removed while a read was on its way, which may still list it.
    removed: Option<PathBuf>,
    /// The line of Messages the selection was on, and its place.
    line: Option<(String, usize)>,
    /// Where the person is in the Journal and in Worktrees.
    pub(crate) lists: lists::Lists,
    /// The file of the work.
    pub(crate) cursor: usize,
    /// How far a long text is scrolled.
    pub(crate) scroll: u16,
    /// The waits just set aside.
    set_aside: Vec<Quiet>,
    /// What is being done, so that it is not asked twice.
    pub(crate) busy: Option<&'static str>,
}

/// A wait the person just set aside, kept until the daemon surely knows.
#[derive(Clone, Debug)]
struct Quiet {
    name: String,
    session: String,
    since: i64,
    until: i64,
    /// The daemon said that it did it.
    taken: bool,
    /// What was taken away, to give back if it is refused.
    wait: Option<WaitsForPerson>,
    above: Option<AsksAbove>,
}

/// The questions of a card: text, header, options, several allowed.
pub(crate) struct Asked {
    pub(crate) question: String,
    pub(crate) header: String,
    pub(crate) options: Vec<(String, String)>,
    pub(crate) multi: bool,
}

pub(crate) fn asked(card: &DecisionCard) -> Vec<Asked> {
    let text = |value: &Value, key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    card.questions
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| Asked {
            question: text(question, "question"),
            header: text(question, "header"),
            multi: question
                .get("multiSelect")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            options: question
                .get("options")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|option| (text(option, "label"), text(option, "description")))
                .collect(),
        })
        .collect()
}

impl App {
    /// The held request the keys act on: the one in front of the person, else
    /// the selection's.
    pub(crate) fn request(&self) -> Option<&DecisionCard> {
        let id = match &self.act.mode {
            Mode::Words(id) => id.clone(),
            _ if self.answers_here() => self.inbox_item()?.card?,
            _ => return self.decision(self.selected.as_deref()?),
        };
        let late = self.snapshot.lapsed.iter().map(|late| &late.card);
        let mut cards = self.snapshot.decisions.iter().chain(late);
        cards.find(|card| card.id == id)
    }

    /// Held requests and questions of no listed agent (`ask_human`).
    pub(crate) fn orphans(&self) -> Vec<&DecisionCard> {
        self.snapshot
            .decisions
            .iter()
            .filter(|d| self.agent(&d.session_id).is_none())
            .collect()
    }

    /// The lines of Messages: what waits for you, then what is to read.
    pub(crate) fn messages(&self) -> Vec<String> {
        let (waiting, finished) = self.column();
        let waiting = waiting.iter().map(|a| &a.session_id);
        let late = self.snapshot.lapsed.iter().map(|l| &l.card.session_id);
        let asked = waiting
            .chain(self.orphans().into_iter().map(|d| &d.session_id))
            .chain(late);
        let mut ids: Vec<String> = Vec::new();
        // Those another agent answers first: seen, and nothing to do yet.
        let above = self.snapshot.agents.iter();
        let above = above.filter(|a| self.listed(a) && self.own_status(a) == Status::AsksAbove);
        let left = above.chain(finished).map(|a| &a.session_id);
        for id in asked.chain(left) {
            if !ids.contains(id) && !self.just_settled(id) {
                ids.push(id.clone());
            }
        }
        ids
    }

    /// The selected agent, when it has finished work.
    pub(crate) fn finished_selection(&self) -> Option<&UiAgent> {
        let agent = match &self.act.mode {
            Mode::Work(session) => self.agent(session)?,
            _ => self.selected_agent()?,
        };
        (self.mode_work().is_some() || self.status(agent) == Status::Finished).then_some(agent)
    }

    fn mode_work(&self) -> Option<&str> {
        match &self.act.mode {
            Mode::Work(session) => Some(session),
            _ => None,
        }
    }

    /// What a key would answer now: the page in front of the person, or the
    /// request of the selection.
    fn subject(&self) -> Option<String> {
        // Nothing, under a conversation: what came there meanwhile was not seen.
        if self.live.is_some() && self.asks.is_none() {
            return None;
        }
        if self.answers_here() {
            return self.page_here();
        }
        self.request().map(|card| card.id.clone())
    }

    /// Starts the delay of a key again when what is under the cursor is another one.
    /// Called after every key, click and snapshot.
    pub(crate) fn arm(&mut self) {
        self.follow_lines();
        self.settle_inbox();
        let id = self.subject();
        match (id, &self.act.armed) {
            (Some(id), Some((armed, _))) if *armed == id => {}
            (Some(id), _) => self.act.armed = Some((id, self.now)),
            (None, _) => self.act.armed = None,
        }
    }

    /// When the selected line of Messages leaves the list (merged, answered,
    /// read), the line that took its place is selected.
    pub(crate) fn follow_lines(&mut self) {
        let on = self.on_the_inbox() && matches!(self.act.mode, Mode::None);
        if !on || self.flown().is_some() {
            return;
        }
        let ids = self.requests();
        if let Some((id, at)) = &self.act.line
            && self.selected.as_ref() == Some(id)
            && !ids.contains(id)
            && let Some(next) = ids.get((*at).min(ids.len().saturating_sub(1)))
        {
            self.selected = Some(next.clone());
        }
        if let Some(at) = ids.iter().position(|id| Some(id) == self.selected.as_ref()) {
            self.act.line = self.selected.clone().map(|id| (id, at));
        }
    }

    /// Asks for the worktrees, one read at a time: what moves while one runs
    /// asks for another when it answers.
    pub(crate) fn read_worktrees(&mut self) -> Option<Effect> {
        if self.act.reading {
            self.act.again = true;
            return None;
        }
        self.act.reading = true;
        Some(Effect::Call(Call::Worktrees))
    }

    /// Whether `page` has been under the keys for `ms`.
    pub(crate) fn armed_for(&self, page: &str, ms: i64) -> bool {
        matches!(&self.act.armed, Some((armed, since)) if armed == page && self.now - since >= ms)
    }

    pub(crate) fn told(&mut self, title: &str, line: &str) {
        self.hear(Report {
            title: title.to_owned(),
            lines: vec![line.to_owned()],
        });
    }

    /// The same, or the window that gives back the text that was refused.
    fn told_with(&mut self, title: &str, line: &str, refused: Option<String>) {
        match refused {
            Some(text) => self.give_back(title.to_owned(), vec![line.to_owned()], text),
            None => self.told(title, line),
        }
    }

    pub(crate) fn close(&mut self) {
        self.act.mode = Mode::None;
        self.act.scroll = 0;
        self.act.cursor = 0;
    }

    /// What a new snapshot changes: the requests that are gone take no answer.
    pub(crate) fn settle(&mut self) {
        self.settle_picks();
        self.arm();
    }

    /// Keeps what was being written, now that it can go nowhere.
    pub(crate) fn keep_text(&mut self, title: &str, lines: Vec<String>, text: String) {
        let back = match &self.act.mode {
            Mode::Work(session) => Some(session.clone()),
            _ => None,
        };
        if back.is_none() {
            self.close();
        }
        self.act.mode = Mode::Gone {
            title: title.to_owned(),
            lines,
            text,
            since: self.now,
            back,
        };
    }

    /// Opens what `o` opens for the selection; `false` for an agent with
    /// nothing to decide or read.
    pub(crate) fn open_selected(&mut self) -> Option<Option<Effect>> {
        let selected = self.selected.clone()?;
        // An agent can ask twice, and what was just answered on « For you » is
        // still held for a moment.
        let inbox = self.on_the_inbox();
        let card = if inbox {
            self.inbox_card(&selected)
        } else {
            self.decision(&selected)
        };
        if let Some(id) = card.map(|card| card.id.clone()) {
            if self.open_prepare_card(&id) {
                return Some(None);
            }
            if !inbox {
                // It is read and answered in Messages.
                return Some(self.go_to(&selected));
            }
        }
        if self.open_preparation(&selected) || self.open_action() || self.open_newest_result() {
            return Some(None);
        }
        let agent = self.agent(&selected)?;
        if self.status(agent) != Status::Finished {
            return None;
        }
        // Its work opens in To review, on its line: `esc` comes back there.
        if !inbox && self.to_review().contains(&selected) {
            self.go_to(&selected);
        }
        Some(Some(self.open_work(selected)))
    }

    fn open_work(&mut self, session: String) -> Effect {
        self.close();
        self.mark_read(&session);
        if self
            .act
            .work
            .as_ref()
            .is_some_and(|w| w.session_id != session)
        {
            self.act.work = None;
        }
        self.act.mode = Mode::Work(session.clone());
        Effect::Call(Call::Work(session))
    }

    /// A key while a line of text is typed: an answer, a reason, a fix.
    fn text_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let text_mode = matches!(
            self.act.mode,
            Mode::Words(_)
                | Mode::Fix { .. }
                | Mode::Write { .. }
                | Mode::CloseMission { .. }
                | Mode::Gone { .. }
        );
        if !text_mode {
            return None;
        }
        if let Some(done) = self.write_key(key) {
            return Some(done);
        }
        let clear = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u');
        match key.code {
            KeyCode::Esc => {
                self.back_from_text();
                return Some(None);
            }
            KeyCode::Enter => return Some(self.send_text()),
            _ => {}
        }
        if let Mode::CloseMission {
            plan: Some(plan), ..
        } = &mut self.act.mode
        {
            match key.code {
                KeyCode::Tab => plan.choose(true),
                KeyCode::BackTab => plan.choose(false),
                KeyCode::Up | KeyCode::Down => plan.turn_to(key.code == KeyCode::Down),
                _ => {}
            }
        }
        let text = self.typed()?;
        match key.code {
            _ if clear => text.clear(),
            KeyCode::Backspace => {
                text.pop();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => text.push(c),
            _ => {}
        }
        Some(self.wait_for_the_words())
    }

    fn typed(&mut self) -> Option<&mut String> {
        if let Mode::Words(id) = &self.act.mode {
            let id = id.clone();
            return self.words_of(&id);
        }
        match &mut self.act.mode {
            Mode::Fix { text, .. } | Mode::CloseMission { text, .. } | Mode::Gone { text, .. } => {
                Some(text)
            }
            Mode::Ask(ask) if ask.on_text() => Some(&mut ask.text),
            Mode::Write { session, .. } => Some(self.drafts.text_mut(session)),
            Mode::Prepare(window) => match window {
                crate::prepare::Window::Project(p) if p.typing => Some(&mut p.commands),
                _ => None,
            },
            _ => None,
        }
    }

    fn back_from_text(&mut self) {
        match self.act.mode.clone() {
            Mode::Words(_) => {
                self.leave_the_field();
                self.arm();
            }
            Mode::Fix { session, .. } => self.act.mode = Mode::Work(session),
            Mode::Write { back, .. } => self.act.mode = *back,
            Mode::CloseMission { .. } => self.close(),
            // An `esc` meant for what was there does not throw the text away.
            Mode::Gone { since, back, .. } if self.now - since >= GUARD_MS => match back {
                Some(session) => self.act.mode = Mode::Work(session),
                None => self.close(),
            },
            _ => {}
        }
    }

    /// Notes a text on its way.
    fn sent(&mut self, title: &'static str, about: &str, text: &str) {
        self.act.sent.push(Sent {
            title,
            about: about.to_owned(),
            text: text.to_owned(),
        });
    }

    fn send_text(&mut self) -> Option<Effect> {
        match self.act.mode.clone() {
            Mode::Words(_) => self.send_words(),
            Mode::Fix { session, text } => {
                if text.trim().is_empty() {
                    return None;
                }
                self.act.mode = Mode::Work(session.clone());
                self.act.busy = Some("sending the fix request…");
                self.acts_on(&session);
                self.sent("fix request", &text, &text);
                Some(Effect::Call(Call::Fix(session, text)))
            }
            Mode::Write { session, back } => self.send_letter(session, *back),
            Mode::CloseMission { name, text, plan } => {
                // Not before the machine was looked at: the window says what
                // closing does, and the person confirms that.
                let Some(plan) = plan else {
                    self.note = Some(
                        "Still looking at what closing does: press ↵ again in a moment.".to_owned(),
                    );
                    return None;
                };
                if self.now - self.act.planned_at < GUARD_MS {
                    self.dropped("key");
                    return None;
                }
                let plan = (*plan).clone();
                // An agent may have started again while the line was typed.
                if let Some(why) = volee_proto::mission::refusal(&self.snapshot, &name, true) {
                    let title = format!("close mission {}", self.mission_called(&name));
                    self.keep_text(&title, why, text);
                    return None;
                }
                self.close();
                self.act.busy = Some("closing the mission, tidying what is done…");
                self.sent("close", &name, &text);
                self.acts_on(&name);
                Some(Effect::Close(Box::new(plan), text))
            }
            _ => None,
        }
    }

    /// Text pasted: it goes where text is typed, and is never a key.
    pub fn paste(&mut self, pasted: &str) -> Option<Effect> {
        if self.drops_paste() || self.late_for_the_asks(None) {
            self.dropped("paste");
            return None;
        }
        if self.popup.is_some() {
            return self.popup_paste(pasted);
        }
        // A remark being written takes it, also over a conversation: it must
        // never reach the agent's own prompt.
        if self.asks.is_none() && self.review_paste(pasted) {
            return None;
        }
        if self.asks.is_none() && self.live.is_some() {
            return self.live_paste(pasted);
        }
        let clean: String = pasted.replace("\r\n", "\n").replace('\r', "\n");
        if self.filtering {
            self.sift_text(clean.trim_end_matches('\n'));
            return None;
        }
        // The setup has no field to type in.
        if self.overlay.is_none() && self.setup.is_some() {
            return None;
        }
        // The launch dialog reads keys: a pasted line break must not launch.
        if matches!(self.overlay, Some(Overlay::New(_))) {
            for c in clean.trim_end_matches('\n').chars() {
                let c = if c.is_control() { ' ' } else { c };
                self.form_key(KeyCode::Char(c));
            }
            return None;
        }
        if self.overlay.is_some() {
            return None;
        }
        if matches!(self.act.mode, Mode::Find { .. }) {
            let line = clean.trim_end_matches('\n').replace('\n', " ");
            self.list_word_mut()?.push_str(&line);
            return None;
        }
        self.typed()?.push_str(&clean);
        let effect = self.wait_for_the_words();
        self.played(effect)
    }

    /// `␣ a z`: the work the selected agent left.
    pub(crate) fn ask_aside(&mut self) -> Option<Effect> {
        if self.on_one_over() {
            return Some(self.ask_close_over());
        }
        let path = self.agent_here().ok()?.folder().to_path_buf();
        Some(self.look_aside(path))
    }

    /// Asks the daemon what would be set aside, before the person is.
    fn look_aside(&mut self, path: PathBuf) -> Effect {
        self.act.busy = Some("reading… what would be set aside");
        Effect::Call(Call::Aside(volee_proto::act::SetAside {
            path,
            ..volee_proto::act::SetAside::default()
        }))
    }

    /// The window that asks, or why there is nothing to ask. Not over what the
    /// person opened meanwhile.
    fn aside_read(&mut self, aside: volee_proto::act::Aside) {
        self.act.busy = None;
        let free = self.act.mode == Mode::None && self.overlay.is_none() && !self.filtering;
        if !aside.ok {
            self.told("set aside", &aside.message);
        } else if free {
            self.act.mode = Mode::Aside(Box::new(aside));
        }
    }

    fn worktree_key(&mut self, c: char) -> Option<Effect> {
        let what = match c {
            'd' => Do::RowDiff,
            'c' => Do::RowRemove,
            's' => Do::RowAside,
            'C' => Do::RowsRemove,
            'p' => Do::RowPrepare,
            BUILDS => Do::RowClean,
            ALL_BUILDS => Do::RowsClean,
            _ => Do::RowEdit,
        };
        if let Err(why) = self.can_press(what) {
            self.say(why);
            // The reason may be gone since the list was read.
            let kept = self
                .worktree()
                .is_some_and(|row| !row.main && row.kept_because.is_some());
            return (what == Do::RowRemove && kept)
                .then(|| self.read_worktrees())
                .flatten();
        }
        if c == 'C' {
            self.ask_tidy_all();
            return None;
        }
        if c == ALL_BUILDS {
            self.ask_clean(None);
            return None;
        }
        let row = self.worktree()?.clone();
        match c {
            BUILDS => {
                self.ask_clean(Some(&row.path));
                None
            }
            'd' => Some(Effect::Open(Open::Diff {
                name: trees::name_of(&row),
                dir: row.path,
                base: row.base?,
                branch: None,
            })),
            'p' => Some(self.open_project(row.repo, None)),
            'e' | 'E' => self.edit(None, Some(row.path), None, 1),
            's' => Some(self.look_aside(row.path)),
            'c' => {
                self.act.mode = Mode::Tidy {
                    repo: row.repo,
                    path: row.path,
                    branch: row.branch.unwrap_or_default(),
                    agreed: row.if_agreed,
                };
                None
            }
            _ => None,
        }
    }

    /// The open mission volee launched that the selected agent is part of, or
    /// the closed one that left it.
    pub(crate) fn selected_mission(&self) -> Option<&str> {
        let agent = self.selected_agent()?;
        if let Some(left_by) = self.left_by(agent)
            && volee_proto::mission::resumed(&self.snapshot, left_by)
            && !volee_proto::mission::parts(&self.snapshot, left_by).is_empty()
        {
            return Some(left_by);
        }
        let name = agent.mission.as_deref()?;
        self.snapshot
            .missions
            .iter()
            .any(|m| m.name == name && m.closed_on.is_none())
            .then_some(name)
    }

    /// The mission of the selection, when it can be closed now. Otherwise the
    /// lines that say why, with the mission when there is one.
    pub(crate) fn closable(&self) -> Result<String, (Option<String>, Vec<String>)> {
        let Some(name) = self.selected_mission().map(str::to_owned) else {
            let elsewhere = self.selected_agent().is_some_and(|a| a.mission.is_some());
            let why = if elsewhere {
                "volee did not launch this mission: close it where it was started.".to_owned()
            } else {
                format!(
                    "{} closes a mission: select its coordinator or one of its workers.",
                    crate::leader::sequence(crate::leader::Act::CloseMission)
                )
            };
            return Err((None, vec![why]));
        };
        match volee_proto::mission::refusal(&self.snapshot, &name, true) {
            Some(lines) => Err((Some(name), lines)),
            None => Ok(name),
        }
    }

    /// `space a c`: close the mission of the selection.
    pub(crate) fn close_key(&mut self) -> Option<Effect> {
        let found = self.closable();
        self.close_found(found, false)
    }

    /// Closes `mission`: `at_once`, without a window, when what the machine says
    /// then is that nothing would be lost or left.
    pub(crate) fn close_named(&mut self, mission: &str, at_once: bool) -> Option<Effect> {
        let found = match volee_proto::mission::refusal(&self.snapshot, mission, true) {
            Some(lines) => Err((Some(mission.to_owned()), lines)),
            None => Ok(mission.to_owned()),
        };
        self.close_found(found, at_once)
    }

    fn close_found(
        &mut self,
        found: Result<String, (Option<String>, Vec<String>)>,
        at_once: bool,
    ) -> Option<Effect> {
        let name = match found {
            Ok(name) => name,
            // One line per agent in the way: a window holds them all.
            Err((Some(mission), lines)) => {
                self.overlay = Some(Overlay::Told(Report {
                    title: format!("close mission {}", self.mission_called(&mission)),
                    lines,
                }));
                return None;
            }
            Err((None, lines)) => {
                self.say(lines.join(" "));
                return None;
            }
        };
        let text = self
            .snapshot
            .missions
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| m.objective.as_deref()?.lines().next())
            .unwrap_or_default()
            .to_owned();
        self.close();
        self.act.at_once = at_once.then(|| name.clone());
        self.act.mode = Mode::CloseMission {
            name: name.clone(),
            text,
            plan: None,
        };
        Some(Effect::PlanClose(name))
    }

    /// What closing `mission` would do, looked at: the window can say it.
    pub(crate) fn can_close(
        &mut self,
        mission: &str,
        found: Result<crate::close::Plan, Vec<String>>,
    ) -> Option<Effect> {
        let at_once = self.act.at_once.take_if(|name| name == mission).is_some();
        let written = self
            .card(mission)
            .is_none_or(|card| card.trees.iter().any(|tree| tree.shown));
        let Mode::CloseMission { name, plan, text } = &mut self.act.mode else {
            return None;
        };
        if name != mission {
            return None;
        }
        match found {
            Ok(found) if at_once && !written && loses_nothing(&found) => {
                let text = std::mem::take(text);
                self.close();
                self.act.busy = Some("closing the mission, tidying what is done…");
                self.sent("close", mission, &text);
                self.acts_on(mission);
                return Some(Effect::Close(Box::new(found), text));
            }
            Ok(found) => {
                *plan = Some(Box::new(found));
                self.act.planned_at = self.now;
                // The wait note, if a ↵ came too early, has done its job.
                self.note = None;
            }
            Err(lines) => {
                let text = std::mem::take(text);
                let called = volee_proto::mission::called(&self.snapshot.missions, mission);
                let title = format!("close mission {called}");
                if text.is_empty() {
                    self.act.mode = Mode::None;
                    self.hear(Report { title, lines });
                } else {
                    self.keep_text(&title, lines, text);
                }
            }
        }
        None
    }

    /// `space a k`: end the selected agent. Where it runs is looked up first; the
    /// confirmation comes with the answer.
    pub(crate) fn end_key(&mut self) -> Option<Effect> {
        let session = self.selected_agent()?.session_id.clone();
        self.act.busy = Some("looking for its terminal…");
        Some(Effect::CheckEnd(session))
    }

    /// What the look for `session` found.
    pub(crate) fn can_end(&mut self, session: String, found: Result<Target, String>) {
        self.act.busy = None;
        // Asked about what is still selected, with nothing opened since.
        if self.selected.as_ref() != Some(&session)
            || self.overlay.is_some()
            || self.live.is_some()
            || self.popup.is_some()
            || !matches!(self.act.mode, Mode::None)
        {
            return;
        }
        match found {
            Ok(target) => {
                self.act.mode = Mode::End {
                    session,
                    target,
                    since: self.now,
                };
            }
            Err(why) => {
                let name = self
                    .agent(&session)
                    .map_or_else(|| session.clone(), Self::name);
                self.told(
                    &format!("end {name}"),
                    &format!("Not ended, nothing changed: {why}"),
                );
            }
        }
    }

    /// Opens an editor, asking which one when there are several.
    pub(crate) fn edit(
        &mut self,
        session_id: Option<String>,
        dir: Option<PathBuf>,
        file: Option<String>,
        line: u32,
    ) -> Option<Effect> {
        let mut params = EditorParams {
            editor: String::new(),
            session_id,
            dir,
            file,
            line,
        };
        match self.act.settings.editors.as_slice() {
            [] => None,
            [only] => {
                params.editor.clone_from(&only.name);
                Some(Effect::Open(Open::Editor(params)))
            }
            _ => {
                self.act.mode = Mode::Editors(params);
                None
            }
        }
    }

    /// The file under the cursor of the work screen, with the line of the
    /// first thing the review found in it.
    fn work_file(&self) -> Option<(String, u32)> {
        let work = self.act.work.as_ref()?;
        let file = work.files.get(self.act.cursor)?;
        let line = work
            .review
            .findings
            .iter()
            .find(|finding| finding.file == file.path)
            .and_then(|finding| finding.line)
            .unwrap_or(1);
        Some((file.path.clone(), line))
    }

    /// `d`, `r`, `f`, `m`, `e`, `E`, `K` on an agent, once [`App::can`] said
    /// that it can be done.
    pub(crate) fn work_key(&mut self, c: char) -> Option<Effect> {
        let agent = self.acted_on()?.clone();
        let finished = self.finished_selection().is_some();
        let session = agent.session_id.clone();
        match c {
            // Finished work is read in the review window (ADR 0086); the
            // person's own diff tool is on `D` there.
            'd' if finished => self.open_review(&session),
            // Work still going on: their tool, with what is not committed.
            'd' => Some(Effect::Open(Open::Diff {
                dir: agent.cwd.clone(),
                base: self.work_base().or(agent.base.as_deref())?.to_owned(),
                branch: agent.branch.clone().filter(|_| finished),
                name: Self::name(&agent),
            })),
            'E' => self.edit(Some(session), None, None, 1),
            'e' => {
                let file = self.mode_work().and_then(|_| self.work_file());
                match file {
                    Some((file, line)) => self.edit(Some(session), None, Some(file), line),
                    None => self.edit(Some(session), None, None, 1),
                }
            }
            'r' => {
                self.act.busy = Some("asking for the review…");
                Some(Effect::Call(Call::Review(session)))
            }
            'f' => {
                self.act.mode = Mode::Fix {
                    session,
                    text: String::new(),
                };
                None
            }
            'm' => {
                let work = self
                    .act
                    .work
                    .as_ref()
                    .filter(|w| w.session_id == session && self.mode_work().is_some());
                match work {
                    // Read before merging: the first `m` on a line opens the
                    // work, and says so.
                    None if self.mode_work().is_none() => {
                        self.note =
                            Some("Reading the work first: press m again to merge it.".to_owned());
                        Some(self.open_work(session))
                    }
                    // The work screen is open: `m` asks at once, and the
                    // confirmation is built from a read made now, never from
                    // the one the last tick left on screen: the agent may
                    // have committed since (see `Reply::MergeWork`).
                    _ => {
                        self.act.busy = Some("reading the work to merge…");
                        Some(Effect::Call(Call::MergeRead(session)))
                    }
                }
            }
            'K' => {
                let risk = self.act.work.as_ref().and_then(|w| w.risk.clone())?;
                // The next level up from what is shown, high to low; a level
                // the rules already gave is no change, so it is never the one
                // asked for. After a high set by hand, back to the rules.
                let next = match (risk.overridden, risk.level.as_str()) {
                    (_, "low") => Some("medium"),
                    (_, "medium") => Some("high"),
                    (false, _) => Some("low"),
                    (true, _) => None,
                };
                Some(Effect::Call(Call::Risk(session, next.map(str::to_owned))))
            }
            _ => None,
        }
    }

    /// A letter that acts on the agent in front: it does it, or says why it
    /// cannot. `None` for any other key.
    fn agent_key(&mut self, c: char) -> Option<Option<Effect>> {
        // These answered a permission before 0.30, and `r` reviews finished
        // work elsewhere.
        let permission = self
            .request()
            .is_some_and(|card| card.kind == DecisionKind::Permission)
            && self.mode_work().is_none();
        if permission && matches!(c, 'y' | 'a' | 't' | 'r') {
            // Nobody answers what they have not read whole (ADR 0071).
            self.say(
                "Nothing is answered from here: M opens the request, to read it first.".into(),
            );
            if c == 'r' {
                self.hold_the_sentence();
            }
            return Some(None);
        }
        // What the agent launched, as in output: `R` is To review.
        if c == 'O' {
            return Some(self.open_output(None));
        }
        let what = match c {
            'y' | 'a' | 't' => Do::Answer,
            'd' => Do::Diff,
            'r' => Do::Review,
            'f' => Do::Fix,
            'm' => Do::Merge,
            'e' | 'E' => Do::Edit,
            'K' => Do::Risk,
            'w' => Do::Write,
            'x' => Do::NotWaiting,
            _ => return None,
        };
        Some(match self.can_press(what) {
            Ok(()) if what == Do::Write => {
                self.open_write();
                self.hold_unless_it_writes();
                None
            }
            Ok(()) if what == Do::NotWaiting => {
                let agent = self.agent_here().ok()?;
                let since = self.may_set_aside(agent)?;
                let session = agent.session_id.clone();
                Some(self.not_waiting(session, since))
            }
            Ok(()) => self.work_key(c),
            Err(why) => {
                self.say(why);
                // A text follows them, `r` too where a permission just left.
                if matches!(what, Do::Write | Do::Fix | Do::Review) {
                    self.hold_the_sentence();
                }
                None
            }
        })
    }

    /// A key of stage 3; `None` when it is not one, so that the rest of the
    /// interface takes it.
    // One key per line, read from top to bottom.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn act_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        if let Some(done) = self
            .ask_key(key)
            .or_else(|| self.list_key(key))
            .or_else(|| self.text_key(key))
            .or_else(|| self.prepare_key(key))
            .or_else(|| self.conversation_key(key))
            .or_else(|| self.inbox_key(key))
        {
            return Some(done);
        }
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if !plain {
            return None;
        }
        let offline = matches!(self.connection, crate::app::Connection::Offline(_));
        let code = key.code;
        let confirming = matches!(
            self.act.mode,
            Mode::Merge { .. }
                | Mode::Tidy { .. }
                | Mode::Aside(_)
                | Mode::TidyAll { .. }
                | Mode::Clean(_)
                | Mode::Ignore { .. }
                | Mode::End { .. }
                | Mode::Release(_)
                | Mode::CloseOver { .. }
        );
        if offline && confirming && code == KeyCode::Char('y') {
            self.say(crate::can::UNREACHABLE.to_owned());
            return Some(None);
        }
        let asks_again = matches!(&self.act.mode, Mode::Again { ask, .. } if !ask.is_empty());
        if code == KeyCode::Char('n') && (confirming || asks_again) {
            // It meant no before 0.30: the window stays, and says what does.
            self.say("n answers nothing here: y confirms, esc cancels.".to_owned());
            return Some(None);
        }
        // Windows of this module take every key.
        match self.act.mode.clone() {
            Mode::Merge { session, tip, base } => {
                if code == KeyCode::Char('y') && !offline {
                    self.act.mode = Mode::Work(session.clone());
                    self.act.busy = Some("reading git, then merging…");
                    self.acts_on(&session);
                    return Some(Some(Effect::Call(Call::Merge(session, tip, base))));
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.act.mode = Mode::Work(session);
                }
                return Some(None);
            }
            Mode::Release(mission) => return Some(self.release_key(code, &mission)),
            Mode::Next(next) => {
                if offline && code == KeyCode::Char('c') {
                    self.say(crate::can::UNREACHABLE.to_owned());
                    return Some(None);
                }
                if let Some(done) = self.next_key(code, next) {
                    return Some(done);
                }
                let KeyCode::Char(c) = code else {
                    return Some(None);
                };
                return self.agent_key(c);
            }
            Mode::Again { on, ask } => return Some(self.again_key(code, on, ask)),
            Mode::CloseOver { looked, .. } => {
                return Some(self.over_key(code, looked.as_deref()));
            }
            Mode::TidyAll { go, .. } => {
                match code {
                    KeyCode::Char('y') if !offline => {
                        self.act.mode = Mode::None;
                        return Some(self.tidy_all(go));
                    }
                    KeyCode::Esc | KeyCode::Char('q') => self.act.mode = Mode::None,
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.act.scroll = self.act.scroll.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.act.scroll = self.act.scroll.saturating_add(1);
                    }
                    KeyCode::Char('g') => self.act.scroll = 0,
                    KeyCode::Char('G') => self.act.scroll = u16::MAX,
                    _ => {}
                }
                return Some(None);
            }
            Mode::Clean(these) => {
                match code {
                    KeyCode::Char('y') if !offline => {
                        self.act.mode = Mode::None;
                        return Some(self.clean_all(these));
                    }
                    KeyCode::Esc | KeyCode::Char('q') => self.act.mode = Mode::None,
                    code => {
                        self.scrolled(code);
                    }
                }
                return Some(None);
            }
            Mode::Tidy {
                repo, path, agreed, ..
            } => {
                // The cursor stays on its row: only the window closes.
                if code == KeyCode::Char('y') && !offline {
                    self.act.mode = Mode::None;
                    self.act.busy = Some("working… removing the worktree");
                    self.act.removing = Some(path.clone());
                    return Some(Some(Effect::Call(Call::Tidy(repo, path, agreed.is_some()))));
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.act.mode = Mode::None;
                }
                return Some(None);
            }
            Mode::Aside(aside) => {
                if code == KeyCode::Char('y') && !offline {
                    self.act.mode = Mode::None;
                    self.act.busy = Some("working… setting the work aside");
                    self.act.removing = Some(aside.path.clone());
                    let asked = volee_proto::act::SetAside {
                        path: aside.path,
                        tip: Some(aside.tip),
                        ..volee_proto::act::SetAside::default()
                    };
                    return Some(Some(Effect::Call(Call::Aside(asked))));
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.act.mode = Mode::None;
                }
                return Some(None);
            }
            Mode::Ignore { path, back, .. } => {
                let after = if back { Mode::Projects } else { Mode::None };
                if code == KeyCode::Char('y') && !offline {
                    self.act.mode = after;
                    return Some(Some(Effect::Call(Call::Ignore(path))));
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.act.mode = after;
                }
                return Some(None);
            }
            Mode::Message { .. } => {
                match code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.close(),
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.act.scroll = self.act.scroll.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.act.scroll = self.act.scroll.saturating_add(1);
                    }
                    KeyCode::Char('g') => self.act.scroll = 0,
                    KeyCode::Char('G') => self.act.scroll = u16::MAX,
                    _ => {}
                }
                return Some(None);
            }
            Mode::Projects => {
                let last = self.act.projects.projects.len().saturating_sub(1);
                let row = self
                    .act
                    .projects
                    .projects
                    .get(self.act.project_row)
                    .cloned();
                match code {
                    KeyCode::Esc | KeyCode::Char('q' | 'P') => self.act.mode = Mode::None,
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.act.project_row = self.act.project_row.saturating_sub(1);
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.act.project_row = (self.act.project_row + 1).min(last);
                    }
                    KeyCode::Char('Z') => match (self.can(Do::RowIgnore), row) {
                        (Ok(()), Some(row)) => {
                            self.act.mode = Mode::Ignore {
                                path: row.path,
                                name: row.name,
                                sessions: row.sessions,
                                back: true,
                            };
                        }
                        (said, _) => self.say(said.err()?),
                    },
                    KeyCode::Char('z') => match (self.can(Do::RowRestore), row) {
                        (Ok(()), Some(row)) => {
                            return Some(Some(Effect::Call(Call::Restore(row.path))));
                        }
                        (said, _) => self.say(said.err()?),
                    },
                    _ => {}
                }
                return Some(None);
            }
            Mode::End {
                session,
                target,
                since,
            } => {
                if code == KeyCode::Char('y') && !offline && self.now - since >= GUARD_MS {
                    self.act.mode = Mode::None;
                    self.act.busy = Some("working… ending it");
                    self.acts_on(&session);
                    return Some(Some(Effect::End(session, target)));
                }
                if code == KeyCode::Char('y') {
                    self.dropped("key");
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.act.mode = Mode::None;
                }
                return Some(None);
            }
            Mode::Editors(mut params) => {
                if let KeyCode::Char(c @ '1'..='9') = code {
                    let at = usize::from(c as u8 - b'1');
                    if let Some(editor) = self.act.settings.editors.get(at) {
                        params.editor.clone_from(&editor.name);
                        self.act.mode = Mode::None;
                        return Some(Some(Effect::Open(Open::Editor(params))));
                    }
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.act.mode = Mode::None;
                }
                return Some(None);
            }
            Mode::Work(session) => match code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    self.close();
                    self.closed_by_a_key();
                    return Some(None);
                }
                // They act on what this work hides.
                KeyCode::Char('v' | '/') => {
                    self.close();
                    return None;
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    if self.act.cursor == 0 {
                        self.act.scroll = self.act.scroll.saturating_sub(1);
                    } else {
                        self.act.cursor -= 1;
                    }
                    return Some(None);
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let files = self.act.work.as_ref().map_or(0, |w| w.files.len());
                    if self.act.cursor + 1 < files {
                        self.act.cursor += 1;
                    } else {
                        self.act.scroll = self.act.scroll.saturating_add(1);
                    }
                    return Some(None);
                }
                KeyCode::Enter => {
                    return Some(self.view_agent(session, crate::live::ViewMode::Normal));
                }
                KeyCode::Char('i') => return Some(self.write_to(session)),
                KeyCode::Char(c) => {
                    if matches!(c, 'y' | 'a' | 't') {
                        self.say("Nothing is answered here: M opens what waits.".to_owned());
                        return Some(None);
                    }
                    if let Some(effect) = self.agent_key(c) {
                        return Some(effect);
                    }
                    // The help and the menu keep working from here.
                    return None;
                }
                _ => return None,
            },
            Mode::None
            | Mode::Find { .. }
            | Mode::Entry(_)
            | Mode::Words(_)
            | Mode::Fix { .. }
            | Mode::Write { .. }
            | Mode::Prepare(_)
            | Mode::Ask(_)
            | Mode::CloseMission { .. }
            | Mode::Gone { .. } => {}
        }
        if code == KeyCode::Char('P') {
            if let Err(why) = self.can(Do::Projects) {
                self.say(why);
                return Some(None);
            }
            self.act.mode = Mode::Projects;
            self.act.project_row = 0;
            return Some(Some(Effect::Call(Call::Projects)));
        }
        if self.talking() {
            return self.other_key(code, offline);
        }
        self.other_key(code, offline)
    }

    /// The keys of an agent that no list took.
    fn other_key(&mut self, code: KeyCode, offline: bool) -> Option<Option<Effect>> {
        if let KeyCode::Char(c) = code
            && let Some(done) = self.sheet_key(c)
        {
            return Some(done);
        }
        match code {
            KeyCode::Char('o') if !offline && !self.on_a_list() => self.open_selected(),
            KeyCode::Char('Z') => {
                match self.can_press(Do::Ignore) {
                    Ok(()) => self.ignore_key(),
                    Err(why) => self.say(why),
                }
                Some(None)
            }
            KeyCode::Char(c) => self.agent_key(c),
            _ => None,
        }
    }

    /// `Z` on a card: asks before hiding the whole project of the selected
    /// session.
    fn ignore_key(&mut self) {
        let Some(agent) = self.selected_agent() else {
            return;
        };
        let (path, name) = (
            agent.cwd.clone(),
            agent.repo.clone().unwrap_or_else(|| {
                agent
                    .cwd
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            }),
        );
        let sessions = self
            .snapshot
            .agents
            .iter()
            .filter(|other| match &agent.repo {
                Some(repo) => other.repo.as_ref() == Some(repo),
                None => other.cwd == agent.cwd,
            })
            .count();
        self.act.mode = Mode::Ignore {
            path,
            name,
            sessions,
            back: false,
        };
    }

    /// Opens the merge confirmation from the read `m` asked for, and from
    /// that read alone: the tip it names is the one a merge must still find.
    fn merge_window(&mut self, work: WorkView) {
        self.act.busy = None;
        if !matches!(&self.act.mode, Mode::Work(session) if *session == work.session_id) {
            return;
        }
        let tip = work.tip.clone();
        let (session, base) = (work.session_id.clone(), work.base.clone());
        // The screen behind the window shows this read too, unless a newer
        // one is already held.
        let older = self
            .act
            .work
            .as_ref()
            .is_some_and(|held| held.session_id == session && held.read_at > work.read_at);
        if !older {
            self.act.work = Some(work);
        }
        // `m` was only taken for a card the interface shows as finished; the
        // daemon checks it again when `y` merges, so this read gives the tip.
        match tip {
            Some(tip) => self.act.mode = Mode::Merge { session, tip, base },
            None => self.told("merge", "There is no finished commit to merge."),
        }
    }

    /// The merge of today, asked from the review window once it closed: the
    /// work opens, and its confirmation is built from a read made now, as
    /// `m` on an open work does.
    pub(crate) fn merge_asked_from_the_review(&mut self, session: String) -> Effect {
        let _work = self.open_work(session.clone());
        self.act.busy = Some("reading the work to merge…");
        Effect::Call(Call::MergeRead(session))
    }

    /// `x`: `session` does not wait for the person since `since`. The screen says so
    /// now, and takes it back if the daemon does not.
    pub(crate) fn not_waiting(&mut self, session: String, since: i64) -> Effect {
        if let Some(agent) = self.agent(&session) {
            self.act.set_aside.push(Quiet {
                name: Self::name(agent),
                session: session.clone(),
                since,
                until: self.now + QUIET_MS,
                taken: false,
                wait: None,
                above: None,
            });
            self.hide_what_is_set_aside();
        }
        Effect::Call(Call::NotWaiting(session, since))
    }

    /// Takes the waits just set aside out of the snapshot: one that was on its way
    /// before the daemon knew still has them.
    pub(crate) fn hide_what_is_set_aside(&mut self) {
        let now = self.now;
        self.act.set_aside.retain(|quiet| now < quiet.until);
        for quiet in &mut self.act.set_aside {
            let mut agents = self.snapshot.agents.iter_mut();
            let Some(agent) = agents.find(|agent| agent.session_id == quiet.session) else {
                continue;
            };
            let since = quiet.since;
            let wait = agent.waits_for_person.take_if(|wait| wait.since == since);
            quiet.wait = wait.or(quiet.wait.take());
            let above = agent.asks_above.take_if(|asked| asked.since == since);
            quiet.above = above.or(quiet.above.take());
        }
    }

    /// What the daemon said of the oldest wait set aside.
    fn aside_said(&mut self, ok: bool) {
        if ok {
            let mut asked = self.act.set_aside.iter_mut();
            let Some(quiet) = asked.find(|quiet| !quiet.taken) else {
                return;
            };
            quiet.taken = true;
            let name = quiet.name.clone();
            self.mention(format!("Set aside: {name} does not wait for you."));
            return;
        }
        let quiet = std::mem::take(&mut self.act.set_aside);
        let (taken, refused): (Vec<_>, Vec<_>) = quiet.into_iter().partition(|quiet| quiet.taken);
        self.act.set_aside = taken;
        if refused.is_empty() {
            return;
        }
        for quiet in refused {
            let mut agents = self.snapshot.agents.iter_mut();
            if let Some(agent) = agents.find(|agent| agent.session_id == quiet.session) {
                agent.waits_for_person = agent.waits_for_person.take().or(quiet.wait);
                agent.asks_above = agent.asks_above.take().or(quiet.above);
            }
        }
        self.arm();
    }

    /// What came of an action, with the text it took if it was refused.
    fn acted(
        &mut self,
        title: &'static str,
        acted: &Acted,
        refused: Option<String>,
    ) -> Option<Effect> {
        self.act.busy = None;
        if !acted.ok {
            self.acted_on_nothing();
        }
        if title == "wait" {
            self.aside_said(acted.ok);
        }
        if title == "resume" {
            self.act.resuming = false;
        }
        if matches!(title, "tidy" | "set aside")
            && let Some(path) = self.act.removing.take()
            && acted.ok
        {
            // It leaves now, not when the list is next read.
            self.act.worktrees.rows.retain(|row| row.path != path);
            self.settle_entry();
            if self.drawn(Drawer::Worktrees) {
                self.note_place();
            }
            if self.act.reading {
                self.act.removed = Some(path);
            }
        }
        let mut acted = acted.clone();
        if title == "tidy" && self.act.tidying.is_some() {
            if let Some(next) = self.tidied_one(&acted) {
                return Some(next);
            }
            if let Some(all) = self.tidied_all() {
                acted = all;
            }
        }
        if title == "free room" && self.act.cleaning.is_some() {
            if let Some(next) = self.cleaned_one(&acted) {
                return Some(next);
            }
            if let Some(all) = self.cleaned_all() {
                acted = all;
            }
        }
        if !acted.ok || !acted.message.is_empty() {
            self.told_with(title, &acted.message, refused);
        }
        // What it changed is read again.
        if matches!(self.act.mode, Mode::Projects) {
            return Some(Effect::Call(Call::Projects));
        }
        if let Mode::Work(session) = &self.act.mode {
            return Some(Effect::Call(Call::Work(session.clone())));
        }
        if self.drawn(Drawer::Worktrees) {
            return self.read_worktrees();
        }
        // A close made here is over: what it left can be read now.
        (self.asks_what_was_left())
            .then(|| self.read_worktrees())
            .flatten()
    }

    /// What the daemon answered.
    #[allow(clippy::too_many_lines)] // One arm per answer.
    pub fn reply(&mut self, reply: Reply) -> Option<Effect> {
        match reply {
            Reply::Acted { title, acted } => return self.acted(title, &acted, None),
            Reply::Setting(said) => return self.setting_said(&said),
            Reply::Practice(said) => self.practice_said(&said),
            Reply::Language(said) => self.language_said(&said),
            Reply::Aside(aside) => self.aside_read(aside),
            Reply::Prepare(said) => self.prepare_said(said),
            Reply::Tuning(session, read) => self.tuning_read(&session, read),
            Reply::Tuned(session, said) => return self.tuned(&session, &said),
            Reply::Letter(session, key, said) => self.letter_said(&session, &key, said),
            Reply::LetterBack(session, text, acted) => self.letter_back(&session, &text, &acted),
            Reply::Sent {
                title,
                about,
                acted,
            } => {
                let mut sent = self.act.sent.iter();
                let at = sent.position(|sent| sent.title == title && sent.about == about);
                let text = at.map(|at| self.act.sent.remove(at).text);
                if matches!(title, "decision" | "opinion") {
                    self.answer_said(&about, &acted);
                }
                return self.acted(title, &acted, text.filter(|_| !acted.ok));
            }
            Reply::Work(work) => {
                self.review_work(&work);
                // Replies to two reads can arrive in either order: an older
                // read never replaces a newer one of the same session.
                let older = self.act.work.as_ref().is_some_and(|held| {
                    held.session_id == work.session_id && held.read_at > work.read_at
                });
                if !older
                    && matches!(&self.act.mode, Mode::Work(session) if *session == work.session_id)
                {
                    self.act.cursor = self.act.cursor.min(work.files.len().saturating_sub(1));
                    self.act.work = Some(*work);
                }
            }
            Reply::MergeWork(work) => self.merge_window(*work),
            Reply::Review(session, review) => {
                self.act.busy = None;
                if let Some(message) = review.message.clone() {
                    self.told("review", &message);
                }
                if let Some(work) = self.act.work.as_mut().filter(|w| w.session_id == session) {
                    work.review = review;
                } else if match &self.act.mode {
                    Mode::None => !self.hands_full(),
                    // Asked from what came of its action.
                    Mode::Next(next) => next.session == session,
                    _ => false,
                } {
                    return Some(self.open_work(session));
                }
            }
            Reply::Between(read) => self.talked(read),
            Reply::Tails(read) => self.tails_read(read),
            Reply::Output(session, id, read) => self.output_read(&session, &id, read),
            Reply::ChangeTree(session, read) => return self.change_tree_read(&session, read),
            Reply::ChangeFile(asked, read) => return self.change_file_read(&asked, read),
            // One answer for two places: the three parts of To review, and
            // the top of the review window.
            Reply::Summary(session, read) => {
                self.summary_read(session.clone(), read.clone());
                return self.change_summary_read(&session, read);
            }
            Reply::Approved(session, answer) => return self.change_approved(&session, answer),
            Reply::Explained(session, read) => return self.change_explained(&session, read),
            Reply::Parts(session, read) => self.change_parts_read(&session, read),
            Reply::ChangeMark(asked, marked) => return self.change_marked(&asked, marked),
            Reply::Remarks(asked, answer) => return self.remarks_answered(&asked, *answer),
            Reply::Message(id, read) => self.message_read(&id, read),
            Reply::Film(read) => self.filmed(read),
            Reply::Journal(entries) => {
                self.act.journal = entries;
                self.settle_entry();
            }
            Reply::Past(name, closed_at, read) => self.act.past = Some(((name, closed_at), read)),
            Reply::Worktrees(mut list) => {
                self.act.reading = list.reading;
                if let Some(path) = &self.act.removed {
                    list.rows.retain(|row| &row.path != path);
                }
                if !list.reading {
                    self.act.removed = None;
                }
                let list_reads = list.reading;
                self.act.worktrees = list;
                self.act.worktrees_read |= !list_reads;
                self.settle_entry();
                if self.drawn(Drawer::Worktrees) {
                    self.note_place();
                }
                if list_reads {
                    return None;
                }
                // A read asked before a close says nothing of what that close left.
                let waited = self.act.closed_now.as_ref().is_some_and(|now| now.asked);
                if std::mem::take(&mut self.act.again) && (waited || self.drawn(Drawer::Worktrees))
                {
                    return self.read_worktrees();
                }
                if waited {
                    self.say_what_was_left();
                }
                return self.weigh();
            }
            Reply::Disk(view) => {
                self.act.weighing = view.weighing;
                self.act.disk = view;
            }
            Reply::Projects(list) => {
                self.act.project_row = self
                    .act
                    .project_row
                    .min(list.projects.len().saturating_sub(1));
                self.act.projects = list;
            }
            Reply::Settings(settings) => self.act.settings = settings,
            Reply::Judged(asked, judged) => return self.subject_judged(asked, judged),
            Reply::Beside(answer) => return self.beside_said(*answer),
            Reply::Changed(asked, answer) => return self.change_answered(&asked, *answer),
            Reply::Renamed(asked, answer) => self.name_answered(&asked, *answer),
            Reply::LeadRenamed(asked, answer) => self.lead_name_answered(&asked, *answer),
            Reply::Failed(why) => {
                self.act.busy = None;
                self.acted_on_nothing();
                self.aside_said(false);
                self.act.removing = None;
                self.act.reading = false;
                self.act.weighing = false;
                self.act.again = false;
                // The read for what a closed mission left may be what failed: the
                // next picture asks again.
                if let Some(waiting) = self.act.closed_now.as_deref_mut() {
                    waiting.asked = false;
                }
                // What was removed before that is said too.
                let mut why = why.clone();
                for done in [self.tidied_all(), self.cleaned_all()] {
                    if let Some(all) = done.filter(|all| !all.message.is_empty()) {
                        why = format!("{why}\n{}", all.message);
                    }
                }
                self.told("the daemon", &why);
            }
        }
        None
    }

    /// The view changed: what it shows is read.
    pub fn entered(&mut self) -> Option<Effect> {
        self.act.cursor = 0;
        self.leave_find();
        match self.drawer()? {
            Drawer::Journal => Some(Effect::Call(Call::Journal)),
            // The snapshot has its lines.
            Drawer::History => None,
            Drawer::Worktrees => self.read_worktrees(),
            Drawer::Messages | Drawer::ToReview => {
                self.talk.on = false;
                self.inbox.read_again();
                let on = self.selected.as_deref().and_then(|id| self.inbox_line(id));
                if let Some(line) = on.or_else(|| self.requests().into_iter().next()) {
                    self.selected = Some(line);
                }
                self.arm();
                self.read_summary()
            }
        }
    }

    /// Notes that the agent whose work is on screen moved. Called with the
    /// snapshot that is about to be replaced.
    pub(crate) fn follow_work(&mut self, next: &volee_proto::ui::Snapshot) {
        let Mode::Work(session) = &self.act.mode else {
            self.act.work_moved = false;
            return;
        };
        let facts = |of: &volee_proto::ui::Snapshot| {
            of.agents
                .iter()
                .find(|agent| agent.session_id == *session)
                .map(|a| {
                    (
                        a.state.clone(),
                        a.changes,
                        a.finished,
                        a.merged_commit.clone(),
                    )
                })
        };
        if facts(&self.snapshot) != facts(next) {
            self.act.work_moved = true;
        }
    }

    /// Reads the open work again when its agent moved, at most once in
    /// [`WORK_PACE_MS`].
    pub(crate) fn next_work(&mut self) -> Option<Effect> {
        let Mode::Work(session) = &self.act.mode else {
            return None;
        };
        if !self.act.work_moved || self.now - self.act.work_read_at < WORK_PACE_MS {
            return None;
        }
        self.act.work_moved = false;
        self.act.work_read_at = self.now;
        Some(Effect::Call(Call::Work(session.clone())))
    }

    /// What is read again while it is on screen, at each tick or snapshot.
    pub fn refresh(&self) -> Option<Effect> {
        match &self.act.mode {
            Mode::Work(session) => Some(Effect::Call(Call::Work(session.clone()))),
            // A finished work that changed is read again before the journal.
            _ if self.on_the_inbox() && self.summary_wanted().is_some() => self
                .summary_wanted()
                .map(|session| Effect::Call(Call::Summary(session))),
            _ if self.drawn(Drawer::Journal) || self.on_the_inbox() => {
                Some(Effect::Call(Call::Journal))
            }
            _ => None,
        }
    }

    /// Whether something on screen moves on its own, and how often it is
    /// drawn again then: a countdown, a review that runs.
    pub fn pace_ms(&self) -> Option<u64> {
        let reading = u64::try_from(crate::talk::PACE_MS).unwrap_or(2_000);
        // What the bottom line says of a dropped key goes away in time.
        self.dropped_words()
            .map(|_| 250)
            .or_else(|| self.subject_waits().then_some(100))
            .or_else(|| self.asks_move().then_some(1000))
            .or_else(|| self.read_waits().then_some(reading))
            .or_else(|| self.output_wakes())
            .or_else(|| self.tails_wake())
            .or_else(|| self.act.work_moved.then_some(1000))
            .into_iter()
            .chain(self.inbox_pace())
            .min()
    }

    /// Whether the review of the work on screen is still running.
    pub fn reviewing(&self) -> bool {
        matches!(self.act.mode, Mode::Work(_))
            && self
                .act
                .work
                .as_ref()
                .is_some_and(|w| matches!(w.review.status.as_str(), "pending" | "running"))
    }
}
