//! A key typed for what was there never acts on what replaced it (ADR 0041).
//!
//! Most windows open, close and change by a key of the person. Some do by
//! themselves: a request answered elsewhere, a view whose pane closed, a
//! confirmation that comes with an answer of the daemon, a list whose selected
//! row ends. So one rule holds for the whole interface: for a moment after what
//! the keys act on was replaced and no key did it, a key that would act on the
//! replacement is held, and the bottom line says it. What commits nothing (a
//! filter, a move, a view, the menu, help, leaving) goes through, and a key
//! that is held takes the rest of its burst with it, never a part.

use std::mem::{Discriminant, discriminant};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Overlay};
use crate::draw::put;
use crate::drawer::Drawer;
use crate::live::is;
use crate::setup::Step;
use crate::theme::{self, bold};
use crate::zoom::Level;

/// A key this recent means that the person is typing.
const TYPING_MS: i64 = 1_000;

/// Keys closer than this are one burst: held or taken together.
pub(crate) const BURST_MS: i64 = 250;

/// How long the bottom line says that a key was dropped.
const SAID_MS: i64 = 1_500;

/// What the keys act on.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Surface {
    Popup,
    /// The requests over a view: the one open, else the line of the list.
    Asks(Option<Window>, Option<String>),
    /// An agent's conversation, and whose the keys are.
    Live(String, Keys),
    /// A step of the setup, and the line the arrows are on.
    Setup(Step, Option<String>),
    /// The filter being typed, and the session it selects.
    Filter(Option<String>),
    /// The menu, and the session it is about.
    Menu(Option<String>),
    Overlay(Discriminant<Overlay>),
    /// The rail over a narrow screen, and the session it selects.
    Rail(Option<String>),
    Window(Window),
    /// The tree, the list or the drawer over them: the session selected, and the
    /// row under the cursor.
    Views(Option<Drawer>, Option<String>, Option<String>),
}

/// Whose the keys are in a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keys {
    /// The agent's: INSERT.
    Agent,
    /// volee's: NORMAL.
    Volee,
    /// Nobody's: the agent is no longer there.
    Nobody,
    /// Still those of a text: the agent went away while it was written.
    Text,
}

/// A window of the actions, and what it is about.
type Window = (Discriminant<Mode>, String);

/// What the keys acted on, and whether text was being typed there.
#[derive(Clone, Debug)]
pub(crate) struct Before {
    surface: Surface,
    text: bool,
    /// The level of the Tree.
    depth: Option<(Level, Option<String>)>,
}

/// What is held after a change, from the least to the most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Held {
    /// Another row came under the cursor: the keys that act on a row.
    #[default]
    Row,
    /// Another screen: all but the keys that only move or look.
    Screen,
    /// Text was being typed, or goes to an agent now: everything.
    Text,
}

/// Why a key was dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// What it was typed for had just changed.
    Changed,
    /// It was text, in a conversation in NORMAL.
    Normal,
    /// It was text where only commands are read.
    Word,
    /// It acts in the tree, and not in a conversation.
    Tree(char),
    /// It was a command: only what follows it in one go is dropped.
    Command,
    /// The button of the mouse was down: what is on screen held still.
    Held,
}

/// The letters typed without a pause: more than one is a word, or a paste the
/// terminal did not mark, and no command.
#[derive(Clone, Copy, Debug, Default)]
struct Run {
    /// All of them.
    letters: u32,
    /// The same without the moves (`j`, `k`) before the first other one.
    words: u32,
    /// How many times in a row the last one came: no word has it three times.
    same: u32,
}

