//! The headings of the rail: a section that was folded opens again, from the
//! keyboard and with the mouse, wherever the selection went meanwhile.

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::app::{App, Section, Zone};
use crate::screen_tests::{app, screen};

fn press(app: &mut App, keys: &[KeyCode]) {
    for key in keys {
        app.key(KeyEvent::new(*key, KeyModifiers::NONE));
    }
}

/// The interface with the keys in the rail, on its first line.
fn on_the_rail() -> App {
    let mut app = app();
    screen(&mut app, 190, 50);
    app.zone = Zone::Rail;
    press(&mut app, &[KeyCode::Char('g'), KeyCode::Char('g')]);
    app
}

fn click(app: &mut App, column: u16, row: u16) {
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

/// Where the heading of a section is on screen: the column of its triangle.
fn heading(app: &mut App, title: &str) -> (u16, u16) {
    let shown = screen(app, 190, 50);
    let row = shown.lines().position(|line| {
        let rail: String = line.chars().take(34).collect();
        rail.contains(title) && (rail.contains('▾') || rail.contains('▸'))
    });
    let row = row.unwrap_or_else(|| panic!("no heading {title}:\n{shown}"));
    let line = shown.lines().nth(row).unwrap_or_default();
    let column = line.chars().position(|c| c == '▾' || c == '▸');
    let column = column.unwrap_or_else(|| panic!("no triangle on {line}"));
    (u16::try_from(column).unwrap(), u16::try_from(row).unwrap())
}

#[test]
fn a_folded_section_opens_again_from_the_keyboard_after_the_selection_moved() {
    let mut app = on_the_rail();
    // The first line is the heading of the leads: it is chosen like a line.
    assert_eq!(app.selected.as_deref(), Some(Section::Leads.id()));
    press(&mut app, &[KeyCode::Left]);
    assert!(app.folded.contains(&Section::Leads));
    // Away, then back: the heading is still a line of the rail.
    press(&mut app, &[KeyCode::Char('j'), KeyCode::Char('j')]);
    assert_ne!(app.selected.as_deref(), Some(Section::Leads.id()));
    screen(&mut app, 190, 50);
    press(&mut app, &[KeyCode::Char('g'), KeyCode::Char('g')]);
    assert_eq!(app.selected.as_deref(), Some(Section::Leads.id()));
    press(&mut app, &[KeyCode::Right]);
    assert!(!app.folded.contains(&Section::Leads));
    // Enter folds and opens too.
    press(&mut app, &[KeyCode::Enter]);
    assert!(app.folded.contains(&Section::Leads));
    press(&mut app, &[KeyCode::Enter]);
    assert!(!app.folded.contains(&Section::Leads));
}

#[test]
fn left_on_a_line_folds_its_section_and_the_selection_goes_to_the_heading() {
    let mut app = on_the_rail();
    press(&mut app, &[KeyCode::Char('j')]);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    press(&mut app, &[KeyCode::Left]);
    assert!(app.folded.contains(&Section::Leads));
    assert_eq!(app.selected.as_deref(), Some(Section::Leads.id()));
    // A new image of the machine leaves the selection on the heading.
    app.take(crate::fixture::snapshot());
    assert_eq!(app.selected.as_deref(), Some(Section::Leads.id()));
    press(&mut app, &[KeyCode::Right]);
    assert!(!app.folded.contains(&Section::Leads));
}

#[test]
fn a_click_on_a_heading_folds_its_section_and_another_opens_it() {
    let mut app = on_the_rail();
    press(&mut app, &[KeyCode::Char('j')]);
    let (column, row) = heading(&mut app, "MISSIONS");
    click(&mut app, column, row);
    assert!(app.folded.contains(&Section::Missions));
    assert_eq!(app.selected.as_deref(), Some(Section::Missions.id()));
    // The selection moved since: the triangle still answers.
    press(&mut app, &[KeyCode::Char('g'), KeyCode::Char('g')]);
    let (column, row) = heading(&mut app, "MISSIONS");
    click(&mut app, column, row);
    assert!(!app.folded.contains(&Section::Missions));
    // On its name too.
    click(&mut app, column + 3, row);
    assert!(app.folded.contains(&Section::Missions));
}

#[test]
fn a_folded_section_says_that_somebody_in_it_waits() {
    let mut app = on_the_rail();
    let (column, row) = heading(&mut app, "MISSIONS");
    click(&mut app, column, row);
    let shown = screen(&mut app, 190, 50);
    let line = shown.lines().nth(usize::from(row)).unwrap_or_default();
    let rail: String = line.chars().take(34).collect();
    assert!(rail.contains("MISSIONS 2") && rail.contains('◉'), "{rail}");
}
