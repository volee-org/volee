//! The window as a person uses it: its keys, what it asks of the daemon, what
//! it shows when the daemon refuses, and how it looks at three sizes.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;
use volee_proto::act::Acted;
use volee_proto::settings::{Line, Setting, Source, find};

use super::invented;
use crate::app::{App, Effect, Overlay};
use crate::fixture::snapshot;
use crate::screen_tests::{app, screen};

/// The rows of a person who chose a few, `config.lua` holding the first.
fn rows() -> Vec<Setting> {
    let mut rows = invented();
    for row in &mut rows {
        match row.key.as_str() {
            "lead.answers" => {
                row.value = json!(true);
                row.source = Source::ConfigLua;
                row.lines = vec![Line {
                    number: 12,
                    text: "lead = { answers = true },".to_owned(),
                }];
            }
            "sound.permission" => {
                row.value = json!("Ping");
                row.source = Source::Chosen;
            }
            _ => {}
        }
    }
    rows
}

fn take(app: &mut App, settings: Vec<Setting>) {
    let mut next = snapshot();
    next.settings = settings;
    app.take(next);
}

fn with(settings: Vec<Setting>) -> App {
    let mut app = app();
    take(&mut app, settings);
    screen(&mut app, 120, 40);
    app
}

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

/// Opens the window and goes down to `name`.
fn on(app: &mut App, name: &str) {
    assert_eq!(key(app, KeyCode::Char(',')), None);
    let at = (app.snapshot.settings.iter())
        .position(|setting| setting.key == name)
        .unwrap();
    for _ in 0..at {
        key(app, KeyCode::Down);
    }
}

fn value(app: &App, name: &str) -> serde_json::Value {
    find(&app.snapshot.settings, name).unwrap().value.clone()
}

/// What was asked of the daemon.
fn asked(effect: Option<Effect>) -> (String, Option<serde_json::Value>) {
    let Some(Effect::Setting(params)) = effect else {
        panic!("not a change: {effect:?}");
    };
    (params.key, params.value)
}

fn said(app: &mut App, ok: bool, message: &str) -> Option<Effect> {
    app.setting_said(&Acted {
        ok,
        message: message.to_owned(),
    })
}

#[test]
fn a_change_is_on_screen_at_once_and_asked_of_the_daemon() {
    let mut app = with(invented());
    on(&mut app, "review.auto");
    let effect = key(&mut app, KeyCode::Right);
    assert_eq!(asked(effect), ("review.auto".to_owned(), Some(json!(true))));
    assert_eq!(value(&app, "review.auto"), json!(true));
    assert!(screen(&mut app, 120, 40).contains("✓ automatic review: on"));
    assert_eq!(said(&mut app, true, ""), None);
    // Back to its default.
    assert_eq!(
        asked(key(&mut app, KeyCode::Char('r'))),
        ("review.auto".to_owned(), None)
    );
    let row = find(&app.snapshot.settings, "review.auto").unwrap();
    assert_eq!((&row.value, row.source), (&json!(false), Source::Default));
    // `r` on what nobody chose does nothing.
    said(&mut app, true, "");
    assert_eq!(key(&mut app, KeyCode::Char('r')), None);
    // The three ways of the reports, around: two lines further down.
    for _ in 0..3 {
        key(&mut app, KeyCode::Down);
    }
    for expected in ["wait", "none", "wake"] {
        let effect = key(&mut app, KeyCode::Char(' '));
        assert_eq!(asked(effect).1, Some(json!(expected)));
        said(&mut app, true, "");
    }
    assert_eq!(key(&mut app, KeyCode::Esc), None);
    assert_eq!(app.overlay, None);
}

