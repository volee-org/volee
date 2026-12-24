//! A key typed for what was there never acts on what replaced it (ADR 0041).
//!
//! Most windows open, close and change by a key of the person. Some do by
//! themselves: a request answered elsewhere, a view whose pane closed, a
//! confirmation that comes with an answer of the daemon. Whoever is typing at
//! that moment goes on for a few letters, and each letter is a command
//! somewhere. So one rule holds for the whole interface: when what the keys
//! act on changes and no key did it, the keys that follow are dropped for a
//! moment, and the bottom line says it. The keys that leave always pass.

use std::mem::{Discriminant, discriminant};

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Overlay, View};
use crate::draw::put;
use crate::live::is;
use crate::setup::Step;
use crate::theme::{self, bold};

/// A key this recent means that the person is typing.
const TYPING_MS: i64 = 1_000;

/// The longest that keys are dropped, however fast the person types on.
const LONGEST_MS: i64 = 3_000;

/// How long the bottom line says that a key was dropped.
const SAID_MS: i64 = 1_500;

/// What the keys act on.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Surface {
    Popup,
    /// The requests over a view: the one open, else the line of the list.
    Asks(Option<Window>, Option<String>),
    /// An agent's view, and whether the keys go to the agent.
    Live(String, bool),
    /// A step of the setup, and the line the arrows are on.
    Setup(Step, Option<String>),
    Filter,
    Overlay(Discriminant<Overlay>),
    Window(Window),
    /// The views: the session selected, and the row under the cursor.
    Views(Option<String>, Option<String>),
}

/// A window of the actions, and what it is about.
type Window = (Discriminant<Mode>, String);

/// What the keys acted on, and whether text was being typed there.
#[derive(Clone, Debug)]
pub(crate) struct Before {
    surface: Surface,
    text: bool,
}

/// The keys dropped since something changed by itself.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Guard {
    until: i64,
    /// A sentence was being typed: each letter dropped is waited for again,
    /// until then.
    renewed_until: Option<i64>,
    /// The last key typed, and when.
    last: Option<(KeyEvent, i64)>,
    /// What was dropped last, and when.
    dropped: Option<(&'static str, i64)>,
}

impl App {
    fn window(&self) -> Option<Window> {
        let about = match &self.act.mode {
            Mode::None => return None,
            Mode::Request(id) | Mode::Reason { id, .. } => id.clone(),
            Mode::Work(session)
            | Mode::Merge { session, .. }
            | Mode::Fix { session, .. }
            | Mode::End { session, .. } => session.clone(),
            Mode::Tidy { path, .. } | Mode::Ignore { path, .. } => path.display().to_string(),
            Mode::CloseMission { name, .. } => name.clone(),
            Mode::Projects => {
                let row = self.act.projects.projects.get(self.act.project_row);
                row.map(|row| row.path.display().to_string())
                    .unwrap_or_default()
            }
            Mode::Message { .. } | Mode::Editors(_) | Mode::Gone { .. } => String::new(),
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
            let line = asks.line().filter(|_| open.is_none());
            return Surface::Asks(open, line.cloned());
        }
        if let Some(view) = &self.live {
            return Surface::Live(view.session.clone(), view.typing());
        }
        // A window that only tells something gives way to the next key, which
        // acts on what is under it.
        let overlay = self
            .overlay
            .as_ref()
            .filter(|overlay| !matches!(overlay, Overlay::Told(_)));
        match (overlay, &self.setup) {
            (None, Some(wizard)) => Surface::Setup(wizard.step, wizard.line()),
            _ if self.filtering => Surface::Filter,
            (Some(overlay), _) => Surface::Overlay(discriminant(overlay)),
            _ => open.map_or_else(
                || {
                    let rows = &self.act.worktrees.rows;
                    let row = rows
                        .get(self.act.cursor)
                        .filter(|_| self.view == View::Worktrees)
                        .map(|row| row.path.display().to_string());
                    Surface::Views(self.selected.clone(), row)
                },
                Surface::Window,
            ),
        }
    }

