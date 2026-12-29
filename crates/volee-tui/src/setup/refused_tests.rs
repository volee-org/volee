//! The session of the guided start that Claude Code did not start: the whole reason,
//! a terminal where it can ask, and the way on without it.

use std::path::Path;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::tests::{opened, press, screen, step, to_choices, write_choices};
use super::{Ask, Launched, Reply, Step};
use crate::app::{App, Effect};
use crate::terminal::claude_there;

/// What Claude Code said, in no words volee knows.
const WHY: &str = "Some reason of Claude Code's own, about a folder: \
                   /Users/somebody/.local/state/volee/first-start. It goes on for a while, \
                   so that no line of the window holds it, and it ends with what to do.";

fn refused() -> App {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    press(&mut app, &[KeyCode::Enter]);
    assert_eq!(app.setup_said(Reply::Claude(Err(WHY.to_owned()))), None);
    app
}

/// The words on screen, whatever the line they are on.
fn words(app: &mut App, width: u16, height: u16) -> String {
    let shown = screen(app, width, height);
    let shown = shown.replace(['│', '┃', '║'], " ");
    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn the_whole_reason_is_on_screen_with_what_to_do() {
    let mut app = refused();
    let why = WHY.split_whitespace().collect::<Vec<_>>().join(" ");
    for (width, height) in [(80, 24), (100, 30), (200, 40)] {
        let shown = words(&mut app, width, height);
        assert!(shown.contains(&why), "{width}\n{shown}");
        assert!(shown.contains("t opens Claude Code"), "{width}\n{shown}");
        assert!(shown.contains("m goes on without an AI"), "{shown}");
    }
    assert!(app.live.is_none(), "nothing opens by itself");
    press(&mut app, &[KeyCode::Char('m')]);
    assert_eq!(step(&app), Some(Step::Projects));
}

#[test]
fn t_lets_claude_code_ask_and_the_session_starts_once_it_is_closed() {
    let mut app = refused();
    let opened = press(&mut app, &[KeyCode::Char('t')]);
    let there = claude_there("/bin/claude", Path::new("/state/first-start"));
    assert_eq!(opened, Some(Effect::Terminal(Box::new(there), None)));
    assert!(app.live.as_ref().is_some_and(|view| view.own));
    let closed = app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
    assert!(app.live.is_none());
    assert_eq!(closed, Some(Effect::Setup(Ask::Claude)));
    // Refused again: the same words, and nothing starts by itself any more.
    assert_eq!(app.setup_said(Reply::Claude(Err(WHY.to_owned()))), None);
    assert!(words(&mut app, 100, 30).contains("it ends with what to do."));
    assert_eq!(press(&mut app, &[KeyCode::Down]), None);
    assert!(app.live.is_none());
}

#[test]
fn t_is_no_key_before_a_refusal() {
    let (mut app, host) = opened(false);
    to_choices(&mut app);
    write_choices(&mut app, &host);
    assert_eq!(press(&mut app, &[KeyCode::Char('t')]), None);
    assert!(app.live.is_none());
    assert!(!words(&mut app, 100, 30).contains("t open Claude Code"));
}

#[test]
fn once_the_session_started_nothing_says_that_it_is_starting() {
    let mut app = refused();
    press(&mut app, &[KeyCode::Char('t')]);
    app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
    assert!(words(&mut app, 100, 30).contains("Starting the session again"));
    app.setup_said(Reply::Claude(Ok(Launched {
        lines: Vec::new(),
        attach: None,
    })));
    let shown = words(&mut app, 100, 30);
    assert!(!shown.contains("Starting the session again"), "{shown}");
    assert!(!shown.contains("Not started yet"), "{shown}");
}

#[test]
fn m_after_a_refusal_leaves_none_of_its_words_on_the_projects() {
    let mut app = refused();
    assert!(words(&mut app, 100, 30).contains("Not started yet. Claude Code says:"));
    press(&mut app, &[KeyCode::Char('m')]);
    assert_eq!(step(&app), Some(Step::Projects));
    let shown = words(&mut app, 100, 30);
    assert!(!shown.contains("Not started yet"), "{shown}");
    assert!(!shown.contains("Starting the session"), "{shown}");
}
