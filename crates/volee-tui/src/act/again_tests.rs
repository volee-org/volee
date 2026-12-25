use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use volee_proto::ui::Snapshot;

use super::*;
use crate::act::Reply;
use crate::act::tests::{keys, screen};
use crate::app::Overlay;
use crate::fixture::snapshot;
use crate::screen_tests::screen as small;

fn row(name: &str, place: Place, hold: Option<Hold>) -> Again {
    Again {
        session_id: format!("s-{name}"),
        name: name.to_owned(),
        place,
        mission: Some("refunds".to_owned()),
        cwd: PathBuf::from("/w/shop"),
        ended_at: Some(1_000_000 - 2 * 60 * 60_000),
        how: "the machine stopped".to_owned(),
        hold,
    }
}

fn app(again: Vec<Again>) -> App {
    let mut app = App::new("volee");
    app.now = 1_000_000;
    app.take(Snapshot {
        updated_at: Some(1),
        again,
        ..snapshot()
    });
    screen(&mut app);
    app.now += 10 * crate::act::GUARD_MS;
    app
}

fn all() -> Vec<Again> {
    let asked = "you or its terminal ended it";
    vec![
        Again {
            how: asked.to_owned(),
            ..row("docs", Place::Worker, Some(Hold::Ask(asked.to_owned())))
        },
        row("api", Place::Worker, None),
        row(
            "old",
            Place::Worker,
            Some(Hold::Cannot("its conversation is not found".to_owned())),
        ),
        row("refunds", Place::Mission, None),
    ]
}

fn press(app: &mut App, text: &str) -> Option<Effect> {
    let done = keys(app, text);
    screen(app);
    app.now += 10 * crate::act::GUARD_MS;
    done
}

fn enter(app: &mut App) -> Option<Effect> {
    app.key(KeyEvent::from(KeyCode::Enter))
}

fn named(names: &[&str]) -> Vec<Named> {
    let of = |name: &&str| (format!("s-{name}"), (*name).to_owned());
    names.iter().map(of).collect()
}

#[test]
fn all_says_how_many_before_anything_starts() {
    let mut app = app(all());
    assert!(screen(&mut app).contains("↺ 3 to resume"));
    assert_eq!(press(&mut app, "A"), None);
    insta::assert_snapshot!("again_100x30", screen(&mut app));
    assert_eq!(press(&mut app, "a"), None);
    insta::assert_snapshot!("again_all_100x30", screen(&mut app));
    // One more was cut meanwhile: the yes is for those that were shown.
    let mut next = app.snapshot.clone();
    next.again.push(row("late", Place::Worker, None));
    app.take(next);
    assert_eq!(
        press(&mut app, "y"),
        Some(Effect::Again(named(&["api", "refunds"]), true))
    );
    // Nor twice.
    press(&mut app, "A");
    assert_eq!(enter(&mut app), None);
    app.overlay = None;
    app.reply(Reply::Acted {
        title: "resume",
        acted: volee_proto::act::Acted {
            ok: true,
            message: "2 of 2 resumed.".to_owned(),
        },
    });
    assert!(matches!(app.overlay, Some(Overlay::Told(_))) || app.note.is_some());
    assert!(!app.act.resuming);
}

#[test]
fn a_small_terminal_has_it_all() {
    let mut app = app(all());
    small(&mut app, 80, 24);
    app.now += 10 * crate::act::GUARD_MS;
    keys(&mut app, "A");
    insta::assert_snapshot!("again_80x24", small(&mut app, 80, 24));
}

#[test]
fn one_is_resumed_alone_when_the_person_chooses_it() {
    let mut app = app(all());
    press(&mut app, "Ajj");
    assert_eq!(
        enter(&mut app),
        Some(Effect::Again(named(&["docs"]), false))
    );
}

#[test]
fn what_cannot_go_on_says_why_and_starts_nothing() {
    let mut app = app(all());
    press(&mut app, "AG");
    assert_eq!(enter(&mut app), None);
    let said = format!("{:?} {:?}", app.note, app.overlay);
    assert!(said.contains("its conversation is not found"), "{said}");
}

#[test]
fn one_left_ended_gives_its_place_to_the_next() {
    let mut app = app(all());
    press(&mut app, "A");
    assert_eq!(
        press(&mut app, "x"),
        Some(Effect::Call(Call::LeaveEnded("s-api".to_owned())))
    );
    assert!(screen(&mut app).contains("▸ coordinator refunds"));
}

#[test]
fn with_none_cut_the_key_says_so_and_the_header_is_silent() {
    let mut app = app(Vec::new());
    assert!(!screen(&mut app).contains("to resume"));
    press(&mut app, "A");
    assert_eq!(app.act.mode, Mode::None);
    assert!(app.note.as_deref().unwrap().contains("Nothing to resume"));
}

/// A daemon from before the resume lists nobody: that proves nothing.
#[test]
fn an_older_daemon_is_not_taken_for_nobody_was_cut() {
    let mut app = app(Vec::new());
    let why = |app: &App| app.can(crate::can::Do::Again).unwrap_err();
    assert!(why(&app).contains("no agent was cut"));
    app.snapshot.looks_again = false;
    let said = why(&app);
    assert!(said.contains("daemon stop && volee daemon start"), "{said}");
}
