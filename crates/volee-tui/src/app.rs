//! The state of the interface and what a key or a click does to it. No IO:
//! what has to happen outside is returned as an [`Effect`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use unicode_width::UnicodeWidthStr;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::prepare::Phase;
use volee_proto::tune::Change;
use volee_proto::ui::{Changes, DecisionCard, DecisionKind, MissionCard, Place, Snapshot, UiAgent};
use volee_proto::weight::QuotaState;

use crate::act::{Act, Call, Open};
use crate::can::Do;
use crate::drawer::{Drawer, Shape};
use crate::launch::{self, Form, FormKey, Parents, Repo, Setup, Where};
use crate::motion::Motion;
use crate::setup::{Ask, Outcome, Reply as SetupReply, SetupHost, Step, Wizard};
use crate::trunk::Way;

/// The part of the screen the arrows move in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zone {
    /// The list on the left.
    Rail,
    /// The view itself.
    #[default]
    View,
}

/// A section of the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    /// Leads.
    Leads,
    /// Mission coordinators.
    Missions,
    /// Workers launched before every launch had a mission (0.25.0), with none.
    Before,
    /// Sessions nobody ranked under a lead or a mission, wherever they run.
    Own,
}

impl Section {
    pub(crate) const ALL: [Self; 4] = [Self::Leads, Self::Missions, Self::Before, Self::Own];

    /// What is selected on the heading of the section in the rail: no session id
    /// looks like this.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Leads => "\u{1}section-leads",
            Self::Missions => "\u{1}section-missions",
            Self::Before => "\u{1}section-before",
            Self::Own => "\u{1}section-own",
        }
    }

    /// The section whose heading `id` is.
    pub(crate) fn headed(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|section| section.id() == id)
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Leads => "LEADS",
            Self::Missions => "MISSIONS",
            Self::Before => "NO MISSION · LAUNCHED BEFORE 0.25.0",
            Self::Own => "ON THEIR OWN",
        }
    }

    /// The same in `room` columns, whole words only.
    pub(crate) fn title_in(self, room: usize) -> &'static str {
        let title = self.title();
        match title.split_once(" · ") {
            Some((short, _)) if title.width() > room => short,
            _ => title,
        }
    }

    /// The section of an agent, `orphan` when nothing listed is above it. A
    /// worker under another agent is reached through that agent; one with
    /// nobody above it is on its own like a session nobody launched.
    pub(crate) fn of(agent: &UiAgent, orphan: bool) -> Option<Self> {
        match agent.place {
            Place::Lead => Some(Self::Leads),
            Place::Mission => Some(Self::Missions),
            Place::Worker if !orphan => None,
            Place::Worker | Place::Own => Some(Self::Own),
        }
    }
}

/// What left a stopped agent behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Left<'a> {
    /// A closed mission, by its name.
    Mission(&'a str),
    /// A lead that is no longer listed, which had asked for it with no mission.
    Lead(&'a str),
}

impl Left<'_> {
    /// How the lists name it.
    pub(crate) fn title(self) -> String {
        match self {
            Self::Mission(name) => name.to_owned(),
            Self::Lead(name) => format!("{name} (gone)"),
        }
    }
}

/// A mission that was closed or a lead that is gone, with the stopped agents
/// listed under it.
pub(crate) struct ClosedMission<'a> {
    pub(crate) from: Left<'a>,
    /// `None` when the daemon no longer sends it: they are many.
    pub(crate) card: Option<&'a MissionCard>,
    pub(crate) agents: Vec<&'a UiAgent>,
}

impl ClosedMission<'_> {
    /// Its name on screen.
    pub(crate) fn title(&self) -> String {
        let called = self.card.map(|card| card.called().to_owned());
        called.unwrap_or_else(|| self.from.title())
    }
}

/// What is selected on the rail's line of closed missions: no session id
/// looks like this.
pub(crate) const CLOSED: &str = "\u{1}closed";

/// What an agent is doing, as the interface says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// A tool waits for permission.
    Permission,
    /// It asked a question.
    Question,
    /// Something else in its terminal waits for the person.
    Waiting,
    /// It ended its turn waiting for the person's word, with no question asked
    /// (ADR 0065).
    InWords {
        /// It said so itself; otherwise volee deduced it from its last message.
        declared: bool,
    },
    /// It ended its turn with a question that the agent above it reads first
    /// (ADR 0065).
    AsksAbove,
    /// Its turn was cut after the person told it something, and it did not go on
    /// (ADR 0065).
    Interrupted,
    /// It stopped and left commits to read.
    Finished,
    /// It said what came of its action, and the person did not read it.
    Result,
    /// The last thing it said of its action is that it is stuck on it: not done,
    /// so neither finished nor counted as finished work (ADR 0079, 5.15).
    Stuck,
    /// Running a turn.
    Working,
    /// Idle itself, while this many agents under it wait.
    Waits(usize),
    /// Alive, nothing to do.
    Idle,
    /// Ended with an error.
    Failed,
    /// A usage limit stopped its turn: it waits for the quota, it did not fail
    /// (ADR 0079, 5.9).
    Quota,
    /// At rest, its work merged.
    Merged,
    /// Its process ended.
    Gone,
}

impl Status {
    /// Whether it needs the person now.
    pub(crate) fn waits_for_you(self) -> bool {
        matches!(
            self,
            Self::Permission
                | Self::Question
                | Self::Waiting
                | Self::InWords { .. }
                | Self::Interrupted
                | Self::Failed
        )
    }

    /// The same, where there is room to say what is to read.
    pub(crate) fn said(self) -> String {
        match self {
            Self::Result => "finished, with a result".to_owned(),
            _ => self.words(),
        }
    }

    /// Whether it left something to read.
    pub(crate) fn is_to_read(self) -> bool {
        matches!(self, Self::Finished | Self::Result)
    }

    pub(crate) fn words(self) -> String {
        match self {
            Self::Permission => "permission".to_owned(),
            Self::Question => "question".to_owned(),
            Self::Waiting | Self::InWords { declared: true } => "waits for you".to_owned(),
            Self::InWords { declared: false } => "seems to wait".to_owned(),
            Self::AsksAbove => "asked above".to_owned(),
            Self::Interrupted => "interrupted".to_owned(),
            // One word for both: nobody waits for an answer.
            Self::Finished | Self::Result => "finished".to_owned(),
            Self::Stuck => "stuck".to_owned(),
            Self::Working => "working".to_owned(),
            Self::Waits(1) => "1 waits".to_owned(),
            Self::Waits(n) => format!("{n} wait"),
            Self::Merged => "merged".to_owned(),
            Self::Idle => "idle".to_owned(),
            Self::Failed => "failed".to_owned(),
            Self::Quota => "waits for quota".to_owned(),
            Self::Gone => "ended".to_owned(),
        }
    }

    pub(crate) fn glyph(self) -> &'static str {
        match self {
            Self::Permission
            | Self::Question
            | Self::Waiting
            | Self::InWords { .. }
            | Self::AsksAbove
            | Self::Interrupted
            | Self::Waits(_) => "◉",
            Self::Finished | Self::Result | Self::Merged => "✓",
            Self::Stuck => "!",
            Self::Working => "●",
            Self::Idle => "○",
            Self::Failed => "✗",
            Self::Quota => "◔",
            Self::Gone => "◌",
        }
    }

    /// The order of "most urgent first".
    fn rank(self) -> u8 {
        match self {
            Self::Permission => 0,
            Self::Question => 1,
            Self::Waiting | Self::InWords { .. } | Self::Interrupted => 2,
            Self::Failed => 3,
            Self::AsksAbove => 4,
            Self::Stuck => 5,
            Self::Finished => 6,
            Self::Result => 7,
            Self::Working => 8,
            Self::Waits(_) => 9,
            Self::Quota => 10,
            Self::Merged => 11,
            Self::Idle => 12,
            Self::Gone => 13,
        }
    }
}

/// Whether the daemon answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    /// No snapshot yet.
    #[default]
    Connecting,
    /// Snapshots arrive.
    Online,
    /// The connection was lost at this time; the last picture stays.
    Offline(i64),
}

/// A small window over the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// The keys.
    Help,
    /// Everything volee knows of the selection.
    Card,
    /// The rail, on a screen too narrow to keep it.
    Rail,
    /// Where the agent is.
    Told(Report),
    /// The dialog that launches a worker, a mission or a lead.
    New(Box<Form>),
    /// The theme picker.
    Themes(crate::picker::Picker),
    /// The sound window.
    Sound(Box<crate::chime::Window>),
    /// The settings of volee.
    Settings(crate::settings::Window),
    /// The settings of one agent.
    AgentSettings(Box<crate::settings::agent::Window>),
    /// What volee does of good practice by itself (ADR 0079).
    Practice(crate::settings::practice::Window),
    /// The same, asked once of somebody who updated.
    PracticeQuestion(crate::settings::practice::Question),
    /// The language of the AI, asked once of somebody who updated (ADR 0091).
    LanguageQuestion(Box<crate::language::once::Question>),
    /// The advice that is said, with its three answers.
    Advice(Box<volee_proto::practice::Advice>),
    /// After how long the birds come by themselves.
    Wait(crate::saver::Window),
    /// Where a session goes: lead, mission, or on its own.
    Link(Box<crate::link::LinkForm>),
    /// The menu `␣` opens, at the end of the keys pressed so far.
    Leader(Vec<char>),
    /// The question that asks to update the connection to Claude Code, whose
    /// settings file is named.
    Update(PathBuf),
    /// Which diff to open.
    Diff(Box<crate::act::diff::Choice>),
    /// What the agent launched, and what the one chosen writes (ADR 0074).
    Output,
    /// The work of an agent, read as a pull request is read (ADR 0086).
    Review,
}

/// What `see` found, to tell the person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The window's title.
    pub title: String,
    /// Its lines.
    pub lines: Vec<String>,
}

impl Report {
    /// What stays on screen while `name` starts.
    pub(crate) fn starting(kind: &str, name: &str) -> Self {
        Self {
            title: format!("new {kind}"),
            lines: vec![format!("Starting {name}…")],
        }
    }
}

/// What is said of a mission that is over and still open.
pub(crate) const TO_CLOSE: &str = "to close";

/// What happens outside the state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Leave.
    Quit,
    /// Open the demo over the interface.
    Demo,
    /// Go to this session's terminal.
    See(String),
    /// Show this session's pane inside volee.
    View(String),
    /// Say why "view in" is not offered for this session, or go there.
    Where(String),
    /// Open a session in a terminal of volee's own, then do what the setup
    /// asked for next, if anything.
    Terminal(Box<crate::terminal::Attach>, Option<Ask>),
    /// Send this to the pane viewed.
    Relay(volee_live::Input),
    /// Start this agent.
    Launch(Box<launch::Request>),
    /// Start the agent an action of a mission needs.
    ForAction(Box<volee_proto::work::NewAgent>),
    /// Open the launch that waits beside the missions it may have the subject of, on
    /// the person's yes (ADR 0093).
    Beside(Box<volee_proto::subject::Waiting>),
    /// Look whether this session can be ended, before asking to confirm.
    CheckEnd(String),
    /// End this session, as confirmed.
    End(String, crate::end::Target),
    /// Resume these, each with its name; true for all that were cut.
    Again(Vec<crate::act::Named>, bool),
    /// Look at what closing this mission would do.
    PlanClose(String),
    /// Close the mission as planned and confirmed, keeping this line.
    Close(Box<crate::close::Plan>, String),
    /// Look at what closing each of these missions would do, for the window that
    /// has this number.
    PlanOver(u32, Vec<String>),
    /// Close these missions, each as planned; the words are of those that went
    /// on and stay open.
    CloseOver(Vec<crate::close::Plan>, Vec<String>),
    /// Ask the daemon.
    Call(Call),
    /// Put this text in the clipboard.
    Copy(String),
    /// Prepare a worktree, or read what prepares it.
    Prepare(crate::prepare::Ask),
    /// Write the theme chosen.
    KeepLook(crate::theme::settings::Settings),
    /// Remember how the birds are drawn.
    KeepBirds(crate::aviary::Taste),
    /// Remember after how long they come by themselves.
    KeepWait(crate::idle::After),
    /// Ask the daemon to change a setting.
    Setting(volee_proto::settings::SetParams),
    /// Ask the daemon to change what volee does of good practice.
    Practice(crate::settings::practice::Ask),
    /// Tell the daemon that the question of the language was passed.
    SkipLanguage,
    /// Write the sound chosen.
    KeepSound(Box<crate::chime::Kept>),
    /// Play a sound once, to hear it.
    PlaySound {
        /// A system sound or a file.
        name: String,
        /// 1 to 100.
        volume: u8,
        /// The player `config.lua` names, if one.
        player: Option<String>,
    },
    /// Open an editor or the diff tool.
    Open(Open),
    /// Show this web address, or this file, as the system does.
    Look(String),
    /// Start this tool in the popup that just opened.
    Tool(Box<crate::popup::Tool>),
    /// Send this to the tool in the popup.
    ToTool(volee_live::Input),
    /// Read or write for the setup.
    Setup(Ask),
    /// Write the connection to Claude Code again: the person pressed Enter.
    UpdateConnection,
    /// Remember that the person does not want the update.
    KeepConnection,
}

