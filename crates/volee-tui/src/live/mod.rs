//! The live view of an agent: its screen inside volee, the keys going to it.
//!
//! This module keeps what the view shows and what a key does in it. The
//! reading and the typing are `volee-live`'s, started by [`io`].

pub(crate) mod draw;
pub(crate) mod io;
mod unsent;

#[cfg(test)]
mod aside_tests;
#[cfg(test)]
mod tests;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::{Position, Rect};
use volee_core::chord::{Chord, ChordKey};
use volee_live::{Code, Frame, History, Input, Key, Update};
use volee_proto::tune::Progress;
use volee_proto::ui::{Snapshot, UiAgent};

use crate::app::{App, Connection, Effect, Overlay, Report};
use crate::can::Do;
use unsent::Unsent;

/// Where a view is in its life.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The pane is being found and reached; keys wait.
    Opening,
    /// The screen follows the pane and keys go to it.
    Live,
    /// The agent is no longer in front of its pane; why.
    Left(String),
    /// The pane closed.
    Gone(String),
    /// The multiplexer does not answer.
    Unreachable(String),
    /// It has no view, and the person was already writing to it; why.
    Elsewhere(String),
}

/// Whose keys are typed in a conversation, as in Vim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ViewMode {
    /// They are volee's: none goes to the agent.
    #[default]
    Normal,
    /// All go to the agent, but the one that leaves the mode.
    Insert,
}

/// What became of a conversation whose agent goes on in another session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Moved {
    /// It is not in front: nothing changed.
    NotInFront,
    /// The person writes in it, or did when its agent went away: it stays on the
    /// old session. `esc`, then `↵`, opens the new one.
    Written,
    /// It moved. The effect opens the new screen, which closes the old one.
    Opens(Effect),
}

/// How the last drawing placed the pane, for the wheel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    /// The screen cell of the first pane cell shown.
    pub(crate) at: (u16, u16),
    /// The first pane column shown.
    pub(crate) column: u16,
    /// The pane row of each line shown; a folded run has its first.
    pub(crate) rows: Vec<u16>,
    /// How many columns are shown.
    pub(crate) width: u16,
}

impl LiveView {
    /// Where another program's screen is on ours, while it is shown: what a
    /// theme must not color. Nothing once a window covers it.
    pub(crate) fn pane(&self) -> Rect {
        let height = match self.phase {
            Phase::Opening | Phase::Live => {
                u16::try_from(self.placed.rows.len()).unwrap_or(u16::MAX)
            }
            _ => 0,
        };
        let (x, y) = self.placed.at;
        Rect::new(x, y, self.placed.width, height)
    }
}

/// The view that is open.
#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)] // Each is a fact of its own.
pub(crate) struct LiveView {
    pub(crate) session: String,
    pub(crate) name: String,
    /// `Rex` or `tmux`, once the pane is found.
    pub(crate) multiplexer: &'static str,
    pub(crate) phase: Phase,
    pub(crate) mode: ViewMode,
    /// The key that opened it was pressed on its own: a letter that follows at
    /// once is meant for this view.
    fresh: bool,
    /// Something was typed for the agent before its screen was reached.
    waiting: bool,
    /// What was typed for it in INSERT and is not sent: what waits, then what
    /// is typed once it is gone.
    pub(crate) text: Unsent,
    /// The session its agent goes on in, elsewhere than on this screen.
    goes_on: Option<String>,
    /// The session its agent has now in the program shown, once a `/clear` gave
    /// it another one (ADR 0063). `session` stays the one it was opened by.
    became: Option<String>,
    /// Whether its agent was the selection when it was last listed: the session
    /// it goes on in may be known only after the one before left the list.
    chosen: bool,
    /// Whether the terminal is volee's own (ADR 0024): it is as big as the
    /// view, and closing the view closes it.
    pub(crate) own: bool,
    /// The size last told to the terminal shown.
    sized: Option<volee_live::Size>,
    /// The last screen read.
    pub(crate) frame: Option<Box<Frame>>,
    pub(crate) placed: Placed,
    /// The pane's cursor on this screen, set by the drawing.
    pub(crate) cursor: Option<(u16, u16)>,
    /// The window it is in, when it leaves some of the screen in sight.
    pub(crate) window: Option<Rect>,
    /// What is in sight around it.
    pub(crate) behind: Option<Box<draw::Behind>>,
}

impl LiveView {
    fn opening(session: &str, name: &str) -> Self {
        Self {
            session: session.to_owned(),
            name: name.to_owned(),
            multiplexer: "",
            phase: Phase::Opening,
            mode: ViewMode::Normal,
            fresh: false,
            waiting: false,
            text: Unsent::default(),
            goes_on: None,
            became: None,
            chosen: false,
            own: false,
            sized: None,
            frame: None,
            placed: Placed::default(),
            cursor: None,
            window: None,
            behind: None,
        }
    }

