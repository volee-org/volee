//! `x` on an agent that seems to wait: in its conversation as in the tree, and
//! the keys of the tree that its conversation does not have.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::act::Acted;
use volee_proto::ui::WaitsForPerson;

use super::{Said, ViewMode};
use crate::act::{Call, GUARD_MS, Reply};
use crate::app::{App, Effect, Status};
use crate::fixture::{NOW, snapshot};

const WHO: &str = "api-orders";
/// It spoke four days ago.
const SINCE: i64 = NOW - 4 * 24 * 60 * 60_000;

/// `WHO` seems to wait since then, and is selected in the tree.
fn waiting(declared: bool) -> App {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.inside = Some("rex");
    let mut now = snapshot();
    now.decisions.retain(|card| card.session_id != WHO);
    let agent = now.agents.iter_mut().find(|a| a.session_id == WHO).unwrap();
    agent.state = Some(volee_core::state::AgentState::Idle);
    agent.waits_for_person = Some(WaitsForPerson {
        since: SINCE,
        why: "Do you want the review now?".to_owned(),
        declared,
    });
    app.take(now);
    app.selected = Some(WHO.to_owned());
    app.now += 2 * GUARD_MS;
    app
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    let effect = app.key(KeyEvent::new(code, KeyModifiers::NONE));
    app.now += 2 * GUARD_MS;
    effect
}

/// In its conversation, in the mode that `code` opens.
fn opened(app: &mut App, code: KeyCode) {
    press(app, code);
    app.live_said(Said::Found("Rex"));
    app.now += 2 * GUARD_MS;
}

fn state(app: &App) -> Status {
    app.status(app.agent(WHO).unwrap())
}

fn set_aside(ok: bool, message: &str) -> Reply {
    Reply::Acted {
        title: "wait",
        acted: Acted {
            ok,
            message: message.to_owned(),
        },
    }
}

#[test]
fn x_sets_a_guess_aside_at_once_in_the_tree_and_in_its_conversation() {
    for inside in [false, true] {
        let mut app = waiting(false);
        if inside {
            opened(&mut app, KeyCode::Enter);
        }
        let before = app.snapshot.clone();
        let sent = press(&mut app, KeyCode::Char('x'));
        let asked = Call::NotWaiting(WHO.to_owned(), SINCE);
        assert_eq!(sent, Some(Effect::Call(asked)), "{inside}");
        assert_eq!(state(&app), Status::Idle, "before the daemon answers");
        // What the daemon sent meanwhile does not bring it back for a moment.
        app.take(before);
        assert_eq!(state(&app), Status::Idle);
        app.reply(set_aside(true, ""));
        let words = "Set aside: api-orders does not wait for you.";
        assert_eq!(app.note.as_deref(), Some(words), "{inside}");
        assert_eq!(app.live.is_some(), inside);
    }
}

#[test]
fn a_wait_the_daemon_did_not_set_aside_is_back() {
    for reply in [
        set_aside(false, "it no longer waits for that"),
        Reply::Failed("no answer".to_owned()),
    ] {
        let mut app = waiting(false);
        press(&mut app, KeyCode::Char('x'));
        app.reply(reply);
        assert_eq!(state(&app), Status::InWords { declared: false });
    }
}

#[test]
fn x_says_the_same_in_both_places_when_it_sets_nothing_aside() {
    let said = [false, true].map(|inside| {
        let mut app = waiting(true);
        if inside {
            opened(&mut app, KeyCode::Enter);
        }
        assert_eq!(press(&mut app, KeyCode::Char('x')), None);
        app.note.clone().unwrap()
    });
    assert!(said[0].starts_with("Nothing to set aside"), "{}", said[0]);
    assert_eq!(said[0], said[1]);
}

#[test]
fn a_key_of_the_tree_says_that_it_does_nothing_in_a_conversation() {
    for c in super::OF_THE_TREE.chars() {
        let mut app = waiting(false);
        opened(&mut app, KeyCode::Enter);
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
        let name = if c == ' ' {
            "space".to_owned()
        } else {
            c.to_string()
        };
        let words = format!("{name} works in the tree, not here: esc goes back to it.");
        assert_eq!(app.dropped_words(), Some(words));
        assert!(app.live.is_some() && app.overlay.is_none(), "{c}");
    }
}

#[test]
fn a_letter_typed_for_the_agent_is_never_caught() {
    let mut app = waiting(false);
    opened(&mut app, KeyCode::Char('i'));
    assert_eq!(app.live.as_ref().unwrap().mode, ViewMode::Insert);
    for c in ['x', 'm', 'w'] {
        let sent = press(&mut app, KeyCode::Char(c));
        assert!(matches!(sent, Some(Effect::Relay(_))), "{c}");
    }
    assert_eq!(state(&app), Status::InWords { declared: false });
    assert_eq!(app.note, None);
}