/// The window asked the daemon, which went away; the menu then wrote the file without
/// it. Its late no brings back neither what was there before nor what it was asked.
#[test]
fn a_late_answer_leaves_what_the_menu_kept_since() {
    for (row, keys, down) in [("theme", ['u', 't'], 1), ("birds_after", ['u', 'b'], 2)] {
        let mut app = with(invented());
        on(&mut app, row);
        let (name, first) = asked(key(&mut app, KeyCode::Right));
        assert_eq!(name, row);
        key(&mut app, KeyCode::Esc);
        key(&mut app, KeyCode::Char(' '));
        for c in keys {
            key(&mut app, KeyCode::Char(c));
        }
        for _ in 0..down {
            key(&mut app, KeyCode::Down);
        }
        let kept = match key(&mut app, KeyCode::Enter) {
            Some(Effect::KeepLook(look)) => json!(look.theme.unwrap()),
            Some(Effect::KeepWait(after)) => after.written(),
            other => panic!("{row}: nothing kept: {other:?}"),
        };
        assert_ne!(Some(&kept), first.as_ref(), "{row}");
        assert_ne!(kept, value(&with(invented()), row), "{row}");
        assert_eq!(value(&app, row), kept);
        assert_eq!(said(&mut app, false, "the daemon went away"), None);
        assert_eq!(value(&app, row), kept, "{row}");
        if row == "theme" {
            assert_eq!(json!(app.look.theme), kept);
        } else {
            assert_eq!(app.saver.waits.chosen.unwrap().written(), kept);
        }
    }
}

#[test]
fn a_refused_change_goes_back_and_says_why() {
    let mut app = with(invented());
    on(&mut app, "sound.volume");
    // Held down: one change goes, the last one waits for its answer.
    assert_eq!(asked(key(&mut app, KeyCode::Right)).1, Some(json!(75)));
    assert_eq!(key(&mut app, KeyCode::Right), None);
    assert_eq!(key(&mut app, KeyCode::Right), None);
    assert_eq!(value(&app, "sound.volume"), json!(85));
    // A snapshot built before does not move it back.
    take(&mut app, invented());
    assert_eq!(value(&app, "sound.volume"), json!(85));
    assert_eq!(asked(said(&mut app, true, "")).1, Some(json!(85)));
    assert_eq!(said(&mut app, false, "nothing changed: broken"), None);
    assert_eq!(value(&app, "sound.volume"), json!(75), "the one before");
    assert!(screen(&mut app, 120, 40).contains("nothing changed: broken"));
    // The first of two is refused: the second, chosen from it, goes too.
    key(&mut app, KeyCode::Left);
    key(&mut app, KeyCode::Left);
    assert_eq!(said(&mut app, false, "no"), None);
    assert_eq!(value(&app, "sound.volume"), json!(75));
    // Closed meanwhile: said on the bottom line.
    key(&mut app, KeyCode::Left);
    key(&mut app, KeyCode::Esc);
    said(&mut app, false, "the daemon is gone");
    assert!(app.note.as_deref().unwrap().contains("the daemon is gone"));
}

#[test]
fn letting_the_lead_answer_is_asked_and_taking_it_back_is_not() {
    let mut app = with(invented());
    on(&mut app, "lead.answers");
    assert_eq!(key(&mut app, KeyCode::Right), None);
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("Let the lead answer in your place"),
        "{shown}"
    );
    assert!(shown.contains("It can never accept the permission of a"));
    // Anything but `y` is no, `↵` included.
    for no in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char(' ')] {
        assert_eq!(key(&mut app, no), None);
        assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
        assert_eq!(value(&app, "lead.answers"), json!(false));
        assert_eq!(key(&mut app, KeyCode::Right), None);
    }
    let effect = key(&mut app, KeyCode::Char('y'));
    assert_eq!(
        asked(effect),
        ("lead.answers".to_owned(), Some(json!(true)))
    );
    said(&mut app, true, "");
    assert_eq!(asked(key(&mut app, KeyCode::Right)).1, Some(json!(false)));
}

#[test]
fn a_yes_changes_only_what_was_asked() {
    let mut app = with(invented());
    on(&mut app, "lead.answers");
    assert_eq!(key(&mut app, KeyCode::Right), None);
    // Another daemon lists something else on that line.
    let mut others = invented();
    others.retain(|row| row.key != "lead.answers");
    take(&mut app, others);
    let shown = screen(&mut app, 120, 40);
    assert!(!shown.contains("yes, I let it"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Char('y')), None);
    // And the question is closed: it does not come back with the line.
    take(&mut app, invented());
    assert_eq!(key(&mut app, KeyCode::Char('y')), None);
    assert_eq!(value(&app, "lead.answers"), json!(false));
}