    /// The session of the agent in this program: what the daemon knows it by.
    pub(crate) fn agent_session(&self) -> &str {
        self.became.as_deref().unwrap_or(&self.session)
    }

    /// Whether its agent goes on in a program that is not on this screen.
    pub(crate) fn went_elsewhere(&self) -> bool {
        self.goes_on.is_some()
    }

    /// The view of a terminal of volee's own, for a session that may not be
    /// an agent of the daemon yet (`session` empty).
    pub(crate) fn own(session: &str, name: &str) -> Self {
        Self {
            multiplexer: "volee",
            own: true,
            ..Self::opening(session, name)
        }
    }

    /// Whether the pane is made as big as the view: a terminal of volee's
    /// own, a Rex pane (ADR 0026), or one that tuios or herdr shows by a
    /// command of its own (ADR 0037). tmux is not resized.
    pub(crate) fn takes_the_size(&self) -> bool {
        self.own || matches!(self.multiplexer, "Rex" | "tuios" | "herdr")
    }

    /// The view was asked for at `size`: a terminal of volee's own starts at it.
    pub(crate) fn started(&mut self, size: volee_live::Size) {
        self.sized = Some(size);
    }

    /// The size to tell the terminal, now that the view has room for `wanted`:
    /// nothing when it has it already, or takes none.
    pub(crate) fn new_size(&mut self, wanted: volee_live::Size) -> Option<volee_live::Size> {
        if !self.takes_the_size() || self.sized == Some(wanted) {
            return None;
        }
        self.sized = Some(wanted);
        self.sized
    }

    /// Whether the pane is there, or on its way.
    pub(crate) fn on(&self) -> bool {
        matches!(self.phase, Phase::Opening | Phase::Live)
    }

    /// Whether keys go to the pane.
    pub(crate) fn typing(&self) -> bool {
        self.on() && self.mode == ViewMode::Insert
    }

    /// Whether the agent went away while the person wrote to it: what they type
    /// is still that text, until they leave.
    pub(crate) fn bereft(&self) -> bool {
        !self.on() && self.mode == ViewMode::Insert
    }

    /// Whether keys were typed for the agent and never reached it.
    pub(crate) fn unsent(&self) -> bool {
        self.waiting && !self.on()
    }

    /// Whether leaving it now loses what was typed.
    fn loses(&self) -> bool {
        self.waiting && self.phase == Phase::Opening
    }
}

/// What is for the agent until its screen is reached. It is kept on this side:
/// closing the view then drops it, and what volee says was not sent never was.
#[derive(Debug, Default)]
pub(crate) struct Early(Vec<Input>);

impl Early {
    pub(crate) fn push(&mut self, input: Input) {
        self.0.push(input);
    }

    /// Another view opens: what waited was not for its agent.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// What can go now, in order: nothing while `view` is being reached, and
    /// never again once it ended.
    pub(crate) fn ready(&mut self, view: Option<&LiveView>) -> Vec<Input> {
        match view.map(|view| &view.phase) {
            Some(Phase::Opening) => Vec::new(),
            Some(Phase::Live) => std::mem::take(&mut self.0),
            _ => {
                self.clear();
                Vec::new()
            }
        }
    }
}

/// What the view's thread says.
#[derive(Debug)]
pub(crate) enum Said {
    /// The pane was found, in this multiplexer.
    Found(&'static str),
    /// The session opened in a terminal of volee's own.
    Own,
    Update(Update),
    /// There is no view of this agent: what to tell instead.
    Instead(Report),
}

/// What a look for an agent's pane found, for `p` and for its card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sight {
    /// The multiplexer of the pane, and whether it was found for sure.
    pub(crate) found: Option<(&'static str, bool)>,
    /// The multiplexer `p` leads to, when it can: the one volee runs in.
    pub(crate) there: Option<&'static str>,
    /// A multiplexer did not answer.
    pub(crate) silent: bool,
    /// The agent runs in Claude Code's background.
    pub(crate) background: bool,
}

/// A multiplexer's name, as the interface writes it.
pub(crate) fn label(name: &str) -> Option<&'static str> {
    match name {
        "rex" => Some("Rex"),
        "tmux" => Some("tmux"),
        "herdr" => Some("herdr"),
        "tuios" => Some("tuios"),
        _ => None,
    }
}

