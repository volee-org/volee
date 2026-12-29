use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::history::{Closed, Done, Link};
use volee_proto::ui::{MissionCard, Snapshot};

use super::super::{Call, Mode, Reply};
use super::*;
use crate::app::Effect;
use crate::screen_tests::{app, screen};

const SIZES: [(u16, u16); 3] = [(80, 24), (100, 30), (190, 50)];

fn link(label: &str, url: Option<&str>) -> Link {
    Link {
        label: label.to_owned(),
        url: url.map(str::to_owned),
    }
}

/// A mission that was released, with all that is kept of it.
fn released() -> Closed {
    Closed {
        repos: vec!["shop-web".to_owned(), "shop-api".to_owned()],
        version: Some("1.4.0".to_owned()),
        links: vec![
            link(
                "v1.4.0",
                Some("https://example.org/shop/web/releases/tag/v1.4.0"),
            ),
            link("#212", Some("https://example.org/shop/web/pull/212")),
        ],
        by: vec![
            "cart".to_owned(),
            "web-cart".to_owned(),
            "api-cart".to_owned(),
        ],
        closed_by: Some("lead-shop".to_owned()),
        report: Some("Released, and the old cart is gone.".to_owned()),
        actions: vec![
            Done {
                goal: "A cart holds more than one thing".to_owned(),
                result: Some("Done in 4 commits, tests green.".to_owned()),
                by: Some("web-cart".to_owned()),
            },
            Done {
                goal: "Tell the stock".to_owned(),
                result: None,
                by: None,
            },
        ],
        left: Vec::new(),
    }
}

fn card(name: &str, day: &str, at: i64, summary: &str, history: Option<Closed>) -> MissionCard {
    MissionCard {
        name: name.to_owned(),
        closed_on: Some(day.to_owned()),
        closed_at: Some(at),
        summary: Some(summary.to_owned()),
        history: history.map(|closed| closed.line()),
        ..MissionCard::default()
    }
}

/// Three closed missions: one released, one that left a worker, one closed by a
/// volee that kept nothing of it.
fn past() -> Snapshot {
    let mut snapshot = crate::fixture::snapshot();
    let left = Closed {
        repos: vec!["shop-web".to_owned()],
        by: vec!["alerts".to_owned(), "mailer".to_owned()],
        left: vec!["mailer".to_owned()],
        ..Closed::default()
    };
    snapshot.missions.extend([
        card(
            "cart",
            "2026-12-27",
            3000,
            "Sell more than one thing",
            Some(released()),
        ),
        card(
            "stock-alerts",
            "2026-12-20",
            2000,
            "Say when the stock is low",
            Some(left),
        ),
        card("login", "2026-11-02", 0, "Passkeys", None),
    ]);
    snapshot
}

fn open(snapshot: Snapshot) -> App {
    let mut app = app();
    app.take(snapshot);
    app.overlay = None;
    press(&mut app, KeyCode::Char('H'));
    app
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

#[test]
fn one_line_per_closed_mission_the_newest_first_at_every_size() {
    for (width, height) in SIZES {
        let mut app = open(past());
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("3 closed missions"), "{shown}");
        let at = |word: &str| {
            shown
                .find(word)
                .unwrap_or_else(|| panic!("{word}: {shown}"))
        };
        assert!(at("2026-12-27") < at("2026-12-20") && at("2026-12-20") < at("2026-11-02"));
        // The version or the pull request is on the line at every width.
        let line = shown.lines().find(|l| l.contains("2026-12-27")).unwrap();
        assert!(line.contains("cart") && line.contains("v1.4.0"), "{line}");
        // Where and who are on the line, or under the list for the one the cursor is on.
        assert!(shown.contains("shop-web, shop-api"), "{shown}");
        assert!(shown.contains("by cart, web-cart, api-cart"), "{shown}");
        assert!(
            shown.contains("closed by") && shown.contains("lead-shop"),
            "{shown}"
        );
        insta::assert_snapshot!(format!("history_{width}x{height}"), shown);
    }
}

#[test]
fn a_mission_closed_before_anything_was_kept_has_honest_blanks() {
    for (width, height) in SIZES {
        let mut app = open(past());
        press(&mut app, KeyCode::Char('G'));
        let shown = screen(&mut app, width, height);
        assert!(shown.contains(ONLY_A_LINE), "{shown}");
        let line = shown.lines().find(|l| l.contains("2026-11-02")).unwrap();
        assert!(
            line.contains("login") && line.contains("Passkeys"),
            "{line}"
        );
        // Nothing is asked of the daemon, which has nothing more: the line opens as it is.
        assert_eq!(press(&mut app, KeyCode::Enter), None);
        let entry = screen(&mut app, width, height);
        assert!(entry.contains("login, closed 2026-11-02"), "{entry}");
        assert!(
            entry.contains(ONLY_A_LINE) && !entry.contains("Reading the rest"),
            "{entry}"
        );
        assert_eq!(press(&mut app, KeyCode::Char('y')), None);
        let said = app.note.clone().unwrap_or_default();
        assert!(said.contains("closed before volee kept one"), "{said}");
    }
}

