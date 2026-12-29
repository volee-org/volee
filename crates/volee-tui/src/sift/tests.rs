//! One filter for the tree and the list, on the frame and behind `/`.

use ratatui::crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};

use super::*;
use crate::app::{Effect, Section};
use crate::fixture::{NOW, minutes};
use crate::screen_tests::{app, screen};

const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

fn press(app: &mut App, keys: &str) -> Option<Effect> {
    keys.chars().fold(None, |_, c| {
        let code = match c {
            '↵' => KeyCode::Enter,
            '⎋' => KeyCode::Esc,
            '↓' => KeyCode::Down,
            c => KeyCode::Char(c),
        };
        app.key(code.into())
    })
}

/// Clicks on `words` on the first line they are on; `false` when they are nowhere.
fn click(app: &mut App, (width, height): (u16, u16), words: &str) -> bool {
    let shown = screen(app, width, height);
    let found = shown.lines().enumerate().find_map(|(y, line)| {
        let before = line.split_once(words)?.0;
        Some((columns(before), u16::try_from(y).unwrap()))
    });
    let Some((column, row)) = found else {
        return false;
    };
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
    true
}

fn shown(app: &App) -> Vec<String> {
    let agents = app.snapshot.agents.iter().filter(|a| app.shown(a));
    agents.map(|a| a.session_id.clone()).collect()
}

fn opinion(session: &str) -> FeedbackCard {
    FeedbackCard {
        id: 1,
        session_id: Some(session.to_owned()),
        asked_by: session.to_owned(),
        text: "Is this wording clear?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: Some("The wording".to_owned()),
        since: minutes(3),
        lost: None,
        typed: None,
    }
}

/// The daemon says who would like an opinion, and who no longer does.
#[test]
fn a_snapshot_says_whose_opinion_is_wanted() {
    let mut app = app();
    let mut snapshot = app.snapshot.clone();
    snapshot.opinions = vec![opinion("try-ratatui")];
    app.take(snapshot.clone());
    let of = |app: &App| {
        let agent = app.agent("try-ratatui").unwrap();
        app.opinion_of(agent).map(|card| card.id)
    };
    assert_eq!(of(&app), Some(1));
    snapshot.opinions.clear();
    app.take(snapshot);
    assert_eq!(of(&app), None);
}

#[test]
fn each_filter_shows_who_it_says_and_counts_them() {
    let mut app = app();
    app.opinions = vec![opinion("try-ratatui")];
    let all: Vec<_> = app.snapshot.agents.clone();
    let listed = all.iter().filter(|a| app.listed(a)).count();
    assert_eq!(app.count_of(&Filter::All), listed);
    for (filter, there) in [
        (Filter::Waits, "api-orders"),
        (Filter::Working, "web-checkout"),
        (Filter::ToRead, "docs-api"),
        (Filter::Opinion, "try-ratatui"),
        (Filter::Mission("checkout".to_owned()), "api-orders"),
        (Filter::from("web"), "web-checkout"),
    ] {
        app.sift(filter.clone());
        let who = shown(&app);
        assert!(who.iter().any(|id| id == there), "{filter:?}: {who:?}");
        assert!(who.len() < listed, "{filter:?}");
        let matching = all.iter().filter(|a| app.listed(a) && app.matches(a));
        assert_eq!(app.count_of(&filter), matching.count(), "{filter:?}");
    }
}

#[test]
fn a_filter_keeps_the_parents_of_what_it_shows_in_both_shapes() {
    for shape in [Shape::Tree, Shape::List] {
        let mut app = app();
        app.put_shape(shape);
        app.sift(Filter::Waits);
        let asks = app.agent("api-orders").unwrap();
        let above = crate::tree::parent_of(&app, asks).map(|a| a.session_id.clone());
        assert_eq!(above.as_deref(), Some("checkout"), "{shape:?}");
        let mission = app.agent(&above.unwrap()).unwrap();
        assert!(app.stands(mission));
        for (width, height) in SIZES {
            let text = screen(&mut app, width, height);
            assert!(text.contains("api-orders"), "{shape:?} {width}\n{text}");
        }
    }
}