/// The line `p` says when "view in" does not apply: why, and what `↵` does.
fn why_not(command: &str, inside: Option<&str>, sight: &Sight) -> String {
    let here = inside.and_then(label);
    match sight.found {
        Some((there, true)) => {
            let enter = "↵ views it here.";
            match here {
                Some(here) if here == there => format!(
                    "Not in your multiplexer: the agent is on another {there} server. {enter}"
                ),
                Some(here) => format!(
                    "Not in your multiplexer: {command} runs in {here}, \
                     the agent is in {there}. {enter}"
                ),
                None => format!(
                    "{command} runs in no multiplexer: it cannot switch to {there}. {enter}"
                ),
            }
        }
        Some((there, false)) => {
            format!("Its {there} pane is only a guess (same directory). ↵ says where it is.")
        }
        None if sight.silent => {
            "A multiplexer did not answer: the pane is not found. ↵ tries again.".to_owned()
        }
        None if sight.background => {
            "It runs in Claude Code's background, with no pane. ↵ opens it here, in volee."
                .to_owned()
        }
        None => "No pane found for this agent. ↵ says where it is.".to_owned(),
    }
}

/// Whether `key` is the chord `back`.
pub(crate) fn is(back: Chord, key: KeyEvent) -> bool {
    let held = (
        key.modifiers.contains(KeyModifiers::CONTROL),
        key.modifiers.contains(KeyModifiers::ALT),
    );
    // Some terminals send ctrl+space as a NUL.
    if key.code == KeyCode::Null {
        return back.ctrl && !back.alt && back.key == ChordKey::Char(' ');
    }
    let same = match (back.key, key.code) {
        (ChordKey::Char(c), KeyCode::Char(pressed)) => c == pressed.to_ascii_lowercase(),
        (ChordKey::F(n), KeyCode::F(pressed)) => n == pressed,
        _ => false,
    };
    same && held == (back.ctrl, back.alt)
}

/// The key as the pane gets it.
pub(crate) fn relayed(key: KeyEvent) -> Option<Key> {
    let mut shift = key.modifiers.contains(KeyModifiers::SHIFT);
    let mut ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let code = match key.code {
        KeyCode::Char(c) => Code::Char(c),
        KeyCode::Null => {
            ctrl = true;
            Code::Char(' ')
        }
        KeyCode::Enter => Code::Enter,
        KeyCode::Esc => Code::Esc,
        KeyCode::Backspace => Code::Backspace,
        KeyCode::Tab => Code::Tab,
        KeyCode::BackTab => {
            shift = true;
            Code::Tab
        }
        KeyCode::Up => Code::Up,
        KeyCode::Down => Code::Down,
        KeyCode::Left => Code::Left,
        KeyCode::Right => Code::Right,
        KeyCode::Home => Code::Home,
        KeyCode::End => Code::End,
        KeyCode::PageUp => Code::PageUp,
        KeyCode::PageDown => Code::PageDown,
        KeyCode::Delete => Code::Delete,
        KeyCode::Insert => Code::Insert,
        KeyCode::F(n @ 1..=12) => Code::F(n),
        _ => return None,
    };
    Some(Key {
        code,
        shift,
        ctrl,
        alt: key.modifiers.contains(KeyModifiers::ALT),
    })
}