/// Where a click selects an agent, filled by the last drawing.
pub(crate) type Hits = Vec<(Rect, String)>;

/// What was under the left button when it went down.
#[derive(Clone, Debug)]
struct Pressed {
    at: Position,
    /// What it does on Messages.
    click: Option<crate::messages::Click>,
    /// A row, by the session it is about.
    row: Option<String>,
    /// What the screen always has: the top line, the bottom one, the frames.
    press: Option<crate::drawer::Press>,
}

/// The whole state of the interface.
#[derive(Clone, Debug, Default)]
// Independent switches of the screen.
#[allow(clippy::struct_excessive_bools)]
pub struct App {
    /// The last snapshot.
    pub snapshot: Snapshot,
    /// Whether the daemon answers.
    pub connection: Connection,
    /// This window is older than the daemon or the installed program.
    pub stale: Option<crate::stale::Stale>,
    /// How the only screen shows the agents.
    pub shape: Shape,
    /// The window over it, if one is.
    pub(crate) drawers: crate::drawer::Drawers,
    /// Where the arrows move.
    pub zone: Zone,
    /// The selected session. It never moves by itself.
    pub selected: Option<String>,
    /// Whether ended sessions and old subagents are shown.
    pub show_hidden: bool,
    /// What is being written to agents, kept until volee holds it.
    pub(crate) drafts: crate::write::Drafts,
    /// How many messages this window sent: each has a key of its own.
    pub(crate) keys: u32,
    /// How the person arranged the views, kept from one start to the next.
    pub(crate) kept: crate::kept::Kept,
    /// Whether the closed missions are unfolded.
    pub closed_open: bool,
    /// Who the tree and the list show.
    pub filter: crate::sift::Filter,
    /// Whether keys go to the list of filters.
    pub filtering: bool,
    /// That list.
    pub(crate) picker: crate::sift::Picker,
    /// Sections of the rail that are folded.
    pub folded: BTreeSet<Section>,
    /// The window over the screen.
    pub overlay: Option<Overlay>,
    /// How many lines of the key list are scrolled off, in a terminal too
    /// small to show it whole.
    pub help_scroll: usize,
    /// The live view of an agent, over everything.
    pub(crate) live: Option<crate::live::LiveView>,
    /// The requests of the other agents, over the live view.
    pub(crate) asks: Option<crate::asks::Asks>,
    /// What the badge of the live view remembers.
    pub(crate) watch: crate::asks::Watch,
    /// Texts refused late, given back once the hands are free.
    pub(crate) unsent: std::collections::VecDeque<(String, Vec<String>, String)>,
    /// The keys dropped since something changed by itself.
    pub(crate) guard: crate::guard::Guard,
    pub(crate) confirm: crate::confirm::Confirm,
    /// The popup, over everything else.
    pub(crate) popup: Option<crate::popup::Popup>,
    /// When the tool of the last popup ended by itself.
    pub(crate) popup_ended: Option<i64>,
    /// The session that can be gone to in the multiplexer volee runs in, and
    /// that multiplexer.
    pub(crate) there: Option<(String, &'static str)>,
    /// What is to be done right after the effect just returned.
    pub(crate) then: Option<Effect>,
    /// The multiplexer of each session whose pane was found for sure.
    pub(crate) panes: BTreeMap<String, &'static str>,
    /// The second tab of Messages.
    pub(crate) talk: crate::talk::Talk,
    /// The last lines of what runs, for the zoom.
    pub(crate) last: Box<crate::output::Last>,
    /// The window of what an agent launched.
    pub(crate) output: Box<crate::output::Shown>,
    /// The review window: the change of an agent, its tree and its diffs.
    pub(crate) review: Box<crate::review::Window>,
    /// The first tab of Messages.
    pub(crate) inbox: crate::messages::Inbox,
    /// What was under the button when it went down: the click is for that,
    /// even when the list moves before the button is up.
    pressed: Option<Pressed>,
    /// One line to say in the bottom bar, until the next key.
    pub(crate) note: Option<String>,
    /// What was said while the person was typing, oldest first.
    pub(crate) unheard: std::collections::VecDeque<Report>,
    /// Until when `note` outlives the keys typed: it was said by itself.
    pub(crate) note_until: i64,
    /// The multiplexer volee runs in, for the top bar.
    pub inside: Option<&'static str>,
    /// The invented machine of the demo, when this interface is one.
    pub(crate) demo: Option<Box<crate::demo::Demo>>,
    /// Whether what volee opens on was chosen, by volee or by a key.
    pub(crate) opened: bool,
    /// How this program is called, for the commands it suggests.
    pub command: String,
    /// The time, in milliseconds since the Unix epoch.
    pub now: i64,
    /// What launching needs.
    pub launching: Setup,
    /// What the setup screens read and write; without it `S` does nothing.
    pub host: Option<Arc<dyn SetupHost>>,
    /// The setup, over the views while it is open.
    pub(crate) setup: Option<Box<Wizard>>,
    /// The width of the last drawing.
    pub(crate) width: u16,
    /// The zoom of the Tree, and where it is drawn.
    pub(crate) zoom: crate::zoom::Zoom,
    /// Where the list was last scrolled to.
    pub(crate) roll: crate::rows::Roll,
    /// Where clicks select, as last drawn.
    pub(crate) hits: Hits,
    /// What clicks do on what the screen always has, as last drawn.
    pub(crate) presses: Vec<(Rect, crate::drawer::Press)>,
    /// The opinions agents would like, and go on without (ADR 0072).
    pub(crate) opinions: Vec<volee_proto::questions::FeedbackCard>,
    /// What is being decided, read or tidied.
    pub(crate) act: Act,
    /// What the animations remember.
    pub(crate) motion: Motion,
    /// The colors.
    pub look: crate::theme::Look,
    /// The birds' screen.
    pub(crate) aviary: crate::aviary::Aviary,
    /// When it comes by itself.
    pub(crate) saver: crate::saver::Saver,
    /// The sound settings the sound window works on.
    pub sound: crate::chime::Setup,
    /// The settings asked of the daemon.
    pub(crate) changing: crate::settings::Changing,
    /// The language of the AI was asked in this run: not twice, whatever the
    /// daemon says before it heard the answer.
    pub(crate) language_asked: bool,
    /// The tab of the tree that is shown, when there are several leads.
    pub(crate) tabs: Box<crate::tabs::Kept>,
}

/// Who runs where, on which branch, and what git says of it.
type InWorktree<'a> = (&'a str, bool, &'a Path, Option<&'a str>, Option<Changes>);

/// What of the agents a row of Worktrees depends on. Not what an agent is
/// doing.
fn in_worktrees(snapshot: &Snapshot) -> Vec<InWorktree<'_>> {
    let mut facts: Vec<_> = snapshot
        .agents
        .iter()
        .map(|agent| {
            (
                agent.session_id.as_str(),
                agent.alive,
                agent.cwd.as_path(),
                agent.branch.as_deref(),
                agent.changes,
            )
        })
        .collect();
    facts.sort_unstable_by_key(|fact| fact.0);
    facts
}

/// What a digit says on the tree and on the list: short, it has the bottom line
/// of the smallest screen.
/// What a digit says in a list, which has no line of that number.
const IN_A_LIST: &str = "A digit chooses nothing in this list: ↑↓ move, ↵ opens.";
const DIGIT: &str = "No list here. M Messages, R To review, J Journal, W Worktrees, H History.";

/// How long an ended subagent stays on screen.
pub(crate) const SUBAGENT_LINGER_MS: i64 = 5 * 60_000;

/// Whether the interface says, when a mission is closed, how many worktrees it
/// left: no, in 0.32 (ADR 0082). Nothing here knows when a close is over: the
/// daemon forgets it the moment the mission is marked closed, and a close made
/// in a window, this one or another, removes after that the worktrees the
/// person decided of. A read made too early counts worktrees that are going,
/// and a window that says a number Worktrees does not show is worse than none.
/// Worktrees, under « left by », and History say it. It comes back when the
/// daemon holds the close until what was decided is carried out.
const SAYS_WHAT_WAS_LEFT: bool = false;

impl App {
    /// A new interface, called `command` by the person.
    pub fn new(command: &str) -> Self {
        Self {
            command: command.to_owned(),
            ..Self::default()
        }
    }

    /// Takes a new snapshot; the first one selects what is most urgent. What
    /// it returns reads again what is on screen and no longer true.
    pub fn take(&mut self, mut snapshot: Snapshot) -> Option<Effect> {
        // Nothing is polled: the worktrees are read when an agent that
        // could be in one, or could change one, moved.
        let moved = in_worktrees(&self.snapshot) != in_worktrees(&snapshot);
        // What is around the selection on screen, the nearest below first, to
        // hand it to a neighbour.
        let around = self.around();
        // The same for the tree or the list under a drawer.
        let under = self
            .drawer()
            .is_some()
            .then(|| self.beneath(|app| (app.around(), app.mission_selected())));
        // Before the agents of this snapshot are followed: volee knows where this
        // one went.
        let back = self.back_from_a_change(&snapshot);
        let opens = back.and_then(|(from, to)| match self.move_the_view(&from, &to) {
            crate::live::Moved::Opens(effect) => Some(effect),
            crate::live::Moved::NotInFront | crate::live::Moved::Written => None,
        });
        self.follow_work(&snapshot);
        self.follow_letters(&snapshot);
        self.take_settings(&mut snapshot.settings);
        self.launching.busy = launch::Busy::of(&snapshot);
        let (missions, on) = (self.missions_zoomed(), self.mission_selected());
        let closed_now = self.closed_since(&snapshot);
        self.snapshot = crate::missions::facts::with_nodes(snapshot);
        // What each left is said once the worktrees are read again: not before.
        if SAYS_WHAT_WAS_LEFT && !closed_now.is_empty() {
            let waiting = self.act.closed_now.get_or_insert_default();
            waiting.names.extend(closed_now);
            waiting.asked = false;
        }
        // A result that is open closes with its mission.
        self.settle_entry();
        self.opinions.clone_from(&self.snapshot.opinions);
        self.hide_what_is_set_aside();
        self.follow_sessions();
        self.follow_missions(missions);
        self.follow_selected(on);
        self.connection = Connection::Online;
        self.ask_practice_once();
        // After it: good practice first, the language at the next calm moment.
        self.ask_language_once();
        self.talk_is_old();
        self.follow_answers();
        // Before the selection of an agent that is gone moves elsewhere.
        self.follow_lines();
        let asked = self
            .selected
            .as_deref()
            .is_some_and(|id| self.decision(id).is_some());
        // Under a conversation too: closing it comes back to that line, for as
        // long as it is one.
        let on_a_line = self.on_the_lines()
            && self
                .selected
                .as_ref()
                .is_some_and(|id| self.flown().is_some() || self.requests().contains(id));
        let on_closed = self.on_a_heading()
            || on_a_line
            || self.selected.as_deref() == Some(CLOSED) && !self.closed_missions().is_empty();
        if !asked && !on_closed {
            self.keep_a_selection(&around);
        }
        if let Some((around, on)) = under {
            self.beneath(|app| {
                app.follow_selected(on);
                let closed = app.selected.as_deref() == Some(CLOSED);
                let on_closed = closed && !app.closed_missions().is_empty();
                if !app.on_a_heading() && !on_closed {
                    app.keep_a_selection(&around);
                }
            });
        }
        // Opens once: as the person left it, else on the list until a lead or a
        // mission exists.
        if !self.opened && !self.urgent().is_empty() {
            self.opened = true;
            let by_itself = if self.newcomer() {
                Shape::List
            } else {
                Shape::Tree
            };
            self.shape = self.kept.shape.unwrap_or(by_itself);
        }
        self.settle_zoom();
        self.observe();
        self.settle();
        self.settle_preparation();
        self.watch_asks();
        let settings = self.follow_agent_settings();
        let reads = settings.or_else(|| {
            let waits = self.asks_what_was_left();
            (waits || moved && self.drawn(Drawer::Worktrees))
                .then(|| self.read_worktrees())
                .flatten()
        });
        if opens.is_none() {
            return reads;
        }
        self.then = reads;
        opens
    }

