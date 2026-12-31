//! What is said of a line that leaves « For you », by the act of the person or by
//! that of somebody else.

use ratatui::crossterm::event::KeyCode;
use volee_core::state::AgentState;
use volee_proto::act::Acted;
use volee_proto::ui::{MissionCard, Snapshot};

use super::night::{in_words, night};
use super::tests::{USUAL, inbox, key, screen};
use crate::act::{Call, GUARD_MS, Mode, Reply};
use crate::app::{App, Effect, Overlay};

const GONE: &str = "That request is gone";
const DONE: &str = "take-over";

/// The night, once `change` was made to the finished work.
fn after(change: impl FnOnce(&mut volee_proto::ui::UiAgent)) -> Snapshot {
    let mut next = night();
    let mut agents = next.agents.iter_mut();
    change(agents.find(|agent| agent.session_id == DONE).unwrap());
    next
}

fn merged() -> Snapshot {
    after(|agent| {
        agent.finished = false;
        agent.merged_commit = Some("e632641".to_owned());
        let changes = agent.changes.as_mut().unwrap();
        (changes.ahead, changes.merged) = (0, true);
    })
}

fn works() -> Snapshot {
    after(|agent| {
        agent.finished = false;
        agent.state = Some(AgentState::Working);
    })
}

fn mission(closed: bool) -> MissionCard {
    MissionCard {
        name: "shop-design".to_owned(),
        closed_on: closed.then(|| "2026-10-02".to_owned()),
        ..MissionCard::default()
    }
}

/// On the finished work, with its first answer chosen.
fn on_the_work() -> App {
    let mut now = night();
    now.missions = vec![mission(false)];
    let mut app = inbox(now);
    app.open_drawer(crate::drawer::Drawer::ToReview);
    app.come_to(Some(DONE.to_owned()));
    screen(&mut app, USUAL);
    app.now += 1_000;
    key(&mut app, KeyCode::Char('1'));
    assert!(app.inbox_item().unwrap().at.is_some());
    app.now += GUARD_MS;
    app
}

/// The merge of that work, asked for and confirmed.
fn merging() -> App {
    let mut app = on_the_work();
    key(&mut app, KeyCode::Enter);
    let tip = ("abc".to_owned(), Some("main".to_owned()));
    app.act.mode = Mode::Merge {
        session: DONE.to_owned(),
        tip: tip.0.clone(),
        base: tip.1.clone(),
    };
    // A window that just came takes no key.
    key(&mut app, KeyCode::Down);
    app.now += 1_000;
    let sent = key(&mut app, KeyCode::Char('y'));
    let asked = Call::Merge(DONE.to_owned(), tip.0, tip.1);
    assert_eq!(sent, Some(Effect::Call(asked)));
    app
}

fn said(app: &mut App, title: &'static str, ok: bool, message: &str) {
    app.reply(Reply::Acted {
        title,
        acted: Acted {
            ok,
            message: message.to_owned(),
        },
    });
}

fn note(app: &App) -> &str {
    app.note.as_deref().unwrap_or_default()
}

/// As it was seen in the demo, on 60 columns.
#[test]
fn a_merge_from_to_review_is_not_said_to_be_gone() {
    let mut app = crate::demo::app("volee", crate::fixture::NOW);
    let size = (60, 26);
    screen(&mut app, size);
    app.key(KeyCode::Char('R').into());
    screen(&mut app, size);
    for _ in 0..3 {
        if app.inbox_item().is_some_and(|item| item.name == "docs-fix") {
            break;
        }
        app.now += 1_000;
        app.key(KeyCode::Char('j').into());
        screen(&mut app, size);
    }
    for c in "1\nmy".chars() {
        app.now += 1_000;
        let code = if c == '\n' {
            KeyCode::Enter
        } else {
            KeyCode::Char(c)
        };
        app.key(code.into());
        screen(&mut app, size);
    }
    let shown = screen(&mut app, size);
    assert!(shown.contains("Merged docs-fix into main."), "{shown}");
    assert!(!shown.contains(GONE), "{shown}");
    assert_eq!(note(&app), "", "the window says it");
}