#[test]
fn every_limit_of_the_lead_is_read_before_a_yes() {
    for (width, height) in [(190, 50), (120, 40), (80, 24)] {
        // Off, asked, and held by config.lua.
        for (settings, asks) in [(invented(), false), (invented(), true), (rows(), false)] {
            let mut app = with(settings);
            on(&mut app, "lead.answers");
            if asks {
                key(&mut app, KeyCode::Right);
            }
            let shown = screen(&mut app, width, height);
            for end in ["another lead.", " so."] {
                assert!(shown.contains(end), "{width}x{height}\n{shown}");
            }
            assert_eq!(shown.contains("y yes, I let it   esc no"), asks, "{shown}");
        }
    }
}

#[test]
fn a_line_config_lua_holds_changes_here_goes_back_and_opens_there() {
    let mut app = with(rows());
    on(&mut app, "lead.answers");
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("Written in config.lua"), "{shown}");
    assert!(shown.contains("12  lead = { answers = true },"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Char('r')), None, "nothing chosen");
    // Taken away here at once, and both are said.
    assert_eq!(
        asked(key(&mut app, KeyCode::Right)),
        ("lead.answers".to_owned(), Some(json!(false)))
    );
    said(&mut app, true, "");
    let row = find(&app.snapshot.settings, "lead.answers").unwrap();
    assert_eq!(
        (row.source, &row.config),
        (Source::Chosen, &Some(json!(true)))
    );
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("config.lua says \"on\""), "{shown}");
    assert!(shown.contains("12  lead = { answers = true },"), "{shown}");
    // Both ways back give the right again: each is asked, and is the line's yes.
    for back in [KeyCode::Char('r'), KeyCode::Right] {
        assert_eq!(key(&mut app, back), None);
        assert!(screen(&mut app, 120, 40).contains("Let the lead answer in your place"));
        assert_eq!(key(&mut app, KeyCode::Esc), None);
        assert_eq!(value(&app, "lead.answers"), json!(false));
    }
    key(&mut app, KeyCode::Char('r'));
    let effect = key(&mut app, KeyCode::Char('y'));
    assert_eq!(asked(effect), ("lead.answers".to_owned(), None));
    said(&mut app, true, "");
    let row = find(&app.snapshot.settings, "lead.answers").unwrap();
    assert!(row.on() && row.source == Source::ConfigLua && row.config.is_none());
    app.changing.folder = Some("/home/me/.config/volee".into());
    app.act.settings.editors = vec![volee_proto::act::EditorInfo {
        name: "nvim".to_owned(),
        run_in: volee_proto::act::RunIn::Pane,
    }];
    let Some(Effect::Open(crate::act::Open::Editor(params))) = key(&mut app, KeyCode::Char('e'))
    else {
        panic!("no editor");
    };
    assert_eq!(
        (params.file.as_deref(), params.line),
        (Some("config.lua"), 12)
    );
    assert_eq!(app.overlay, None);
}

#[test]
fn the_theme_and_the_sounds_are_heard_and_seen_from_here() {
    let mut app = with(rows());
    on(&mut app, "theme");
    let before = app.look.theme.clone();
    let (name, theme) = asked(key(&mut app, KeyCode::Right));
    assert_eq!(name, "theme");
    assert_ne!(app.look.theme, before, "on screen at once");
    assert_eq!(theme, Some(json!(app.look.theme)));
    said(&mut app, true, "");
    key(&mut app, KeyCode::Esc);
    on(&mut app, "sound.permission");
    let Some(Effect::PlaySound { name, .. }) = key(&mut app, KeyCode::Char('p')) else {
        panic!("nothing is played");
    };
    assert_eq!(name, "Ping");
}

#[test]
fn a_reminder_is_said_in_words_and_its_hours_make_no_sound() {
    let mut app = with(invented());
    on(&mut app, "sound.remind_after");
    assert!(screen(&mut app, 120, 40).contains("30 min"));
    for (value, shown) in [(60, "1 h"), (0, "never"), (10, "10 min")] {
        assert_eq!(asked(key(&mut app, KeyCode::Right)).1, Some(json!(value)));
        said(&mut app, true, "");
        let line = format!("✓ remind me after: {shown}");
        assert!(screen(&mut app, 120, 40).contains(&line), "{line}");
    }
    assert!(key(&mut app, KeyCode::Char('p')).is_some());
    key(&mut app, KeyCode::Down);
    assert_eq!(key(&mut app, KeyCode::Char('p')), None);
    assert_eq!(
        asked(key(&mut app, KeyCode::Right)),
        ("sound.quiet_hours".to_owned(), Some(json!("22:00-07:00")))
    );
}