    /// An agent that ended and left the list is not a selection to keep: another
    /// one takes it, of those `around` it first.
    fn keep_a_selection(&mut self, around: &[String]) {
        if self.selected_agent().is_some_and(|a| self.stands(a)) {
            return;
        }
        // A filter that shows nobody under the tab shown leaves that tab shown:
        // the tree says which ones have somebody.
        if self.selected_agent().is_some_and(|a| self.listed(a))
            && self.nobody_under_the_tab().is_some()
        {
            return;
        }
        // The heading of a section, while the keys are in the rail.
        let on_rail = self.zone == Zone::Rail || self.overlay == Some(Overlay::Rail);
        if on_rail && self.on_a_section() {
            return;
        }
        let listed = self.urgent();
        // A zoom stays on what it shows.
        let mut zoomed = self.zoom.on.iter().rev();
        let zoomed = zoomed.find(|id| self.agent(id).is_some_and(|a| self.stands(a)));
        // What waits for the person first, else the neighbour of the one that
        // left, else the most urgent.
        let waiting = listed
            .first()
            .filter(|a| self.status(a).waits_for_you())
            .or_else(|| {
                let listed = |id: &String| listed.iter().find(|a| &a.session_id == id);
                around.iter().find_map(listed)
            })
            .or_else(|| listed.first());
        self.selected = zoomed
            .cloned()
            .or_else(|| waiting.map(|a| a.session_id.clone()))
            .or_else(|| {
                let first = self.cards().next();
                first.map(|d| d.session_id.clone())
            });
    }

    /// The daemon went away.
    pub fn lost(&mut self) {
        if self.connection == Connection::Online {
            self.connection = Connection::Offline(self.now);
        }
    }

    pub(crate) fn agent(&self, session: &str) -> Option<&UiAgent> {
        self.snapshot
            .agents
            .iter()
            .find(|a| a.session_id == session)
    }

    pub(crate) fn selected_agent(&self) -> Option<&UiAgent> {
        self.agent(self.selected.as_deref()?)
    }

    pub(crate) fn decision(&self, session: &str) -> Option<&DecisionCard> {
        self.cards().find(|d| d.session_id == session)
    }

    /// Since when `agent` waits for the person, when they may say that it does not:
    /// volee only read it in its last words, or its session ended, and the agent
    /// may never be there again to take an answer. What a living agent declares, a
    /// question or a permission is answered.
    pub(crate) fn may_set_aside(&self, agent: &UiAgent) -> Option<i64> {
        let session = &agent.session_id;
        if self
            .snapshot
            .decisions
            .iter()
            .any(|d| d.session_id == *session && !d.is_about_settings())
        {
            return None;
        }
        let mut late = self.snapshot.lapsed.iter();
        if let Some(late) = late.find(|late| late.card.session_id == *session) {
            return (!agent.alive).then_some(late.card.created_at);
        }
        match self.own_status(agent) {
            Status::InWords { .. } => {}
            Status::AsksAbove => return agent.asks_above.as_ref().map(|asked| asked.since),
            Status::Interrupted => return agent.interrupted,
            _ => return None,
        }
        // What the agent said itself with `volee waits` ends with its own word; a
        // question nobody above answered was not said that way, and `x` is theirs.
        let wait = agent.waits_for_person.as_ref()?;
        (!wait.declared || !agent.alive).then_some(wait.since)
    }

    /// Every request that can be answered here: those volee holds, then the
    /// questions whose hold ended, when the daemon can still send their answer as
    /// a message (ADR 0065).
    pub(crate) fn cards(&self) -> impl Iterator<Item = &DecisionCard> {
        let late = self.snapshot.lapsed.iter();
        let late = late.filter(|late| late.only_there.is_none());
        let held = self.snapshot.decisions.iter();
        held.chain(late.map(|late| &late.card))
    }

    pub(crate) fn own_status(&self, agent: &UiAgent) -> Status {
        if let Some(view) = &agent.preparation {
            return match view.phase {
                Phase::Queued | Phase::Running | Phase::Ready => Status::Working,
                Phase::Asks => Status::Question,
                Phase::Failed => Status::Failed,
                // Its worktree is there, and what becomes of it is asked.
                Phase::Cancelled => Status::Waiting,
            };
        }
        if let Some(held) = self.decision(&agent.session_id) {
            return match held.kind {
                DecisionKind::Permission => Status::Permission,
                DecisionKind::Question => Status::Question,
            };
        }
        // Before what it left to read, and also once its session ended: Claude Code
        // stops one that waited for hours.
        // A question nobody above answered is no guess: it waits, as what it said.
        let words = agent.waits_for_person.as_ref().map(|w| Status::InWords {
            declared: w.declared || agent.unanswered_above.is_some(),
        });
        let words = words.or(agent.asks_above.as_ref().map(|_| Status::AsksAbove));
        if let Some(waits) = words.filter(|_| !agent.alive) {
            return waits;
        }
        if !agent.alive {
            // What it left is still there, whether it runs or not.
            return if self.is_stuck(agent) {
                Status::Stuck
            } else if agent.finished && !self.set_down(agent) {
                Status::Finished
            } else if self.has_result(agent) {
                Status::Result
            } else {
                Status::Gone
            };
        }
        match &agent.state {
            Some(AgentState::NeedsInput { request }) => match request {
                InputRequest::Permission { .. } => Status::Permission,
                InputRequest::Question => Status::Question,
                InputRequest::Dialog | InputRequest::Other { .. } => Status::Waiting,
            },
            // Kept alive so that nothing is done without it: the person says what it is.
            _ if agent.change.as_ref().is_some_and(Change::is_lost) => Status::Waiting,
            Some(AgentState::Working | AgentState::Launching) => Status::Working,
            // Stuck wins over failed: an agent that said it is stuck ends its turn
            // on what it tried, and Claude Code lists such last words as an error.
            // It is alive and at rest, and what it said is to read.
            Some(AgentState::Failed) if self.is_stuck(agent) => Status::Stuck,
            Some(AgentState::Failed) => Status::Failed,
            Some(AgentState::Stopped | AgentState::Lost) => Status::Gone,
            // The limit was reset and Claude Code waits for a key in its terminal:
            // that is the person's. Before, nobody can do anything.
            _ if agent.quota.is_some_and(|q| q.state == QuotaState::Back) => Status::Waiting,
            _ if agent.quota.is_some() => Status::Quota,
            _ if words.is_some() => words.unwrap_or(Status::Idle),
            _ if agent.interrupted.is_some() => Status::Interrupted,
            // Before what it left to read: stuck is not finished.
            _ if self.is_stuck(agent) => Status::Stuck,
            _ if agent.finished && !self.set_down(agent) => Status::Finished,
            _ if self.has_result(agent) => Status::Result,
            // At rest with its work in the base; the commit tells it from a
            // branch with nothing on it yet.
            _ if agent.changes.is_some_and(|c| c.merged && !c.dirty)
                && agent.merged_commit.is_some() =>
            {
                Status::Merged
            }
            _ => Status::Idle,
        }
    }

    /// The words for `status`, that of `agent`: where its worktree is, while it
    /// did not start yet.
    pub(crate) fn words(&self, agent: &UiAgent, status: Status) -> String {
        if self.to_close(agent) {
            return TO_CLOSE.to_owned();
        }
        if status == Status::AsksAbove {
            return format!("asked {}", self.above_it(agent));
        }
        self.preparing_short(agent)
            .or_else(|| self.first_of_all(agent))
            .unwrap_or_else(|| status.words())
    }

    /// What the agent above `agent` is called.
    pub(crate) fn above_it(&self, agent: &UiAgent) -> String {
        let above = agent.parent.as_deref().and_then(|id| self.agent(id));
        above.map_or_else(|| "the one above".to_owned(), Self::name)
    }

    /// The agents under `session`, at any depth.
    pub(crate) fn under(&self, session: &str) -> Vec<&UiAgent> {
        let mut found: Vec<&UiAgent> = Vec::new();
        let mut parents = vec![session.to_owned()];
        while let Some(parent) = parents.pop() {
            for agent in &self.snapshot.agents {
                if agent.parent.as_deref() == Some(&parent)
                    && !found.iter().any(|f| f.session_id == agent.session_id)
                {
                    parents.push(agent.session_id.clone());
                    found.push(agent);
                }
            }
        }
        found
    }

    pub(crate) fn status(&self, agent: &UiAgent) -> Status {
        if crate::missions::facts::is_node(agent) {
            return self.state_of_all(agent);
        }
        let own = self.own_status(agent);
        if matches!(
            own,
            Status::Idle
                | Status::Merged
                | Status::Finished
                | Status::Result
                | Status::Stuck
                | Status::AsksAbove
        ) {
            let waiting = self
                .under(&agent.session_id)
                .iter()
                .filter(|a| self.own_status(a).waits_for_you())
                .count();
            if waiting > 0 {
                return Status::Waits(waiting);
            }
        }
        own
    }

    /// How many agents wait for the person, and how many finished works are
    /// unread: the numbers every view shows.
    pub(crate) fn counts(&self) -> (usize, usize) {
        let agents = &self.snapshot.agents;
        let there = |a: &UiAgent| {
            a.alive
                || a.preparation.is_some()
                || a.waits_for_person.is_some()
                || self.decision(&a.session_id).is_some()
        };
        let waiting = agents
            .iter()
            .filter(|a| there(a) && self.status(a).waits_for_you());
        let to_read = agents
            .iter()
            .filter(|a| self.own_status(a).is_to_read() && !self.put_away(a));
        (waiting.count(), to_read.count())
    }

    /// How many actions somebody asked for did not start, in the open missions:
    /// the work of these missions is not to read before they did.
    pub(crate) fn to_start(&self) -> usize {
        let open = self.snapshot.missions.iter();
        let open = open.filter(|card| card.closed_on.is_none());
        open.map(|card| volee_proto::work::waiting(&card.actions).len())
            .sum()
    }

    /// Whether the agent or one under it needs the person, for the rail.
    pub(crate) fn calls(&self, agent: &UiAgent) -> bool {
        self.status(agent).waits_for_you()
            || self
                .under(&agent.session_id)
                .iter()
                .any(|a| self.own_status(a).waits_for_you())
    }