#[test]
fn what_the_window_says_is_not_said_again() {
    // The answer comes before the snapshot, or after it.
    for first in [true, false] {
        let mut app = merging();
        app.note = None;
        if first {
            said(&mut app, "merge", true, "Merged take-over into main.");
        }
        app.take(merged());
        if !first {
            said(&mut app, "merge", true, "Merged take-over into main.");
        }
        assert_eq!(note(&app), "", "{first}");
        assert!(matches!(app.overlay, Some(Overlay::Told(_))));
    }
}

#[test]
fn a_correction_sent_from_messages_is_not_said_again() {
    let mut app = on_the_work();
    key(&mut app, KeyCode::Enter);
    app.act.mode = Mode::Fix {
        session: DONE.to_owned(),
        text: "shorter".to_owned(),
    };
    let sent = key(&mut app, KeyCode::Enter);
    assert!(matches!(sent, Some(Effect::Call(Call::Fix(..)))));
    app.note = None;
    app.take(works());
    assert_eq!(note(&app), "");
}

#[test]
fn a_merge_that_was_refused_says_nothing_of_the_next_one() {
    let mut app = merging();
    said(&mut app, "merge", false, "The branch moved.");
    app.overlay = None;
    app.take(merged());
    assert_eq!(note(&app), "take-over left this list: merged into main.");
}

/// A lead, another window or an automatic merge did it.
#[test]
fn what_somebody_else_did_is_said_as_it_is() {
    let mut left = night();
    left.agents.retain(|agent| agent.session_id != DONE);
    let mut closed = left.clone();
    closed.missions = vec![mission(true)];
    let read = after(|agent| agent.finished = false);
    for (next, words) in [
        (merged(), "take-over left this list: merged into main."),
        (works(), "take-over left this list: working."),
        (read, "take-over left this list: idle."),
        (closed, "take-over left this list: its mission is closed."),
        (left, "take-over left this list: volee lists it no more."),
    ] {
        // On its line, on its work, and as the person confirms.
        for step in 0..3 {
            let mut app = on_the_work();
            if step > 0 {
                key(&mut app, KeyCode::Enter);
            }
            if step > 1 {
                app.act.mode = Mode::Merge {
                    session: DONE.to_owned(),
                    tip: "abc".to_owned(),
                    base: Some("main".to_owned()),
                };
            }
            app.note = None;
            app.take(next.clone());
            assert_eq!(note(&app), words, "{step}");
        }
    }
}

#[test]
fn a_line_that_only_changed_is_not_said_to_have_left() {
    let mut app = on_the_work();
    app.take(after(|agent| agent.since = agent.since.map(|at| at + 1)));
    assert_eq!(
        note(&app),
        "What take-over has for you changed: read it again."
    );
    assert!(app.inbox_item().is_some());
}

#[test]
fn a_wait_in_words_that_ended_was_not_answered_by_volee() {
    let mut app = inbox(in_words(true));
    app.come_to(Some("review-daemon".to_owned()));
    screen(&mut app, USUAL);
    app.now += 1_000;
    key(&mut app, KeyCode::Char('1'));
    let mut next = in_words(true);
    next.agents[3].waits_for_person = None;
    next.agents[3].state = Some(AgentState::Working);
    app.take(next);
    assert_eq!(note(&app), "review-daemon left this list: working.");
}

#[test]
fn a_mission_closed_from_here_is_not_said_again() {
    let mut app = on_the_work();
    app.acts_on("shop-design");
    let mut next = night();
    next.agents.retain(|agent| agent.session_id != DONE);
    next.missions = vec![mission(true)];
    app.take(next);
    assert_eq!(note(&app), "");
}

/// A question keeps its sentence: volee held it, and sent nothing.
#[test]
fn a_question_answered_elsewhere_is_still_said_to_be_gone() {
    let mut app = inbox(night());
    app.come_to(Some("birds-nests".to_owned()));
    screen(&mut app, USUAL);
    let mut next = night();
    next.decisions.remove(2);
    app.take(next);
    assert!(note(&app).starts_with(GONE), "{}", note(&app));
    assert!(note(&app).ends_with("Nothing was sent."));
}
