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
            Self::Char(' ') => "␣".to_owned(),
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
/// Opens Messages, where what an agent asks is read and answered.
const MESSAGES: Key = Key::Char('M');
/// Links the selected session: puts it under a lead or a mission.
pub(crate) const LINK: Key = Key::Char('L');
/// Opens the settings of volee, and good practice.
pub(crate) const SETTINGS: Key = Key::Char(',');
/// Opens the settings of the selected agent, in a window of its own.
pub(crate) const TUNE: Key = Key::Char('S');
/// Shows the tab of the next lead in the tree, and of the one before.
pub(crate) const NEXT_TAB: Key = Key::Char(']');
pub(crate) const TAB_BEFORE: Key = Key::Char('[');
/// Shows every key.
pub(crate) const HELP: Key = Key::Char('?');

/// One gesture: its key, if it has one, and what it does.
pub(crate) struct Gesture {
    pub(crate) key: Option<Key>,
    pub(crate) what: &'static str,
}

/// Opens the menu: every other action is a word in it.
pub(crate) const MENU: Key = Key::Char(' ');

/// The base gestures, in the order they are taught.
pub(crate) const GESTURES: [Gesture; 4] = [
    Gesture {
        key: Some(OPEN),
        what: "opens an agent, to read it; there, i writes to it",
    },
    Gesture {
        key: Some(MESSAGES),
        what: "answers who waits for you, named at the top",
    },
    Gesture {
        key: Some(LINK),
        what: "links a session you started yourself to a lead or a mission",
    },
    Gesture {
        key: Some(MENU),
        what: "opens the menu: new agent, theme, setup, all keys",
    },
];

/// The gestures as lines: the key in a column of its own.
pub(crate) fn lines() -> Vec<String> {
    GESTURES
        .iter()
        .map(|gesture| {
            let key = gesture.key.map_or_else(String::new, Key::label);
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
        assert!(MENU.is(KeyCode::Char(' ')) && HELP.is(KeyCode::Char('?')));
        assert_eq!(
            lines(),
            [
                "↵    opens an agent, to read it; there, i writes to it",
                "M    answers who waits for you, named at the top",
                "L    links a session you started yourself to a lead or a mission",
                "␣    opens the menu: new agent, theme, setup, all keys",
            ]
        );
    }
}