    /// What an agent is called on every screen: the name the person gave it
    /// since, else the one it was launched with, else the start of its id.
    pub(crate) fn name(agent: &UiAgent) -> String {
        let called = agent.called().map(str::to_owned);
        called.unwrap_or_else(|| agent.session_id.chars().take(8).collect())
    }

    /// The selected lead, which `space a n` gives another name.
    pub(crate) fn lead_to_name(&self) -> Option<&UiAgent> {
        let agent = self.selected_agent()?;
        (agent.place == Place::Lead).then_some(agent)
    }

    /// Keeps a listed agent selected as the filter is typed: the one that has
    /// this very name, for the workers of a mission match by its branch too.
    pub(crate) fn follow_filter(&mut self) {
        let wanted = match &self.filter {
            crate::sift::Filter::Word(word) => word.to_lowercase(),
            _ => String::new(),
        };
        // Under the tab shown: a filter never changes the tab.
        let mut listed = self.urgent();
        let tabs = crate::tabs::Tabs::of(self);
        listed.retain(|a| tabs.has(self, a));
        // By the name it has now, or by one it had: each still means it.
        let named = |a: &&&UiAgent| {
            let names = [Self::name(a)].into_iter().chain(a.name.clone());
            let mut names = names.chain(a.before.iter().cloned());
            names.any(|name| name.to_lowercase() == wanted)
        };
        let kept = self.selected_agent().is_some_and(|a| self.shown(a));
        let next = listed
            .iter()
            .find(named)
            .or_else(|| listed.first().filter(|_| !kept))
            .map(|a| a.session_id.clone());
        if next.is_some() {
            self.selected = next;
        }
    }

    /// Whether the agent is listed now.
    pub(crate) fn shown(&self, agent: &UiAgent) -> bool {
        self.listed(agent) && self.matches(agent)
    }

    /// Whether the agent would be listed without the filter.
    pub(crate) fn listed(&self, agent: &UiAgent) -> bool {
        (self.show_hidden || agent.kept || self.own_status(agent) != Status::Gone)
            && !self.put_away(agent)
    }

    /// The missions that are open here and closed in `next`: closed just now,
    /// by the person, a lead or a shell.
    fn closed_since(&self, next: &Snapshot) -> Vec<String> {
        let open = |card: &&MissionCard| card.closed_on.is_none();
        let was_open = self.snapshot.missions.iter().filter(open);
        was_open
            .filter(|card| {
                let mut named = next.missions.iter().filter(|m| m.name == card.name);
                named.clone().any(|m| m.closed_on.is_some()) && named.all(|m| m.closed_on.is_some())
            })
            .map(|card| card.name.clone())
            .collect()
    }

    /// Whether the worktrees are to be read now for what the missions closed just
    /// now left: once, when their close is over. A close made here marks the
    /// mission closed before it removes the worktrees the person decided of, and
    /// one it is about to remove says nothing: not while it is still at work.
    pub(crate) fn asks_what_was_left(&mut self) -> bool {
        let at_work = self.act.busy.is_some();
        let Some(waiting) = self.act.closed_now.as_deref_mut() else {
            return false;
        };
        if waiting.asked || at_work {
            return false;
        }
        waiting.asked = true;
        true
    }

    /// Says once, when a mission is closed, how many worktrees it left and where
    /// they are: its agents leave the tree with it. It counts the rows Worktrees
    /// has under « left by » that mission, read after the close, and names
    /// nobody: the list does. A close that left none says nothing.
    pub(crate) fn say_what_was_left(&mut self) {
        let closed = self.act.closed_now.take();
        for mission in closed.iter().flat_map(|now| now.names.iter()) {
            let group = crate::act::trees::Group::Left(mission.clone());
            let rows = self.act.worktrees.rows.iter();
            let left = rows.filter(|row| self.group_of(row) == group).count();
            let (count, lists) = match left {
                0 => continue,
                1 => ("1 worktree".to_owned(), "has it and says why"),
                many => (format!("{many} worktrees"), "has them and says why"),
            };
            let called = self.mission_called(mission).to_owned();
            self.hear(Report {
                title: format!("{called} is closed"),
                lines: vec![
                    format!("It left {count}."),
                    format!("Nothing is lost: W, under « left by {called} », {lists}."),
                    "H has the mission and its result.".to_owned(),
                ],
            });
        }
    }

    /// What the finished work of `agent` is now: its commits and its lines. The
    /// same work has the same mark, and work that changed has another.
    pub(crate) fn work_mark(agent: &UiAgent) -> String {
        let changes = agent.changes.unwrap_or_default();
        let (ahead, files) = (changes.ahead, changes.files);
        let (plus, minus) = (changes.insertions, changes.deletions);
        let branch = agent.branch.as_deref().unwrap_or_default();
        format!("{branch} {ahead} {files} +{plus} -{minus}")
    }

    /// Whether the finished work of `agent` no longer waits to be read: the
    /// person said they saw it, or approved it as it is now (ADR 0089). The
    /// daemon says the second, and says when the work is back: one more
    /// commit, or a file not committed that is no longer what it was.
    pub(crate) fn set_down(&self, agent: &UiAgent) -> bool {
        let approved = agent.to_review.as_ref().is_some_and(|review| !review.waits);
        approved || self.is_seen(agent)
    }

    /// Whether the person said they saw the finished work of `agent`, as it is
    /// now. Work that changed since is new.
    pub(crate) fn is_seen(&self, agent: &UiAgent) -> bool {
        let seen = self.kept.seen.get(&agent.session_id);
        seen.is_some_and(|mark| *mark == Self::work_mark(agent))
    }

    /// The person saw the finished work of `session`: it leaves what is listed
    /// as finished and the counts, until its work changes. Its worktree is in
    /// Worktrees as long as nothing proves that its work is in its base.
    pub(crate) fn see(&mut self, session: &str) -> bool {
        let Some(agent) = self.agent(session) else {
            return false;
        };
        let (mission, result) = (agent.mission.clone(), self.has_result(agent));
        let finished = agent.finished;
        let mark = Self::work_mark(agent);
        if finished {
            // Marks of sessions that are gone are of no use to anybody.
            let there = |id: &String| self.snapshot.agents.iter().any(|a| a.session_id == *id);
            let gone: Vec<String> = self
                .kept
                .seen
                .keys()
                .filter(|id| !there(id))
                .cloned()
                .collect();
            for id in gone {
                self.kept.seen.remove(&id);
            }
            self.kept.seen.insert(session.to_owned(), mark);
        }
        // What came of an action is read as it is when it is opened.
        if let Some(mission) = mission.filter(|_| result) {
            let cards = &self.snapshot.missions;
            let card = cards.iter().find(|card| card.name == mission);
            let newest = card
                .and_then(|card| self.result_to_read(card))
                .map(|a| a.id);
            if let Some(id) = newest {
                self.result_is_read(&mission, id);
            }
        }
        finished || result
    }

    /// Whether a closed mission left it, and it neither runs nor waits for the
    /// person: it is nowhere on the screen of the work in progress. History has
    /// its mission, and Worktrees its work while nothing proves that it is in
    /// its base.
    pub(crate) fn put_away(&self, agent: &UiAgent) -> bool {
        !agent.alive && self.left_by(agent).is_some() && !self.own_status(agent).waits_for_you()
    }

    /// Whether the agent keeps its place, running or not: a lead, or somebody of
    /// an open mission, for as long as it is listed. The Tree and the birds ask
    /// the same question, so they never disagree on who is there. One whose
    /// mission is over leaves both: the mission stays in MISSIONS, to close.
    pub(crate) fn has_a_place(&self, agent: &UiAgent) -> bool {
        self.listed(agent)
            && self.left_under(agent).is_none()
            && !self.to_close(agent)
            && (matches!(agent.place, Place::Lead | Place::Mission) || agent.mission.is_some())
    }

