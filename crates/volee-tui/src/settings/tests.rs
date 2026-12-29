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
    // The three ways of the reports, around.
    key(&mut app, KeyCode::Down);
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
        for _ in 0..6 {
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