#[test]
fn a_setting_of_a_newer_daemon_is_listed_by_its_name() {
    let mut rows = rows();
    let mut later = rows[1].clone();
    later.key = "later.on".to_owned();
    later.problem = Some("settings.json cannot be read".to_owned());
    rows.insert(2, later);
    let mut app = with(rows);
    on(&mut app, "later.on");
    let shown = screen(&mut app, 120, 40);
    assert!(shown.contains("▸ later.on"), "{shown}");
    assert!(shown.contains("settings.json cannot be read"), "{shown}");
}

#[test]
fn the_comma_is_a_letter_where_text_is_typed() {
    let mut app = with(rows());
    key(&mut app, KeyCode::Char('/'));
    key(&mut app, KeyCode::Char(','));
    assert_eq!((app.overlay.is_none(), &app.filter), (true, &",".into()));
    // A daemon too old to say its settings: said, and no empty window.
    let mut old = app_without();
    key(&mut old, KeyCode::Char(','));
    assert!(!matches!(old.overlay, Some(Overlay::Settings(_))));
}

fn app_without() -> App {
    with(Vec::new())
}

#[test]
fn the_window_at_three_sizes() {
    for (width, height) in [(190, 50), (120, 40), (80, 24)] {
        let mut app = with(rows());
        let shot = |app: &mut App, name: &str| {
            insta::assert_snapshot!(
                format!("settings_{name}_{width}x{height}"),
                screen(app, width, height)
            );
        };
        on(&mut app, "lead.answers");
        shot(&mut app, "held");
        key(&mut app, KeyCode::Right);
        shot(&mut app, "over");
        for _ in 0..8 {
            key(&mut app, KeyCode::Down);
        }
        shot(&mut app, "sound");
        // The last line, where a small screen scrolled.
        key(&mut app, KeyCode::Esc);
        key(&mut app, KeyCode::Char(','));
        key(&mut app, KeyCode::Up);
        shot(&mut app, "last");
        let mut app = with(invented());
        on(&mut app, "lead.answers");
        key(&mut app, KeyCode::Right);
        shot(&mut app, "asks");
    }
}

/// Beside the limits of the lead, which all stay on a small screen.
#[test]
fn what_claude_code_still_asks_is_on_the_line_of_a_lead_that_answers() {
    for (width, height) in [(190, 50), (120, 40), (80, 24)] {
        let mut app = with(rows());
        on(&mut app, "lead.answers");
        let says = "your lead can answer, but Claude Code";
        let shown = screen(&mut app, width, height);
        assert!(!shown.contains(says), "it does not count: {shown}");
        app.snapshot.lead_answers = true;
        assert!(app.snapshot.still_asked().is_some(), "a lead is there");
        let shown = screen(&mut app, width, height);
        assert!(shown.contains(says), "{shown}");
        assert!(shown.contains("Journal says"), "{shown}");
        insta::assert_snapshot!(format!("settings_still_asked_{width}x{height}"), shown);
        key(&mut app, KeyCode::Down);
        assert!(!screen(&mut app, width, height).contains(says));
    }
}

