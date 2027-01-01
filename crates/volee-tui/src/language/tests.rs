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
    field.draw(&mut buffer, Rect::new(0, 0, width, 1), true);
    let line: String = (0..width).map(|x| buffer[(x, 0)].symbol()).collect();
    line.trim_end().to_owned()
}

#[test]
fn the_field_opens_on_the_choice_then_the_guess_then_english() {
    assert_eq!(Field::of(Some(&chosen("Deutsch"))).text, "Deutsch");
    let guess = guessed("français", Asked::Never);
    assert_eq!(Field::of(Some(&guess)).text, "français");
    // The code of the system's language is nobody's word: English, as the line says.
    assert_eq!(
        Field::of(Some(&nothing_known(Some("fr-FR")))).text,
        "English"
    );
    assert_eq!(Field::of(Some(&nothing_known(None))).text, "English");
    // A code that Claude Code's setting holds is shown as it is written there.
    assert_eq!(
        Field::of(Some(&guessed("pt-BR", Asked::Never))).text,
        "pt-BR"
    );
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

mod once {
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use serde_json::json;
    use volee_proto::language::{AiLanguage, Asked, KEY};
    use volee_proto::ui::Snapshot;

    use super::{chosen, guessed, nothing_known};
    use crate::app::{App, Effect, Overlay};
    use crate::fixture::snapshot;
    use crate::screen_tests::{app, screen};

    /// A calm moment: nothing waits for the person, and the daemon says the
    /// language as `language`.
    fn calm(language: Option<AiLanguage>) -> Snapshot {
        let mut next = snapshot();
        next.decisions.clear();
        next.settings = crate::settings::invented();
        next.language = language.map(Box::new);
        next
    }

    fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
        app.key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn asked(app: &App) -> bool {
        matches!(app.overlay, Some(Overlay::LanguageQuestion(_)))
    }

    fn put(language: AiLanguage) -> App {
        let mut app = app();
        app.take(calm(Some(language)));
        assert!(asked(&app), "the question is not there");
        app
    }

    #[test]
    fn an_install_that_never_answered_is_asked_at_a_calm_moment() {
        let app = put(guessed("français", Asked::Never));
        let Some(Overlay::LanguageQuestion(question)) = &app.overlay else {
            unreachable!()
        };
        // Filled in advance with the guess.
        assert_eq!(question.field.text, "français");
    }

    #[test]
    fn the_field_follows_a_guess_that_comes_later_until_a_key_is_pressed() {
        let mut app = put(nothing_known(Some("en-US")));
        app.take(calm(Some(guessed("français", Asked::Never))));
        let Some(Overlay::LanguageQuestion(question)) = &app.overlay else {
            panic!("the question left");
        };
        assert_eq!(question.field.text, "français");
        // What the person typed is theirs: no snapshot writes over it.
        key(&mut app, KeyCode::Char('x'));
        app.take(calm(Some(guessed("Deutsch", Asked::Never))));
        let Some(Overlay::LanguageQuestion(question)) = &app.overlay else {
            panic!("the question left");
        };
        assert_eq!(question.field.text, "françaisx");
    }

    #[test]
    fn nobody_is_asked_once_chosen_once_passed_or_by_an_older_daemon() {
        for language in [
            Some(chosen("Deutsch")),
            Some(guessed("français", Asked::Skipped)),
            None,
        ] {
            let mut app = app();
            app.take(calm(language));
            assert_eq!(app.overlay, None);
        }
    }

    #[test]
    fn it_never_comes_on_top_of_what_waits_for_the_person() {
        let mut app = app();
        let mut next = calm(Some(guessed("français", Asked::Never)));
        next.decisions = snapshot().decisions;
        assert!(!next.decisions.is_empty(), "the fixture has decisions");
        app.take(next);
        assert_eq!(app.overlay, None);
        // Once it is answered, the next snapshot is a calm moment.
        app.take(calm(Some(guessed("français", Asked::Never))));
        assert!(asked(&app));
    }

    #[test]
    fn it_never_comes_on_top_of_a_window_nor_of_the_guided_start() {
        let mut app = app();
        app.take(calm(None));
        key(&mut app, KeyCode::Char(','));
        assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
        app.take(calm(Some(guessed("français", Asked::Never))));
        assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
        key(&mut app, KeyCode::Esc);
        // A new install is asked by the guided start, not by this window.
        let (wizard, _) = crate::setup::Wizard::new();
        app.setup = Some(Box::new(wizard));
        app.take(calm(Some(guessed("français", Asked::Never))));
        assert_eq!(app.overlay, None);
    }

    #[test]
    fn the_question_about_good_practice_comes_first() {
        let mut app = app();
        let mut next = calm(Some(guessed("français", Asked::Never)));
        next.practice.known = true;
        app.take(next.clone());
        assert!(matches!(app.overlay, Some(Overlay::PracticeQuestion(_))));
        // Still on screen at the next snapshot: the language waits.
        app.take(next.clone());
        assert!(matches!(app.overlay, Some(Overlay::PracticeQuestion(_))));
        assert!(key(&mut app, KeyCode::Esc).is_some());
        assert_eq!(app.overlay, None);
        next.practice.said.asked = true;
        app.take(next);
        assert!(asked(&app));
    }

    #[test]
    fn enter_keeps_what_is_written_as_the_choice_and_it_is_not_put_again() {
        let mut app = put(guessed("français", Asked::Never));
        let Some(Effect::Setting(params)) = key(&mut app, KeyCode::Enter) else {
            panic!("nothing was asked of the daemon");
        };
        assert_eq!(
            (params.key.as_str(), params.value),
            (KEY, Some(json!("français")))
        );
        assert_eq!(app.overlay, None);
        // The daemon has not heard yet: the same snapshot does not ask twice.
        app.take(calm(Some(guessed("français", Asked::Never))));
        assert_eq!(app.overlay, None);
    }

    #[test]
    fn another_language_is_typed_and_every_letter_is_text() {
        let mut app = put(guessed("français", Asked::Never));
        for _ in 0.."français".chars().count() {
            key(&mut app, KeyCode::Backspace);
        }
        // An empty name is refused, and the window says why.
        assert_eq!(key(&mut app, KeyCode::Enter), None);
        assert!(asked(&app));
        for c in "q, pt-BR".chars() {
            assert_eq!(key(&mut app, KeyCode::Char(c)), None);
        }
        assert!(asked(&app));
        for _ in 0.."q, pt-BR".len() {
            key(&mut app, KeyCode::Backspace);
        }
        for c in "pt-BR".chars() {
            key(&mut app, KeyCode::Char(c));
        }
        let Some(Effect::Setting(params)) = key(&mut app, KeyCode::Enter) else {
            panic!("nothing was asked of the daemon");
        };
        assert_eq!(params.value, Some(json!("pt-BR")));
    }

    #[test]
    fn esc_keeps_the_guess_tells_the_daemon_and_it_is_never_shown_again() {
        let mut app = put(guessed("français", Asked::Never));
        assert_eq!(key(&mut app, KeyCode::Esc), Some(Effect::SkipLanguage));
        assert_eq!(app.overlay, None);
        app.take(calm(Some(guessed("français", Asked::Never))));
        assert_eq!(app.overlay, None);
        app.take(calm(Some(guessed("français", Asked::Skipped))));
        assert_eq!(app.overlay, None);
    }

    #[test]
    fn the_window_at_two_sizes() {
        for (width, height) in [(200, 60), (100, 30)] {
            let mut app = put(guessed("français", Asked::Never));
            let shown = screen(&mut app, width, height);
            assert!(
                shown.contains("↵ keep “français” as your choice"),
                "{shown}"
            );
            assert!(shown.contains("esc keep the guess"), "{shown}");
            assert!(shown.contains("ASKED ONCE"), "{shown}");
            // At 100 columns the hint is dropped, not cut.
            assert_eq!(shown.contains(super::HINT), width == 200, "{shown}");
            assert!(!shown.contains("write it as you like: D\n"), "{shown}");
            insta::assert_snapshot!(format!("asked_once_{width}x{height}"), shown);
            let mut app = put(nothing_known(Some("fr-FR")));
            let shown = screen(&mut app, width, height);
            assert!(
                shown.contains("nothing says another language, so English"),
                "{shown}"
            );
            insta::assert_snapshot!(format!("asked_once_nothing_known_{width}x{height}"), shown);
        }
    }
}
