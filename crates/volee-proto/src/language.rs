//! The language of the AI (ADR 0091): the one every AI volee starts or asks
//! writes to the person in. The interface of volee itself stays in English.
//!
//! It is the person's choice, or a guess that is said to be one. The name is
//! a free text kept as the person wrote it ("français", "pt-BR"), and is
//! passed as data: see `volee_config::language` for what is refused.

use serde::{Deserialize, Serialize};

use crate::methods::{Empty, Method};

/// The key of the setting, for `settings.set`.
pub const KEY: &str = "ai.language";

/// What it is when nobody chose and nothing lets volee guess.
pub const ENGLISH: &str = "English";

/// What every screen says beside it: volee gives the language in the
/// instructions of what it starts, and cannot hide the person's own files.
pub const OWN_INSTRUCTIONS: &str = "your own Claude Code instructions are read by every session \
                                    and can win over it";

/// Where a language is known from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whence {
    /// The person chose it in volee: the guided start, the Settings, a command.
    Volee,
    /// The person wrote it in `config.lua`.
    ConfigLua,
    /// A guess: the `language` setting of Claude Code.
    ClaudeCode,
    /// Nothing says: it is English.
    Nothing,
    /// From a volee newer than this one.
    #[default]
    #[serde(other)]
    Unknown,
}

impl Whence {
    /// In words, after "from".
    pub fn words(self) -> &'static str {
        match self {
            Self::Volee => "your choice in volee",
            Self::ConfigLua => "your config.lua",
            Self::ClaudeCode => "the language setting of Claude Code",
            Self::Nothing => "nothing: no language is set anywhere",
            Self::Unknown => "a source this volee does not know",
        }
    }
}

/// Whether this install was asked its language: the one field of the guided
/// start, shown once to an install that was there before (ADR 0091).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Asked {
    /// Never: the field is still to show, once, when nothing else waits.
    #[default]
    Never,
    /// The person chose, there or anywhere else: nothing is asked.
    Chosen,
    /// Asked, and they passed: the guess is kept as a guess, and the field
    /// is not shown again. The Settings always have the line.
    Skipped,
}

/// A language volee guessed, and from what.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guess {
    /// The name, as its source writes it.
    pub value: String,
    /// What it was read from.
    pub from: Whence,
}

/// The language of the AI as it holds now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiLanguage {
    /// The name, as the person typed it or as its source writes it.
    pub value: String,
    /// Whether the person chose it. Otherwise it is a guess, and is said to be.
    #[serde(default)]
    pub chosen: bool,
    /// Where `value` comes from.
    #[serde(default)]
    pub from: Whence,
    /// When it was chosen in volee, in milliseconds since the Unix epoch.
    /// `None` for a guess, for a line of `config.lua`, and when it is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    /// What it is without the person's choice: what taking the choice back
    /// returns to. `None` when nothing lets volee guess: English then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guess: Option<Guess>,
    /// What the field of the guided start is filled with in advance: the
    /// guess, else the language of the system. Nothing is kept until the
    /// person confirms it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefill: Option<String>,
    /// Whether this install was asked.
    #[serde(default)]
    pub asked: Asked,
    /// What a source said that was not used, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

impl AiLanguage {
    /// The language the agents volee starts are told to write to the person
    /// in: a choice, or a guess read somewhere. None when nothing says: an
    /// agent is then told nothing, and answers as it is spoken to.
    pub fn told(&self) -> Option<&str> {
        (self.chosen || self.guess.is_some()).then_some(self.value.as_str())
    }

    /// How it is known, on one line: "chosen by you" or "a guess: you never
    /// chose", and from where.
    pub fn known(&self) -> String {
        match (self.chosen, self.from) {
            (true, Whence::ConfigLua) => "chosen by you, in config.lua".to_owned(),
            (true, _) => "chosen by you".to_owned(),
            (false, Whence::Nothing) => {
                "a guess: you never chose, and nothing says another language".to_owned()
            }
            (false, from) => format!("a guess: you never chose. From {}", from.words()),
        }
    }
}

/// A text an AI wrote for the person, when it did not come back in the
/// language that was asked: "asked in German, came back in French".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameBack {
    /// The language that was asked for.
    pub asked: String,
    /// The language the text is in, as who wrote it says; `None` when volee
    /// only knows that it is another one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<String>,
}

impl CameBack {
    /// In words. The person's own instructions are the usual reason, and
    /// volee does not read them: it says "can", never "did".
    pub fn says(&self) -> String {
        let back = self.wrote.as_deref().map_or_else(
            || "came back in another language".to_owned(),
            |wrote| format!("came back in {wrote}"),
        );
        format!("asked in {}, {back}: {OWN_INSTRUCTIONS}", self.asked)
    }
}

/// The person passed the question: the guess stays a guess, and the field is
/// not shown again. For the person only.
#[derive(Clone, Copy, Debug)]
pub struct LanguageSkip;

impl Method for LanguageSkip {
    const NAME: &'static str = "language.skip";
    type Params = Empty;
    type Output = crate::act::Acted;
}

/// The language of the AI, and how it is known.
#[derive(Clone, Copy, Debug)]
pub struct LanguageGet;

impl Method for LanguageGet {
    const NAME: &'static str = "language.get";
    type Params = Empty;
    type Output = AiLanguage;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_and_a_guess_are_never_said_the_same_way() {
        let chosen = AiLanguage {
            value: "français".into(),
            chosen: true,
            from: Whence::Volee,
            at: Some(1),
            ..AiLanguage::default()
        };
        assert_eq!(chosen.known(), "chosen by you");
        assert_eq!(chosen.told(), Some("français"));
        let guessed = AiLanguage {
            value: "french".into(),
            from: Whence::ClaudeCode,
            guess: Some(Guess {
                value: "french".into(),
                from: Whence::ClaudeCode,
            }),
            ..AiLanguage::default()
        };
        assert_eq!(
            guessed.known(),
            "a guess: you never chose. From the language setting of Claude Code"
        );
        assert_eq!(guessed.told(), Some("french"));
        let nothing = AiLanguage {
            value: ENGLISH.into(),
            from: Whence::Nothing,
            ..AiLanguage::default()
        };
        assert!(nothing.known().starts_with("a guess: you never chose"));
        assert_eq!(nothing.told(), None, "an agent is told nothing");
    }

    #[test]
    fn a_text_in_another_language_says_what_was_asked() {
        let back = CameBack {
            asked: "Deutsch".into(),
            wrote: Some("French".into()),
        };
        assert!(
            back.says()
                .starts_with("asked in Deutsch, came back in French: your own")
        );
        let unknown: Whence = serde_json::from_str("\"later\"").unwrap();
        assert_eq!(unknown, Whence::Unknown);
        assert_eq!(LanguageGet::NAME, "language.get");
    }
}
