//! The language of the AI, asked once of an install that was there before
//! (ADR 0091): a window over the tree, at a calm moment, and never twice.
//!
//! `↵` keeps what is written as the person's choice. `esc` keeps the guess as
//! a guess and tells the daemon that the question was passed (`language.skip`),
//! so that it is not put again. A new install is asked by the guided start.

use std::path::Path;
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use volee_proto::act::Acted;
use volee_proto::blocking;
use volee_proto::language::{AiLanguage, Asked, KEY, LanguageSkip};
use volee_proto::methods::Empty;

use super::{Field, Typed, guessed_from};
use crate::act::draw::honest;
use crate::app::{App, Effect, Overlay};
use crate::draw::windows::{keys, open_at};
use crate::settings::paragraph;
use crate::theme::{self, bold, fg};

const UPDATED: &str = "volee was updated. One thing to tell it, once:";
const QUESTION: &str = "In which language do you want the AI to write to you?";
const ABOUT: &str = "The AI review, the explanation of a change and the summaries of a work are \
                     written in that language, and your agents are told to write to you in it. \
                     Names in the code are never translated, and volee's own screens stay in \
                     English.";
/// From this many columns on, the hint is beside the field.
const HINT_FROM: u16 = 110;
const LATER: &str = "To change it later: the Settings (,) or volee language in a shell.";

/// The window: what is typed, and why `↵` did not keep it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub(crate) field: Field,
    refused: Option<String>,
    /// The person pressed a key in it: what is written is theirs from then on.
    touched: bool,
}

/// Tells the daemon that the question was passed.
pub(crate) fn skip(socket: &Path) -> Acted {
    blocking::call::<LanguageSkip>(socket, Empty {}, Duration::from_secs(10)).unwrap_or_else(
        |error| Acted {
            ok: false,
            message: error.to_string(),
        },
    )
}

impl App {
    /// Whether the question is due: the daemon says nobody chose nor passed,
    /// it was not put in this run, the guided start is not there (it asks a
    /// new install itself), and this is a calm moment: nothing is open, nothing
    /// waits for the person, and the question about good practice is neither
    /// on screen nor due, since it comes first.
    pub(crate) fn language_question_is_due(&self) -> bool {
        let never = (self.snapshot.language.as_deref())
            .is_some_and(|language| language.asked == Asked::Never);
        never
            && !self.language_asked
            && self.overlay.is_none()
            && self.setup.is_none()
            && self.live.is_none()
            && self.snapshot.decisions.is_empty()
            && !self.snapshot.agents.is_empty()
            && !self.practice_question_is_due()
    }

    /// Puts the question, when it is due. While it is on screen and the person
    /// typed nothing, the field follows what the daemon says: a guess that
    /// comes a moment later is the one `↵` would keep.
    pub(crate) fn ask_language_once(&mut self) {
        let now = Field::of(self.snapshot.language.as_deref());
        if let Some(Overlay::LanguageQuestion(question)) = &mut self.overlay
            && !question.touched
        {
            question.field = now;
            return;
        }
        if self.language_question_is_due() {
            self.language_asked = true;
            let field = Field::of(self.snapshot.language.as_deref());
            self.overlay = Some(Overlay::LanguageQuestion(Box::new(Question {
                field,
                ..Question::default()
            })));
        }
    }

    /// The keys of the question. Every letter is text.
    pub(crate) fn language_question_key(
        &mut self,
        mut question: Box<Question>,
        code: KeyCode,
    ) -> Option<Effect> {
        question.refused = None;
        question.touched = true;
        match question.field.key(code) {
            Typed::Kept(name) => {
                self.overlay = None;
                self.note = Some(format!(
                    "language of the AI: {}, your choice. The settings (,) change it",
                    honest(&name)
                ));
                return self.change_setting(KEY, Some(name.into()));
            }
            Typed::Left => {
                self.overlay = None;
                self.note = Some(
                    "language of the AI: the guess is kept, as a guess. The settings (,) change it"
                        .to_owned(),
                );
                return Some(Effect::SkipLanguage);
            }
            Typed::Refused(why) => question.refused = Some(why),
            Typed::Stay => {}
        }
        self.overlay = Some(Overlay::LanguageQuestion(question));
        None
    }

    /// What the daemon said of a question passed: only a refusal is news.
    pub(crate) fn language_said(&mut self, said: &Acted) {
        if !said.ok {
            self.note = Some(format!("not kept: {}", said.message));
        }
    }
}

/// What the guess is, in one line under the field.
fn guess_line(language: Option<&AiLanguage>) -> String {
    match language {
        Some(language) if language.chosen => honest(&language.known()),
        Some(language) => guessed_from(language),
        None => String::new(),
    }
}

/// The window, in the middle of `area`.
pub(crate) fn draw(app: &App, question: &Question, buffer: &mut Buffer, area: Rect) {
    let width = 96.min(area.width.saturating_sub(4));
    let height = 18.min(area.height.saturating_sub(2));
    let at = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let inside = open_at(buffer, at, "The language of the AI · asked once");
    if inside.width < 24 || inside.height < 8 {
        return;
    }
    let mut room = Rect::new(
        inside.x + 2,
        inside.y + 1,
        inside.width - 4,
        inside.height.saturating_sub(3),
    );
    let down = |room: &mut Rect, lines: u16| {
        let lines = lines.min(room.height);
        room.y += lines;
        room.height -= lines;
    };
    let took = paragraph(buffer, room, UPDATED, 2, fg(theme::YELLOW));
    down(&mut room, took);
    let took = paragraph(buffer, room, QUESTION, 2, bold(theme::LAVENDER));
    down(&mut room, took + 1);
    if room.height > 0 {
        // On a narrow screen the hint goes: the question and the keys say enough.
        let hint = area.width >= HINT_FROM;
        question
            .field
            .draw(buffer, Rect { height: 1, ..room }, hint);
        down(&mut room, 1);
    }
    let under = Rect::new(
        room.x + 2,
        room.y,
        room.width.saturating_sub(2),
        room.height,
    );
    let (said, style) = match &question.refused {
        Some(why) => (why.clone(), fg(theme::YELLOW)),
        None => (guess_line(app.snapshot.language.as_deref()), fg(theme::DIM)),
    };
    let took = paragraph(buffer, under, &said, 2, style);
    down(&mut room, took + 1);
    let took = paragraph(buffer, room, ABOUT, 4, fg(theme::TEXT));
    down(&mut room, took + 1);
    paragraph(buffer, room, LATER, 2, fg(theme::DIM));
    let written = volee_config::language::clean(&question.field.text).ok();
    let keep = written.map_or_else(
        || "↵ keep it as your choice".to_owned(),
        |name| format!("↵ keep “{}” as your choice", honest(&name)),
    );
    let words = format!("{keep}   type another language   ⌫ erase   esc keep the guess");
    keys(
        buffer,
        inside.x + 2,
        inside.bottom() - 1,
        inside.width - 4,
        &words,
    );
}
