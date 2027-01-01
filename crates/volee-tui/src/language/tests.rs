//! The field a language is typed in, and the made-up languages of the tests.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use volee_proto::language::{AiLanguage, Asked, Guess, Whence};

use super::{Field, HINT, Typed, guessed_from};

/// A language the person chose in volee.
pub(crate) fn chosen(name: &str) -> AiLanguage {
    AiLanguage {
        value: name.to_owned(),
        chosen: true,
        from: Whence::Volee,
        asked: Asked::Chosen,
        ..AiLanguage::default()
    }
}

/// A language volee guesses from the setting of Claude Code.
pub(crate) fn guessed(name: &str, asked: Asked) -> AiLanguage {
    AiLanguage {
        value: name.to_owned(),
        from: Whence::ClaudeCode,
        guess: Some(Guess {
            value: name.to_owned(),
            from: Whence::ClaudeCode,
        }),
        prefill: Some(name.to_owned()),
        asked,
        ..AiLanguage::default()
    }
}

/// Nothing says a language: English, and the system's as a start.
pub(crate) fn nothing_known(prefill: Option<&str>) -> AiLanguage {
    AiLanguage {
        value: "English".to_owned(),
        from: Whence::Nothing,
        prefill: prefill.map(str::to_owned),
        ..AiLanguage::default()
    }
}

fn line(field: &Field, width: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, 1));
    field.draw(&mut buffer, Rect::new(0, 0, width, 1));
    let line: String = (0..width).map(|x| buffer[(x, 0)].symbol()).collect();
    line.trim_end().to_owned()
}

#[test]
fn the_field_opens_on_the_choice_then_the_guess_then_what_is_proposed() {
    assert_eq!(Field::of(Some(&chosen("Deutsch"))).text, "Deutsch");
    let guess = guessed("français", Asked::Never);
    assert_eq!(Field::of(Some(&guess)).text, "français");
    assert_eq!(Field::of(Some(&nothing_known(Some("fr-FR")))).text, "fr-FR");
    assert_eq!(Field::of(Some(&nothing_known(None))).text, "");
    assert_eq!(Field::of(None).text, "");
}

#[test]
fn every_letter_is_text_and_enter_keeps_the_name_as_the_daemon_would() {
    let mut field = Field::default();
    for c in " pt-BR  q,".chars() {
        assert_eq!(field.key(KeyCode::Char(c)), Typed::Stay);
    }
    assert_eq!(field.text, " pt-BR  q,");
    field.key(KeyCode::Backspace);
    field.key(KeyCode::Backspace);
    assert_eq!(field.key(KeyCode::Enter), Typed::Kept("pt-BR".to_owned()));
    assert_eq!(field.key(KeyCode::Esc), Typed::Left);
}

#[test]
fn what_is_not_the_name_of_a_language_is_refused_with_its_reason() {
    let mut field = Field::default();
    let Typed::Refused(why) = field.key(KeyCode::Enter) else {
        panic!("an empty name was kept");
    };
    assert_ne!(why, "");
    // No more than the daemon keeps.
    for _ in 0..200 {
        field.key(KeyCode::Char('a'));
    }
    assert_eq!(field.text.chars().count(), volee_config::language::MOST);
}

#[test]
fn the_hint_is_dropped_when_it_does_not_fit_and_never_cut() {
    let field = Field {
        text: "français".to_owned(),
    };
    let wide = line(&field, 70);
    assert!(wide.starts_with("▸ français▏"), "{wide}");
    assert!(wide.ends_with(HINT), "{wide}");
    let narrow = line(&field, 48);
    assert_eq!(narrow, "▸ français▏");
}

#[test]
fn a_guess_says_where_it_comes_from() {
    assert_eq!(
        guessed_from(&guessed("français", Asked::Never)),
        "a guess: the language setting of Claude Code says “français”"
    );
    assert_eq!(
        guessed_from(&nothing_known(None)),
        "a guess: nothing says another language, so English"
    );
}