/// The keys held since something changed by itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct Guard {
    until: i64,
    held: Held,
    /// What was on screen then: a window the person opened since has its keys.
    at: Option<Surface>,
    /// A key was dropped: those that follow without a pause go with it.
    burst: i64,
    /// `esc` closed what a sentence was typed in, or nothing opened for it: the
    /// rest of it is held, on what is there now.
    carried: bool,
    /// What is held was typed for something that did not open.
    unopened: bool,
    /// The last key typed, and when.
    last: Option<(KeyEvent, i64)>,
    run: Run,
    /// Until when a letter is the end of the word whose first one closed a
    /// conversation, or opened a window over it.
    rest: i64,
    /// What was dropped last, when, and why.
    dropped: Option<(&'static str, i64, Why)>,
}

/// Whether `key` is a letter that only moves.
fn moves(key: KeyEvent) -> bool {
    matches!(key.code, KeyCode::Char('h' | 'j' | 'k' | 'l'))
}

/// Whether both are the same list or text, on another row. The end of a filter
/// leaves the list it chose in.
fn same_place(old: &Surface, new: &Surface) -> bool {
    let again = Mode::Again {
        on: None,
        ask: Vec::new(),
    };
    let lists = [discriminant(&Mode::Projects), discriminant(&again)];
    match (old, new) {
        // A drawer is another place than what it covers.
        (Surface::Views(old, ..), Surface::Views(new, ..)) => old == new,
        (Surface::Filter(_), Surface::Filter(_) | Surface::Views(..))
        | (Surface::Menu(_), Surface::Menu(_))
        | (Surface::Rail(_), Surface::Rail(_))
        | (Surface::Asks(None, _), Surface::Asks(None, _)) => true,
        (Surface::Setup(old, _), Surface::Setup(new, _)) => old == new,
        (Surface::Window(was), Surface::Window(is)) => {
            was == is || (was.0 == is.0 && lists.contains(&is.0))
        }
        (old, new) => old == new,
    }
}

impl App {
    pub(crate) fn window(&self) -> Option<Window> {
        let about = match &self.act.mode {
            Mode::None => return None,
            Mode::Words(id) => id.clone(),
            Mode::Work(session)
            | Mode::Merge { session, .. }
            | Mode::Fix { session, .. }
            | Mode::Write { session, .. }
            | Mode::End { session, .. } => session.clone(),
            Mode::Next(next) => self.next_about(next),
            Mode::Ask(ask) => self.ask_about(ask),
            Mode::Release(mission) => self.release_about(mission),
            Mode::TidyAll { go, .. } => format!("{go:?}"),
            // The session under the cursor, whatever `on` says.
            Mode::Again { on, ask } if ask.is_empty() => {
                self.cut_under(on.as_deref()).unwrap_or_default().to_owned()
            }
            Mode::Again { ask, .. } => format!("again {ask:?}"),
            Mode::Tidy { path, .. } | Mode::Ignore { path, .. } => path.display().to_string(),
            Mode::Aside(aside) => format!("{} {}", aside.path.display(), aside.tip),
            Mode::CloseMission { name, .. } => name.clone(),
            Mode::CloseOver { names, looked } => format!("{names:?} {}", looked.is_some()),
            Mode::Prepare(open) => open.about(),
            Mode::Clean(these) => format!("{these:?}"),
            Mode::Projects => {
                let row = self.act.projects.projects.get(self.act.project_row);
                row.map(|row| row.path.display().to_string())
                    .unwrap_or_default()
            }
            Mode::Entry(entry) => format!("{entry:?}"),
            Mode::Find { .. } | Mode::Message { .. } | Mode::Editors(_) | Mode::Gone { .. } => {
                String::new()
            }
        };
        Some((discriminant(&self.act.mode), about))
    }

