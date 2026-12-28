//! What the person does from the interface (stage 3): decide permissions and
//! questions, read and act on finished work, open a diff or an editor, read
//! the journal, tidy a worktree. State and keys only, no IO: what has to
//! happen outside is an [`crate::app::Effect`].

mod again;
pub(crate) mod builds;
pub(crate) mod diff;
pub(crate) mod draw;
pub(crate) mod over;
pub(crate) mod trees;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::Value;
use volee_proto::act::{
    Acted, Decision, EditorParams, JournalLine, ReviewView, Settings, WorkView, WorktreeList,
};
use volee_proto::letters::LetterSent;
use volee_proto::ui::{DecisionCard, DecisionKind, UiAgent};

pub(crate) use again::Named;

use crate::app::{App, Effect, Overlay, Report, Status, View};
use crate::can::Do;
use crate::end::Target;

/// How often the open work is read again while its agent moves.
const WORK_PACE_MS: i64 = 5_000;

/// No key decides anything this long after a request appears or changes
/// under the cursor: it was meant for what was there before.
pub(crate) const GUARD_MS: i64 = 500;
/// How often typing an answer asks for more time.
const EXTEND_EVERY_MS: i64 = 30_000;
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
    /// The last messages between agents.
    Between(u32),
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
    /// Record the role of a session.
    Link(String, volee_proto::roles::Role),
    /// Tell a session the role that waits for it, now.
    TellRole(String),
    /// The session does not wait for the person: the wait that began then.
    NotWaiting(String, i64),
    /// Write to a session: the words, and the key of this message.
    Write(String, String, String),
    /// Leave a session ended: it is no longer proposed.
    LeaveEnded(String),
    /// Take back a message volee holds: the session, its number, its words.
    TakeBack(String, i64, String),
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
    /// The messages between agents, or why there are none.
    Between(Result<crate::talk::Page, String>),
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
    /// What came of another name for a mission, with that name.
    Renamed(
        Box<volee_proto::work::RenameParams>,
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
    /// The whole of a permission or a question.
    Request(String),
    /// The whole of a message between agents, as read, and when it left.
    Message {
        message: Box<volee_proto::between::AgentMessage>,
        when: String,
    },
    /// The reason of a denial.
    Reason { id: String, text: String },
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

/// The answers being given to a question.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Form {
    pub(crate) id: String,
    pub(crate) step: usize,
    pub(crate) cursor: usize,
    pub(crate) ticked: BTreeSet<usize>,
    pub(crate) answers: BTreeMap<String, String>,
    /// The line of "Other answer" while it is typed.
    pub(crate) typing: Option<String>,
    pub(crate) extended_at: i64,
}

/// What the keys acted on, put aside while something else takes them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kept {
    mode: Mode,
    form: Option<Form>,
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
        && !plan.resumed
        && !plan.tidy.iter().any(|tidy| tidy.consented)
        && !plan.programs.iter().any(|program| !program.proven)
}

impl Act {
    /// Puts aside what the keys act on.
    pub(crate) fn put_aside(&mut self) -> Kept {
        Kept {
            mode: std::mem::take(&mut self.mode),
            form: self.form.take(),
            scroll: std::mem::take(&mut self.scroll),
            cursor: std::mem::take(&mut self.cursor),
        }
    }

    /// Gives it back.
    pub(crate) fn take_back(&mut self, kept: Kept) {
        self.mode = kept.mode;
        self.form = kept.form;
        self.scroll = kept.scroll;
        self.cursor = kept.cursor;
    }
}