/// A folder of `config.lua` with these files of the person under `instructions`.
fn instructions(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let path = dir.path().join("instructions").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

/// Opens the window on the row of the person's instructions: the last one.
fn on_instructions(app: &mut App, config: &std::path::Path) {
    app.changing.folder = Some(config.to_path_buf());
    assert_eq!(key(app, KeyCode::Char(',')), None);
    key(app, KeyCode::Up);
}

#[test]
fn the_row_of_your_instructions_lists_them_and_e_opens_the_one_shown() {
    let dir = instructions(&[
        ("lead.md", "one\ntwo\nthree\n"),
        ("coordinator.md", "  \n"),
        ("worker.md", "always run the tests\n"),
        ("projects/shop/worker.md", "a\nb\n"),
    ]);
    let mut app = with(rows());
    app.act.settings.editors = vec![volee_proto::act::EditorInfo {
        name: "nvim".to_owned(),
        run_in: volee_proto::act::RunIn::Pane,
    }];
    on_instructions(&mut app, dir.path());
    for (width, height) in [(80, 24), (120, 40), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("▸ your instructions"), "{width}: {shown}");
        assert!(shown.contains("lead · 3 lines"), "{width}: {shown}");
        assert!(shown.contains("1 of 3"), "{width}: {shown}");
        assert!(shown.contains("e open it"), "{width}: {shown}");
        // A file that holds nothing is no file, and no word of one is shown.
        assert!(!shown.contains("coordinator ·"), "{width}: {shown}");
        assert!(!shown.contains("always run the tests"), "{width}: {shown}");
    }
    // Beside the list, every file with its size.
    let wide = screen(&mut app, 190, 50);
    assert!(wide.contains("worker  1 line"), "{wide}");
    assert!(wide.contains("worker in shop  2 lines"), "{wide}");
    assert_eq!(key(&mut app, KeyCode::Right), None);
    assert_eq!(key(&mut app, KeyCode::Right), None);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("worker in shop · 2 lines"), "{shown}");
    assert!(shown.contains("3 of 3"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Left), None);
    let Some(Effect::Open(crate::act::Open::Editor(params))) = key(&mut app, KeyCode::Char('e'))
    else {
        panic!("no editor");
    };
    assert_eq!(
        (params.file.as_deref(), params.line),
        (Some("worker.md"), 1)
    );
    assert_eq!(params.dir, Some(dir.path().join("instructions")));
    assert_eq!(app.overlay, None);
}

#[test]
fn with_no_instructions_the_row_says_where_one_would_go_and_volee_creates_none() {
    let dir = instructions(&[]);
    let mut app = with(rows());
    on_instructions(&mut app, dir.path());
    let would = dir.path().join("instructions").join("worker.md");
    for (width, height) in [(80, 24), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("▸ your instructions"), "{width}: {shown}");
        assert!(shown.contains("volee creates none"), "{width}: {shown}");
        assert!(!shown.contains("e open it"), "{width}: {shown}");
    }
    assert_eq!(key(&mut app, KeyCode::Char('e')), None);
    let Some(Overlay::Settings(window)) = &app.overlay else {
        panic!("the window closed");
    };
    let (kept, said) = window.said.clone().unwrap();
    assert!(!kept && said.contains("volee creates no file"), "{said}");
    assert!(said.contains(&would.display().to_string()), "{said}");
    assert!(!dir.path().join("instructions").exists());
    // The arrows still go round every line.
    assert_eq!(key(&mut app, KeyCode::Down), None);
    assert!(screen(&mut app, 120, 40).contains("▸ the lead answers for me"));
}

#[test]
fn without_a_known_folder_the_window_has_no_row_for_instructions() {
    let mut app = with(rows());
    assert_eq!(key(&mut app, KeyCode::Char(',')), None);
    key(&mut app, KeyCode::Up);
    let shown = screen(&mut app, 190, 50);
    assert!(!shown.contains("your instructions"), "{shown}");
}

/// The rows with a language of the AI beside them, as the daemon says both.
fn with_language(language: volee_proto::language::AiLanguage, source: Source) -> App {
    let mut rows = rows();
    for row in &mut rows {
        if row.key == volee_proto::language::KEY {
            row.source = source;
            if language.chosen {
                row.value = json!(language.value);
            }
        }
    }
    let mut app = app();
    let mut next = snapshot();
    next.settings = rows;
    next.language = Some(Box::new(language));
    app.take(next);
    screen(&mut app, 120, 40);
    app
}

#[test]
fn the_explanation_of_a_change_has_three_values_and_writes_its_key() {
    let mut app = with(rows());
    on(&mut app, "review.explain");
    let shown = screen(&mut app, 190, 50);
    assert!(
        shown.contains("▸ explanation of a change    ‹ only on a key ›"),
        "{shown}"
    );
    assert!(shown.contains("It uses your quota"), "{shown}");
    assert!(
        shown.contains("when several parts: written ahead of time"),
        "{shown}"
    );
    assert_eq!(
        asked(key(&mut app, KeyCode::Right)),
        ("review.explain".to_owned(), Some(json!("several_parts")))
    );
    said(&mut app, true, "");
    assert_eq!(
        asked(key(&mut app, KeyCode::Right)),
        ("review.explain".to_owned(), Some(json!("always")))
    );
    said(&mut app, true, "");
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("‹ always ›"), "{shown}");
}