/// A paste as the program gets it: terminals end its lines with a carriage
/// return.
pub(crate) fn pasted(text: &str) -> Input {
    Input::Paste(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// A turn of the wheel over a screen placed at `placed`.
pub(crate) fn wheel(placed: &Placed, mouse: MouseEvent) -> Option<Input> {
    let up = match mouse.kind {
        MouseEventKind::ScrollUp => true,
        MouseEventKind::ScrollDown => false,
        _ => return None,
    };
    let Placed {
        at,
        column: first,
        rows,
        width,
    } = placed;
    let column = mouse.column.checked_sub(at.0).filter(|c| c < width)?;
    let row = *rows.get(usize::from(mouse.row.checked_sub(at.1)?))?;
    Some(Input::Wheel {
        up,
        column: column + first,
        row,
    })
}

/// Said when another conversation would take the place of a text not sent.
const IN_THE_WAY: &str = "Not opened: your text is not sent. esc closes it first.";

/// Said when the agent was never reached.
pub(crate) const NOT_SENT: &str = "What you typed was not sent.";

/// The letters that act in the tree and that a conversation does not have.
const OF_THE_TREE: &str = " .+-=0/AEGHJKLPRWZbeghlmoprsvw";

impl App {
    /// The key that leaves the view.
    pub(crate) fn back_key(&self) -> Chord {
        self.act.settings.back.parse().unwrap_or_default()
    }

    /// Opens the conversation of `session`, in `mode`: the one way to it, from
    /// every screen.
    pub(crate) fn view_agent(&mut self, session: String, mode: ViewMode) -> Option<Effect> {
        let opened = self.opens(session, mode);
        if opened.is_none() {
            // What follows was for the agent, not for what is there instead,
            // however slowly it is typed.
            self.hold_the_sentence();
        }
        opened
    }

    /// The conversation with `session`, unless something is in its way: that is
    /// said, or shown.
    fn opens(&mut self, session: String, mode: ViewMode) -> Option<Effect> {
        if matches!(self.connection, Connection::Offline(_)) {
            self.overlay = Some(Overlay::Told(Report {
                title: "view".to_owned(),
                lines: vec!["The daemon is unreachable: it says where agents are.".to_owned()],
            }));
            return None;
        }
        if self.text_in_the_way() {
            self.mention(IN_THE_WAY.to_owned());
            return None;
        }
        if self.open_preparation(&session) {
            return None;
        }
        let lost = self.live.as_ref().is_some_and(LiveView::loses);
        let name = self
            .agent(&session)
            .map_or_else(|| session.clone(), Self::name);
        self.overlay = None;
        self.live = Some(LiveView {
            mode,
            fresh: self.on_its_own(),
            ..LiveView::opening(&session, &name)
        });
        if lost {
            self.mention(NOT_SENT.to_owned());
        }
        Some(Effect::View(session))
    }

    /// Whether a text that was not sent is in front, or under the requests: no
    /// other conversation takes its place.
    pub(crate) fn text_in_the_way(&self) -> bool {
        let view = self.live.as_ref();
        view.is_some_and(|view| view.bereft() && !view.text.is_empty())
    }

    /// The multiplexer the selected agent can be gone to in, when it can.
    pub(crate) fn there(&self) -> Option<&'static str> {
        let (session, multiplexer) = self.there.as_ref()?;
        (self.selected.as_ref() == Some(session)).then_some(*multiplexer)
    }

    /// A key while the conversation is open.
    pub(crate) fn live_key(&mut self, key: KeyEvent) -> Option<Effect> {
        if self.now >= self.note_until {
            self.note = None;
        }
        let back = self.back_key();
        let view = self.live.as_mut()?;
        let fresh = std::mem::take(&mut view.fresh);
        if is(back, key) {
            if view.typing() {
                // From there on what was typed is said, not shown.
                view.mode = ViewMode::Normal;
            } else {
                self.leave_view(key);
            }
            return None;
        }
        if view.typing() {
            if self.opens_asks(key) {
                self.open_asks();
                return None;
            }
            let sent = relayed(key).map(|key| Effect::Relay(Input::Key(key)));
            if sent.is_some() {
                self.note_waiting(|unsent| unsent.key(key));
            }
            return sent;
        }
        if view.bereft() {
            self.unsent_key(key);
            return None;
        }
        if !view.on() {
            return self.ended_key(key);
        }
        self.normal_key(key, fresh)
    }

    /// Notes what was typed while the agent is not reached yet: `write` adds it
    /// to what is not sent.
    fn note_waiting(&mut self, write: impl FnOnce(&mut Unsent)) {
        if let Some(view) = &mut self.live
            && view.phase == Phase::Opening
        {
            view.waiting = true;
            write(&mut view.text);
        }
    }

    /// A key once the agent left, or its pane, in NORMAL.
    fn ended_key(&mut self, key: KeyEvent) -> Option<Effect> {
        let view = self.live.as_ref()?;
        match key.code {
            // A letter of a word meant for something else, or its Enter.
            KeyCode::Enter | KeyCode::Char('q' | 'r') if !self.starts_a_word() => {
                self.dropped("key");
            }
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => self.leave_view(key),
            KeyCode::Char('r') if matches!(view.phase, Phase::Unreachable(_)) => {
                let session = view.agent_session().to_owned();
                let opened = self.view_agent(session, ViewMode::Normal);
                // The `i` of a word that starts with this `r` writes nothing.
                if let Some(view) = &mut self.live {
                    view.fresh = false;
                }
                return opened;
            }
            _ => {}
        }
        None
    }

    /// A key in NORMAL: a command of volee's, or nothing. One in the middle of
    /// a burst is no command: that text was meant for something else, and no
    /// part of it acts nor reaches the agent.
    #[allow(clippy::match_same_arms)] // `k` is read after what may drop a letter.
    fn normal_key(&mut self, key: KeyEvent, fresh: bool) -> Option<Effect> {
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        let control = key.modifiers == KeyModifiers::CONTROL;
        // Half a screen: a page key, or `ctrl` and a letter.
        let half = match key.code {
            KeyCode::Char(_) => control,
            _ => plain,
        };
        if self.opens_asks(key) {
            self.open_asks();
            return None;
        }
        match key.code {
            KeyCode::Esc => self.leave_view(key),
            KeyCode::Up if plain => return self.look_back(true, 1),
            KeyCode::Down if plain => return self.look_back(false, 1),
            KeyCode::PageUp | KeyCode::Char('u') if half => {
                return self.look_back(true, self.half_a_view());
            }
            KeyCode::PageDown | KeyCode::Char('d') if half => {
                return self.look_back(false, self.half_a_view());
            }
            KeyCode::Char('c') if control => {
                self.mention("ctrl+c interrupts the agent in INSERT: i, then ctrl+c".to_owned());
            }
            KeyCode::Char(_) | KeyCode::Enter if plain && !fresh && !self.starts_a_word() => {
                self.drop_the_text(key);
            }
            KeyCode::Char('i' | 'a') if plain => {
                if let Some(view) = &mut self.live {
                    view.mode = ViewMode::Insert;
                }
                self.note = None;
                // The end of what it says is where it is written to.
                return Some(Effect::Relay(Input::Follow));
            }
            KeyCode::Char('k') if plain => return self.look_back(true, 1),
            KeyCode::Char('j') if plain => return self.look_back(false, 1),
            KeyCode::Char('q') if plain => self.leave_view(key),
            KeyCode::Char('f') if plain => self.kept.full = !self.kept.full,
            KeyCode::Char('n' | 'N' | 'M') if plain => {
                if self.asks_lines().is_empty() {
                    self.mention("Nothing else waits for you.".to_owned());
                } else {
                    self.open_asks();
                }
            }
            KeyCode::Char('u') if plain && self.can_undo() => self.undo(),
            KeyCode::Char('d') if plain => return self.diff_of_the_view(),
            KeyCode::Char('x') if plain => return self.aside_in_the_view(key),
            // The settings of the agent in front; the comma is volee's, as everywhere.
            KeyCode::Char('S') if plain => {
                self.hold_the_rest();
                return self.open_agent_settings();
            }
            KeyCode::Char(',') if plain => {
                self.hold_the_rest();
                self.open_settings();
            }
            KeyCode::Char('O') if plain => {
                self.hold_the_rest();
                return self.open_output(None);
            }
            KeyCode::Char(']') if plain => return self.view_beside(1),
            KeyCode::Char('[') if plain => return self.view_beside(-1),
            KeyCode::Char('?') if plain => {
                self.help_scroll = 0;
                self.overlay = Some(Overlay::Help);
            }
            KeyCode::Char(c) if plain && OF_THE_TREE.contains(c) => {
                self.drop_for_the_tree(key, c);
            }
            KeyCode::Char(_) if plain => self.drop_the_text(key),
            _ => {}
        }
        None
    }

    /// Closes the conversation; what follows at once the `q` or the Enter that
    /// closed it is not for what is under it.
    fn leave_view(&mut self, key: KeyEvent) {
        if self.live.take().is_some_and(|view| view.loses()) {
            self.mention(NOT_SENT.to_owned());
        }
        if matches!(key.code, KeyCode::Char('q') | KeyCode::Enter) {
            self.hold_the_rest();
        }
    }

    /// The lines of half the conversation, for `ctrl+u` and `ctrl+d`.
    fn half_a_view(&self) -> u16 {
        let shown = self.live.as_ref().map_or(0, |view| view.placed.rows.len());
        u16::try_from(shown / 2).unwrap_or(u16::MAX).max(1)
    }

    /// Moves in what the agent wrote before, where its terminal allows it.
    fn look_back(&mut self, up: bool, lines: u16) -> Option<Effect> {
        let history = self
            .live
            .as_ref()?
            .frame
            .as_ref()
            .map(|frame| &frame.history);
        match history {
            None => self.mention("Still opening: nothing to go back in yet.".to_owned()),
            Some(History::None(why)) => {
                let why = (*why).to_owned();
                self.mention(why);
            }
            Some(History::Program | History::Kept { .. }) => {
                return Some(Effect::Relay(Input::Scroll { up, lines }));
            }
        }
        None
    }

    /// `x`: this agent does not wait for the person, as in the tree.
    fn aside_in_the_view(&mut self, key: KeyEvent) -> Option<Effect> {
        self.hold_after_the_command(key);
        let session = self.live.as_ref()?.agent_session().to_owned();
        // What is open under the conversation may be about another agent.
        let kept = self.act.put_aside();
        let selected = self.selected.replace(session.clone());
        let can = self.can(Do::NotWaiting);
        self.selected = selected;
        self.act.take_back(kept);
        if let Err(why) = can {
            self.mention(why);
            return None;
        }
        let since = self.may_set_aside(self.agent(&session)?)?;
        Some(self.not_waiting(session, since))
    }

    /// `d`: the work of this agent, over its conversation.
    fn diff_of_the_view(&mut self) -> Option<Effect> {
        let session = self.live.as_ref()?.agent_session().to_owned();
        if self.agent(&session).is_none() {
            self.mention("The daemon does not know this session yet.".to_owned());
            return None;
        }
        self.selected = Some(session);
        // What is open under the conversation may be about another agent.
        let kept = self.act.put_aside();
        let effect = match self.can(Do::Diff) {
            Ok(()) => {
                self.hold_the_rest();
                self.work_key('d')
            }
            Err(why) => {
                self.mention(why);
                None
            }
        };
        self.act.take_back(kept);
        effect
    }

    /// A key while help, a choice or an answer is open over the conversation:
    /// none of them is for what is under it.
    pub(crate) fn over_the_view(&mut self, key: KeyEvent) -> Option<Effect> {
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        match (self.overlay.clone(), key.code) {
            (Some(Overlay::Diff(choice)), code) if plain && code != KeyCode::Char('q') => {
                return self.diff_key(*choice, code);
            }
            // `q` closes the window, whatever it asks, as over a diff.
            (Some(Overlay::Settings(window)), code) if plain && code != KeyCode::Char('q') => {
                return self.settings_key(window, code);
            }
            (Some(Overlay::AgentSettings(window)), code) if plain && code != KeyCode::Char('q') => {
                return self.agent_settings_key(*window, code);
            }
            (Some(Overlay::Practice(window)), code) if plain && code != KeyCode::Char('q') => {
                return self.practice_key(window, code);
            }
            (Some(Overlay::Output), code) if plain => return self.output_key(code, false),
            (Some(Overlay::Review), _) if plain => return self.review_key(key),
            (Some(Overlay::Help), KeyCode::Down | KeyCode::Char('j')) => self.help_scroll += 1,
            (Some(Overlay::Help), KeyCode::Up | KeyCode::Char('k')) => {
                self.help_scroll = self.help_scroll.saturating_sub(1);
            }
            _ => self.overlay = None,
        }
        None
    }

    /// `i` on an agent: its conversation opens in INSERT, and all that follows
    /// goes to it. In the middle of a word it is a letter of something else.
    pub(crate) fn write_to(&mut self, session: String) -> Option<Effect> {
        if !self.on_its_own() {
            self.drop_the_word(KeyEvent::from(KeyCode::Char('i')));
            return None;
        }
        let opened = self.view_agent(session, ViewMode::Insert);
        if opened.is_some() && self.demo.is_some() {
            // The demo has no conversation either, only a window that tells.
            self.hold_the_rest();
        }
        opened
    }

    /// The agents that have a screen: in the order of the Tree, then those it
    /// does not show.
    fn with_a_screen(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        let tree = crate::tree::rows(self);
        let tree = tree.iter().filter_map(|row| self.agent(row.id.as_ref()?));
        let others = self.snapshot.agents.iter().filter(|a| self.shown(a));
        for agent in tree.chain(others) {
            let has = (agent.alive || agent.background)
                && agent.preparation.is_none()
                && !crate::missions::facts::is_node(agent);
            if has && !ids.contains(&agent.session_id) {
                ids.push(agent.session_id.clone());
            }
        }
        ids
    }

    /// `]` and `[`: the conversation of the next agent that has one, or of the
    /// one before. What waited for the agent left goes with its view.
    fn view_beside(&mut self, by: isize) -> Option<Effect> {
        if self.setup.is_some() {
            self.mention("The setup is not over: esc goes back to it.".to_owned());
            return None;
        }
        let here = self.live.as_ref()?.agent_session().to_owned();
        // The filter of the list under it is not in sight: it hides nobody.
        let all = if self.filter.is_empty() {
            self.with_a_screen()
        } else {
            let mut whole = self.clone();
            whole.filter.clear();
            whole.with_a_screen()
        };
        let count = isize::try_from(all.len()).ok()?;
        let at = all.iter().position(|id| *id == here);
        let at = at.and_then(|at| isize::try_from(at).ok());
        let next = match (at, by > 0) {
            (Some(at), _) => at + by,
            (None, true) => 0,
            (None, false) => count - 1,
        };
        let next = usize::try_from(next.rem_euclid(count.max(1))).ok()?;
        let Some(id) = all.get(next).filter(|id| **id != here) else {
            self.mention("No other agent has a screen to open.".to_owned());
            return None;
        };
        let opened = self.view_agent(id.clone(), ViewMode::Normal)?;
        self.selected = Some(id.clone());
        // The list shows who was in front when the conversation closes.
        if self.agent(id).is_some_and(|agent| !self.shown(agent)) {
            self.filter.clear();
        }
        // `[i` is a text more often than two commands.
        if let Some(view) = &mut self.live {
            view.fresh = false;
        }
        Some(opened)
    }

    /// An agent has another session once its conversation was cleared, or went
    /// to the background (ADR 0063): the selection stays on it. The conversation
    /// in front stays too, with its keys: the program it shows is the same one
    /// after a `/clear`, and otherwise volee says where the agent went.
    pub(crate) fn follow_sessions(&mut self) {
        let listed = |session: &str| self.agent(session).is_some();
        let front = self.live.as_ref().map(LiveView::agent_session);
        let on_it = front.is_some() && self.selected.as_deref() == front;
        let there = front.is_some_and(listed);
        let astray = self.live.as_ref().and_then(|view| view.goes_on.as_deref());
        // The person came back from there.
        let back = there && astray.is_some_and(|session| !listed(session));
        if let Some(view) = &mut self.live {
            view.chosen = on_it || view.chosen && !there;
            if back {
                view.goes_on = None;
            }
        }
        let after = |was: &str| {
            if self.agent(was).is_some_and(|agent| agent.alive) {
                return None;
            }
            self.snapshot.agents.iter().find_map(|agent| {
                let before = agent.earlier.iter().find(|one| one.session == was)?;
                let same = before.pid.is_some() && before.pid == agent.pid;
                Some((agent.session_id.clone(), same))
            })
        };
        let selected = self.selected.as_deref().and_then(after);
        let under = self.drawers.selected_under();
        let under = under.and_then(|was| Some((was.to_owned(), after(was)?.0)));
        let front = self.live.as_ref().map(LiveView::agent_session);
        let front = front.and_then(after);
        if let Some((now, _)) = selected {
            self.selected = Some(now);
        }
        if let Some((was, now)) = under {
            self.drawers.follow(&was, &now);
        }
        let (Some((now, same)), Some(view)) = (front, &mut self.live) else {
            return;
        };
        if view.chosen {
            self.selected = Some(now.clone());
        }
        if same {
            view.became = Some(now);
            view.goes_on = None;
        } else if view.goes_on.as_ref() != Some(&now) {
            view.goes_on = Some(now);
            let name = view.name.clone();
            self.mention(format!(
                "{name} goes on in another terminal: close this one, ↵ on it opens it."
            ));
        }
    }

    /// Where the agent in front runs, when it is back in `next` from a change of
    /// its settings (ADR 0067): its terminal closed with the program volee
    /// stopped, and the new one can have the same session.
    pub(crate) fn back_from_a_change(&self, next: &Snapshot) -> Option<(String, String)> {
        let view = self.live.as_ref()?;
        let from = view.agent_session();
        let agent = self.agent(from)?;
        let was = &agent.change.as_ref()?.progress;
        if !was.open() {
            return None;
        }
        let same = |a: &&UiAgent| {
            a.change.is_some()
                && (a.session_id == from || a.launch.is_some() && a.launch == agent.launch)
        };
        // The session it left can be listed too, before or after its copy: it says
        // nothing of where the agent is.
        let to = next.agents.iter().filter(same).find_map(|now| {
            match &now.change.as_ref()?.progress {
                Progress::Back { session_id, .. } => Some(session_id),
                // One that was not stopped is still on this screen.
                Progress::Failed { restored: true, .. }
                    if *was == Progress::Stopped || !view.on() =>
                {
                    Some(&now.session_id)
                }
                _ => None,
            }
        })?;
        Some((from.to_owned(), to.clone()))
    }

    /// Moves the conversation in front from the session `from` to `to`, which
    /// goes on with the same agent (Claude Code started again, for instance).
    /// In NORMAL it opens in NORMAL and no key goes with it: what is being typed
    /// is held (ADR 0041), and what the old one never got is said. In INSERT it
    /// stays: what is written is for the old one, whose end leaves the text in
    /// sight (ADR 0064). A window open over the conversation stays too.
    pub(crate) fn move_the_view(&mut self, from: &str, to: &str) -> Moved {
        let Some(view) = self.live.as_mut().filter(|v| v.agent_session() == from) else {
            return Moved::NotInFront;
        };
        let writing = view.mode == ViewMode::Insert;
        let lost = view.loses();
        let opened = LiveView::opening(to, &view.name);
        if writing && from != to {
            view.goes_on = Some(to.to_owned());
        }
        let before = self.before();
        // It is what `↵` opens once the conversation closes.
        if self.selected.as_deref() == Some(from) {
            self.selected = Some(to.to_owned());
        }
        if writing {
            return Moved::Written;
        }
        self.live = Some(opened);
        self.arrived(&before);
        if lost {
            self.mention(NOT_SENT.to_owned());
        }
        Moved::Opens(Effect::View(to.to_owned()))
    }

    pub(crate) fn live_paste(&mut self, text: &str) -> Option<Effect> {
        let view = self.live.as_ref()?;
        if view.typing() {
            self.note_waiting(|unsent| unsent.add(text));
            return Some(Effect::Relay(pasted(text)));
        }
        if view.bereft() {
            if let Some(view) = &mut self.live {
                view.text.add(text);
            }
            return None;
        }
        if view.on() {
            self.refused("paste");
        }
        None
    }

    pub(crate) fn live_mouse(&mut self, mouse: MouseEvent) -> Option<Effect> {
        let at = Position::new(mouse.column, mouse.row);
        if self.overlay.is_some() {
            return None;
        }
        if mouse.kind == MouseEventKind::Down(MouseButton::Left)
            && self.watch.at.is_some_and(|badge| badge.contains(at))
        {
            self.open_asks();
            return None;
        }
        if let Some(view) = self.live.as_mut().filter(|view| view.bereft()) {
            match mouse.kind {
                MouseEventKind::ScrollUp => view.text.turn(true, unsent::TURN),
                MouseEventKind::ScrollDown => view.text.turn(false, unsent::TURN),
                _ => {}
            }
            return None;
        }
        let view = self.live.as_ref().filter(|v| v.on())?;
        let turned = wheel(&view.placed, mouse)?;
        let kept = |frame: &Frame| matches!(frame.history, History::Kept { .. });
        // volee moves in the lines the terminal kept: the program has no part
        // in it.
        Some(Effect::Relay(match turned {
            Input::Wheel { up, .. } if view.frame.as_deref().is_some_and(kept) => {
                Input::Scroll { up, lines: 3 }
            }
            turned => turned,
        }))
    }

    /// Takes what a look for `session`'s pane found: its card says where it
    /// is, and "view in" follows it.
    pub(crate) fn seen(&mut self, session: &str, sight: Sight) {
        match sight.found {
            Some((multiplexer, true)) => {
                self.panes.insert(session.to_owned(), multiplexer);
            }
            _ if !sight.silent => {
                self.panes.remove(session);
            }
            _ => {}
        }
        self.there = sight
            .there
            .map(|multiplexer| (session.to_owned(), multiplexer));
    }

    /// The answer to a `p` pressed where "view in" was not offered: it goes
    /// there if the look says it can, and says why not otherwise.
    pub(crate) fn located(
        &mut self,
        session: &str,
        sight: Result<Sight, String>,
    ) -> Option<Effect> {
        if self.selected.as_deref() != Some(session) {
            return None;
        }
        match sight {
            Ok(sight) => {
                self.seen(session, sight);
                // Asked before what is being typed now: it does not leave.
                if self.hands_full() {
                    return None;
                }
                if sight.there.is_some() {
                    return Some(Effect::See(session.to_owned()));
                }
                self.note = Some(why_not(&self.command, self.inside, &sight));
            }
            Err(why) => self.note = Some(format!("The daemon did not say where it is: {why}")),
        }
        None
    }

    /// Takes what the view's thread said.
    pub(crate) fn live_said(&mut self, said: Said) {
        let Some(view) = &mut self.live else {
            return;
        };
        let opening = view.phase == Phase::Opening && view.mode == ViewMode::Normal;
        match said {
            Said::Found(multiplexer) => {
                view.multiplexer = multiplexer;
                // A Rex pane was there before, at a size of its own: it has to
                // be told. The others are shown on a terminal just started.
                if multiplexer == "Rex" {
                    view.sized = None;
                }
                self.panes.insert(view.session.clone(), multiplexer);
            }
            Said::Own => {
                view.multiplexer = "volee";
                view.own = true;
            }
            // Nobody types into it again by itself.
            Said::Update(Update::Frame(_)) if view.bereft() => {}
            Said::Update(Update::Frame(frame)) => {
                // A program that does not read its terminal yet may be showing
                // why it ends: what was typed still waits here.
                if !frame.waits {
                    view.phase = Phase::Live;
                    view.waiting = false;
                    view.text = Unsent::of_the_rest();
                }
                view.frame = Some(frame);
            }
            Said::Update(Update::Left(why)) => view.phase = Phase::Left(why),
            Said::Update(Update::Gone(why)) => {
                view.phase = Phase::Gone(why);
                self.panes.remove(&view.session);
            }
            Said::Update(Update::Unreachable(why)) => view.phase = Phase::Unreachable(why),
            // The person writes: the view stays, says why, and keeps the text.
            Said::Instead(report) if view.mode == ViewMode::Insert => {
                view.phase = Phase::Elsewhere(report.lines.join("\n").trim().to_owned());
            }
            // The window over the view is being used: the view stays under
            // it, and says why when it is left.
            Said::Instead(report) if self.asks.is_some() => {
                let why = report.lines.first().cloned().unwrap_or_default();
                view.phase = Phase::Unreachable(why);
                self.hear(report);
            }
            Said::Instead(mut report) => {
                if view.waiting {
                    report.lines.push(String::new());
                    report.lines.push(NOT_SENT.to_owned());
                }
                self.live = None;
                self.hear(report);
            }
        }
        // It did not open after all: what is typed now was for the agent. A text
        // for something else goes on, and a window over it was not for it.
        let open = self.live.as_ref().is_some_and(LiveView::on);
        if opening && !open && self.asks.is_none() && !self.writes() {
            self.hold_the_sentence();
            self.carry_the_hold();
        }
    }
}
