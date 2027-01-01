//! `volee language`: the language of the AI (ADR 0091), the one every AI
//! volee starts or asks writes to you in. Printed with how it is known: your
//! choice, or a guess and where it comes from. With a name it is chosen, with
//! `--guess` the choice is taken back. The interface of volee stays English.

use std::fmt::Write as _;

use anyhow::{Result, bail};
use serde_json::Value;
use volee_proto::language::{AiLanguage, Asked, KEY, LanguageGet, LanguageSkip, OWN_INSTRUCTIONS};
use volee_proto::methods::{Empty, Method};
use volee_proto::settings::{SetParams, SettingsSet};

use crate::connect::connect_or_start;
use crate::text::{one_line, printable};

/// What `volee language` was asked.
#[derive(Debug, clap::Args)]
pub(crate) struct LanguageAsked {
    /// The language the AI writes to you in, as you name it: français,
    /// Deutsch, pt-BR. One line, the name of a language. Only the person.
    #[arg(conflicts_with_all = ["guess", "skip"])]
    pub(crate) name: Option<String>,
    /// Take your choice back: it is the guess again. Only the person.
    #[arg(long, conflicts_with = "skip")]
    pub(crate) guess: bool,
    /// Keep the guess as a guess and do not be asked again. Only the person.
    #[arg(long)]
    pub(crate) skip: bool,
    /// Print what the daemon answers, as JSON.
    #[arg(long)]
    pub(crate) json: bool,
}

fn ask<M: Method>(params: M::Params) -> Result<M::Output> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async { Ok(connect_or_start().await?.call::<M>(params).await?) })
}

/// A day, from milliseconds since the Unix epoch, in UTC: `2027-01-01`.
fn day(at: i64) -> String {
    // Days since 1970-01-01, then the civil date (Howard Hinnant's algorithm).
    let days = at.div_euclid(86_400_000) + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// What a person reads of it.
pub(crate) fn text(now: &AiLanguage) -> String {
    let mut text = String::new();
    let _ = writeln!(text, "language of the AI: {}", one_line(&now.value));
    let when = now
        .at
        .map_or_else(String::new, |at| format!(" on {}", day(at)));
    let _ = writeln!(text, "  {}{when}", now.known());
    if now.chosen {
        let back = now.guess.as_ref().map_or_else(
            || "English: nothing says another language".to_owned(),
            |guess| format!("{}, from {}", one_line(&guess.value), guess.from.words()),
        );
        let _ = writeln!(text, "  without your choice it would be {back}");
    } else {
        let asked = match now.asked {
            Asked::Skipped => "you were asked and passed: volee does not ask again",
            _ => "you were not asked yet",
        };
        let _ = writeln!(text, "  {asked}. Choose with: volee language <name>");
    }
    let told = match now.told() {
        Some(name) => format!(
            "the agents volee starts are told to write to you in \"{}\"",
            one_line(name)
        ),
        None => "the agents volee starts are told no language: they answer as you write".to_owned(),
    };
    let _ = writeln!(text, "  {told}");
    let _ = writeln!(
        text,
        "  what goes into a repository follows its own rules; volee itself stays in English"
    );
    let _ = writeln!(text, "  {OWN_INSTRUCTIONS}");
    for note in &now.notes {
        let _ = writeln!(text, "  note: {}", printable(note));
    }
    text
}

pub(crate) fn run(asked: &LanguageAsked) -> Result<()> {
    let change = match (&asked.name, asked.guess) {
        (Some(name), _) => {
            // Checked here too, for the same words as the daemon's.
            let name = volee_config::language::clean(name).map_err(anyhow::Error::msg)?;
            Some(Some(Value::from(name)))
        }
        (None, true) => Some(None),
        (None, false) => None,
    };
    if let Some(value) = change {
        let done = ask::<SettingsSet>(SetParams {
            key: KEY.to_owned(),
            value,
        })?;
        if !done.ok {
            bail!("{}", printable(&done.message));
        }
    }
    if asked.skip {
        let done = ask::<LanguageSkip>(Empty {})?;
        if !done.ok {
            bail!("{}", printable(&done.message));
        }
    }
    let now = ask::<LanguageGet>(Empty {})?;
    if asked.json {
        println!("{}", serde_json::to_string_pretty(&now)?);
    } else {
        print!("{}", text(&now));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use volee_proto::language::{Guess, Whence};

    use super::*;

    #[test]
    fn a_day_is_read_from_milliseconds() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_798_761_600_000), "2027-01-01");
        assert_eq!(day(951_782_400_000), "2000-02-29");
    }

    #[test]
    fn a_choice_and_a_guess_are_printed_as_what_they_are() {
        let guess = Some(Guess {
            value: "french".to_owned(),
            from: Whence::ClaudeCode,
        });
        let chosen = AiLanguage {
            value: "Deutsch".to_owned(),
            chosen: true,
            from: Whence::Volee,
            at: Some(1_798_761_600_000),
            guess: guess.clone(),
            asked: Asked::Chosen,
            ..AiLanguage::default()
        };
        let printed = text(&chosen);
        let wanted = "language of the AI: Deutsch\n  chosen by you on 2027-01-01\n  without your \
                      choice it would be french, from the language setting of Claude Code\n";
        assert!(printed.starts_with(wanted), "{printed}");
        assert!(printed.contains("told to write to you in \"Deutsch\""));
        assert!(printed.contains("can win over it"));

        let guessed = AiLanguage {
            value: "french".to_owned(),
            from: Whence::ClaudeCode,
            guess,
            ..AiLanguage::default()
        };
        let printed = text(&guessed);
        assert!(
            printed.contains("a guess: you never chose. From the language setting of Claude Code"),
            "{printed}"
        );
        assert!(printed.contains("you were not asked yet"));

        let nothing = AiLanguage {
            value: "English".to_owned(),
            from: Whence::Nothing,
            asked: Asked::Skipped,
            notes: vec!["a note\u{1b}[2J".to_owned()],
            ..AiLanguage::default()
        };
        let printed = text(&nothing);
        assert!(printed.contains("you were asked and passed"), "{printed}");
        assert!(printed.contains("are told no language"));
        assert!(!printed.contains('\u{1b}'));
    }
}