#[test]
fn the_explanation_says_when_config_lua_wins() {
    let mut settings = rows();
    for row in &mut settings {
        if row.key == "review.explain" {
            row.value = json!("always");
            row.source = Source::ConfigLua;
            row.lines = vec![Line {
                number: 7,
                text: "review = { explain = \"always\" },".to_owned(),
            }];
        }
    }
    let mut app = with(settings);
    on(&mut app, "review.explain");
    let shown = screen(&mut app, 190, 50);
    assert!(
        shown.contains("Written in config.lua. What you choose here wins over it:"),
        "{shown}"
    );
    assert!(
        shown.contains("7  review = { explain = \"always\" },"),
        "{shown}"
    );
}

#[test]
fn the_language_is_typed_on_its_line_and_kept_as_a_change_of_the_setting() {
    use volee_proto::language::Asked;
    let guess = crate::language::tests::guessed("français", Asked::Skipped);
    let mut app = with_language(guess, Source::Default);
    on(&mut app, "ai.language");
    let shown = screen(&mut app, 190, 50);
    assert!(
        shown.contains("▸ language of the AI           français"),
        "{shown}"
    );
    assert!(shown.contains("a guess · ↵ to choose"), "{shown}");
    assert!(
        shown.contains("▸ 1 the language setting of Claude Code   says “français”"),
        "{shown}"
    );
    assert!(
        shown.contains("volee asked you once, and you kept the guess."),
        "{shown}"
    );
    // The arrows change nothing: a language is typed.
    assert_eq!(key(&mut app, KeyCode::Right), None);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("français▏"), "{shown}");
    assert!(
        shown.contains("↵ keep   type the language   ⌫ erase"),
        "{shown}"
    );
    for _ in 0.."français".chars().count() {
        key(&mut app, KeyCode::Backspace);
    }
    // A letter that is a shortcut elsewhere is text here.
    for c in "q,".chars() {
        assert_eq!(key(&mut app, KeyCode::Char(c)), None);
    }
    assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
    key(&mut app, KeyCode::Backspace);
    key(&mut app, KeyCode::Backspace);
    // An empty name is refused, and the field stays.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(screen(&mut app, 190, 50).contains("▏"));
    for c in "Deutsch".chars() {
        key(&mut app, KeyCode::Char(c));
    }
    assert_eq!(
        asked(key(&mut app, KeyCode::Enter)),
        ("ai.language".to_owned(), Some(json!("Deutsch")))
    );
    let shown = screen(&mut app, 190, 50);
    assert!(
        shown.contains("✓ language of the AI: Deutsch, your choice"),
        "{shown}"
    );
}

#[test]
fn esc_leaves_the_language_as_it_was_and_r_goes_back_to_the_guess() {
    let mut app = with_language(crate::language::tests::chosen("Deutsch"), Source::Chosen);
    on(&mut app, "ai.language");
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("chosen by you"), "{shown}");
    assert!(shown.contains("r back to the guess"), "{shown}");
    key(&mut app, KeyCode::Enter);
    key(&mut app, KeyCode::Char('x'));
    assert_eq!(key(&mut app, KeyCode::Esc), None);
    // The window is still there, and nothing was asked.
    assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
    assert!(!screen(&mut app, 190, 50).contains("Deutschx"));
    assert_eq!(
        asked(key(&mut app, KeyCode::Char('r'))),
        ("ai.language".to_owned(), None)
    );
    assert!(screen(&mut app, 190, 50).contains("✓ language of the AI: back to the guess"));
}

#[test]
fn the_new_lines_at_two_sizes() {
    use volee_proto::language::Asked;
    for (width, height) in [(200, 60), (100, 30)] {
        let mut app = with(rows());
        on(&mut app, "review.explain");
        insta::assert_snapshot!(
            format!("settings_explain_{width}x{height}"),
            screen(&mut app, width, height)
        );
        let mut app = with_language(crate::language::tests::chosen("français"), Source::Chosen);
        on(&mut app, "ai.language");
        insta::assert_snapshot!(
            format!("settings_language_chosen_{width}x{height}"),
            screen(&mut app, width, height)
        );
        let guess = crate::language::tests::guessed("français", Asked::Skipped);
        let mut app = with_language(guess, Source::Default);
        on(&mut app, "ai.language");
        insta::assert_snapshot!(
            format!("settings_language_guessed_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}