/// A worker of a mission has no line of its own in the rail: without who is above
/// it, a filter that shows it would leave the rail empty beside the tree.
#[test]
fn a_filter_on_a_worker_keeps_its_lead_and_its_mission_in_the_rail() {
    let size = (200, 56);
    let mut app = app();
    app.sift(Filter::from("web-checkout"));
    assert_eq!(shown(&app), ["web-checkout"]);
    let ids = |app: &App, section| -> Vec<String> {
        let agents = app.section(section).into_iter();
        agents.map(|a| a.session_id.clone()).collect()
    };
    assert_eq!(ids(&app, Section::Leads), ["lead-shop"]);
    assert_eq!(ids(&app, Section::Missions), ["checkout"]);
    assert_eq!(ids(&app, Section::Own), [""; 0]);

    // The arrows go through the same ones.
    app.zone = crate::app::Zone::Rail;
    app.selected = Some("lead-shop".to_owned());
    let text = screen(&mut app, size.0, size.1);
    assert!(text.contains("▾ LEADS"), "{text}");
    // Through the heading of the missions, a line like another.
    press(&mut app, "↓");
    assert_eq!(app.selected.as_deref(), Some(Section::Missions.id()));
    press(&mut app, "↓");
    assert_eq!(app.selected.as_deref(), Some("checkout"));
    screen(&mut app, size.0, size.1);
    app.take(app.snapshot.clone());
    assert_eq!(app.selected.as_deref(), Some("checkout"), "it is let there");

    // Folded, a section counts the lines it has once unfolded.
    for section in [Section::Leads, Section::Missions] {
        let lines = ids(&app, section).len();
        app.folded.insert(section);
        let text = screen(&mut app, size.0, size.1);
        let head = format!("▸ {} {lines}", section.title());
        assert!(text.contains(&head), "{head}\n{text}");
        app.folded.remove(&section);
    }
}

#[test]
fn turning_the_tree_into_a_list_keeps_the_filter_and_the_selection() {
    let mut app = app();
    screen(&mut app, 200, 56);
    app.sift(Filter::Working);
    let on = app.selected.clone();
    press(&mut app, "v");
    assert!(app.uncovered(Shape::List));
    assert_eq!((&app.filter, &app.selected), (&Filter::Working, &on));
    press(&mut app, "v");
    assert!(app.uncovered(Shape::Tree));
    assert_eq!((&app.filter, &app.selected), (&Filter::Working, &on));
}

#[test]
fn slash_opens_the_list_and_only_escape_gives_back_what_was_there() {
    let mut app = app();
    screen(&mut app, 200, 56);
    press(&mut app, "/↵");
    assert_eq!(app.filter, Filter::All, "nothing chosen");
    press(&mut app, "/↓↵");
    assert_eq!(app.filter, Filter::Waits);
    // It opens on what is there: at once, `↵` changes nothing.
    press(&mut app, "/↵");
    assert_eq!(app.filter, Filter::Waits);
    press(&mut app, "/↓↓");
    assert_eq!(app.filter, Filter::ToRead, "seen behind the list");
    press(&mut app, "⎋");
    assert_eq!(app.filter, Filter::Waits);
    press(&mut app, "/web↵");
    assert_eq!(app.filter, Filter::from("web"));
    // On the tree, `esc` takes it away.
    press(&mut app, "⎋");
    assert_eq!(app.filter, Filter::All);
}

#[test]
fn a_choice_of_the_frame_is_clicked_and_clicked_again_goes_away() {
    for size in [(280, 84), (200, 56), (120, 40)] {
        for shape in [Shape::Tree, Shape::List] {
            let mut app = app();
            app.put_shape(shape);
            let words = format!(" at work {} ", app.count_of(&Filter::Working));
            assert!(click(&mut app, size, &words), "{size:?}");
            assert_eq!(app.filter, Filter::Working, "{size:?}");
            assert!(click(&mut app, size, &words), "{size:?}");
            assert_eq!(app.filter, Filter::All, "{size:?}");
        }
    }
}

#[test]
fn a_repository_and_a_mission_are_chosen_with_the_mouse_alone() {
    let mut app = app();
    let size = (200, 56);
    assert!(click(&mut app, size, " mission… "));
    assert!(app.filtering);
    assert!(click(&mut app, size, "mission checkout"));
    assert_eq!(app.filter, Filter::Mission("checkout".to_owned()));
    assert!(!app.filtering);
    let text = screen(&mut app, size.0, size.1);
    assert!(text.contains(" mission checkout "), "{text}");
}

