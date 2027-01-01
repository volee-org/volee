//! The language of the AI in the guided start (ADR 0091): one field, filled in
//! advance with what volee guesses, asked first, before what volee found. `↵` keeps what is
//! written as the person's choice; `esc` passes, and the guess stays a guess.
//! It is part of a setup only when the daemon says nobody chose nor passed.
//! Nothing is written here: the answer is one of the lines `y` writes.

use ratatui::crossterm::event::KeyCode;
use ratatui::style::Style;
use volee_proto::language::{AiLanguage, Asked};

use super::{Step, Task, Wizard};
use crate::act::draw::honest;
use crate::draw::windows::wrap;
use crate::language::{Field, HINT, Typed, guessed_from};
use crate::theme::{self, bold, fg};

const QUESTION: &str = "In which language do you want the AI to write to you?";
const IS: [&str; 3] = [
    "what your lead and your agents answer, ask and report to you",
    "the explanations of a change and the words in their diagrams",
    "the summaries of what was asked and of what was done",
];
const IS_NOT: [&str; 3] = [
    "the language of volee: its screens stay in English",
    "the language of what goes into a repository: code, commits and documents follow the rules \
     of each repository",
    "a translation of the code: its names are never translated",
];
const LATER: &str = "Everything the AI writes to you is in that language until you change it, in \
                     the settings (,). If you skip, the guess is kept and shown there as a guess, \
                     not as your choice.";

/// What the person answered on the step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// The name they kept.
    Name(String),
    /// They passed: the guess stays a guess.
    Passed,
}

/// The step, while this setup asks it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LanguageStep {
    pub(crate) field: Field,
    /// Where the guess comes from, as the daemon said it.
    guess: String,
    /// What the person answered, once they went through the step.
    pub(crate) kept: Option<Answer>,
    /// Why `↵` did not keep what is written.
    refused: Option<String>,
    /// The person pressed a key in it: what is written is theirs from then on.
    touched: bool,
}

impl Wizard {
    /// Makes the field part of this setup, or not: only while nobody chose nor
    /// passed. It is settled before the first choice, as the other question.
    pub(crate) fn ask_language(&mut self, language: Option<&AiLanguage>) {
        if !matches!(self.step, Step::Looking | Step::Language | Step::Found) {
            return;
        }
        let asks = language.filter(|language| language.asked == Asked::Never);
        self.language = match (asks, self.language.take()) {
            // Until a key is pressed the field follows what the daemon says: a
            // guess that comes a moment late is the one `↵` would keep.
            (Some(language), Some(step)) if !step.touched => Some(LanguageStep {
                field: Field::of(Some(language)),
                guess: guessed_from(language),
                ..step
            }),
            (Some(_), Some(step)) => Some(step),
            (Some(language), None) => Some(LanguageStep {
                field: Field::of(Some(language)),
                guess: guessed_from(language),
                kept: None,
                refused: None,
                touched: false,
            }),
            (None, _) => None,
        };
    }

    /// What `y` writes of the language: a name, or that the person passed.
    /// Nothing when this setup did not ask, or the step was not gone through.
    pub(crate) fn language_task(&self) -> Option<Task> {
        let kept = self.language.as_ref()?.kept.clone()?;
        Some(Task::Language(match kept {
            Answer::Name(name) => Some(name),
            Answer::Passed => None,
        }))
    }

    /// Whether the setup opens on the field: it is asked, and the person did
    /// not go through it yet. It comes first, before what volee found.
    pub(super) fn language_is_asked_first(&self) -> bool {
        (self.language.as_ref()).is_some_and(|step| step.kept.is_none())
    }

