//! The language of the AI, as a person types it (ADR 0091): one field, the same
//! in the Settings, in the guided start and in the window asked once, and the
//! words that say where a language is known from.
//!
//! Nothing is kept here. What is typed is checked with the daemon's own rule
//! (`volee_config::language::clean`) and leaves as a change of the setting
//! `ai.language`; the daemon checks who asks.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;
use volee_proto::language::{AiLanguage, Asked, ENGLISH, Whence};

use crate::act::draw::honest;
use crate::draw::put;
use crate::theme::{self, bold, fg};

#[cfg(test)]
pub(crate) mod tests;

/// What is written beside the field while it has room.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the guided start and the window asked once draw it"
    )
)]
pub(crate) const HINT: &str = "write it as you like: Deutsch, pt-BR";

/// What the language is the language of, in one paragraph.
pub(crate) const ABOUT: &str = "What your lead and your agents write to you, the explanations of \
                                a change, their diagrams and the summaries are in this language. \
                                volee's own screens stay in English. What goes into a repository \
                                follows its own rules, and names of the code are never translated.";

/// The field a language is typed in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Field {
    pub(crate) text: String,
}

/// What a key did to the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// It goes on.
    Stay,
    /// `↵`: the name to keep, as the daemon would keep it.
    Kept(String),
    /// `↵` on what is not the name of a language, with the reason.
    Refused(String),
    /// `esc`.
    Left,
}

impl Field {
    /// The field as it opens: the person's choice, else what volee would
    /// guess, else what the daemon proposes to start from.
    pub(crate) fn of(language: Option<&AiLanguage>) -> Self {
        let text = language.map_or_else(String::new, |language| {
            (language.told().map(str::to_owned))
                .or_else(|| language.prefill.clone())
                .unwrap_or_default()
        });
        Self { text }
    }

    /// One key. Every letter is text here: none is a shortcut.
    pub(crate) fn key(&mut self, code: KeyCode) -> Typed {
        match code {
            KeyCode::Esc => return Typed::Left,
            KeyCode::Enter => {
                return match volee_config::language::clean(&self.text) {
                    Ok(name) => Typed::Kept(name),
                    Err(why) => Typed::Refused(why),
                };
            }
            KeyCode::Backspace => {
                self.text.pop();
            }
            KeyCode::Char(c)
                if !c.is_control() && self.text.chars().count() < volee_config::language::MOST =>
            {
                self.text.push(c);
            }
            _ => {}
        }
        Typed::Stay
    }

    /// What is typed, with the mark of where the next letter goes.
    pub(crate) fn shown(&self) -> String {
        format!("{}▏", honest(&self.text))
    }

    /// Draws the field on one line of `at`, and [`HINT`] on its right when the
    /// whole of it fits: it is dropped, never cut.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the guided start and the window asked once draw it"
        )
    )]
    pub(crate) fn draw(&self, buffer: &mut Buffer, at: Rect) {
        let Rect { x, y, width, .. } = at;
        put(buffer, x, y, 1, "▸", bold(theme::LAVENDER));
        let end = put(
            buffer,
            x + 2,
            y,
            width.saturating_sub(2),
            &self.shown(),
            bold(theme::TEXT),
        );
        let long = u16::try_from(HINT.width()).unwrap_or(u16::MAX);
        let from = (x + width).saturating_sub(long);
        if from >= end + 3 {
            put(buffer, from, y, long, HINT, fg(theme::DIM));
        }
    }
}

/// Where a guess comes from, in words: "the language setting of Claude Code
/// says “français”", or that nothing says another language.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the guided start and the window asked once draw it"
    )
)]
pub(crate) fn guessed_from(language: &AiLanguage) -> String {
    match &language.guess {
        Some(guess) if guess.from == Whence::ClaudeCode => format!(
            "a guess: the language setting of Claude Code says “{}”",
            honest(&guess.value)
        ),
        Some(guess) => format!("a guess, from {}", guess.from.words()),
        None => format!("a guess: nothing says another language, so {ENGLISH}"),
    }
}

/// What the person did of the question that is asked once.
pub(crate) fn asked(language: &AiLanguage) -> &'static str {
    match language.asked {
        Asked::Skipped => {
            "volee asked you once, and you kept the guess. ↵ chooses: your choice always wins \
             over a guess. It is not asked again."
        }
        _ => "You were not asked yet. ↵ chooses: your choice always wins over a guess.",
    }
}
