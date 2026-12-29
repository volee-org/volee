//! A yes answers what was read (ADR 0041).
//!
//! `guard` covers what changed by itself. This covers what a key opened: a
//! word typed in the wrong place opens a window with one of its letters and
//! says yes to it with another. So a key that commits is held for a moment
//! after its window came, and after any letter that means nothing there; and
//! what is longer than its window is read to its end before a yes.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Overlay};
use crate::setup::Prompt;

/// The window that waits for a yes, as the person has it on screen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Confirm {
    about: Option<String>,
    /// Since when a yes may be about it.
    since: i64,
    /// Its end was on screen.
    whole: bool,
}

/// What commits in a window, and its other keys.
struct Keys {
    commits: &'static str,
    enter: bool,
    others: &'static str,
    /// It lists what goes: a yes needs its end.
    lists: bool,
}

const YES: Keys = Keys {
    commits: "y",
    enter: false,
    others: "q",
    lists: false,
};

const LIST: Keys = Keys {
    others: "qjkgG",
    lists: true,
    ..YES
};

impl App {
    /// What a key would commit now, by a name of its own.
    fn confirms(&self) -> Option<(String, Keys)> {
        if self.popup.is_some() || self.asks.is_some() || self.live.is_some() {
            return None;
        }
        // A window that only tells something gives way to the next key.
        let told = matches!(self.overlay, None | Some(Overlay::Told(_)));
        if !told || self.filtering {
            return None;
        }
        if let Some(about) = self.fresh_asks() {
            return Some((about, YES));
        }
        if let Some(wizard) = self.setup.as_ref().filter(|_| self.overlay.is_none()) {
            let prompt = wizard.prompt.as_ref()?;
            return (!matches!(prompt, Prompt::Whole(_))).then(|| (format!("{prompt:?}"), YES));
        }
        let keys = match &self.act.mode {
            Mode::Merge { .. }
            | Mode::Tidy { .. }
            | Mode::Aside(_)
            | Mode::Ignore { .. }
            | Mode::End { .. } => YES,
            Mode::Again { ask, .. } if ask.is_empty() => {
                let keys = Keys {
                    commits: "xa",
                    enter: true,
                    others: "qjkgG",
                    lists: false,
                };
                // One window, whatever row the cursor is on.
                return Some(("again".to_owned(), keys));
            }
            Mode::CloseOver { looked: None, .. } => return None,
            Mode::CloseOver { .. } | Mode::TidyAll { .. } | Mode::Clean(_) | Mode::Again { .. } => {
                LIST
            }
            _ => return None,
        };
        Some((format!("{:?}", self.window()), keys))
    }

    /// To call after anything that may have opened a window.
    pub(crate) fn note_confirm(&mut self) {
        let about = self.confirms().map(|(about, _)| about);
        if about != self.confirm.about {
            self.confirm = Confirm {
                about,
                since: self.now,
                whole: false,
            };
        }
    }

    /// Whether the end of the window was drawn.
    pub(crate) fn read_to_the_end(&mut self, whole: bool) {
        self.confirm.whole |= whole;
    }

    /// Whether `key` commits what the person cannot have read yet.
    pub(crate) fn hasty(&mut self, key: KeyEvent) -> bool {
        self.note_confirm();
        let Some((_, keys)) = self.confirms() else {
            return false;
        };
        if !(key.modifiers - KeyModifiers::SHIFT).is_empty() {
            return false;
        }
        let commits = match key.code {
            KeyCode::Enter => keys.enter,
            KeyCode::Char(c) => keys.commits.contains(c),
            _ => false,
        };
        if commits {
            if self.now - self.confirm.since < GUARD_MS {
                return self.dropped("key");
            }
            if keys.lists && !self.confirm.whole {
                self.say("There is more to read first: j goes down.".to_owned());
                return true;
            }
        } else if matches!(key.code, KeyCode::Char(c) if !keys.others.contains(c)) {
            // A word is being typed: the rest of it says yes to nothing.
            self.confirm.since = self.now;
        }
        false
    }
}

#[cfg(test)]
mod tests;