    /// Whether the keys write text now.
    fn writes(&self) -> bool {
        match self.surface() {
            Surface::Popup | Surface::Filter => true,
            Surface::Live(_, typing) => typing,
            Surface::Overlay(_) => matches!(self.overlay, Some(Overlay::New(_))),
            Surface::Asks(..) | Surface::Window(_) => {
                self.act.typing()
                    || matches!(self.act.mode, Mode::Fix { .. } | Mode::CloseMission { .. })
            }
            Surface::Setup(..) | Surface::Views(..) => false,
        }
    }

    /// To call before anything that is not a key.
    pub(crate) fn before(&self) -> Before {
        Before {
            surface: self.surface(),
            text: self.writes(),
        }
    }

    /// To call after it.
    pub(crate) fn arrived(&mut self, before: &Before) {
        let after = self.surface();
        // What is read for the first time takes nobody's place.
        let row = |old: &Option<String>, new: &Option<String>| old.is_none() || old == new;
        let same = match (&before.surface, &after) {
            (Surface::Views(session, at), Surface::Views(now, there)) => {
                row(session, now) && row(at, there)
            }
            // Nothing was taken while the machine was read, and the first screen
            // only goes on: it writes nothing.
            (Surface::Setup(Step::Looking, _), Surface::Setup(Step::Found, _)) => true,
            (Surface::Setup(step, at), Surface::Setup(now, there)) => step == now && row(at, there),
            (Surface::Popup, _) => after == Surface::Popup || self.quits_a_tool(),
            (old, new) => old == new,
        };
        // The text being typed went on into that window: nothing acts there.
        if same || matches!(self.act.mode, Mode::Gone { .. }) {
            return;
        }
        let typing = self
            .guard
            .last
            .is_some_and(|(_, at)| self.now - at < TYPING_MS);
        // Neither the end of a sentence for the agent that left, nor one
        // without its beginning for the agent that came.
        if typing && (before.text || self.writes()) {
            self.guard
                .renewed_until
                .get_or_insert(self.now + LONGEST_MS);
        }
        self.guard.until = self.now + GUARD_MS;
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
        self.guard.last = Some((key, self.now));
        if !self.guarded() {
            self.guard.renewed_until = None;
            return false;
        }
        if self.leaves(key) {
            return false;
        }
        let letter = matches!(key.code, KeyCode::Char(_))
            && (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if let Some(longest) = self.guard.renewed_until.filter(|_| letter) {
            let wanted = (self.now + GUARD_MS).min(longest);
            self.guard.until = self.guard.until.max(wanted);
        }
        self.dropped("key")
    }

    /// Whether `key` only leaves: it is never dropped. `esc` interrupts an
    /// agent, so it is not one of them where the keys go to an agent.
    fn leaves(&self, key: KeyEvent) -> bool {
        let to_an_agent = matches!(self.surface(), Surface::Live(_, true));
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        is(self.back_key(), key)
            || (control && key.code == KeyCode::Char('c'))
            || (key.code == KeyCode::Esc && !to_an_agent)
    }

    /// Notes that a key or a paste was dropped, for the bottom line.
    pub(crate) fn dropped(&mut self, what: &'static str) -> bool {
        self.guard.dropped = Some((what, self.now));
        true
    }

    /// Whether what is typed or pasted now was meant for something else.
    pub(crate) fn guarded(&self) -> bool {
        self.now < self.guard.until
    }

    /// What the bottom line says of the keys dropped.
    pub(crate) fn dropped_words(&self) -> Option<String> {
        let (what, _) = self
            .guard
            .dropped
            .filter(|(_, at)| (0..SAID_MS).contains(&(self.now - at)))?;
        Some(if self.guarded() {
            "keys wait: this just changed".to_owned()
        } else {
            format!("that {what} was dropped: this had just changed")
        })
    }
}

/// Says over the bottom line that keys were dropped, while it is fresh.
pub(crate) fn draw(app: &App, buffer: &mut Buffer) {
    let area = buffer.area;
    let Some(words) = app.dropped_words().filter(|_| area.height > 0) else {
        return;
    };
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