/// The state of stage 3.
#[derive(Clone, Debug, Default)]
// Independent facts of the screen.
#[allow(clippy::struct_excessive_bools)]
pub struct Act {
    pub(crate) mode: Mode,
    pub(crate) form: Option<Form>,
    /// What a key answers, a request or a line without one, and since when.
    pub(crate) armed: Option<(String, i64)>,
    /// The request whose whole text is on screen, as last drawn.
    pub(crate) whole: Option<String>,
    /// Editors and diff tool.
    pub(crate) settings: Settings,
    /// The diff opened last, offered first.
    pub(crate) shown: diff::Shown,
    /// The finished work on screen.
    pub(crate) work: Option<WorkView>,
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
    /// The row of the journal or of the worktrees, the file of the work.
    pub(crate) cursor: usize,
    /// How far a long text is scrolled.
    pub(crate) scroll: u16,
    /// What is being done, so that it is not asked twice.
    pub(crate) busy: Option<&'static str>,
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
    /// The held request the keys act on: the open card's, else the
    /// selection's.
    pub(crate) fn request(&self) -> Option<&DecisionCard> {
        match &self.act.mode {
            Mode::Request(id) | Mode::Reason { id, .. } => {
                let late = self.snapshot.lapsed.iter().map(|late| &late.card);
                let mut cards = self.snapshot.decisions.iter().chain(late);
                cards.find(|d| &d.id == id)
            }
            _ if self.on_the_inbox() => self.inbox_card(self.selected.as_deref()?),
            _ => self.decision(self.selected.as_deref()?),
        }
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
        for id in asked.chain(finished.iter().map(|a| &a.session_id)) {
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

    /// What a key would answer now: the request, or the line of « For you » that
    /// has none.
    fn subject(&self) -> Option<String> {
        // Nothing, under a conversation: what came there meanwhile was not seen.
        if self.live.is_some() && self.asks.is_none() {
            return None;
        }
        if self.act.mode == Mode::None && self.on_the_inbox() {
            return self.inbox_item().map(|item| item.subject());
        }
        self.request().map(|card| card.id.clone())
    }

    /// Starts the 500 ms again when what is under the cursor is another one.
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
        if self.view != View::Messages || self.talk.on || !matches!(self.act.mode, Mode::None) {
            return;
        }
        let ids = self.messages();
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

    pub(crate) fn armed(&self, id: &str) -> bool {
        matches!(&self.act.armed, Some((armed, since)) if armed == id && self.now - since >= GUARD_MS)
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
        self.act.form = None;
        self.act.scroll = 0;
        self.act.cursor = 0;
    }

    /// What a new snapshot changes: cards that are gone close.
    pub(crate) fn settle(&mut self) {
        let gone = match &self.act.mode {
            Mode::Request(id) | Mode::Reason { id, .. }
                if self.request().is_none_or(|card| &card.id != id) =>
            {
                Some(id.clone())
            }
            _ => None,
        };
        if let Some(id) = gone {
            let written = self.typed().map(std::mem::take);
            self.close();
            let how = self
                .snapshot
                .settled
                .iter()
                .rev()
                .find(|settled| settled.id == id)
                .map_or(
                    "answered in the terminal, or its hold ran out and the terminal asks now",
                    |settled| settled.how.as_str(),
                )
                .to_owned();
            let words = format!("This request is gone: it was {how}.");
            let over_a_view = self.ask_is_gone(&how);
            if let Some(text) = written.filter(|text| !text.is_empty()) {
                self.keep_text("gone", vec![words], text);
            } else if !over_a_view {
                self.told("gone", &words);
            }
        }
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
        let card = if self.on_the_inbox() {
            self.inbox_card(&selected)
        } else {
            self.decision(&selected)
        };
        if let Some(id) = card.map(|card| card.id.clone()) {
            self.open_card(&id);
            return Some(None);
        }
        if self.open_preparation(&selected) || self.open_action() || self.open_newest_result() {
            return Some(None);
        }
        let agent = self.agent(&selected)?;
        if self.status(agent) != Status::Finished {
            return None;
        }
        Some(Some(self.open_work(selected)))
    }

    /// Opens the held request `id`, whole.
    pub(crate) fn open_card(&mut self, id: &str) {
        if self.open_prepare_card(id) {
            return;
        }
        let Some(kind) = self.cards().find(|c| c.id == id).map(|c| c.kind) else {
            return;
        };
        self.close();
        if kind == DecisionKind::Question {
            self.act.form = Some(Form {
                id: id.to_owned(),
                ..Form::default()
            });
        }
        self.act.mode = Mode::Request(id.to_owned());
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

    /// Answers the request `id`: at once, but on « For you », where an answer
    /// can be taken back for a moment.
    pub(crate) fn decide(&mut self, id: String, decision: Decision) -> Option<Effect> {
        let inbox = self.on_the_inbox();
        self.close();
        if inbox {
            return self.give(id, decision);
        }
        Some(Effect::Call(Call::Decide(id, decision)))
    }

    /// `y`, `a`, `n`, `r`, `t` on a permission.
    fn permission_key(&mut self, c: char) -> Option<Effect> {
        let what = match c {
            'y' => Do::Allow,
            'a' => Do::AllowAlways,
            't' => Do::Terminal,
            _ => Do::Deny,
        };
        if let Err(why) = self.can_press(what) {
            self.say(why);
            return None;
        }
        let card = self.request()?.clone();
        if !self.armed(&card.id) {
            self.dropped("key");
            return None;
        }
        if self.act.whole.as_deref() != Some(&card.id) {
            // Nobody approves what they cannot read.
            self.close();
            self.act.mode = Mode::Request(card.id);
            return None;
        }
        match c {
            'y' => self.decide(card.id, Decision::Allow { suggestion: None }),
            'a' => {
                let suggestion = Some(card.suggestions.first()?.index);
                self.decide(card.id, Decision::Allow { suggestion })
            }
            'n' => self.decide(card.id, Decision::Deny { message: None }),
            'r' => {
                self.close();
                self.act.mode = Mode::Reason {
                    text: self.take_words(&card.id),
                    id: card.id,
                };
                None
            }
            't' => self.decide(card.id, Decision::Terminal),
            _ => None,
        }
    }

    /// `r` on a permission: when it opens no line for the reason, the reason is
    /// typed all the same, and answers nothing.
    fn reason_key(&mut self) -> Option<Effect> {
        let effect = self.permission_key('r');
        self.hold_unless_it_writes();
        effect
    }

    /// The keys of an open question.
    fn question_key(&mut self, code: KeyCode) -> Option<Effect> {
        let card = self.request()?.clone();
        let questions = asked(&card);
        let mut form = self.act.form.clone().filter(|f| f.id == card.id)?;
        let question = questions.get(form.step)?;
        // The options, then "Other answer", where it takes one.
        let last = question.options.len();
        let end = last.saturating_sub(usize::from(card.is_about_settings()));
        match code {
            KeyCode::Up | KeyCode::Char('k') => form.cursor = form.cursor.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => form.cursor = (form.cursor + 1).min(end),
            KeyCode::Char(c @ '1'..='9') => {
                let at = usize::from(c as u8 - b'1');
                if at <= end {
                    form.cursor = at;
                    if question.multi && at < last && !form.ticked.remove(&at) {
                        form.ticked.insert(at);
                    }
                }
            }
            KeyCode::Char(' ') if question.multi && form.cursor < last => {
                if !form.ticked.remove(&form.cursor) {
                    form.ticked.insert(form.cursor);
                }
            }
            KeyCode::Char('x') => {
                let since = self.may_set_aside(self.agent(&card.session_id)?)?;
                if !self.armed(&card.id) {
                    self.dropped("key");
                    return None;
                }
                self.act.mode = Mode::None;
                return Some(Effect::Call(Call::NotWaiting(card.session_id, since)));
            }
            KeyCode::Char('t') if card.expires_at > 0 => {
                if !self.armed(&card.id) {
                    return None;
                }
                return self.decide(card.id, Decision::Terminal);
            }
            KeyCode::Char('i') if !self.on_its_own() => {
                self.drop_the_word(code.into());
                return None;
            }
            KeyCode::Char('i') => {
                if !self.armed(&card.id) || self.act.whole.as_deref() != Some(&card.id) {
                    self.dropped("key");
                    self.hold_what_follows();
                    return None;
                }
                return self.answer_in_words();
            }
            KeyCode::Enter => {
                // Nobody answers what was not on screen.
                if !self.armed(&card.id) || self.act.whole.as_deref() != Some(&card.id) {
                    self.dropped("key");
                    if form.cursor == last {
                        self.hold_the_sentence();
                    }
                    return None;
                }
                if form.cursor == last {
                    return self.answer_in_words();
                }
                let answer = if question.multi {
                    form.ticked
                        .iter()
                        .filter_map(|at| question.options.get(*at))
                        .map(|(label, _)| label.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                } else {
                    question.options.get(form.cursor)?.0.clone()
                };
                if answer.is_empty() {
                    return None;
                }
                return self.answered(&card, &questions, form, answer);
            }
            _ => {}
        }
        self.act.form = Some(form);
        None
    }

    /// Opens the field of "Other answer", under the question that is open.
    fn answer_in_words(&mut self) -> Option<Effect> {
        let card = self.request()?.clone();
        if card.is_about_settings() {
            self.tell(ONLY_ITS_ANSWERS.to_owned());
            self.hold_the_sentence();
            return None;
        }
        let mut form = self.act.form.clone().filter(|f| f.id == card.id)?;
        form.cursor = asked(&card).get(form.step)?.options.len();
        form.typing = Some(self.typed_before(&card.id, form.step));
        form.extended_at = self.now;
        self.act.form = Some(form);
        (card.expires_at > 0).then_some(Effect::Call(Call::Extend(card.id)))
    }

    /// Opens the field for the person's own words on the request just opened:
    /// the reason of a refusal, or an answer. Why not, when it takes none.
    pub(crate) fn words_for_it(&mut self) -> Result<Option<Effect>, String> {
        // What prepares a project takes no words: its window is there instead.
        let Mode::Request(id) = &self.act.mode else {
            return Err(String::new());
        };
        let id = id.clone();
        if matches!(self.connection, crate::app::Connection::Offline(_)) {
            return Err(crate::can::UNREACHABLE.to_owned());
        }
        let card = self.request();
        if card.is_some_and(DecisionCard::is_about_settings) {
            return Err(ONLY_ITS_ANSWERS.to_owned());
        }
        if card.map(|card| card.kind) == Some(DecisionKind::Question) {
            return Ok(self.answer_in_words());
        }
        self.can_press(Do::Deny)?;
        self.act.mode = Mode::Reason {
            id,
            text: String::new(),
        };
        Ok(None)
    }

    /// Takes the answer of the current step, sends when it was the last.
    pub(crate) fn answered(
        &mut self,
        card: &DecisionCard,
        questions: &[Asked],
        mut form: Form,
        answer: String,
    ) -> Option<Effect> {
        form.answers
            .insert(questions.get(form.step)?.question.clone(), answer);
        if form.step + 1 < questions.len() {
            form.step += 1;
            form.cursor = 0;
            form.ticked.clear();
            form.typing = None;
            self.act.form = Some(form);
            // Another question under the same request: it is read first, from
            // its top, like one that just came.
            self.act.armed = Some((card.id.clone(), self.now));
            self.act.whole = None;
            self.act.scroll = 0;
            self.inbox.scroll = 0;
            return None;
        }
        let answers = form.answers;
        self.decide(card.id.clone(), Decision::Answer { answers })
    }

    /// A key while a line of text is typed: an answer, a reason, a fix.
    fn text_key(&mut self, key: KeyEvent) -> Option<Option<Effect>> {
        let typing = self.act.form.as_ref().is_some_and(|f| f.typing.is_some());
        let text_mode = matches!(
            self.act.mode,
            Mode::Reason { .. }
                | Mode::Fix { .. }
                | Mode::Write { .. }
                | Mode::CloseMission { .. }
                | Mode::Gone { .. }
        );
        if !typing && !text_mode {
            return None;
        }
        if let Some(done) = self.write_key(key) {
            return Some(done);
        }
        let clear = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u');
        match key.code {
            KeyCode::Esc => {
                if self.reply_typed().is_some() {
                    // Typed under the request itself, which is there again.
                    self.close();
                    return Some(None);
                }
                match &mut self.act.form {
                    Some(form) if typing => form.typing = None,
                    _ => self.back_from_text(),
                }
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
        Some(self.keep_waiting())
    }

    fn typed(&mut self) -> Option<&mut String> {
        match &mut self.act.mode {
            Mode::Reason { text, .. }
            | Mode::Fix { text, .. }
            | Mode::CloseMission { text, .. }
            | Mode::Gone { text, .. } => Some(text),
            Mode::Ask(ask) => Some(&mut ask.text),
            Mode::Write { session, .. } => Some(self.drafts.text_mut(session)),
            Mode::Prepare(window) => match window {
                crate::prepare::Window::Project(p) if p.typing => Some(&mut p.commands),
                _ => None,
            },
            _ => self.act.form.as_mut().and_then(|f| f.typing.as_mut()),
        }
    }

    /// While the person types an answer, the hold is extended.
    fn keep_waiting(&mut self) -> Option<Effect> {
        let card = self.request()?;
        if card.kind != DecisionKind::Question || card.expires_at == 0 {
            return None;
        }
        let id = card.id.clone();
        let now = self.now;
        let form = self.act.form.as_mut()?;
        (now - form.extended_at >= EXTEND_EVERY_MS).then(|| {
            form.extended_at = now;
            Effect::Call(Call::Extend(id))
        })
    }

    fn back_from_text(&mut self) {
        match self.act.mode.clone() {
            Mode::Reason { id, text } => {
                self.keep_words(&id, &text);
                self.act.mode = Mode::Request(id);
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

    /// Notes a text on its way. The texts written for one request (a question
    /// with several parts) are one.
    fn sent(&mut self, title: &'static str, about: &str, text: &str) {
        let same = |sent: &&mut Sent| title == "decision" && sent.about == about;
        if let Some(sent) = self.act.sent.iter_mut().find(same) {
            sent.text = format!("{}\n{text}", sent.text);
        } else {
            self.act.sent.push(Sent {
                title,
                about: about.to_owned(),
                text: text.to_owned(),
            });
        }
    }

    /// Takes back the text written for the request `id`, which did not leave:
    /// left there, it would be joined to the next one.
    pub(crate) fn unsent_text(&mut self, id: &str) -> Option<String> {
        let mut sent = self.act.sent.iter();
        let at = sent.position(|sent| sent.title == "decision" && sent.about == id)?;
        Some(self.act.sent.remove(at).text)
    }

    fn send_text(&mut self) -> Option<Effect> {
        match self.act.mode.clone() {
            Mode::Reason { id, text } => {
                if self.read_first(&id, &text) {
                    return None;
                }
                let message = Some(text.trim().to_owned()).filter(|t| !t.is_empty());
                if let Some(text) = &message {
                    self.sent("decision", &id, text);
                }
                self.decide(id, Decision::Deny { message })
            }
            Mode::Fix { session, text } => {
                if text.trim().is_empty() {
                    return None;
                }
                self.act.mode = Mode::Work(session.clone());
                self.act.busy = Some("sending the fix request…");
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
                    self.keep_text(&format!("close mission {name}"), why, text);
                    return None;
                }
                self.close();
                self.act.busy = Some("closing the mission, tidying what is done…");
                self.sent("close", &name, &text);
                Some(Effect::Close(Box::new(plan), text))
            }
            Mode::Gone { .. } => None,
            _ => {
                let card = self.request()?.clone();
                let mut form = self.act.form.clone()?;
                let typed = form.typing.take()?.trim().to_owned();
                if typed.is_empty() {
                    return None;
                }
                let questions = asked(&card);
                let question = questions.get(form.step)?;
                // Ticked options of a multiple choice go with the text.
                let answer = form
                    .ticked
                    .iter()
                    .filter_map(|at| question.options.get(*at))
                    .map(|(label, _)| label.clone())
                    .chain(std::iter::once(typed))
                    .collect::<Vec<_>>()
                    .join(", ");
                if form.answers.is_empty() {
                    // The first part: what an attempt given up left is not it.
                    self.unsent_text(&card.id);
                }
                self.sent("decision", &card.id, &answer);
                self.answered(&card, &questions, form, answer)
            }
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
        if self.asks.is_none() && self.live.is_some() {
            return self.live_paste(pasted);
        }
        let clean: String = pasted.replace("\r\n", "\n").replace('\r', "\n");
        if self.filtering {
            self.filter.push_str(clean.trim_end_matches('\n'));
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
        self.typed()?.push_str(&clean);
        let effect = self.keep_waiting();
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
            'f' => Do::RowClean,
            'F' => Do::RowsClean,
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
        if c == 'F' {
            self.ask_clean(None);
            return None;
        }
        let row = self.worktree()?.clone();
        match c {
            'f' => {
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

    /// `X`: end the selected agent. Where it runs is looked up first; the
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

    /// `d`, `r`, `f`, `m`, `e`, `E`, `R` on an agent, once [`App::can`] said
    /// that it can be done.
    pub(crate) fn work_key(&mut self, c: char) -> Option<Effect> {
        let agent = self.acted_on()?.clone();
        let finished = self.finished_selection().is_some();
        let session = agent.session_id.clone();
        match c {
            // On the work screen, the base the work was read against.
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
            'R' => {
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
        // `r` denies with a reason where a permission waits, and reviews
        // finished work elsewhere.
        let permission = self
            .request()
            .is_some_and(|card| card.kind == DecisionKind::Permission)
            && self.mode_work().is_none();
        let what = match c {
            'y' | 'a' | 'n' | 't' => return Some(self.permission_key(c)),
            'r' if permission => return Some(self.reason_key()),
            'd' => Do::Diff,
            'r' => Do::Review,
            'f' => Do::Fix,
            'm' => Do::Merge,
            'e' | 'E' => Do::Edit,
            'R' => Do::Risk,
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
            // As its digit: the key may be meant for the line that was there.
            Ok(())
                if what == Do::NotWaiting
                    && self.on_the_inbox()
                    && !self.subject().is_some_and(|id| self.armed(&id)) =>
            {
                self.dropped("key");
                None
            }
            Ok(()) if what == Do::NotWaiting => {
                let agent = self.agent_here().ok()?;
                let since = self.may_set_aside(agent)?;
                Some(Effect::Call(Call::NotWaiting(
                    agent.session_id.clone(),
                    since,
                )))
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
        // Windows of this module take every key.
        match self.act.mode.clone() {
            Mode::Merge { session, tip, base } => {
                if code == KeyCode::Char('y') && !offline {
                    self.act.mode = Mode::Work(session.clone());
                    self.act.busy = Some("working… merging");
                    return Some(Some(Effect::Call(Call::Merge(session, tip, base))));
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('n' | 'q')) {
                    self.act.mode = Mode::Work(session);
                }
                return Some(None);
            }
            Mode::Release(mission) => return Some(self.release_key(code, &mission)),
            Mode::Next(next) => {
                if offline && matches!(code, KeyCode::Char('1'..='9' | 'c')) {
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
                    KeyCode::Esc | KeyCode::Char('n' | 'q') => self.act.mode = Mode::None,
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
                    KeyCode::Esc | KeyCode::Char('n' | 'q') => self.act.mode = Mode::None,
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
                if matches!(code, KeyCode::Esc | KeyCode::Char('n' | 'q')) {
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
                if matches!(code, KeyCode::Esc | KeyCode::Char('n' | 'q')) {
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
                if matches!(code, KeyCode::Esc | KeyCode::Char('n' | 'q')) {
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
                    return Some(Some(Effect::End(session, target)));
                }
                if code == KeyCode::Char('y') {
                    self.dropped("key");
                }
                if matches!(code, KeyCode::Esc | KeyCode::Char('n' | 'q')) {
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
            Mode::Request(_) => {
                if matches!(code, KeyCode::Esc | KeyCode::Char('q')) {
                    self.close();
                    return Some(None);
                }
                if code == KeyCode::Char('?') {
                    return None;
                }
                let question = self
                    .request()
                    .is_some_and(|c| c.kind == DecisionKind::Question);
                if offline {
                    self.say(crate::can::UNREACHABLE.to_owned());
                    // The keys that words may follow, for the answer or for the
                    // agent.
                    if matches!(code, KeyCode::Enter | KeyCode::Char('i' | 'r')) {
                        self.hold_the_sentence();
                    }
                    return Some(None);
                }
                if question {
                    return Some(self.question_key(code));
                }
                return Some(match code {
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.act.scroll = self.act.scroll.saturating_sub(1);
                        None
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.act.scroll = self.act.scroll.saturating_add(1);
                        None
                    }
                    KeyCode::Char('r') => self.reason_key(),
                    KeyCode::Char(c @ ('y' | 'a' | 'n' | 't')) => self.permission_key(c),
                    KeyCode::Enter => {
                        let session = self.request().map(|c| c.session_id.clone());
                        // It can still be answered when nothing opens.
                        if !self.text_in_the_way() {
                            self.close();
                        }
                        session.and_then(|session| {
                            self.view_agent(session, crate::live::ViewMode::Normal)
                        })
                    }
                    KeyCode::Char('i') => {
                        let session = self.request().map(|c| c.session_id.clone());
                        if self.on_its_own() && !self.text_in_the_way() {
                            self.close();
                        }
                        session.and_then(|session| self.write_to(session))
                    }
                    KeyCode::Char('p') => {
                        // The card stays open when there is only a reason to say.
                        if self.there().is_some() {
                            self.close();
                        }
                        self.go_there()
                    }
                    _ => None,
                });
            }
            Mode::Work(session) => match code {
                KeyCode::Esc => {
                    self.close();
                    return Some(None);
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
                    if matches!(c, 'y' | 'a' | 'n' | 't') {
                        self.say("Nothing is decided here: esc goes back.".to_owned());
                        return Some(None);
                    }
                    if let Some(effect) = self.agent_key(c) {
                        return Some(effect);
                    }
                    // Views, help and quit keep working from here.
                    if matches!(c, '1'..='5') {
                        self.close();
                    }
                    return None;
                }
                _ => return None,
            },
            Mode::None
            | Mode::Reason { .. }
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
        if self.on_a_list() {
            let rows = match self.view {
                View::Journal => self.act.journal.len(),
                _ => self.tree_stops().len(),
            };
            let last = rows.saturating_sub(1);
            let moved = match code {
                KeyCode::Up | KeyCode::Char('k') => Some(self.act.cursor.saturating_sub(1)),
                KeyCode::Down | KeyCode::Char('j') => Some((self.act.cursor + 1).min(last)),
                KeyCode::Char('g') => Some(0),
                KeyCode::Char('G') => Some(last),
                _ => None,
            };
            if let Some(cursor) = moved {
                self.act.cursor = cursor.min(last);
                return Some(None);
            }
            if self.view == View::Worktrees {
                match code {
                    KeyCode::Char(c @ ('d' | 'c' | 's' | 'C' | 'e' | 'E' | 'p' | 'f' | 'F')) => {
                        return Some(self.worktree_key(c));
                    }
                    KeyCode::Left | KeyCode::Char('h') => self.fold_trees(true),
                    KeyCode::Right | KeyCode::Char('l') | KeyCode::Enter => self.fold_trees(false),
                    _ => return self.other_key(code, offline),
                }
                return Some(None);
            }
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

    /// What came of an action, with the text it took if it was refused.
    fn acted(
        &mut self,
        title: &'static str,
        acted: &Acted,
        refused: Option<String>,
    ) -> Option<Effect> {
        self.act.busy = None;
        if title == "resume" {
            self.act.resuming = false;
        }
        if matches!(title, "tidy" | "set aside")
            && let Some(path) = self.act.removing.take()
            && acted.ok
        {
            // It leaves now, not when the list is next read.
            let place = self.tree_place();
            self.act.worktrees.rows.retain(|row| row.path != path);
            if self.view == View::Worktrees {
                self.back_to_place(place);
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
        if self.view == View::Worktrees {
            return self.read_worktrees();
        }
        if title == "decision" && self.on_the_inbox() {
            return Some(Effect::Call(Call::Journal));
        }
        None
    }

    /// What the daemon answered.
    #[allow(clippy::too_many_lines)] // One arm per answer.
    pub fn reply(&mut self, reply: Reply) -> Option<Effect> {
        match reply {
            Reply::Acted { title, acted } => return self.acted(title, &acted, None),
            Reply::Setting(said) => return self.setting_said(&said),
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
                if title == "decision" {
                    self.answer_said(&about, &acted);
                }
                return self.acted(title, &acted, text.filter(|_| !acted.ok));
            }
            Reply::Work(work) => {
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
            Reply::Message(id, read) => self.message_read(&id, read),
            Reply::Film(read) => self.filmed(read),
            Reply::Journal(entries) => {
                self.act.journal = entries;
                if self.view == View::Journal {
                    self.act.cursor = self
                        .act
                        .cursor
                        .min(self.act.journal.len().saturating_sub(1));
                }
            }
            Reply::Worktrees(mut list) => {
                self.act.reading = list.reading;
                if let Some(path) = &self.act.removed {
                    list.rows.retain(|row| &row.path != path);
                }
                if !list.reading {
                    self.act.removed = None;
                }
                let place = self.tree_place();
                let list_reads = list.reading;
                self.act.worktrees = list;
                self.act.worktrees_read |= !list_reads;
                if self.view == View::Worktrees {
                    self.back_to_place(place);
                }
                if list_reads {
                    return None;
                }
                if std::mem::take(&mut self.act.again) && self.view == View::Worktrees {
                    return self.read_worktrees();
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
            Reply::Changed(asked, answer) => return self.change_answered(&asked, *answer),
            Reply::Renamed(asked, answer) => self.name_answered(&asked, *answer),
            Reply::Failed(why) => {
                self.act.busy = None;
                self.act.removing = None;
                self.act.reading = false;
                self.act.weighing = false;
                self.act.again = false;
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
        match self.view {
            View::Journal => Some(Effect::Call(Call::Journal)),
            View::Worktrees => self.read_worktrees(),
            View::Messages => {
                self.talk.on = false;
                let ids = self.messages();
                if !ids.iter().any(|id| Some(id) == self.selected.as_ref())
                    && let Some(first) = ids.first()
                {
                    self.selected = Some(first.clone());
                }
                self.arm();
                // What was settled is folded under the requests.
                Some(Effect::Call(Call::Journal))
            }
            _ => None,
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
            _ if self.view == View::Journal || self.on_the_inbox() => {
                Some(Effect::Call(Call::Journal))
            }
            _ => None,
        }
    }

    /// Whether something on screen moves on its own, and how often it is
    /// drawn again then: a countdown, a review that runs.
    pub fn pace_ms(&self) -> Option<u64> {
        let counting = matches!(self.act.mode, Mode::Request(_))
            && self
                .request()
                .is_some_and(|c| c.kind == DecisionKind::Question && c.expires_at > 0);
        let reading = u64::try_from(crate::talk::PACE_MS).unwrap_or(2_000);
        // What the bottom line says of a dropped key goes away in time.
        self.dropped_words()
            .map(|_| 250)
            .or_else(|| counting.then_some(1000))
            .or_else(|| self.asks_move().then_some(1000))
            .or_else(|| self.read_waits().then_some(reading))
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
