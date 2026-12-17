//! The few gestures a new person is shown, in one place: the guided start's
//! last screen and the main screen while nothing waits both read them here.
//!
//! The key of a gesture is a [`Key`], and the same value is what the key
//! handler matches, so what is printed is what works. The list is data: a
//! gesture added, removed or re-keyed changes every screen that teaches it.

use ratatui::crossterm::event::KeyCode;

/// A key a gesture is made with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Enter,
    Char(char),
}

impl Key {
    /// How the key is written on screen.
    pub(crate) fn label(self) -> String {
        match self {
            Self::Enter => "↵".to_owned(),
            Self::Char(c) => c.to_string(),
        }
    }

    /// Whether `code` is this key.
    pub(crate) fn is(self, code: KeyCode) -> bool {
        match self {
            Self::Enter => code == KeyCode::Enter,
            Self::Char(c) => code == KeyCode::Char(c),
        }
    }
}

/// Opens the selected agent.
pub(crate) const OPEN: Key = Key::Enter;
/// Starts an agent.
pub(crate) const NEW: Key = Key::Char('+');
/// Links the selected session: puts it under a lead or a mission.
pub(crate) const LINK: Key = Key::Char('L');
/// Shows every key.
pub(crate) const HELP: Key = Key::Char('?');

/// One gesture: its key, if it has one, and what it does.
pub(crate) struct Gesture {
    pub(crate) key: Option<Key>,
    pub(crate) what: &'static str,
}

/// The base gestures, in the order they are taught.
pub(crate) const GESTURES: [Gesture; 4] = [
    Gesture {
        key: Some(OPEN),
        what: "opens an agent, to see it or to answer it",
    },
    Gesture {
        key: None,
        what: "what waits for you is shown at the top of the screen",
    },
    Gesture {
        key: Some(NEW),
        what: "starts an agent that volee follows",
    },
    Gesture {
        key: Some(HELP),
        what: "shows every key",
    },
];

/// The gestures as lines: the key in a column of its own, or `top` for the
/// one that has none.
pub(crate) fn lines() -> Vec<String> {
    GESTURES
        .iter()
        .map(|gesture| {
            let key = gesture.key.map_or_else(|| "top".to_owned(), Key::label);
            format!("{key:<5}{}", gesture.what)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_printed_is_what_the_handler_matches() {
        assert!(OPEN.is(KeyCode::Enter) && !OPEN.is(KeyCode::Char('o')));
        assert!(NEW.is(KeyCode::Char('+')) && HELP.is(KeyCode::Char('?')));
        assert_eq!(
            lines(),
            [
                "↵    opens an agent, to see it or to answer it",
                "top  what waits for you is shown at the top of the screen",
                "+    starts an agent that volee follows",
                "?    shows every key",
            ]
        );
    }
}