#[test]
fn the_shape_is_changed_with_the_mouse_at_every_size() {
    for size in SIZES {
        let mut app = app();
        assert!(app.uncovered(Shape::Tree));
        assert!(click(&mut app, size, " List "), "{size:?}");
        assert!(app.uncovered(Shape::List), "{size:?}");
        assert!(click(&mut app, size, " Tree "), "{size:?}");
        assert!(app.uncovered(Shape::Tree), "{size:?}");
    }
}

#[test]
fn a_filter_that_shows_nobody_says_so_and_hides_nobody_from_the_top_line() {
    let mut app = app();
    app.sift(Filter::from("no such name"));
    assert_eq!(shown(&app), [""; 0]);
    let (waiting, _) = app.column();
    assert!(!waiting.is_empty(), "who waits is never filtered");
    for (width, height) in SIZES {
        let text = screen(&mut app, width, height);
        assert!(text.contains("api-orders"), "{width}\n{text}");
    }
}

#[test]
fn the_selection_goes_to_one_the_filter_shows() {
    let mut app = app();
    app.selected = Some("try-ratatui".to_owned());
    app.sift(Filter::Waits);
    let on = app.selected_agent().unwrap();
    assert!(app.stands(on), "{:?}", on.session_id);
    assert_eq!(app.section(Section::Own).len(), 0);
    assert!(app.now >= NOW);
}

#[test]
fn the_list_at_every_size() {
    for (width, height) in SIZES {
        let mut app = app();
        screen(&mut app, width, height);
        press(&mut app, "/");
        let shown = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("filter_{width}x{height}"), shown);
    }
}

/// The tree has every lead, mission and session at once: the filter leaves nobody
/// out, whoever is selected.
#[test]
fn a_filter_shows_in_the_tree_all_that_it_shows_in_the_list() {
    for (width, height) in SIZES {
        let mut app = app();
        app.sift(Filter::Working);
        for selected in ["web-checkout", "nightly-deps"] {
            app.selected = Some(selected.to_owned());
            assert_eq!(crate::tree::elsewhere(&app), 0);
            let text = screen(&mut app, width, height);
            assert!(text.contains("nightly-deps"), "{text}");
            assert!(text.contains("web-checkout"), "{text}");
            assert!(!text.contains("v lists all"), "{text}");
        }
    }
}

/// What a filter is called finds it: a word no name has does not empty the screen
/// while a choice of the list has it.
#[test]
fn a_word_no_name_has_goes_to_the_choice_that_has_it() {
    let mut app = app();
    app.opinions = vec![opinion("web-checkout")];
    for (word, filter) in [("waits", Filter::Waits), ("opin", Filter::Opinion)] {
        press(&mut app, &format!("/{word}"));
        assert_eq!(app.filter, filter);
        assert_ne!(shown(&app), [""; 0]);
        app.sift_key(KeyCode::Backspace);
        assert_eq!(app.filter, filter, "{word}");
        press(&mut app, "↵");
        assert_eq!(app.filter, filter);
        press(&mut app, "⎋");
        assert_eq!(app.filter, Filter::All);
    }
    // A word a name has stays a word, and so does one that nothing has.
    for word in ["web", "nowhere"] {
        press(&mut app, &format!("/{word}↵"));
        assert_eq!(app.filter, Filter::from(word));
        press(&mut app, "⎋");
    }
}

#[test]
fn a_filter_that_shows_nobody_says_how_to_leave_it() {
    for (width, height) in SIZES {
        for shape in [Shape::Tree, Shape::List] {
            let mut app = app();
            app.put_shape(shape);
            app.sift(Filter::from("no such name"));
            let text = screen(&mut app, width, height);
            for said in ["The filter shows nobody.", "esc shows everybody"] {
                assert!(text.contains(said), "{width} {shape:?}\n{text}");
            }
            press(&mut app, "⎋");
            assert_eq!(app.filter, Filter::All);
            let text = screen(&mut app, width, height);
            assert!(!text.contains("shows nobody"), "{width} {shape:?}\n{text}");
        }
    }
}