    /// What a key would act on now: the order is that of [`App::key`].
    fn surface(&self) -> Surface {
        let open = self.window();
        if self.popup.is_some() {
            return Surface::Popup;
        }
        if let Some(asks) = &self.asks {
            // Another request on the same line, or another question of it, is
            // another place.
            let page = self.page_here();
            let line = page.or_else(|| asks.line().map(str::to_owned));
            let line = line.filter(|_| open.is_none());
            return Surface::Asks(open, line);
        }
        // A window over the conversation has the keys.
        if let Some(view) = self.live.as_ref().filter(|_| self.overlay.is_none()) {
            let keys = match (view.on(), view.typing()) {
                (_, true) => Keys::Agent,
                (true, false) => Keys::Volee,
                (false, false) if view.bereft() => Keys::Text,
                (false, false) => Keys::Nobody,
            };
            return Surface::Live(view.session.clone(), keys);
        }
        // A window that only tells something gives way to the next key, which
        // acts on what is under it.
        let overlay = self
            .overlay
            .as_ref()
            .filter(|overlay| !matches!(overlay, Overlay::Told(_)));
        match (overlay, &self.setup) {
            (None, Some(wizard)) => Surface::Setup(wizard.step, wizard.line()),
            _ if self.filtering => Surface::Filter(self.selected.clone()),
            (Some(Overlay::Leader(_)), _) => Surface::Menu(self.selected.clone()),
            (Some(Overlay::Rail), _) => Surface::Rail(self.selected.clone()),
            (Some(overlay), _) => Surface::Overlay(discriminant(overlay)),
            _ => open.map_or_else(
                || {
                    let row = self
                        .drawn(Drawer::Worktrees)
                        .then(|| self.tree_place())
                        .flatten()
                        .map(|place| format!("{place:?}"))
                        .or_else(|| self.on_the_inbox().then(|| self.page_here()).flatten())
                        .or_else(|| self.sheet_row());
                    Surface::Views(self.drawer(), self.selected.clone(), row)
                },
                Surface::Window,
            ),
        }
    }

    /// Whether the keys write text now.
    pub(crate) fn writes(&self) -> bool {
        match self.surface() {
            Surface::Popup | Surface::Filter(_) => true,
            Surface::Live(_, keys) => matches!(keys, Keys::Agent | Keys::Text),
            Surface::Overlay(_) => matches!(self.overlay, Some(Overlay::New(_))),
            Surface::Asks(..) | Surface::Window(_) => {
                self.act.typing()
                    || matches!(&self.act.mode, Mode::Prepare(open) if open.typing())
                    || matches!(
                        self.act.mode,
                        Mode::Fix { .. }
                            | Mode::CloseMission { .. }
                            | Mode::Write { .. }
                            | Mode::Ask(_)
                            | Mode::Find { .. }
                    )
            }
            Surface::Setup(..) | Surface::Views(..) | Surface::Menu(_) | Surface::Rail(_) => false,
        }
    }

    /// To call before anything that is not a key.
    pub(crate) fn before(&self) -> Before {
        Before {
            surface: self.surface(),
            text: self.writes(),
            depth: self.depth(),
        }
    }

    /// To call after it.
    pub(crate) fn arrived(&mut self, before: &Before) {
        self.settle_again();
        self.note_confirm();
        let after = self.surface();
        let depths = before.depth.as_ref().zip(self.depth());
        if depths.is_some_and(|(old, new)| *old != new) {
            self.zoom.waits = self.now + GUARD_MS;
        }
        // What is read for the first time takes nobody's place.
        let row = |old: &Option<String>, new: &Option<String>| old.is_none() || old == new;
        let same = match (&before.surface, &after) {
            (Surface::Views(was, session, at), Surface::Views(is, now, there)) => {
                was == is && row(session, now) && row(at, there)
            }
            (Surface::Rail(session), Surface::Rail(now)) => row(session, now),
            // Nothing was taken while the machine was read, and the first screen
            // only goes on: it writes nothing.
            (Surface::Setup(Step::Looking, _), Surface::Setup(Step::Found, _)) => true,
            (Surface::Setup(step, at), Surface::Setup(now, there)) => step == now && row(at, there),
            (Surface::Popup, _) => after == Surface::Popup || self.quits_a_tool(),
            (old, new) => old == new,
        };
        // The text being typed went on into that window: nothing acts there.
        let goes_on = matches!(after, Surface::Live(_, Keys::Text));
        if same || goes_on || matches!(self.act.mode, Mode::Gone { .. }) {
            return;
        }
        let typing = self
            .guard
            .last
            .is_some_and(|(_, at)| self.now - at < TYPING_MS);
        let held = if same_place(&before.surface, &after) {
            Held::Row
        } else if matches!(after, Surface::Live(_, Keys::Agent)) || (typing && before.text) {
            // Neither the end of a sentence for the agent that left, nor one
            // without its beginning for the agent that came.
            Held::Text
        } else {
            Held::Screen
        };
        if !self.guarded() {
            self.guard.held = held;
            self.guard.unopened = false;
        }
        self.guard.held = self.guard.held.max(held);
        self.guard.until = self.now + GUARD_MS;
        self.guard.at = Some(after);
    }

