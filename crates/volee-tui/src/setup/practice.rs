//! The question of the guided start (ADR 0079): what volee does of good
//! practice by itself. Three positions in plain words, one example each, the
//! cursor on "volee proposes": `↵` alone is not a choice made on purpose, so it
//! never gives "volee looks after it". It is asked once: it is not part of a setup when
//! somebody answered already, or when the daemon does not know the setting.
//! Nothing is written here: the answer is one of the lines `y` writes.

use ratatui::style::Style;
use volee_core::practice::Position;

use super::{Step, Wizard};
use crate::draw::windows::wrap;
use crate::settings::practice::words;
use crate::theme::{self, bold, fg};

impl Wizard {
    /// Makes the question part of this setup, or not: `asks` when the daemon
    /// knows the setting and nobody answered. It is settled before the first
    /// choice: a setup that asked it goes on as it started, whatever is
    /// written meanwhile.
    pub(crate) fn ask_practice(&mut self, asks: bool) {
        if matches!(self.step, Step::Looking | Step::Found) {
            self.practice = asks.then_some(self.practice.unwrap_or_else(preselected));
        }
    }

    /// What the person chose on the step, when it is part of this setup.
    pub(crate) fn chosen_practice(&self) -> Option<Position> {
        let at = self.practice?;
        Position::ALL.get(at).copied()
    }

    /// The step after the colors: the question when it is asked, else the
    /// choices.
    pub(super) fn after_theme(&mut self) {
        if let Some(at) = self.practice {
            self.step = Step::Practice;
            self.cursor = at;
        } else {
            self.step = Step::Choices;
            self.cursor = 0;
        }
    }

    /// `↵` on the question: the line the cursor is on is kept for the choices.
    pub(super) fn keep_practice(&mut self) {
        self.practice = Some(self.cursor.min(Position::ALL.len() - 1));
        self.step = Step::Choices;
        self.cursor = 0;
    }

    /// `←` on the choices: back to the question when it is asked, else to the
    /// colors.
    pub(super) fn before_choices(&mut self) {
        if let Some(at) = self.practice {
            self.step = Step::Practice;
            self.cursor = at;
        } else {
            self.step = Step::Theme;
            self.cursor = 0;
        }
    }
}

/// The line the cursor starts on: "volee proposes", wherever it is in the
/// order the positions are asked in.
fn preselected() -> usize {
    Position::ALL
        .iter()
        .position(|one| *one == Position::Propose)
        .unwrap_or(Position::ALL.len() - 1)
}

/// What `y` says it writes for `position`.
pub(super) fn file_line(position: Position) -> String {
    format!("settings.json: good practice, {}", position.says())
}

/// The question as drawn: its lines, and the line of the cursor.
/// On a screen with little `room`, only the line of the cursor has its example,
/// so that the three positions are seen together.
pub(super) fn lines(
    wizard: &Wizard,
    (wide, room): (usize, usize),
) -> (Vec<(String, Style)>, usize) {
    let roomy = room >= 24;
    let mut lines = Vec::new();
    let mut cursor = 0;
    let say = |lines: &mut Vec<(String, Style)>, indent: &str, text: &str, style: Style| {
        let room = wide.saturating_sub(indent.len() + 4).max(20);
        for line in wrap(text, room) {
            lines.push((format!("{indent}{line}"), style));
        }
    };
    lines.push((String::new(), fg(theme::TEXT)));
    say(&mut lines, "", words::QUESTION, bold(theme::TEXT));
    lines.push((String::new(), fg(theme::TEXT)));
    for (at, position) in Position::ALL.into_iter().enumerate() {
        let selected = at == wizard.cursor;
        let (does, example) = words::position(position);
        let (pointer, style) = if selected {
            cursor = lines.len();
            ("▸", bold(theme::LAVENDER))
        } else {
            (" ", fg(theme::TEXT))
        };
        lines.push((format!("{pointer} {}", position.says()), style));
        say(&mut lines, "    ", does, fg(theme::TEXT));
        if roomy || selected {
            say(
                &mut lines,
                "    ",
                &format!("e.g. {example}"),
                fg(theme::DIM),
            );
        }
        if roomy {
            lines.push((String::new(), fg(theme::TEXT)));
        }
    }
    say(&mut lines, "", words::NEVER_AUTOMATIC, fg(theme::DIM));
    if roomy {
        say(&mut lines, "", words::LATER, fg(theme::DIM));
    }
    (lines, cursor)
}