    /// What the leads that are gone left, by lead. Nothing of a closed mission
    /// is here: its line is in History, and what it left in Worktrees.
    pub(crate) fn closed_missions(&self) -> Vec<ClosedMission<'_>> {
        let mut left: BTreeMap<Left<'_>, Vec<&UiAgent>> = BTreeMap::new();
        for agent in self.snapshot.agents.iter().filter(|a| self.shown(a)) {
            if let Some(from @ Left::Lead(_)) = self.left_under(agent) {
                left.entry(from).or_default().push(agent);
            }
        }
        for agents in left.values_mut() {
            agents.sort_by_key(|a| (Self::name(a), a.session_id.clone()));
        }
        let groups = left.into_iter();
        groups
            .map(|(from, agents)| ClosedMission {
                from,
                card: None,
                agents,
            })
            .collect()
    }

    /// How many of them are missions, and leads that are gone, in words:
    /// `closed (2) · leads (1)`, shorter when that takes more than `room`
    /// columns: the numbers are never cut.
    pub(crate) fn closed_words(&self, room: usize) -> String {
        let closed = self.closed_missions();
        let leads = |m: &&ClosedMission<'_>| matches!(m.from, Left::Lead(_));
        let leads = closed.iter().filter(leads).count();
        match (closed.len() - leads, leads) {
            (missions, 0) => format!("closed ({missions})"),
            (0, leads) => format!("former leads ({leads})"),
            (missions, leads) => {
                let long = format!("closed ({missions}) · leads ({leads})");
                if long.width() <= room {
                    return long;
                }
                let short = format!("closed {missions}, leads {leads}");
                if short.width() <= room {
                    return short;
                }
                format!("closed {missions}+{leads}")
            }
        }
    }

    /// What an agent is listed under, not on its own: it stopped, a closed
    /// mission or a lead that is gone left it, and nobody is listed under it
    /// (ADR 0056). Closing a mission puts what it leaves under the lead that
    /// asked for it: that lead, at work on something else, does not hold it.
    pub(crate) fn left_under<'a>(&self, agent: &'a UiAgent) -> Option<Left<'a>> {
        let from = self.left_from(agent)?;
        // Another one that the same mission left goes there too.
        let other = |a: &UiAgent| self.listed(a) && self.left_from(a) != Some(from);
        let above = agent.parent.as_deref().and_then(|id| self.agent(id));
        let above = above.filter(|a| a.place != Place::Lead);
        let holds = |a: &UiAgent| a.parent.as_deref() == Some(&agent.session_id) && other(a);
        (!agent.alive
            && matches!(agent.place, Place::Worker | Place::Own)
            && !self.own_status(agent).waits_for_you()
            && !above.is_some_and(|a| a.alive && other(a))
            && !self.snapshot.agents.iter().any(holds))
        .then_some(from)
    }

    /// Whether it was left behind with work the person has still to read: it
    /// is then listed with what is finished.
    pub(crate) fn left_unread(&self, agent: &UiAgent) -> bool {
        !agent.alive && agent.finished && self.left_from(agent).is_some()
    }

    /// What left an agent behind, whether it is listed there or not.
    fn left_from<'a>(&self, agent: &'a UiAgent) -> Option<Left<'a>> {
        let lead = || agent.former_lead.as_deref().map(Left::Lead);
        self.left_by(agent).map(Left::Mission).or_else(lead)
    }

    /// Whether `child` is drawn under `parent`, which its record names: what a
    /// closed mission left is under that mission instead.
    pub(crate) fn hangs(&self, child: &UiAgent, parent: &UiAgent) -> bool {
        child.parent.as_deref() == Some(&parent.session_id)
            && self
                .left_under(child)
                .is_none_or(|from| self.left_from(parent) == Some(from))
    }

    /// The closed mission that left an agent. Closing takes the record of its
    /// coordinator back: that session is known by the branch of the mission.
    pub(crate) fn left_by<'a>(&self, agent: &'a UiAgent) -> Option<&'a str> {
        if agent.left_by.is_some() {
            return agent.left_by.as_deref();
        }
        if agent.alive || agent.place != Place::Own || agent.launch.is_some() {
            return None;
        }
        let name = agent.branch.as_deref()?.strip_prefix("mission/")?;
        volee_proto::mission::resumed(&self.snapshot, name).then_some(name)
    }

    /// Whether the closed missions are listed, not only counted. The selection
    /// never goes out of sight, nor what the filter found.
    pub(crate) fn closed_unfolded(&self) -> bool {
        self.closed_open
            || self.show_hidden
            || self
                .selected_agent()
                .is_some_and(|a| self.left_under(a).is_some())
            || !self.filter.is_empty()
                && self.closed_missions().iter().any(|m| !m.agents.is_empty())
    }

    /// Folds the closed missions, or unfolds them. The selection goes to their
    /// line when it was inside.
    pub(crate) fn open_closed(&mut self, open: bool) {
        self.closed_open = open;
        if !open
            && self
                .selected_agent()
                .is_some_and(|a| self.left_under(a).is_some())
        {
            self.selected = Some(CLOSED.to_owned());
        }
    }

    /// How many ended sessions and how many old subagents `.` would add.
    pub(crate) fn hidden_parts(&self) -> (usize, usize) {
        if self.show_hidden {
            return (0, 0);
        }
        self.snapshot
            .agents
            .iter()
            .fold((0, 0), |(ended, old), agent| {
                (
                    ended + usize::from(self.own_status(agent) == Status::Gone && !agent.kept),
                    old + agent.drones.len() - crate::tree::drones(self, agent).len(),
                )
            })
    }

    /// How many agents and subagents `.` would add.
    pub(crate) fn hidden(&self) -> usize {
        let (ended, old) = self.hidden_parts();
        ended + old
    }

    /// The listed agents, the most urgent first, then the one that has been
    /// so the longest among those that wait, else the newest change.
    pub(crate) fn urgent(&self) -> Vec<&UiAgent> {
        self.by_urgency(|agent| self.shown(agent))
    }

    fn by_urgency(&self, keep: impl Fn(&UiAgent) -> bool) -> Vec<&UiAgent> {
        let agents = self.snapshot.agents.iter();
        let mut agents: Vec<&UiAgent> = agents.filter(|agent| keep(agent)).collect();
        agents.sort_by_cached_key(|agent| self.urgency(agent));
        agents
    }

    /// What the person is wanted for by the agent or one under it: 0 when one is
    /// blocked, 1 for an opinion, 2 for neither (ADR 0072).
    pub(crate) fn wanted(&self, agent: &UiAgent) -> u8 {
        if self.calls(agent) {
            0
        } else if self.seeks_opinion(agent) {
            1
        } else {
            2
        }
    }

    /// The place of an agent among others: the smallest is the most urgent. An
    /// opinion comes after what is blocked, before what is to read.
    pub(crate) fn urgency(&self, agent: &UiAgent) -> impl Ord + use<> {
        let status = self.status(agent);
        let since = agent.since.unwrap_or(0);
        let order = if status.waits_for_you() {
            since
        } else {
            -since
        };
        let after = !status.waits_for_you();
        (
            after,
            after && self.opinion_of(agent).is_none(),
            status.rank(),
            order,
            Self::name(agent),
            agent.session_id.clone(),
        )
    }

    /// The section of the rail an agent is in, if it has a line there.
    pub(crate) fn section_of(&self, agent: &UiAgent) -> Option<Section> {
        // Under its mission, with the closed ones, or under the other coordinator.
        if self.left_under(agent).is_some() || self.second(agent) {
            return None;
        }
        if self.mission_shown(agent).is_some() {
            return Some(Section::Missions);
        }
        // Listed even under the lead that has them, as the missions are.
        if agent.outside_missions() {
            return Some(Section::Before);
        }
        Section::of(agent, crate::tree::parent_of(self, agent).is_none())
    }

    /// The sessions with no role: on their own, and nobody said so.
    pub(crate) fn without_role(&self) -> Vec<&UiAgent> {
        self.snapshot
            .agents
            .iter()
            .filter(|a| a.alive && a.place == Place::Own && a.role_source.is_none())
            .collect()
    }

    /// The listed agents of a section of the rail, by name. A filter keeps who is
    /// above those it shows, as in the tree.
    pub(crate) fn section(&self, section: Section) -> Vec<&UiAgent> {
        let mut agents: Vec<&UiAgent> = self
            .snapshot
            .agents
            .iter()
            .filter(|a| self.section_of(a) == Some(section) && self.stands(a))
            .collect();
        if section == Section::Leads {
            // As they were launched: the order of their tabs.
            agents.sort_by_cached_key(|a| crate::tabs::as_launched(a));
        } else {
            agents.sort_by_key(|a| (Self::name(a), a.session_id.clone()));
        }
        agents
    }

    /// Who waits for the person, then whose work is finished and unread, for the
    /// top line and Messages. The filter of the tree hides none of them. Whoever
    /// has an answer given here waits no more, unless it is taken back or lost.
    /// On purpose, this is not what the tree says: here is what is left for the
    /// person to do, there the state of an agent, which is held until it leaves.
    pub(crate) fn column(&self) -> (Vec<&UiAgent>, Vec<&UiAgent>) {
        let urgent = self.by_urgency(|agent| self.listed(agent));
        (
            urgent
                .iter()
                .copied()
                .filter(|a| self.status(a).waits_for_you())
                .filter(|a| !self.just_settled(&a.session_id))
                .collect(),
            urgent
                .iter()
                .copied()
                .filter(|a| self.own_status(a).is_to_read())
                .collect(),
        )
    }

    fn rail_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        for section in Section::ALL {
            let closed = self.closed_missions();
            let agents = self.section(section);
            if agents.is_empty() && (section != Section::Missions || closed.is_empty()) {
                continue;
            }
            // Its heading is a line like another: a folded section is reached again.
            ids.push(section.id().to_owned());
            if self.folded.contains(&section) {
                continue;
            }
            ids.extend(agents.iter().map(|a| a.session_id.clone()));
            if section == Section::Missions && !closed.is_empty() {
                ids.push(CLOSED.to_owned());
                if self.closed_unfolded() {
                    let agents = closed.iter().flat_map(|m| &m.agents);
                    ids.extend(agents.map(|a| a.session_id.clone()));
                }
            }
        }
        ids
    }

    /// The ids the arrows walk in the zone that has them.
    fn walked(&self) -> Vec<String> {
        match (&self.overlay, self.zone) {
            (Some(Overlay::Rail), _) | (_, Zone::Rail) => self.rail_ids(),
            _ => match (self.drawer(), self.shape) {
                (None, Shape::List) => crate::rows::all(self)
                    .into_iter()
                    .filter(|item| !item.context)
                    .map(|item| item.id)
                    .collect(),
                (Some(Drawer::Messages | Drawer::ToReview), _) => self.requests(),
                (None, Shape::Tree) => self.on_the_canvas(),
                _ => Vec::new(),
            },
        }
    }

    /// The rows after the selected one, then those before it from the nearest.
    fn around(&self) -> Vec<String> {
        let mut rows = self.walked();
        let selected = |rows: &[String]| {
            rows.iter()
                .position(|id| Some(id) == self.selected.as_ref())
        };
        let at = selected(&rows).or_else(|| {
            // A view that does not show it.
            rows = self.urgent().iter().map(|a| a.session_id.clone()).collect();
            selected(&rows)
        });
        let Some(at) = at else {
            return Vec::new();
        };
        let mut around = rows.split_off(at);
        around.remove(0);
        around.extend(rows.into_iter().rev());
        around
    }

    fn step(&mut self, by: isize) {
        let ids = self.walked();
        let Some(last) = ids.len().checked_sub(1) else {
            return;
        };
        let at = ids.iter().position(|id| Some(id) == self.selected.as_ref());
        let next = at.map_or(0, |at| at.saturating_add_signed(by).min(last));
        self.selected = Some(ids[next].clone());
    }

    fn jump(&mut self, to_last: bool) {
        let ids = self.walked();
        let found = if to_last { ids.last() } else { ids.first() };
        if let Some(id) = found {
            self.selected = Some(id.clone());
        }
    }

    fn arrow(&mut self, key: KeyCode) {
        let on_rail = self.zone == Zone::Rail || self.overlay == Some(Overlay::Rail);
        let tree = self.uncovered(Shape::Tree) && self.zone == Zone::View && !on_rail;
        let all = self.uncovered(Shape::List) && self.zone == Zone::View && !on_rail;
        if tree {
            return self.walk(match key {
                KeyCode::Up => Way::Up,
                KeyCode::Down => Way::Down,
                KeyCode::Left => Way::Left,
                _ => Way::Right,
            });
        }
        match key {
            KeyCode::Up => self.step(-1),
            KeyCode::Down => self.step(1),
            KeyCode::Left | KeyCode::Right
                if on_rail
                    && (self.selected.as_deref() == Some(CLOSED)
                        || self
                            .selected_agent()
                            .is_some_and(|a| self.left_under(a).is_some())) =>
            {
                self.open_closed(key == KeyCode::Right);
            }
            KeyCode::Left | KeyCode::Right if on_rail => {
                let Some(section) = self.rail_section() else {
                    return;
                };
                self.fold_section(section, key == KeyCode::Left);
            }
            KeyCode::Left if all => self.fold(),
            KeyCode::Right if all => self.unfold(),
            _ => {}
        }
    }

    /// The section of the rail the selection is in, or on the heading of.
    fn rail_section(&self) -> Option<Section> {
        let headed = self.selected.as_deref().and_then(Section::headed);
        headed.or_else(|| self.selected_agent().and_then(|a| self.section_of(a)))
    }

    /// Whether the heading of a section of the rail is selected.
    pub(crate) fn on_a_section(&self) -> bool {
        let headed = self.selected.as_deref().and_then(Section::headed);
        headed.is_some_and(|section| self.rail_ids().iter().any(|id| id == section.id()))
    }

    /// Folds a section of the rail or opens it. Folded, the selection goes to its
    /// heading when it was inside: it is never on a line out of sight.
    pub(crate) fn fold_section(&mut self, section: Section, fold: bool) {
        if fold {
            let inside = self.selected_agent().and_then(|a| self.section_of(a)) == Some(section);
            self.folded.insert(section);
            if inside {
                self.selected = Some(section.id().to_owned());
            }
        } else {
            self.folded.remove(&section);
        }
    }

    /// The same from Enter or a click on the heading: the other way.
    pub(crate) fn turn_section(&mut self, section: Section) {
        let folded = self.folded.contains(&section);
        self.selected = Some(section.id().to_owned());
        self.fold_section(section, !folded);
    }

    /// Whether the rail is on screen, for the keys to go to.
    fn has_rail(&self) -> bool {
        self.width >= crate::draw::NARROW && self.drawer().is_none()
    }

    fn zones(&self) -> Vec<Zone> {
        let mut zones = Vec::new();
        if self.has_rail() {
            zones.push(Zone::Rail);
        }
        zones.push(Zone::View);
        zones
    }

    fn next_zone(&mut self, by: isize) {
        let zones = self.zones();
        let at = zones.iter().position(|z| *z == self.zone).unwrap_or(0);
        let len = zones.len().cast_signed();
        let next = (at.cast_signed() + by).rem_euclid(len).cast_unsigned();
        self.zone = zones[next];
        if !self
            .walked()
            .iter()
            .any(|id| Some(id) == self.selected.as_ref())
        {
            self.jump(false);
        }
    }

    /// `p` and `shift+enter`: go to the agent in the multiplexer volee runs in,
    /// to its pane or else to a tab of its own, where that applies, and
    /// otherwise find out why not, to say it.
    pub(crate) fn go_there(&mut self) -> Option<Effect> {
        let why = match self.can_press(Do::There) {
            Ok(()) => return Some(Effect::See(self.selected.clone()?)),
            Err(why) => why,
        };
        // The look knows more than the last one said: it goes there, or says
        // which pane it is.
        if matches!(self.connection, Connection::Online) && self.selected_agent().is_some() {
            return Some(Effect::Where(self.selected.clone()?));
        }
        self.say(why);
        None
    }

    /// The dialog of `+`, on the selection's repository.
    fn new_form(&self) -> Form {
        // Read again at each opening: a repository added while volee runs
        // (`volee repos add`) is offered at once.
        let mut repos = offered(
            self.host.as_ref().map(|host| host.repositories()),
            &self.launching.repos,
        );
        // Without a configured repository, the directories of the agents'
        // own checkouts are offered.
        if repos.is_empty() {
            for agent in &self.snapshot.agents {
                let repo = Repo::at(&agent.cwd);
                if agent.repo.as_ref() == Some(&repo.name) && !repos.contains(&repo) {
                    repos.push(repo);
                }
            }
        }
        let of = |place: Place| {
            self.snapshot
                .agents
                .iter()
                .filter(move |a| a.place == place && a.alive)
        };
        let parents = Parents {
            missions: of(Place::Mission)
                .filter_map(|a| Some((a.mission.clone()?, a.session_id.clone())))
                .collect(),
            leads: of(Place::Lead)
                .map(|a| (Self::name(a), a.session_id.clone()))
                .collect(),
        };
        // Only the repository the selected card is in; nothing is guessed.
        let repo = self.selected_agent().and_then(|agent| {
            let name = agent.repo.clone()?;
            repos
                .iter()
                .find(|r| r.name == name)
                .or_else(|| repos.iter().find(|r| agent.cwd.starts_with(&r.path)))
                .map(|r| r.name.clone())
        });
        let home = self.launching.env.get("HOME").cloned().unwrap_or_default();
        let mut form = Form::new(
            repos,
            parents,
            repo.as_deref(),
            Path::new(&home),
            &self.launching.here,
            self.launching.models.clone(),
        );
        form.set_around(launch::advice::Around::of(&self.snapshot));
        form
    }

    /// Opens the window that links the selected session.
    fn open_link(&mut self) {
        let Some(agent) = self.selected_agent().filter(|a| self.stands(a)) else {
            return;
        };
        let there = if agent.background {
            "background".to_owned()
        } else {
            self.panes
                .get(&agent.session_id)
                .map_or("a terminal", |m| m)
                .to_owned()
        };
        let form = crate::link::LinkForm::new(agent, &self.snapshot, &there);
        self.overlay = Some(Overlay::Link(Box::new(form)));
    }

    /// A key of the menu: a letter goes down a group or does the action,
    /// backspace goes up, `esc` closes.
    fn leader_key(&mut self, mut path: Vec<char>, code: KeyCode) -> Option<Effect> {
        use crate::leader::Act;
        match code {
            KeyCode::Esc => self.overlay = None,
            KeyCode::Backspace => {
                if path.pop().is_some() {
                    self.overlay = Some(Overlay::Leader(path));
                } else {
                    self.overlay = None;
                }
            }
            KeyCode::Char(key) => {
                let found = crate::leader::at(&path)?.iter().find(|e| e.key == key)?;
                match found.to {
                    // A group with nothing to do now says why, as its first
                    // line would.
                    crate::leader::To::Group(_) if found.offered(self).is_err() => {
                        self.overlay = None;
                        self.say(found.offered(self).err()?);
                    }
                    crate::leader::To::Group(_) => {
                        path.push(key);
                        self.overlay = Some(Overlay::Leader(path));
                    }
                    crate::leader::To::Do(act) => {
                        self.overlay = None;
                        // The session it would act on just took the place of
                        // the one the menu was opened for.
                        if self.guarded() && act.on_the_selection() {
                            self.dropped("key");
                            if matches!(act, Act::Write | Act::Work('f') | Act::Rename) {
                                self.hold_what_follows();
                            }
                            return None;
                        }
                        return self.leader_do(act);
                    }
                }
            }
            _ => {}
        }
        None
    }

    /// What an action of the menu does.
    fn leader_do(&mut self, act: crate::leader::Act) -> Option<Effect> {
        use crate::leader::Act;
        // Why a mission stays open takes more than a line: `close_key` says it.
        if act != Act::CloseMission
            && let Some(Err(why)) = act.needs().map(|what| self.can(what))
        {
            self.say(why);
            if matches!(act, Act::Write | Act::Work('f') | Act::Rename) {
                self.hold_the_sentence();
            }
            return None;
        }
        let new = |app: &mut Self, kind: launch::Kind| {
            let mut form = app.new_form();
            form.open_as(kind);
            app.overlay = Some(Overlay::New(Box::new(form)));
        };
        match act {
            Act::NewWorker => new(self, launch::Kind::Worker),
            Act::NewMission => new(self, launch::Kind::Mission),
            Act::NewLead => new(self, launch::Kind::Lead),
            Act::Link => self.open_link(),
            Act::Unlink => {
                let session = self.selected_agent()?.session_id.clone();
                return Some(Effect::Call(Call::Link(
                    session,
                    volee_proto::roles::Role::Alone,
                    None,
                )));
            }
            Act::TellRole => {
                let session = self.selected_agent()?.session_id.clone();
                return Some(Effect::Call(Call::TellRole(session)));
            }
            Act::Fresh => return self.fresh_key(),
            Act::SendReports => {
                let session = self.selected_agent()?.session_id.clone();
                return Some(Effect::Call(Call::SendReports(session)));
            }
            Act::SetAside => return self.ask_aside(),
            Act::Write => self.open_write(),
            Act::Again => self.open_again(),
            Act::CloseMission => return self.close_key(),
            Act::Rename => {
                if let Some(lead) = self.lead_to_name() {
                    let session = lead.session_id.clone();
                    self.ask_lead_name(&session);
                    return None;
                }
                let mission = self.selected_mission()?.to_owned();
                self.ask_name(&mission);
            }
            Act::Prepare => {
                let dir = self.acted_on()?.cwd.clone();
                return Some(self.open_project(dir, None));
            }
            Act::EndAgent => return self.end_key(),
            Act::Work(c) => return self.work_key(c),
            Act::Card => self.overlay = Some(Overlay::Card),
            Act::Setup => return self.open_setup(),
            Act::Settings => self.open_settings(),
            Act::Tune => return self.open_agent_settings(),
            Act::Theme => self.choose_theme(),
            Act::Sound => self.choose_sound(),
            Act::Birds => self.choose_wait(),
            Act::Demo => {
                return Some(Effect::Demo);
            }
            Act::Keys => {
                self.help_scroll = 0;
                self.overlay = Some(Overlay::Help);
            }
            Act::Open(drawer) => return self.open_drawer(drawer),
            Act::Turn => self.turn_over(),
            Act::Filter => self.open_sift(None),
            Act::Quit => return Some(Effect::Quit),
        }
        None
    }

    /// Opens the setup, which first looks at the machine.
    pub fn open_setup(&mut self) -> Option<Effect> {
        let home = self.host.as_ref()?.home();
        let (mut wizard, ask) = Wizard::new();
        wizard.home = home;
        self.setup = Some(Box::new(wizard));
        self.overlay = None;
        Some(Effect::Setup(ask))
    }

    /// The last screen of the setup, for a list that was written elsewhere.
    pub fn open_finish(&mut self) -> Option<Effect> {
        let home = self.host.as_ref()?.home();
        let (mut wizard, ask) = Wizard::finished();
        wizard.home = home;
        self.setup = Some(Box::new(wizard));
        self.overlay = None;
        Some(Effect::Setup(ask))
    }

    /// The connection to Claude Code is outdated: asks, once at start, whether
    /// to update it. Nothing is asked over another window or the setup; the
    /// question comes back at the next start.
    pub(crate) fn offer_update(&mut self, file: PathBuf) {
        if !self.hands_full() {
            self.overlay = Some(Overlay::Update(file));
        }
    }

    /// What the machine answered; ignored once the setup is closed.
    pub(crate) fn setup_said(&mut self, reply: SetupReply) -> Option<Effect> {
        self.setup.as_ref()?;
        let wizard = self.setup.as_mut()?;
        // The session was started in Claude Code's background: it opens in
        // volee's own terminal, and the setup goes on following it.
        let mut reply = reply;
        let attach = match &mut reply {
            SetupReply::Claude(Ok(launched)) | SetupReply::Lead(Ok(launched)) => {
                launched.attach.take()
            }
            _ => None,
        };
        if let SetupReply::Claude(Ok(_)) = &reply
            && let Some(attach) = &attach
        {
            wizard.reopen = Some(attach.clone());
        }
        if let SetupReply::Wrote(wrote) = &reply
            && wrote.contains(&(crate::setup::Task::Lazygit, Ok(())))
        {
            self.act.shown = crate::act::diff::Shown::Lazygit;
        }
        wizard.review =
            volee_proto::settings::find(&self.snapshot.settings, "review.auto").cloned();
        let practice = &self.snapshot.practice;
        wizard.ask_practice(
            practice.known && !practice.said.answered() && practice.said.unreadable.is_none(),
        );
        wizard.ask_language(self.snapshot.language.as_deref());
        // A setup that asks the language is the one place it is asked in this run.
        self.language_asked |= wizard.language.is_some();
        let next = wizard.take(reply);
        wizard.follow_theme(&mut self.look);
        match attach {
            Some(attach) => Some(self.open_terminal(attach, next)),
            None => next.map(Effect::Setup),
        }
    }

    /// Opens `attach` in volee's own terminal, over everything.
    pub(crate) fn open_terminal(
        &mut self,
        attach: crate::terminal::Attach,
        then: Option<Ask>,
    ) -> Effect {
        self.overlay = None;
        self.live = Some(crate::live::LiveView::own(
            attach.session.as_deref().unwrap_or_default(),
            &attach.name,
        ));
        Effect::Terminal(Box::new(attach), then)
    }

    fn close_setup(&mut self) {
        if let Some(mut wizard) = self.setup.take() {
            wizard.drop_theme(&mut self.look);
        }
    }

    fn setup_key(&mut self, key: KeyCode) -> Option<Effect> {
        let host = Arc::clone(self.host.as_ref()?);
        let wizard = self.setup.as_mut()?;
        let outcome = if wizard.step == Step::Theme && wizard.theme_key(key, &mut self.look) {
            Outcome::Stay
        } else {
            wizard.key(key, host.as_ref())
        };
        wizard.follow_theme(&mut self.look);
        match outcome {
            Outcome::Stay => None,
            Outcome::Close => {
                // Only a way through the setup, not a quit, marks it seen.
                host.mark_seen();
                self.close_setup();
                None
            }
            Outcome::Quit => Some(Effect::Quit),
            Outcome::Demo => Some(Effect::Demo),
            Outcome::Ask(ask) => Some(Effect::Setup(ask)),
            Outcome::Terminal(attach) => Some(self.open_terminal(attach, None)),
            Outcome::Reopen(attach) => Some(self.open_terminal(attach, Some(Ask::Follow))),
        }
    }

    /// The repository at `path`: the listed one, else one named after its
    /// directory.
    fn repository_at(&self, path: PathBuf) -> Repo {
        let listed = &self.launching.repos;
        listed
            .iter()
            .find(|r| r.path == path)
            .cloned()
            .unwrap_or_else(|| Repo {
                name: volee_config::repo_name(&path, |name| listed.iter().any(|r| r.name == name)),
                path,
            })
    }

    /// The main checkout of a typed path.
    fn main_checkout(&self, path: &Path) -> Result<PathBuf, String> {
        match &self.host {
            Some(host) => host.main_checkout(path),
            None => Ok(path.to_owned()),
        }
    }

    /// What the dialog asks the daemon of its subject, once the person paused.
    pub fn next_subject(&mut self) -> Option<Effect> {
        let now = self.now;
        let Some(Overlay::New(form)) = &mut self.overlay else {
            return None;
        };
        let question = form.next_question(now)?;
        Some(Effect::Call(Call::Judge(question)))
    }

    /// Whether that question is still to leave.
    pub(crate) fn subject_waits(&self) -> bool {
        matches!(&self.overlay, Some(Overlay::New(form)) if form.question_waits())
    }

    /// The answer to it: the launch goes on when Enter waited for it, and nothing was
    /// found.
    pub(crate) fn subject_judged(
        &mut self,
        question: volee_proto::subject::JudgeParams,
        judged: volee_proto::subject::Judged,
    ) -> Option<Effect> {
        let Some(Overlay::New(form)) = &mut self.overlay else {
            return None;
        };
        if form.judged(question, judged) {
            return self.form_key(KeyCode::Enter);
        }
        None
    }

    pub(crate) fn form_key(&mut self, key: KeyCode) -> Option<Effect> {
        let Some(Overlay::New(form)) = &mut self.overlay else {
            return None;
        };
        let asked = form.key(key);
        // What only the machine can say about a typed path.
        let typed = form.typed_path();
        let (by_path, kind) = (form.by_path(), form.kind);
        let main = match (&asked, typed) {
            (FormKey::AddPath, Some(path)) => Some(self.main_checkout(&path)),
            (FormKey::Launch, Some(path)) if by_path && kind == launch::Kind::Worker => {
                Some(self.main_checkout(&path))
            }
            (FormKey::Launch, Some(path)) if by_path && kind == launch::Kind::Lead => Some(
                path.is_dir()
                    .then(|| path.clone())
                    .ok_or_else(|| format!("{} is not a directory", path.display())),
            ),
            _ => None,
        };
        let main = main.map(|found| found.map(|path| self.repository_at(path)));
        let Some(Overlay::New(form)) = &mut self.overlay else {
            return None;
        };
        match asked {
            FormKey::Filling => None,
            FormKey::Cancel => {
                self.overlay = None;
                None
            }
            FormKey::AddPath => {
                match main {
                    Some(Ok(repo)) => form.add_repository(repo),
                    Some(Err(why)) => {
                        form.ask_path();
                        form.refuse(why);
                    }
                    None => form.refuse("type the path of a repository".to_owned()),
                }
                None
            }
            FormKey::Launch => {
                let mut request = form.request();
                request.subject = form.said_of_the_subject();
                match main {
                    Some(Ok(repo)) => {
                        if !request.remember.is_empty() {
                            request.remember = vec![repo.path.clone()];
                        }
                        request.repos = vec![repo];
                    }
                    Some(Err(why)) => {
                        form.refuse(why);
                        return None;
                    }
                    None => {}
                }
                // What would be refused stays in the dialog.
                if let Some(taken) = launch::taken(&request, &self.launching) {
                    form.refuse_name(taken);
                    return None;
                }
                if let Err(why) = launch::plan(&request, &self.launching, "…", Where::Background)
                {
                    form.refuse(why);
                    return None;
                }
                self.overlay = Some(Overlay::Told(Report::starting(
                    request.kind.word(),
                    &request.name,
                )));
                Some(Effect::Launch(Box::new(request)))
            }
        }
    }

    /// A key press.
    pub fn key(&mut self, key: KeyEvent) -> Option<Effect> {
        self.let_go();
        let effect = self.key_down(key);
        self.let_go();
        effect
    }

    fn key_down(&mut self, key: KeyEvent) -> Option<Effect> {
        if key.kind == KeyEventKind::Release {
            return None;
        }
        if self.drops(key) {
            return None;
        }
        if self.hasty(key) {
            return None;
        }
        let bare = self.nothing_over();
        let told = std::mem::take(&mut self.act.leaving);
        // The second one leaves: it does not only close what the first one said.
        if told && matches!(self.overlay, Some(Overlay::Told(_))) && key.code == KeyCode::Char('q')
        {
            self.overlay = None;
        }
        // Claude Code did not open: nothing was closed, so nothing starts again.
        let asked = self.live.is_some();
        let mut effect = self.take_key(key);
        if effect.is_none() && self.live.is_none() {
            effect = self.start_the_session_again(asked);
        }
        if effect == Some(Effect::Quit)
            && !told
            && let Some(undone) = self.undone()
        {
            self.act.leaving = true;
            self.told("still removing", &undone);
            effect = None;
        }
        // A window that opens or closes leaves the tree where the wheel put it.
        if bare && self.nothing_over() {
            self.zoom.turned = None;
        }
        self.note_confirm();
        self.carry_the_hold();
        effect
    }

    /// The person closed Claude Code, opened so that it could ask what it had to: the
    /// session of the setup starts again.
    fn start_the_session_again(&mut self, closed: bool) -> Option<Effect> {
        let wizard = self.setup.as_mut()?;
        if !std::mem::take(&mut wizard.asking) || !closed {
            return None;
        }
        wizard.busy = true;
        wizard.note = Some("Starting the session again…".to_owned());
        Some(Effect::Setup(Ask::Claude))
    }

    /// What quitting now would leave undone: the interface asks for it one after
    /// the other, and nobody goes on once it is closed.
    fn undone(&self) -> Option<String> {
        let trees = |n: usize| if n == 1 { "worktree" } else { "worktrees" };
        let of =
            |n: usize, what: &str| (n > 0).then(|| format!("{n} {} still to {what}.", trees(n)));
        let tidying = self
            .act
            .tidying
            .as_ref()
            .map_or(0, crate::act::trees::Tidying::left);
        let cleaning = self
            .act
            .cleaning
            .as_ref()
            .map_or(0, crate::act::builds::Cleaning::left);
        let whose = if cleaning == 1 { "its" } else { "their" };
        let builds = format!("free of {whose} builds");
        let left: Vec<String> = [of(tidying, "remove"), of(cleaning, &builds)]
            .into_iter()
            .flatten()
            .collect();
        (!left.is_empty()).then(|| {
            format!(
                "{}\nThe one being removed goes on; the others stay as they are.\nPress the \
                 same key again to quit, esc to stay.",
                left.join("\n")
            )
        })
    }

    /// A key that nothing holds.
    fn take_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if self.popup.is_some() {
            return self.popup_key(key);
        }
        if self.late_for_the_popup() && self.drops_late(key) {
            return None;
        }
        if self.asks.is_some() {
            let effect = self.asks_key(key);
            self.arm();
            return self.played(effect);
        }
        if self.late_for_the_asks(Some(key)) && self.drops_late(key) {
            return None;
        }
        let effect = if self.live.is_some() {
            if self.overlay.is_some() {
                self.over_the_view(key)
            } else {
                self.live_key(key)
            }
        } else {
            if self.now >= self.note_until {
                self.note = None;
            }
            // `shift+enter` is `p` wherever `enter` opens the agent.
            let there = key.code == KeyCode::Enter
                && key.modifiers.contains(KeyModifiers::SHIFT)
                && self.on_an_agent();
            let under = self.under_a_window();
            let effect = self.press(if there {
                KeyEvent::new(KeyCode::Char('p'), KeyModifiers::NONE)
            } else {
                key
            });
            if key.code == KeyCode::Char('q') && under && !self.under_a_window() {
                self.closed_by_a_key();
            }
            self.settle_zoom();
            self.leave_words();
            self.arm();
            self.played(effect)
        };
        self.catch_up();
        effect
    }

    /// Whether something is over the tree and its windows, and has the keys.
    fn under_a_window(&self) -> bool {
        self.overlay.is_some() || self.act.mode != crate::act::Mode::None
    }

    /// Whether the keys are those of an agent: no window, no text to type.
    fn on_an_agent(&self) -> bool {
        self.setup.is_none()
            && self.overlay.is_none()
            && !self.filtering
            && matches!(
                self.act.mode,
                crate::act::Mode::None | crate::act::Mode::Work(_)
            )
    }

    // One key per line, read from top to bottom.
    #[allow(clippy::too_many_lines)]
    fn press(&mut self, key: KeyEvent) -> Option<Effect> {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        if control && key.code == KeyCode::Char('c') {
            return Some(Effect::Quit);
        }
        if control
            && key.code == KeyCode::Char('o')
            && let Some(Overlay::New(form)) = &mut self.overlay
        {
            form.whole = !form.whole && !form.hides_the_command();
            return None;
        }
        // No field takes it, and no multiplexer: `ctrl+b` is the prefix of three.
        if control
            && key.code == KeyCode::Char('n')
            && let Some(Overlay::New(form)) = &mut self.overlay
            && form.turn_apart()
        {
            return None;
        }
        // The explanation of a review has one: ctrl+x stops its writing.
        let explaining = self.overlay == Some(Overlay::Review) && self.review.explaining();
        if control
            && !explaining
            && (self.filtering || self.overlay.is_some() || self.setup.is_some())
        {
            return None;
        }
        if self.setup.is_some() && self.overlay.is_none() {
            return self.setup_key(key.code);
        }
        if self.filtering {
            self.sift_key(key.code);
            return None;
        }
        if let Some(Overlay::Diff(choice)) = self.overlay.clone() {
            return self.diff_key(*choice, key.code);
        }
        if matches!(self.overlay, Some(Overlay::Update(_))) {
            return match key.code {
                // Only the person's Enter writes the settings of Claude Code.
                KeyCode::Enter => {
                    self.overlay = None;
                    Some(Effect::UpdateConnection)
                }
                KeyCode::Char('n') => {
                    self.overlay = None;
                    Some(Effect::KeepConnection)
                }
                // Later: asked again at the next start.
                KeyCode::Esc => {
                    self.overlay = None;
                    None
                }
                _ => None,
            };
        }
        if let Some(Overlay::Themes(picker)) = self.overlay.clone() {
            return self.picker_key(picker, key.code);
        }
        if let Some(Overlay::Sound(window)) = self.overlay.clone() {
            return self.sound_key(window, key.code);
        }
        if let Some(Overlay::Settings(window)) = self.overlay.clone() {
            return self.settings_key(window, key.code);
        }
        if let Some(Overlay::AgentSettings(window)) = self.overlay.clone() {
            return self.agent_settings_key(*window, key.code);
        }
        if let Some(Overlay::Practice(window)) = self.overlay.clone() {
            return self.practice_key(window, key.code);
        }
        if let Some(Overlay::PracticeQuestion(question)) = self.overlay {
            return self.practice_question_key(question, key.code);
        }
        if let Some(Overlay::LanguageQuestion(question)) = self.overlay.clone() {
            return self.language_question_key(question, key.code);
        }
        if let Some(Overlay::Advice(advice)) = self.overlay.clone() {
            return self.advice_key(advice, key.code);
        }
        if let Some(Overlay::Wait(window)) = self.overlay {
            return self.wait_key(window, key.code);
        }
        if self.overlay == Some(Overlay::Output) {
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            return self.output_key(key.code, ctrl);
        }
        if self.overlay == Some(Overlay::Review) {
            return self.review_key(key);
        }
        if matches!(self.overlay, Some(Overlay::New(_))) {
            return self.form_key(key.code);
        }
        if let Some(Overlay::Leader(path)) = self.overlay.clone() {
            return self.leader_key(path, key.code);
        }
        if let Some(Overlay::Link(form)) = &mut self.overlay {
            return match form.key(key.code) {
                crate::link::LinkKey::Open => None,
                crate::link::LinkKey::Cancel => {
                    self.overlay = None;
                    None
                }
                crate::link::LinkKey::Tell => {
                    let session = form.session.clone();
                    self.overlay = None;
                    Some(Effect::Call(Call::TellRole(session)))
                }
                crate::link::LinkKey::Link(role) => {
                    let session = form.session.clone();
                    self.overlay = None;
                    // A session the person names has no brief: the text of its
                    // role goes once with its notice (ADR 0078).
                    let told = launch::role_text(&role, &self.launching);
                    Some(Effect::Call(Call::Link(session, role, told)))
                }
            };
        }
        if let Some(yes) = self.fresh_yes(key) {
            return Some(yes);
        }
        // A window that only reports a result gives way to the next key, and
        // that key does what it always does, but `esc` and `q`, which close it.
        if matches!(self.overlay, Some(Overlay::Told(_))) {
            self.overlay = None;
            if key.code == KeyCode::Char('q') {
                self.closed_by_a_key();
                return None;
            }
            if key.code == KeyCode::Esc {
                return None;
            }
        }
        if let Some(overlay) = &self.overlay {
            let rail = *overlay == Overlay::Rail;
            match key.code {
                KeyCode::Esc => self.overlay = None,
                KeyCode::Char('q') => {
                    self.overlay = None;
                    self.closed_by_a_key();
                }
                KeyCode::Down | KeyCode::Char('j') if *overlay == Overlay::Help => {
                    self.help_scroll += 1;
                }
                KeyCode::Up | KeyCode::Char('k') if *overlay == Overlay::Help => {
                    self.help_scroll = self.help_scroll.saturating_sub(1);
                }
                KeyCode::Up | KeyCode::Char('k') if rail => self.arrow(KeyCode::Up),
                KeyCode::Down | KeyCode::Char('j') if rail => self.arrow(KeyCode::Down),
                KeyCode::Left | KeyCode::Char('h') if rail => self.arrow(KeyCode::Left),
                KeyCode::Right | KeyCode::Char('l') if rail => self.arrow(KeyCode::Right),
                KeyCode::Enter if rail && self.selected.as_deref() == Some(CLOSED) => {
                    self.open_closed(!self.closed_open);
                }
                KeyCode::Enter if rail && self.on_a_section() => {
                    if let Some(section) = self.rail_section() {
                        self.turn_section(section);
                    }
                }
                KeyCode::Tab | KeyCode::Enter if rail => self.overlay = None,
                // Any other key closes a window that only says something.
                _ if !rail => self.overlay = None,
                _ => {}
            }
            return None;
        }
        if self.aviary.on {
            return self.aviary_key(key);
        }
        if let Some(effect) = self.everywhere(key) {
            return effect;
        }
        if let Some(effect) = self.act_key(key) {
            return effect;
        }
        if control {
            return None;
        }
        match key.code {
            KeyCode::Char('q') if self.drawer().is_some() => self.close_drawer(),
            // The `q` that closed a window, pressed twice, leaves nothing.
            KeyCode::Char('q') if self.closed_a_moment_ago() => {}
            KeyCode::Char('q') => return Some(Effect::Quit),
            code if crate::gestures::HELP.is(code) => {
                self.help_scroll = 0;
                self.overlay = Some(Overlay::Help);
            }
            KeyCode::Char('b') => return self.open_birds(),
            KeyCode::Char(crate::settings::practice::advice::KEY) => self.open_advice(),
            KeyCode::Char(crate::held::KEY) => return self.let_held_go(),
            KeyCode::Char('A') => match self.can_press(Do::Again) {
                Ok(()) => self.open_again(),
                Err(why) => self.say(why),
            },
            KeyCode::Char(' ') => self.overlay = Some(Overlay::Leader(Vec::new())),
            code if crate::gestures::SETTINGS.is(code) => self.open_settings(),
            code if crate::gestures::TUNE.is(code) => return self.tune_key(),
            code if crate::gestures::LINK.is(code) => match self.can_press(Do::Link) {
                Ok(()) => self.open_link(),
                Err(why) => self.say(why),
            },
            KeyCode::Char('o') => match self.can_press(Do::Open) {
                Ok(()) => self.overlay = Some(Overlay::Card),
                Err(why) => self.say(why),
            },
            // The tab of that number, in the tree that has tabs.
            KeyCode::Char(digit @ '1'..='9') if self.uncovered(Shape::Tree) && self.has_tabs() => {
                self.number_tab(digit.to_digit(10).map_or(0, |n| n as usize));
            }
            KeyCode::Char('0'..='9') => {
                let in_a_list = matches!(
                    self.drawer(),
                    Some(Drawer::Journal | Drawer::Worktrees | Drawer::History)
                );
                self.say(if in_a_list { IN_A_LIST } else { DIGIT }.to_owned());
            }
            code if crate::gestures::NEXT_TAB.is(code) || crate::gestures::TAB_BEFORE.is(code) => {
                match self.can_press(Do::Tab) {
                    Ok(()) => self.step_tab(crate::gestures::NEXT_TAB.is(code)),
                    Err(why) => self.say(why),
                }
            }
            KeyCode::Char('v') if self.drawer().is_none() => self.turn_over(),
            KeyCode::Up | KeyCode::Char('k') => self.arrow(KeyCode::Up),
            KeyCode::Down | KeyCode::Char('j') => self.arrow(KeyCode::Down),
            KeyCode::Left | KeyCode::Char('h') => self.arrow(KeyCode::Left),
            KeyCode::Right | KeyCode::Char('l') => self.arrow(KeyCode::Right),
            KeyCode::Char('+' | '=') => match self.can_press(Do::ZoomIn) {
                Ok(()) => self.zoom_in(),
                Err(why) => self.say(why),
            },
            KeyCode::Char('-' | '_') => match self.can_press(Do::ZoomOut) {
                Ok(()) => self.zoom_out(),
                Err(why) => self.say(why),
            },
            KeyCode::Char('g') => self.jump(false),
            KeyCode::Char('G') => self.jump(true),
            // Under 100 columns the rail is a panel: `tab` opens it.
            KeyCode::Tab | KeyCode::BackTab if self.drawer().is_none() && !self.has_rail() => {
                self.overlay = Some(Overlay::Rail);
            }
            KeyCode::Tab => self.next_zone(1),
            KeyCode::BackTab => self.next_zone(-1),
            KeyCode::Char('.') => match self.can_press(Do::Hidden) {
                Ok(()) => {
                    let why = self.unhides_nothing();
                    self.show_hidden = !self.show_hidden;
                    if let Some(why) = why {
                        self.say(why);
                    }
                }
                Err(why) => self.say(why),
            },
            KeyCode::Char('s') => match self.can_press(Do::Sort) {
                Ok(()) => self.sort_next(),
                Err(why) => self.say(why),
            },
            // Never refused, whatever the list: what follows is a text, and
            // its letters would act as keys.
            KeyCode::Char('/') if self.drawer().is_none() => self.open_sift(None),
            KeyCode::Char('/') => {
                self.say("The filter is that of the tree: esc goes back to it.".to_owned());
                self.hold_the_sentence();
            }
            KeyCode::Esc if self.drawer().is_some() => self.close_drawer(),
            KeyCode::Esc => {
                if !self.filter.is_empty() {
                    self.filter.clear();
                } else if self.uncovered(Shape::Tree) && !self.zoom.on.is_empty() {
                    self.zoom_out();
                } else {
                    self.zone = Zone::View;
                }
            }
            KeyCode::Enter if self.uncovered(Shape::List) && self.on_a_heading() => {
                self.toggle_heading();
            }
            KeyCode::Enter if self.selected.as_deref() == Some(CLOSED) => {
                self.open_closed(!self.closed_open);
            }
            KeyCode::Enter if self.zone == Zone::Rail && self.on_a_section() => {
                if let Some(section) = self.rail_section() {
                    self.turn_section(section);
                }
            }
            KeyCode::Enter => match self.can_press(Do::View) {
                Ok(()) => {
                    let id = self.selected_agent()?.session_id.clone();
                    return self.view_agent(id, crate::live::ViewMode::Normal);
                }
                Err(why) => {
                    self.say(why);
                    self.hold_the_sentence();
                }
            },
            KeyCode::Char('i') => match self.can_press(Do::View) {
                Ok(()) => {
                    let id = self.selected_agent()?.session_id.clone();
                    return self.write_to(id);
                }
                Err(why) => {
                    self.say(why);
                    // What follows was for the agent, however slowly it is typed.
                    self.hold_the_sentence();
                }
            },
            KeyCode::Char('p') => return self.go_there(),
            _ => {}
        }
        None
    }

    /// A click selects, the wheel moves; in the view, the wheel goes to the
    /// agent.
    fn hit(&self, at: Position) -> Pressed {
        let row = self.hits.iter().rev().find(|(r, _)| r.contains(at));
        Pressed {
            at,
            click: self.inbox_hit(at),
            row: row.map(|(_, id)| id.clone()),
            press: self.press_at(at),
        }
    }

    /// The left button went down: a click is known when it is up.
    pub(crate) fn pressed(&mut self, mouse: MouseEvent) {
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            self.pressed = Some(self.hit(Position::new(mouse.column, mouse.row)));
        }
    }

    pub fn mouse(&mut self, mouse: MouseEvent) -> Option<Effect> {
        self.let_go();
        let effect = self.mouse_moved(mouse);
        self.let_go();
        effect
    }

    fn mouse_moved(&mut self, mouse: MouseEvent) -> Option<Effect> {
        let pressed = self.pressed.take();
        if self.popup.is_some() {
            return self.popup_mouse(mouse);
        }
        if self.asks.is_some() {
            let effect = self.asks_mouse(mouse);
            self.arm();
            return self.played(effect);
        }
        // Over the tree or over a conversation: the review takes the mouse.
        if self.overlay == Some(Overlay::Review) {
            let effect = self.review_mouse(mouse);
            return self.played(effect);
        }
        if self.live.is_some() {
            return self.live_mouse(mouse);
        }
        if self.birds_shown() {
            self.aviary_mouse(mouse);
            return None;
        }
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.ends_the_word();
                let at = Position::new(mouse.column, mouse.row);
                let pressed = pressed.filter(|pressed| pressed.at == at);
                let Pressed {
                    click, row, press, ..
                } = pressed.unwrap_or_else(|| self.hit(at));
                if let Some(effect) = click.and_then(|click| self.inbox_click(click)) {
                    self.arm();
                    let effect = self.played(effect);
                    self.carry_the_hold();
                    return effect;
                }
                if let Some(press) = press {
                    let effect = self.do_press(press);
                    // As a key: nothing of the demo reaches the daemon.
                    return self.played(effect);
                }
                // Gone since, it is not chosen, nor what took its place.
                if let Some(section) = row.as_deref().and_then(Section::headed) {
                    // The heading of a section of the rail: its triangle and its name.
                    if self.has_rail() {
                        self.zone = Zone::Rail;
                    }
                    self.turn_section(section);
                } else if let Some((session, id)) = row.as_deref().and_then(crate::output::line_of)
                {
                    // A line about something an agent launched: what it writes.
                    self.selected = Some(session.to_owned());
                    let effect = self.open_output(Some(id));
                    return self.played(effect);
                } else if let Some(id) = row.filter(|id| self.hits.iter().any(|(_, on)| on == id)) {
                    self.selected = Some(id);
                    self.zoom.turned = None;
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let down = mouse.kind == MouseEventKind::ScrollDown;
                if self.filtering {
                    self.sift_key(if down { KeyCode::Down } else { KeyCode::Up });
                    return None;
                }
                if self.list_wheel(down) || self.wheel(down) {
                    return None;
                }
                if self.uncovered(Shape::Tree) {
                    self.turn_tree(down);
                } else if self.uncovered(Shape::List) {
                    self.turn_list(down);
                } else {
                    self.step(if down { 1 } else { -1 });
                }
            }
            _ => {}
        }
        self.settle_zoom();
        self.arm();
        None
    }
}

/// The repositories the dialog offers: the ones just read, else the ones
/// known when volee started.
fn offered(read: Option<Vec<Repo>>, known: &[Repo]) -> Vec<Repo> {
    read.filter(|repos| !repos.is_empty())
        .unwrap_or_else(|| known.to_vec())
}

#[cfg(test)]
mod offered_tests {
    use super::*;

    #[test]
    fn a_repository_added_while_volee_runs_is_offered() {
        let old = Repo::at(Path::new("/code/alpha"));
        let new = Repo::at(Path::new("/code/beta"));
        let now = vec![old.clone(), new.clone()];
        assert_eq!(offered(Some(now.clone()), std::slice::from_ref(&old)), now);
        assert_eq!(
            offered(None, std::slice::from_ref(&old)),
            std::slice::from_ref(&old)
        );
        assert_eq!(offered(Some(Vec::new()), std::slice::from_ref(&old)), [old]);
    }
}