#[test]
fn enter_reads_the_whole_result_and_y_copies_its_link() {
    for (width, height) in SIZES {
        let mut app = open(past());
        let read = press(&mut app, KeyCode::Enter);
        let call = Call::Past("cart".to_owned(), 3000);
        assert_eq!(read, Some(Effect::Call(call)));
        assert!(matches!(app.act.mode, Mode::Entry(_)));
        assert!(screen(&mut app, width, height).contains("Reading the rest"));
        app.reply(Reply::Past("cart".to_owned(), 3000, Ok(released())));
        let shown = screen(&mut app, width, height);
        for words in [
            "cart, closed 2026-12-27",
            "WHERE TO READ IT",
            "WHEN IT WAS CLOSED",
            "Released, and the old cart is gone.",
            "WHAT WAS DONE",
            "1. A cart holds more than one thing",
            "Done in 4 commits, tests green. (web-cart)",
            "Nobody said it was done.",
        ] {
            assert!(shown.contains(words), "{words}: {shown}");
        }
        insta::assert_snapshot!(format!("history_entry_{width}x{height}"), shown);
        let address = "https://example.org/shop/web/releases/tag/v1.4.0".to_owned();
        assert_eq!(
            press(&mut app, KeyCode::Char('y')),
            Some(Effect::Copy(address.clone()))
        );
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.act.mode, Mode::None);
        assert_eq!(app.drawer(), Some(crate::drawer::Drawer::History));
        assert_eq!(
            press(&mut app, KeyCode::Char('y')),
            Some(Effect::Copy(address))
        );
    }
    // What the daemon cannot read is said, and the line stays.
    let mut app = open(past());
    press(&mut app, KeyCode::Enter);
    app.reply(Reply::Past(
        "cart".to_owned(),
        3000,
        Err("the daemon is gone".to_owned()),
    ));
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("The rest could not be read: the daemon is gone"),
        "{shown}"
    );
    assert!(shown.contains("WHERE TO READ IT"), "{shown}");
}

#[test]
fn what_a_mission_left_is_said_on_its_line_and_in_its_result() {
    for (width, height) in SIZES {
        let mut app = open(past());
        press(&mut app, KeyCode::Down);
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("Left in Worktrees (W): mailer."), "{shown}");
        press(&mut app, KeyCode::Enter);
        let entry = screen(&mut app, width, height);
        assert!(entry.contains("Left in Worktrees (W): mailer."), "{entry}");
        // No release and no pull request: no link, and why.
        assert_eq!(press(&mut app, KeyCode::Char('y')), None);
        let said = app.note.clone().unwrap_or_default();
        assert!(said.contains("no release and no pull request"), "{said}");
    }
}

#[test]
fn the_word_filters_by_name_project_day_version_and_who() {
    for (word, found) in [
        ("stock", "stock-alerts"),
        ("shop-api", "cart"),
        ("2026-11", "login"),
        ("v1.4", "cart"),
        ("mailer", "stock-alerts"),
        ("passkeys", "login"),
    ] {
        let mut app = open(past());
        press(&mut app, KeyCode::Char('/'));
        for c in word.chars() {
            press(&mut app, KeyCode::Char(c));
        }
        let lines = app.history_lines();
        let names: Vec<&str> = lines.iter().map(|card| card.name.as_str()).collect();
        assert_eq!(names, [found], "{word}");
        let shown = screen(&mut app, 100, 30);
        assert!(shown.contains("1 of 3 closed missions"), "{word}: {shown}");
    }
}

#[test]
fn with_no_closed_mission_the_page_says_so() {
    let mut snapshot = crate::fixture::snapshot();
    snapshot.missions.retain(|card| card.closed_on.is_none());
    for (width, height) in SIZES {
        let mut app = open(snapshot.clone());
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("No mission was closed yet."), "{shown}");
        assert_eq!(press(&mut app, KeyCode::Enter), None);
        insta::assert_snapshot!(format!("history_empty_{width}x{height}"), shown);
    }
}

#[test]
fn the_menu_opens_it_too_and_the_cursor_stays_on_its_mission() {
    let mut app = app();
    app.take(past());
    app.overlay = None;
    press(&mut app, KeyCode::Char(' '));
    assert!(screen(&mut app, 100, 30).contains("History"));
    press(&mut app, KeyCode::Char('H'));
    assert_eq!(app.drawer(), Some(crate::drawer::Drawer::History));
    press(&mut app, KeyCode::Down);
    assert_eq!(
        app.history_on().map(|c| c.name.as_str()),
        Some("stock-alerts")
    );
    // One more is closed: it comes above, and the cursor stays where it was.
    let mut next = past();
    next.missions
        .push(card("newer", "2026-12-29", 9000, "Later", None));
    next.missions
        .sort_by_key(|card| std::cmp::Reverse(card.closed_at));
    app.take(next);
    assert_eq!(
        app.history_on().map(|c| c.name.as_str()),
        Some("stock-alerts")
    );
    // An open result closes when its mission is no longer sent.
    press(&mut app, KeyCode::Enter);
    assert!(matches!(app.act.mode, Mode::Entry(_)));
    let mut gone = past();
    gone.missions.retain(|card| card.name != "stock-alerts");
    app.take(gone);
    assert_eq!(app.act.mode, Mode::None);
}