    /// A key on the field. Every letter is text: none leaves the setup.
    pub(super) fn language_key(&mut self, key: KeyCode) {
        let Some(step) = &mut self.language else {
            self.step = Step::Found;
            return;
        };
        step.refused = None;
        step.touched = true;
        match step.field.key(key) {
            Typed::Kept(name) => {
                step.kept = Some(Answer::Name(name));
                self.step = Step::Found;
            }
            Typed::Left => {
                step.kept = Some(Answer::Passed);
                self.step = Step::Found;
            }
            Typed::Refused(why) => step.refused = Some(why),
            Typed::Stay => {}
        }
        self.cursor = 0;
    }
}

/// What `y` says it writes for `kept`.
pub(super) fn file_line(kept: Option<&str>) -> String {
    match kept {
        Some(name) => format!("settings.json: the language of the AI, “{}”", honest(name)),
        None => "settings.json: the language of the AI stays a guess, not asked again".to_owned(),
    }
}

/// What the last screen says was written for `kept`.
pub(super) fn wrote(kept: Option<&str>) -> (String, Style) {
    let line = match kept {
        Some(name) => format!("✓ language of the AI: {}, your choice", honest(name)),
        None => "✓ language of the AI: the guess is kept, as a guess".to_owned(),
    };
    (line, fg(theme::DIM))
}

/// The keys of the step, which name what `↵` would keep.
pub(super) fn keys(wizard: &Wizard) -> String {
    let written = (wizard.language.as_ref())
        .and_then(|step| volee_config::language::clean(&step.field.text).ok());
    let keep = written.map_or_else(
        || "↵ keep".to_owned(),
        |name| format!("↵ keep “{}”", honest(&name)),
    );
    format!("{keep}   type another language   ⌫ erase   esc pass   ctrl+c quit")
}

/// The step as drawn: its lines, and the line of the field.
pub(super) fn lines(
    wizard: &Wizard,
    (wide, room): (usize, usize),
) -> (Vec<(String, Style)>, usize) {
    let Some(step) = &wizard.language else {
        return (Vec::new(), 0);
    };
    let roomy = room >= 24;
    let mut lines = Vec::new();
    let say = |lines: &mut Vec<(String, Style)>, indent: &str, text: &str, style: Style| {
        let room = wide.saturating_sub(indent.chars().count() + 4).max(20);
        for (at, line) in wrap(text, room).into_iter().enumerate() {
            let indent = if at == 0 {
                indent.to_owned()
            } else {
                " ".repeat(indent.chars().count())
            };
            lines.push((format!("{indent}{line}"), style));
        }
    };
    lines.push((String::new(), fg(theme::TEXT)));
    say(&mut lines, "", QUESTION, bold(theme::TEXT));
    lines.push((String::new(), fg(theme::TEXT)));
    let cursor = lines.len();
    // The hint is beside the field only when the whole of it fits.
    let typed = format!("▸ {}", step.field.shown());
    let long = typed.chars().count() + 3 + HINT.chars().count();
    let field = if long + 4 <= wide {
        let gap = wide - 4 - typed.chars().count() - HINT.chars().count();
        format!("{typed}{}{HINT}", " ".repeat(gap))
    } else {
        typed
    };
    lines.push((field, bold(theme::LAVENDER)));
    match &step.refused {
        Some(why) => say(&mut lines, "  ", why, fg(theme::YELLOW)),
        None => say(&mut lines, "  ", &step.guess, fg(theme::DIM)),
    }
    lines.push((String::new(), fg(theme::TEXT)));
    say(
        &mut lines,
        "",
        "It is the language of what the AI writes to you:",
        fg(theme::TEXT),
    );
    for one in IS {
        say(&mut lines, "  ✓ ", one, fg(theme::TEXT));
    }
    if roomy {
        lines.push((String::new(), fg(theme::TEXT)));
    }
    say(&mut lines, "", "It is not:", fg(theme::TEXT));
    for one in IS_NOT {
        say(&mut lines, "  · ", one, fg(theme::TEXT));
    }
    if roomy {
        lines.push((String::new(), fg(theme::TEXT)));
        say(&mut lines, "", LATER, fg(theme::DIM));
    }
    (lines, cursor)
}