    /// Whether the last key is one that ends a tool: then it did not end by
    /// itself, and it has a shorter delay of its own.
    fn quits_a_tool(&self) -> bool {
        self.guard.last.is_some_and(|(key, _)| {
            key.modifiers.contains(KeyModifiers::CONTROL)
                || matches!(
                    key.code,
                    KeyCode::Char('q' | 'Q') | KeyCode::Enter | KeyCode::Esc
                )
        })
    }

    /// Runs `act`, which no key asked for, under the rule of this module.
    #[cfg(test)]
    pub(crate) fn by_itself<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.before();
        let done = act(self);
        self.arrived(&before);
        done
    }

    /// Whether this key is dropped. A chord with the command key is the
    /// terminal's or the system's: without this it would be its plain letter.
    pub(crate) fn drops(&mut self, key: KeyEvent) -> bool {
        let foreign = KeyModifiers::SUPER | KeyModifiers::HYPER | KeyModifiers::META;
        if key.modifiers.intersects(foreign) {
            return true;
        }
        self.count(key);
        self.guard.last = Some((key, self.now));
        if !self.guarded() {
            self.guard.unopened = false;
        }
        let surface = self.surface();
        let a_text = matches!(surface, Surface::Live(_, Keys::Text));
        if self.leaves(key) {
            // Whoever leaves a text, by an `esc` meant for the agent for one,
            // may write on.
            self.guard.carried = a_text
                || (key.code == KeyCode::Esc && self.guard.held == Held::Text && self.guarded());
            self.guard.burst = 0;
            return false;
        }
        // No key acts there: each is a part of the text.
        if a_text {
            self.guard.rest = 0;
            self.guard.burst = 0;
            return false;
        }
        // The rest of a word goes with its first letter, however long it is.
        if self.now >= self.guard.rest || self.guard.run.letters <= 1 {
            self.guard.rest = 0;
        } else {
            self.guard.rest = self.now + BURST_MS;
            if !moves(key) {
                return self.dropped("key");
            }
        }
        let in_burst = self.now < self.guard.burst;
        let same = self
            .guard
            .at
            .as_ref()
            .is_some_and(|at| same_place(at, &surface));
        let level = matches!(surface, Surface::Views(..)) && self.zoom_waits(key);
        let held =
            level || self.now < self.guard.until && same && !self.passes(key, self.guard.held);
        if !held && !in_burst {
            return false;
        }
        let sentence = same && self.guard.held == Held::Text;
        // Held down, `j` and `k` are no part of a sentence: they move, and all
        // the others still wait.
        let walks = matches!(key.code, KeyCode::Char('j' | 'k')) && self.guard.run.same > 2;
        if sentence && walks && !level && !self.writes() {
            self.hold_the_burst(key, GUARD_MS);
            return false;
        }
        self.drop_with_the_rest(key, if sentence { GUARD_MS } else { BURST_MS })
    }

    /// Drops `key`, and what follows it for `pause` without a key; after one that
    /// asks for a line of text, the whole sentence.
    fn drop_with_the_rest(&mut self, key: KeyEvent, pause: i64) -> bool {
        self.hold_the_burst(key, pause);
        if self.asks_for_a_line(key) {
            self.hold_what_follows();
            self.carry_the_hold();
        }
        self.dropped("key")
    }

    /// Counts `key` in the letters typed without a pause.
    fn count(&mut self, key: KeyEvent) {
        let text = matches!(key.code, KeyCode::Char(_) | KeyCode::Enter)
            && (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if !text {
            self.guard.run = Run::default();
            return;
        }
        let last = self.guard.last;
        if last.is_none_or(|(_, at)| self.now - at >= BURST_MS) {
            self.guard.run = Run::default();
        }
        // A key held down repeats: that is no word.
        let held = last.is_some_and(|(before, _)| before == key) && self.guard.run.letters == 1;
        let run = &mut self.guard.run;
        run.letters += u32::from(!held);
        run.words += u32::from(run.words > 0 || !moves(key));
        let again = last.is_some_and(|(before, at)| {
            (before.code, before.modifiers) == (key.code, key.modifiers) && self.now - at < BURST_MS
        });
        run.same = if again { run.same + 1 } else { 1 };
    }

    /// Whether the last key is the first letter after a pause, or the same one
    /// held down.
    pub(crate) fn starts_a_word(&self) -> bool {
        self.guard.run.letters <= 1
    }

    /// Whether the last key was pressed on its own, moves aside: then it opens
    /// a conversation for what follows. In the middle of a word it does not.
    pub(crate) fn on_its_own(&self) -> bool {
        self.guard.run.words <= 1
    }

    /// A click is no letter: what it does is not a part of what was typed.
    pub(crate) fn ends_the_word(&mut self) {
        self.guard.run = Run::default();
    }

    /// Drops `key`, and what follows it without a pause: text typed in a
    /// conversation in NORMAL, which goes to nobody.
    pub(crate) fn drop_the_text(&mut self, key: KeyEvent) {
        self.hold_the_burst(key, BURST_MS);
        self.refused("key");
    }

    /// The same for a letter that acts in the tree: it is said to do nothing here.
    pub(crate) fn drop_for_the_tree(&mut self, key: KeyEvent, c: char) {
        self.hold_the_burst(key, BURST_MS);
        self.guard.dropped = Some(("key", self.now, Why::Tree(c)));
    }

    /// `key` was a command in NORMAL: what follows it without a pause is a text.
    pub(crate) fn hold_after_the_command(&mut self, key: KeyEvent) {
        self.hold_the_burst(key, BURST_MS);
        self.guard.dropped = Some(("key", self.now, Why::Command));
    }

    /// Drops an `i` in the middle of a word, with the rest of it: it opens no
    /// conversation for that text to end in.
    pub(crate) fn drop_the_word(&mut self, key: KeyEvent) {
        self.hold_the_burst(key, BURST_MS);
        // Slowly typed, the rest of it is still for whom it was meant.
        self.hold_what_follows();
        self.guard.dropped = Some(("key", self.now, Why::Word));
    }

    /// Notes that a key came while the mouse was selecting.
    pub(crate) fn typed_while_held(&mut self) {
        self.guard.dropped = Some(("key", self.now, Why::Held));
    }

    /// Notes that a key or a paste goes to nobody: the mode is NORMAL.
    pub(crate) fn refused(&mut self, what: &'static str) {
        self.guard.dropped = Some((what, self.now, Why::Normal));
    }

    /// What follows this key without a pause goes with it: it closed or
    /// changed what is in front.
    pub(crate) fn hold_the_rest(&mut self) {
        self.guard.rest = self.now + BURST_MS;
    }

    /// Whether `key` opens a line of text on what is there, when it can, or gives
    /// the keys to an agent.
    fn asks_for_a_line(&self, key: KeyEvent) -> bool {
        let KeyCode::Char(c) = key.code else {
            return false;
        };
        key.modifiers.is_empty()
            && match self.surface() {
                Surface::Views(..) | Surface::Window(_) | Surface::Asks(..) => {
                    matches!(c, 'i' | 'w' | 'f' | 'r')
                }
                Surface::Live(_, Keys::Volee) => matches!(c, 'i' | 'a'),
                _ => false,
            }
    }

    /// To call after a key or a click that writes to an agent, or answers it, in
    /// words. When nothing takes text now, volee said why, and what follows was
    /// for it: on what is there, a `y` would allow and an `m` would merge.
    pub(crate) fn hold_unless_it_writes(&mut self) {
        // A request over a view is in front of it, and has the keys.
        if !self.writes() && (self.live.is_none() || self.asks.is_some()) {
            self.hold_the_sentence();
        }
    }

    /// What follows this key is a sentence for something that did not open: it
    /// is held until a pause.
    pub(crate) fn hold_the_sentence(&mut self) {
        self.hold_what_follows();
        self.guard.unopened = true;
    }

    /// The same for a key that is dropped because something had just changed: the
    /// bottom line says that.
    pub(crate) fn hold_what_follows(&mut self) {
        self.guard.carried = true;
    }

    /// To call after a key or a click: an `esc` in the middle of a sentence
    /// closes what had just ended under it, and does not make commands of the
    /// rest.
    pub(crate) fn carry_the_hold(&mut self) {
        if std::mem::take(&mut self.guard.carried) {
            self.guard.at = Some(self.surface());
            self.guard.held = Held::Text;
            self.guard.until = self.now + GUARD_MS;
        }
    }

    /// The keys that follow `key`, just dropped, for `pause` without a key, go
    /// with it: half a word is worse than none. It lasts as long as the person
    /// types on, and no longer: the end of a long sentence would be read as
    /// commands, or sent without its beginning. A key that is in no text (an
    /// arrow held down) makes nothing wait.
    fn hold_the_burst(&mut self, key: KeyEvent, pause: i64) {
        let text = matches!(key.code, KeyCode::Char(_) | KeyCode::Enter)
            && (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if text {
            self.guard.burst = self.now + pause;
        }
    }

    /// Whether a key typed just after the person closed a window is dropped,
    /// with the rest of its burst: it may belong to that window.
    pub(crate) fn drops_late(&mut self, key: KeyEvent) -> bool {
        let in_the_list = matches!(self.surface(), Surface::Views(..) | Surface::Filter(_));
        if in_the_list && self.passes(key, Held::Screen) {
            return false;
        }
        self.drop_with_the_rest(key, BURST_MS)
    }

    /// Whether `key` commits nothing on what is there now, so that it goes
    /// through whatever changed.
    fn passes(&self, key: KeyEvent, held: Held) -> bool {
        let now = self.surface();
        // The filter takes text, and the menu holds its own actions.
        if matches!(now, Surface::Filter(_) | Surface::Menu(_)) {
            return true;
        }
        let plain = (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if held == Held::Text || !plain {
            return false;
        }
        let in_views = matches!(now, Surface::Views(..));
        let in_rail = matches!(now, Surface::Rail(_));
        match key.code {
            KeyCode::Up | KeyCode::Down => true,
            // In a text they are its letters, held or taken with the others.
            KeyCode::Char('j' | 'k' | '?') => !self.writes(),
            // Elsewhere than in the views, some of these change a value.
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h' | 'l') => in_views || in_rail,
            KeyCode::Tab
            | KeyCode::BackTab
            | KeyCode::Char(
                'b' | 'g' | 'G' | '/' | ' ' | '.' | 'P' | '+' | '-' | '=' | '_' | 'v' | 'n' | 'N'
                | 'M' | 'R' | 'J' | 'W' | 'H',
            ) => in_views,
            // It closed the window that went, if one did. The requests over a
            // conversation stay open on the next one: it is a letter there.
            KeyCode::Char('q') => held == Held::Row && !matches!(now, Surface::Asks(..)),
            _ => false,
        }
    }

    /// Whether `key` only leaves: it is never dropped. `esc` and `ctrl+c`
    /// interrupt an agent, so they are not where the keys go to an agent.
    fn leaves(&self, key: KeyEvent) -> bool {
        let to_an_agent = matches!(self.surface(), Surface::Live(_, Keys::Agent));
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        is(self.back_key(), key)
            || (self.asks.is_some() && is(self.requests_key(), key))
            || (!to_an_agent
                && (key.code == KeyCode::Esc || (control && key.code == KeyCode::Char('c'))))
    }

    /// Notes that a key or a paste was dropped, for the bottom line.
    pub(crate) fn dropped(&mut self, what: &'static str) -> bool {
        // The rest of a text already refused is refused for the same reason.
        let now = self.now;
        let same = |(_, at, _): &(_, i64, Why)| now - at < BURST_MS;
        let why = self
            .guard
            .dropped
            .filter(same)
            .map_or(Why::Changed, |d| match d.2 {
                Why::Tree(_) | Why::Command => Why::Normal,
                why => why,
            });
        self.guard.dropped = Some((what, now, why));
        true
    }

    /// Whether what is typed or pasted now was meant for something else.
    pub(crate) fn guarded(&self) -> bool {
        self.now < self.guard.until.max(self.guard.burst)
    }

    /// Whether a paste is dropped: it is text, for what takes text.
    pub(crate) fn drops_paste(&self) -> bool {
        let surface = self.surface();
        if matches!(surface, Surface::Live(_, Keys::Text)) {
            return false;
        }
        let same = self
            .guard
            .at
            .as_ref()
            .is_some_and(|at| same_place(at, &surface));
        let held = self.now < self.guard.until && same && !matches!(surface, Surface::Filter(_));
        held || self.now < self.guard.burst
    }

    /// What the bottom line says of the keys dropped.
    pub(crate) fn dropped_words(&self) -> Option<String> {
        let (what, _, why) = self
            .guard
            .dropped
            .filter(|(_, at, _)| (0..SAID_MS).contains(&(self.now - at)))?;
        if why == Why::Command {
            return None;
        }
        if let Why::Tree(c) = why {
            let name = if c == ' ' { "space" } else { &c.to_string() };
            return Some(format!(
                "{name} works in the tree, not here: esc goes back to it."
            ));
        }
        if why == Why::Held {
            return Some("not typed: the mouse was selecting".to_owned());
        }
        if why == Why::Word {
            return Some(
                "typed in one go: i writes to an agent when pressed on its own".to_owned(),
            );
        }
        if why == Why::Normal {
            return Some(format!(
                "NORMAL: that {what} went to nobody. i writes to the agent"
            ));
        }
        Some(match (self.guarded(), self.guard.unopened) {
            (true, true) => "keys wait for a pause: nothing opened".to_owned(),
            (false, true) => format!("that {what} was dropped: nothing opened"),
            (true, false) => "keys wait: this just changed".to_owned(),
            (false, false) => format!("that {what} was dropped: this had just changed"),
        })
    }
}

/// Says over the bottom line that keys were dropped, while it is fresh.
pub(crate) fn draw(app: &App, buffer: &mut Buffer) {
    if let Some(words) = app.dropped_words() {
        over_the_bottom(&words, buffer);
    }
}

/// Writes `words` in place of the bottom line.
pub(crate) fn over_the_bottom(words: &str, buffer: &mut Buffer) {
    let area = buffer.area;
    if area.height == 0 {
        return;
    }
    let y = area.bottom() - 1;
    for x in area.left()..area.right() {
        buffer[(x, y)].reset();
    }
    put(
        buffer,
        area.x,
        y,
        area.width,
        &format!("  {words}"),
        bold(theme::YELLOW),
    );
}

#[cfg(test)]
mod tests;
