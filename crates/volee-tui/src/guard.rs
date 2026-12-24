//! A key typed for what was there never acts on what replaced it.
//!
//! Most windows open, close and change by a key of the person. Some do by
//! themselves: a request answered elsewhere, a view whose pane closed, a
//! confirmation that comes with an answer of the daemon. Whoever is typing at
//! that moment goes on for a few letters, and each letter is a command
//! somewhere. So one rule holds for the whole interface: when what the keys
//! act on changes and no key did it, the keys that follow are dropped.
//! Someone in the middle of a word is waited for until they pause.

use std::mem::{Discriminant, discriminant};

use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Overlay};
use crate::setup::Step;

/// A key this recent means that the person is typing.
const TYPING_MS: i64 = 1_000;

/// What the keys act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Surface {
    Popup,
    /// The requests over a view: the one open, else the line of the list.
    Asks(Option<Window>, Option<String>),
    /// An agent's view, and whether the keys go to the agent.
    Live(String, bool),
    Setup(Step),
    Filter,
    Overlay(Discriminant<Overlay>),
    Window(Window),
    /// The views, and the session selected.
    Views(Option<String>),
}

/// A window of the actions, and what it is about.
type Window = (Discriminant<Mode>, String);

/// The keys dropped since something changed by itself.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Guard {
    until: i64,
    /// The person was typing: each key dropped is waited for again.
    typing: bool,
    /// The last key typed.
    last: i64,
}

fn window(mode: &Mode) -> Option<Window> {
    let about = match mode {
        Mode::None => return None,
        Mode::Request(id) | Mode::Reason { id, .. } => id.clone(),
        Mode::Work(session)
        | Mode::Merge { session, .. }
        | Mode::Fix { session, .. }
        | Mode::End { session, .. } => session.clone(),
        Mode::Tidy { path, .. } | Mode::Ignore { path, .. } => path.display().to_string(),
        Mode::CloseMission { name, .. } => name.clone(),
        Mode::Message { .. } | Mode::Projects | Mode::Editors(_) | Mode::Gone { .. } => {
            String::new()
        }
    };
    Some((discriminant(mode), about))
}

impl App {
    /// What a key would act on now: the order is that of [`App::key`].
    pub(crate) fn surface(&self) -> Surface {
        let open = window(&self.act.mode);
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
            (None, Some(wizard)) => Surface::Setup(wizard.step),
            _ if self.filtering => Surface::Filter,
            (Some(overlay), _) => Surface::Overlay(discriminant(overlay)),
            _ => open.map_or_else(|| Surface::Views(self.selected.clone()), Surface::Window),
        }
    }

    /// To call after anything that is not a key, with what the keys acted on
    /// before it.
    pub(crate) fn arrived(&mut self, before: &Surface) {
        let after = self.surface();
        let same = match (before, &after) {
            // The first selection takes nobody's place; and a tool ends by the
            // person's `q`, with a short delay of its own.
            (Surface::Views(None), Surface::Views(_)) | (Surface::Popup, _) => true,
            _ => *before == after,
        };
        // The text being typed went on into that window: nothing acts there.
        if same || matches!(self.act.mode, Mode::Gone { .. }) {
            return;
        }
        self.guard.until = self.now + GUARD_MS;
        self.guard.typing = self.now - self.guard.last < TYPING_MS;
    }

    /// Runs `act`, which no key asked for, under the rule of this module.
    #[cfg(test)]
    pub(crate) fn by_itself<T>(&mut self, act: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.surface();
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
        self.guard.last = self.now;
        let dropped = self.guarded();
        if dropped && self.guard.typing {
            self.guard.until = self.now + GUARD_MS;
        }
        dropped
    }

    /// Whether what is typed or pasted now was meant for something else.
    pub(crate) fn guarded(&self) -> bool {
        self.now < self.guard.until
    }
}

#[cfg(test)]
mod tests;
