//! « For you » by its keys, on the state and on its screens.

use std::collections::BTreeMap;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use volee_proto::prepare::{Phase, Preparation};
use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot};
use volee_proto::waits::{Lapsed, Lost};

use super::night::{in_words, journal, night, nothing_to_do};
use super::*;
use crate::act::{GUARD_MS, Reply};
use crate::draw::draw;
use crate::fixture::NOW;

/// The four sizes the screen was made for.
pub(super) const SIZES: [(u16, u16); 4] = [(190, 50), (120, 40), (80, 24), (48, 36)];

pub(crate) fn screen(app: &mut App, (width, height): (u16, u16)) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    let line = |y| {
        let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
        line.trim_end().to_owned()
    };
    (0..height).map(line).collect::<Vec<_>>().join("\n")
}

/// « For you » on `snapshot`, looked at for long enough to answer.
pub(crate) fn inbox(snapshot: Snapshot) -> App {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.take(snapshot);
    screen(&mut app, SIZES[1]);
    key(&mut app, KeyCode::Char('3'));
    app.reply(Reply::Journal(journal()));
    later(&mut app, GUARD_MS);
    app
}

fn later(app: &mut App, ms: i64) {
    screen(app, SIZES[1]);
    app.now += ms;
    screen(app, SIZES[1]);
}

pub(super) fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    let effect = app.key(KeyEvent::new(code, KeyModifiers::NONE));
    screen(app, SIZES[1]);
    effect
}

fn digit(app: &mut App, c: char) -> Option<Effect> {
    let effect = key(app, KeyCode::Char(c));
    later(app, GUARD_MS);
    effect
}

#[allow(clippy::unnecessary_wraps)] // Compared with what a key returns.
fn decided(id: &str, decision: Decision) -> Option<Effect> {
    Some(Effect::Call(Call::Decide(id.to_owned(), decision)))
}

fn allow() -> Decision {
    Decision::Allow { suggestion: None }
}

fn select(app: &mut App, session: &str) {
    app.selected = Some(session.to_owned());
    app.arm();
    later(app, GUARD_MS);
}

#[test]
fn a_digit_answers_and_goes_to_the_next_request() {
    let mut app = inbox(night());
    assert_eq!(app.messages().len(), 5);
    select(&mut app, "volee-0-25-0");
    assert_eq!(digit(&mut app, '1'), None, "it can be taken back first");
    assert_eq!(app.messages().len(), 4);
    let next = app.selected.clone();
    assert!(next.as_deref().is_some_and(|id| id != "volee-0-25-0"));
    assert_eq!(app.answer_due(), None);
    app.now += UNDO_MS;
    let question = "Everything is green, but for 7 minor defects. Do I publish 0.25.0?\nYou said \
                    yes \"once all is green\". The blocking one and the 3 important ones are \
                    fixed. Seven details of display are left: none loses any work.";
    let answer = "Yes, publish. The 7 go into 0.26.0 (Recommended)";
    let answers = BTreeMap::from([(question.to_owned(), answer.to_owned())]);
    assert_eq!(
        app.answer_due(),
        decided("d-publish", Decision::Answer { answers })
    );
    assert_eq!(app.answer_due(), None, "once");
}

#[test]
fn an_answer_is_taken_back_with_u() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    assert_eq!(digit(&mut app, '1'), None);
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("it waits"), "{shown}");
    key(&mut app, KeyCode::Char('u'));
    assert_eq!(app.selected.as_deref(), Some("actions-daemon"));
    app.now += 60_000;
    assert_eq!(app.answer_due(), None);
    assert!(app.messages().contains(&"actions-daemon".to_owned()));
}

#[test]
fn a_refusal_leaves_at_once() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    let denied = Decision::Deny { message: None };
    assert_eq!(digit(&mut app, '2'), decided("d-push", denied));
    assert!(!app.can_undo());
}

#[test]
fn the_next_answer_and_another_screen_send_the_one_that_waits() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    digit(&mut app, '1');
    select(&mut app, "birds-nests");
    assert_eq!(digit(&mut app, '1'), decided("d-push", allow()));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.view, View::Tree);
    assert!(matches!(
        app.answer_due(),
        Some(Effect::Call(Call::Decide(id, _))) if id == "d-tree"
    ));
}

#[test]
fn quitting_sends_what_waits() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    digit(&mut app, '1');
    assert_eq!(app.answer_left(), decided("d-push", allow()));
    assert_eq!(app.answer_left(), None);
}

#[test]
fn a_request_about_to_end_is_answered_at_once() {
    let mut snapshot = night();
    snapshot.decisions[1].expires_at = NOW + 4_000;
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert_eq!(digit(&mut app, '1'), decided("d-push", allow()));
}

#[test]
fn what_is_typed_as_a_request_arrives_answers_nothing() {
    let mut app = inbox(nothing_to_do());
    assert_eq!(app.selected.as_deref(), Some(SETTLED));
    app.take(night());
    screen(&mut app, SIZES[1]);
    for c in ['1', '2', '1'] {
        assert_eq!(key(&mut app, KeyCode::Char(c)), None);
    }
    app.now += 10 * UNDO_MS;
    assert_eq!(app.answer_due(), None);
    assert_eq!(app.messages().len(), 5);
}

#[test]
fn a_request_gone_before_its_answer_left_is_said() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    digit(&mut app, '1');
    let mut gone = night();
    gone.decisions.remove(1);
    app.take(gone);
    app.now += UNDO_MS;
    assert_eq!(app.answer_due(), None);
    assert!(app.note.is_some_and(|note| note.contains("not sent")));
}

#[test]
fn a_refused_answer_comes_back() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    digit(&mut app, '1');
    app.now += UNDO_MS;
    app.answer_due();
    assert!(!app.messages().contains(&"actions-daemon".to_owned()));
    app.reply(Reply::Sent {
        title: "decision",
        about: "d-push".to_owned(),
        acted: Acted {
            ok: false,
            message: "the daemon is gone".to_owned(),
        },
    });
    assert!(app.messages().contains(&"actions-daemon".to_owned()));
}

#[test]
fn a_command_cut_by_the_screen_is_read_before_it_is_answered() {
    let mut snapshot = night();
    let command: Vec<String> = (1..60).map(|n| format!("echo {n}")).collect();
    snapshot.decisions[1].tool_input = serde_json::json!({ "command": command.join("\n") });
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert_eq!(digit(&mut app, '2'), None);
    assert!(app.note.as_deref().is_some_and(|note| note.contains('J')));
    for _ in 0..80 {
        key(&mut app, KeyCode::Char('J'));
    }
    assert!(digit(&mut app, '2').is_some());
}

#[test]
fn an_answer_in_words_is_typed_under_the_request() {
    let mut app = inbox(night());
    select(&mut app, "birds-nests");
    assert_eq!(key(&mut app, KeyCode::Char('i')), None);
    for c in "the old oak".chars() {
        key(&mut app, KeyCode::Char(c));
    }
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("the old oak"), "{shown}");
    assert!(shown.contains("The great oak") && shown.contains("Your answer"));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    app.now += UNDO_MS;
    assert!(matches!(
        app.answer_due(),
        Some(Effect::Call(Call::Decide(id, Decision::Answer { answers })))
            if id == "d-tree" && answers.values().any(|a| a == "the old oak")
    ));
}

#[test]
fn a_request_about_settings_takes_no_words() {
    let mut snapshot = night();
    let mut decisions = snapshot.decisions.iter_mut();
    let card = decisions.find(|d| d.session_id == "birds-nests").unwrap();
    card.id = format!("{}1", volee_proto::tune::CARD_PREFIX);
    let mut app = inbox(snapshot);
    select(&mut app, "birds-nests");
    let shown = screen(&mut app, SIZES[1]);
    assert!(
        !shown.contains("own words") && !shown.contains("i write"),
        "{shown}"
    );
    assert_eq!(key(&mut app, KeyCode::Char('i')), None);
    assert!(
        app.act
            .form
            .as_ref()
            .is_none_or(|form| form.typing.is_none())
    );
    assert!(
        app.note
            .as_deref()
            .is_some_and(|note| note.contains("choose an answer"))
    );
}

#[test]
fn a_wait_volee_only_guessed_is_set_aside() {
    for declared in [true, false] {
        let mut app = inbox(in_words(declared));
        select(&mut app, "review-daemon");
        let since = crate::fixture::minutes(7);
        let aside = Some(Effect::Call(Call::NotWaiting(
            "review-daemon".to_owned(),
            since,
        )));
        let shown = screen(&mut app, SIZES[0]);
        if declared {
            // It said so itself: there is nothing to correct.
            assert_ne!(digit(&mut app, '2'), aside);
        } else {
            assert_eq!(digit(&mut app, '2'), aside);
        }
        assert_eq!(shown.contains("volee thinks so"), !declared, "{shown}");
    }
}

#[test]
fn a_question_whose_time_ran_out_is_still_answered() {
    let lapsed = |only_there: Option<&str>| {
        let mut snapshot = night();
        let card = snapshot.decisions.remove(2);
        snapshot.lapsed = vec![Lapsed {
            card,
            at: NOW - 60_000,
            only_there: only_there.map(str::to_owned),
            typed: BTreeMap::new(),
            lost: None,
        }];
        let mut app = inbox(snapshot);
        select(&mut app, "birds-nests");
        app
    };
    let mut app = lapsed(None);
    assert_eq!(digit(&mut app, '1'), None);
    app.now += UNDO_MS;
    assert!(matches!(
        app.answer_due(),
        Some(Effect::Call(Call::Decide(id, _))) if id == "d-tree"
    ));
    let mut app = lapsed(Some("It asks in its terminal, which volee cannot reach."));
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("volee cannot reach"), "{shown}");
    app.now += UNDO_MS;
    digit(&mut app, '2');
    app.now += UNDO_MS;
    assert_eq!(app.answer_due(), None);
}

/// The answer went as a message, and that message was lost.
#[test]
fn an_answer_that_did_not_arrive_is_typed_already() {
    let mut snapshot = night();
    let card = snapshot.decisions.remove(2);
    let question = asked(&card)[0].question.clone();
    snapshot.lapsed = vec![Lapsed {
        card,
        at: NOW - 60_000,
        only_there: None,
        typed: [(question, "As a tree".to_owned())].into(),
        lost: Some(Lost {
            why: "its session is gone".to_owned(),
            at: NOW - 1_000,
        }),
    }];
    let mut app = inbox(snapshot);
    select(&mut app, "birds-nests");
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("did not arrive"), "{shown}");
    key(&mut app, KeyCode::Char('i'));
    let form = app.act.form.as_ref().unwrap();
    assert_eq!(form.typing.as_deref(), Some("As a tree"));
}

#[test]
fn a_question_whose_answer_was_lost_is_asked_again() {
    let night = |lost: Option<i64>| {
        let mut snapshot = night();
        let card = snapshot.decisions.remove(2);
        snapshot.lapsed = vec![Lapsed {
            card,
            at: NOW - 60_000,
            only_there: None,
            typed: BTreeMap::new(),
            lost: lost.map(|at| Lost {
                why: "its session ended".to_owned(),
                at,
            }),
        }];
        snapshot
    };
    let there = |app: &App| app.messages().contains(&"birds-nests".to_owned());
    let mut app = inbox(night(None));
    // The same reason twice: each loss brings it back, and none does it twice.
    for (before, after) in [(None, NOW + 1), (Some(NOW + 1), NOW + 2)] {
        select(&mut app, "birds-nests");
        digit(&mut app, '1');
        app.take(night(before));
        assert!(!there(&app), "it waits to leave");
        app.now += UNDO_MS;
        assert!(app.answer_due().is_some());
        app.take(night(before));
        assert!(!there(&app), "it is on its way");
        // From one snapshot to the next, it never left the list.
        app.take(night(Some(after)));
        assert!(there(&app), "it did not arrive");
    }
}

#[test]
fn a_click_answers_and_takes_back() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    let click = |app: &mut App, wanted: &Click| {
        let hits = app.inbox.hits.clone();
        let (area, _) = hits.iter().find(|(_, click)| click == wanted).unwrap();
        app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: area.x + 1,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        });
        screen(app, SIZES[1]);
    };
    click(&mut app, &Click::Choice("actions-daemon".to_owned(), 0));
    assert!(app.can_undo());
    click(&mut app, &Click::Undo);
    assert!(!app.can_undo());
    assert_eq!(app.selected.as_deref(), Some("actions-daemon"));
    click(&mut app, &Click::Tab(true));
    assert!(app.talk.on);
}

#[test]
fn what_was_settled_unfolds() {
    let mut app = inbox(night());
    key(&mut app, KeyCode::Char('G'));
    assert_eq!(app.selected.as_deref(), Some(SETTLED));
    key(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("git merge"), "{shown}");
    key(&mut app, KeyCode::Char('G'));
    assert_ne!(app.selected.as_deref(), Some(SETTLED));
    key(&mut app, KeyCode::Esc);
    assert!(app.selected_agent().is_some(), "an agent is selected again");
}

/// The night, where the question of the tree has two parts.
fn two_parts(several: bool) -> App {
    let mut snapshot = night();
    let part = |question: &str| {
        serde_json::json!({
            "question": question,
            "multiSelect": several,
            "options": [{ "label": "One" }, { "label": "Two" }]
        })
    };
    snapshot.decisions[2].questions = serde_json::json!([part("Which tree?"), part("Which nest?")]);
    let mut app = inbox(snapshot);
    select(&mut app, "birds-nests");
    app
}

#[test]
fn a_part_that_was_not_read_is_not_answered() {
    let mut app = two_parts(false);
    assert_eq!(key(&mut app, KeyCode::Char('1')), None);
    assert_eq!(key(&mut app, KeyCode::Char('1')), None);
    assert!(!app.can_undo(), "the second part was just drawn");
    assert!(screen(&mut app, SIZES[1]).contains("Which nest?"));
    // Two keys read together, with no screen between them.
    let mut app = two_parts(false);
    for _ in 0..2 {
        app.key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
        app.now += GUARD_MS;
    }
    assert!(!app.can_undo(), "the second part was never drawn");
    later(&mut app, GUARD_MS);
    digit(&mut app, '2');
    app.now += UNDO_MS;
    let answers = [("Which tree?", "One"), ("Which nest?", "Two")];
    let answers = answers.map(|(ask, said)| (ask.to_owned(), said.to_owned()));
    let answers = BTreeMap::from(answers);
    assert_eq!(
        app.answer_due(),
        decided("d-tree", Decision::Answer { answers })
    );
}

#[test]
fn what_is_ticked_is_sent_for_one_part_only() {
    let mut app = two_parts(true);
    digit(&mut app, '1');
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    key(&mut app, KeyCode::Char('2'));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(!app.can_undo());
}

#[test]
fn a_digit_meant_for_a_request_sets_no_other_line_aside() {
    let mut snapshot = in_words(false);
    snapshot.decisions = vec![night().decisions.remove(1)];
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert!(key(&mut app, KeyCode::Char('2')).is_some(), "denied");
    assert_eq!(app.selected.as_deref(), Some("review-daemon"));
    assert_eq!(key(&mut app, KeyCode::Char('2')), None);
    assert_eq!(app.messages().first().unwrap(), "review-daemon");
    later(&mut app, GUARD_MS);
    assert!(matches!(
        key(&mut app, KeyCode::Char('2')),
        Some(Effect::Call(Call::NotWaiting(..)))
    ));
}

fn write_an_answer(app: &mut App, words: &str) {
    key(app, KeyCode::Char('i'));
    for c in words.chars() {
        key(app, KeyCode::Char(c));
    }
    assert_eq!(key(app, KeyCode::Enter), None);
}

fn kept(app: &App) -> Option<&str> {
    match &app.act.mode {
        Mode::Gone { text, .. } => Some(text),
        _ => None,
    }
}

#[test]
fn the_words_of_an_answer_taken_back_are_given_back() {
    let mut app = inbox(night());
    select(&mut app, "birds-nests");
    write_an_answer(&mut app, "the old oak");
    key(&mut app, KeyCode::Char('u'));
    assert_eq!(kept(&app), Some("the old oak"));
    assert_eq!(app.act.sent, []);
    // The next one goes alone.
    app.now += GUARD_MS;
    key(&mut app, KeyCode::Esc);
    later(&mut app, GUARD_MS);
    write_an_answer(&mut app, "the birch");
    assert_eq!(app.act.sent[0].text, "the birch");
}

#[test]
fn the_words_of_an_answer_that_could_not_leave_are_given_back() {
    let mut app = inbox(night());
    select(&mut app, "birds-nests");
    write_an_answer(&mut app, "the old oak");
    let mut gone = night();
    gone.decisions.remove(2);
    app.take(gone);
    assert_eq!(kept(&app), Some("the old oak"));
    assert_eq!(app.act.sent, []);
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("not sent"), "{shown}");
}

#[test]
fn an_answer_leaves_before_a_program_takes_the_terminal() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    digit(&mut app, '1');
    let sent = std::cell::RefCell::new(Vec::new());
    let before = app.step_aside(
        |_, call| sent.borrow_mut().push(call.clone()),
        || sent.borrow().clone(),
    );
    assert_eq!(before, [Call::Decide("d-push".to_owned(), allow())]);
    assert_eq!(app.answer_left(), None);
}

#[test]
fn the_end_of_a_wide_command_is_read_before_it_is_allowed() {
    let mut snapshot = night();
    // Each one is another, so that one that is missing is found out.
    let wide: Vec<char> = ('\u{4e00}'..).take(60).collect();
    let text: String = wide.iter().collect();
    let command = format!("echo \"{text}\" && rm -rf src");
    snapshot.decisions[1].tool_input = serde_json::json!({ "command": command });
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    for size in SIZES {
        let mut seen = String::new();
        for _ in 0..40 {
            seen.push_str(&screen(&mut app, size));
            key(&mut app, KeyCode::Char('J'));
        }
        assert!(seen.contains("src"), "{size:?}: {seen}");
        for c in &wide {
            assert!(seen.contains(*c), "{size:?} {c}: {seen}");
        }
        app.inbox.scroll = 0;
    }
}

#[test]
fn a_command_keeps_its_indentation() {
    let mut snapshot = night();
    let command = "for f in a b\ndo\n    echo one\ndone";
    snapshot.decisions[1].tool_input = serde_json::json!({ "command": command });
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    let shown = screen(&mut app, SIZES[1]);
    assert!(shown.contains("       echo one"), "{shown}");
}

#[test]
fn what_an_answer_does_is_never_cut() {
    let size = (48, 24);
    let mut app = inbox(night());
    select(&mut app, "volee-0-25-0");
    let shown = screen(&mut app, size);
    app.now += GUARD_MS;
    app.key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
    assert!(!app.can_undo(), "the last effect was not on screen");
    let mut seen = shown;
    for _ in 0..30 {
        app.key(KeyEvent::new(KeyCode::Char('J'), KeyModifiers::NONE));
        seen.push_str(&screen(&mut app, size));
    }
    // The last words of the longest one.
    assert!(seen.contains("published meanwhile."), "{seen}");
    app.key(KeyEvent::new(KeyCode::Char('1'), KeyModifiers::NONE));
    assert!(app.can_undo());
    // What the agent says of its command is, and the key that shows it is there.
    let mut snapshot = night();
    snapshot.decisions[1].tool_input = serde_json::json!({
        "command": "make migrate",
        "description": "Apply the new tables to the local database, then read them again",
    });
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    let shown = screen(&mut app, size);
    assert!(shown.contains("o whole request"), "{shown}");
}

#[test]
fn a_preparation_opens_its_own_window() {
    for phase in [Phase::Failed, Phase::Asks, Phase::Cancelled] {
        let mut snapshot = night();
        let agent = &mut snapshot.agents[3];
        agent.alive = false;
        agent.preparation = Some(Preparation {
            launch: "l1".to_owned(),
            phase,
            ..Preparation::default()
        });
        let words = "it did not start: bun install failed";
        snapshot.decisions = vec![DecisionCard {
            id: "prepare:l1:0".to_owned(),
            kind: DecisionKind::Question,
            session_id: "review-daemon".to_owned(),
            summary: words.to_owned(),
            questions: serde_json::json!([{ "question": words, "options": [] }]),
            ..snapshot.decisions[0].clone()
        }];
        for code in [KeyCode::Char('1'), KeyCode::Char('i')] {
            let mut app = inbox(snapshot.clone());
            select(&mut app, "review-daemon");
            let shown = screen(&mut app, SIZES[1]);
            assert!(shown.contains(words), "{shown}");
            assert!(!shown.contains("own words"), "{shown}");
            assert!(!shown.contains("i write"), "{shown}");
            assert_eq!(key(&mut app, code), None);
            assert!(
                matches!(&app.act.mode, Mode::Prepare(crate::prepare::Window::Agent(launch)) if launch == "l1"),
                "{phase:?} {code:?}: {:?}",
                app.act.mode
            );
        }
    }
}

/// ADR 0064: a line that only a terminal can answer is opened to read it, or to
/// write there, and closing comes back to it.
#[test]
fn a_conversation_opened_from_a_line_comes_back_to_it() {
    use volee_core::state::{AgentState, InputRequest};
    for code in [KeyCode::Char('1'), KeyCode::Enter, KeyCode::Char('i')] {
        let mut snapshot = in_words(false);
        let agent = &mut snapshot.agents[3];
        agent.waits_for_person = None;
        agent.state = Some(AgentState::NeedsInput {
            request: InputRequest::Question,
        });
        let mut app = inbox(snapshot);
        select(&mut app, "review-daemon");
        let shown = screen(&mut app, SIZES[1]);
        assert!(shown.contains("i write"), "{shown}");
        let view = Some(Effect::View("review-daemon".to_owned()));
        assert_eq!(key(&mut app, code), view, "{code:?}");
        let writes = code == KeyCode::Char('i');
        for c in "go on".chars() {
            let sent = matches!(key(&mut app, KeyCode::Char(c)), Some(Effect::Relay(_)));
            assert_eq!(sent, writes, "{code:?} {c}");
        }
        later(&mut app, GUARD_MS);
        while app.live.is_some() {
            app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
        }
        assert_eq!(app.view, View::Messages);
        assert_eq!(app.selected.as_deref(), Some("review-daemon"));
        // What is there again is read before a digit acts on it.
        assert_eq!(key(&mut app, KeyCode::Char('1')), None);
        later(&mut app, GUARD_MS);
        assert_eq!(key(&mut app, KeyCode::Char('1')), view);
    }
}

/// What follows an `i` that opened nothing was for an agent: no letter of it
/// allows, merges or leaves.
#[test]
fn a_sentence_after_an_i_that_was_refused_does_nothing() {
    let mut just_come = inbox(night());
    select(&mut just_come, "birds-nests");
    just_come.selected = Some("actions-daemon".to_owned());
    just_come.arm();
    for mut app in [just_come, inbox(nothing_to_do())] {
        let (lines, on) = (app.messages(), app.selected.clone());
        assert_eq!(key(&mut app, KeyCode::Char('i')), None);
        assert_eq!(app.act.mode, Mode::None);
        slowly(&mut app, "yes 1, merge it now q");
        assert_eq!((app.messages(), app.selected.clone()), (lines, on));
        assert_eq!((app.view, &app.act.mode), (View::Messages, &Mode::None));
        assert!(!app.can_undo() && app.overlay.is_none());
    }
}

/// The same when the line it was typed for had just left.
#[test]
fn a_sentence_after_an_i_that_was_dropped_does_nothing() {
    for every in [300, 400] {
        let mut app = inbox(night());
        select(&mut app, "actions-daemon");
        let mut next = app.snapshot.clone();
        next.agents.retain(|a| a.session_id != "actions-daemon");
        next.decisions.retain(|c| c.session_id != "actions-daemon");
        app.by_itself(|app| app.take(next));
        assert_ne!(app.selected.as_deref(), Some("actions-daemon"));
        app.now += 100;
        screen(&mut app, SIZES[1]);
        assert_eq!(key(&mut app, KeyCode::Char('i')), None);
        let (lines, on) = (app.messages(), app.selected.clone());
        for c in "yes 1, no 2: merge a quiet one".chars() {
            app.now += every;
            assert_eq!(key(&mut app, KeyCode::Char(c)), None, "{c}");
        }
        assert_eq!((app.messages(), app.selected.clone()), (lines, on));
        assert_eq!((app.view, &app.act.mode), (View::Messages, &Mode::None));
        assert!(!app.can_undo() && app.overlay.is_none());
    }
}

/// Types `text` one letter at a time, and nothing comes of it.
pub(super) fn slowly(app: &mut App, text: &str) {
    for c in text.chars() {
        app.now += 400;
        assert_eq!(key(app, KeyCode::Char(c)), None, "{c}");
    }
}

/// A conversation that does not open, asked for by a key or by a click: what is
/// typed for its agent answers nothing.
#[test]
fn a_sentence_after_a_conversation_that_did_not_open_does_nothing() {
    use volee_core::state::{AgentState, InputRequest};
    let on = || {
        let mut snapshot = in_words(false);
        let agent = &mut snapshot.agents[3];
        agent.waits_for_person = None;
        agent.state = Some(AgentState::NeedsInput {
            request: InputRequest::Question,
        });
        let mut app = inbox(snapshot);
        select(&mut app, "review-daemon");
        app
    };
    for case in 0..5 {
        let mut app = on();
        // The daemon left; the line just came; it left under the button.
        if case < 3 {
            app.lost();
        } else {
            app.act.armed = None;
            app.arm();
        }
        let asked = match case {
            0 | 3 => key(&mut app, KeyCode::Char('1')),
            1 | 4 => key(&mut app, KeyCode::Enter),
            _ => {
                let effect = app.inbox_click(Click::Choice("review-daemon".to_owned(), 0));
                app.carry_the_hold();
                effect.expect("a click of this screen")
            }
        };
        assert_eq!(asked, None, "{case}");
        assert!(app.live.is_none(), "{case}");
        let before = (app.view, app.selected.clone(), app.act.mode.clone());
        slowly(&mut app, "yes, quit any 2, i would");
        let after = (app.view, app.selected.clone(), app.act.mode.clone());
        assert_eq!(after, before, "{case}");
        // After a pause its keys work again.
        later(&mut app, GUARD_MS);
        key(&mut app, KeyCode::Char('q'));
        assert_ne!(app.view, View::Messages, "{case}");
    }
}

/// The same for a click on the line that `i` is written on.
#[test]
fn a_sentence_after_a_click_that_was_refused_does_nothing() {
    let on = |app: &mut App| {
        select(app, "birds-nests");
        app.selected = Some("actions-daemon".to_owned());
        app.arm();
        screen(app, SIZES[1]);
        let wanted = Click::Reply("actions-daemon".to_owned());
        let hits = app.inbox.hits.clone();
        let (area, _) = hits.iter().find(|(_, click)| *click == wanted).unwrap();
        MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: area.x + 1,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        }
    };
    // It just came; the daemon left; its line went away under the button.
    for case in 0..3 {
        let mut app = inbox(night());
        let mouse = on(&mut app);
        app.pressed(mouse);
        match case {
            0 => {}
            1 => {
                later(&mut app, GUARD_MS);
                app.lost();
            }
            _ => {
                app.selected = Some("volee-0-25-0".to_owned());
                app.arm();
                later(&mut app, GUARD_MS);
            }
        }
        assert_eq!(app.mouse(mouse), None, "{case}");
        let (lines, on) = (app.messages(), app.selected.clone());
        assert_eq!(app.act.mode, Mode::None, "{case}");
        slowly(&mut app, "yes, n, a quiet 1 or 2");
        assert_eq!(
            (app.messages(), app.selected.clone()),
            (lines, on),
            "{case}"
        );
        assert_eq!((app.view, &app.act.mode), (View::Messages, &Mode::None));
        assert!(!app.can_undo() && app.overlay.is_none(), "{case}");
    }
    // One that is taken opens the field, which has the first letter.
    let mut app = inbox(night());
    let mouse = on(&mut app);
    later(&mut app, GUARD_MS);
    app.pressed(mouse);
    app.mouse(mouse);
    slowly(&mut app, "no");
    assert!(matches!(&app.act.mode, Mode::Reason { text, .. } if text == "no"));
}

#[test]
fn a_session_that_ended_has_no_conversation_to_open() {
    for declared in [true, false] {
        let mut snapshot = in_words(declared);
        snapshot.agents[3].alive = false;
        snapshot.agents[3].background = false;
        let mut app = inbox(snapshot);
        select(&mut app, "review-daemon");
        let shown = screen(&mut app, SIZES[1]);
        assert!(!shown.contains("Open its conversation"), "{shown}");
        assert!(!shown.contains("1 open"), "{shown}");
        assert_eq!(digit(&mut app, '1'), None);
        // Declared or not: nobody is there any more to say it again.
        assert!(shown.contains(" 2   It does not wait for me"), "{shown}");
        assert!(shown.contains("2 answer"), "{shown}");
        assert_eq!(shown.contains("volee thinks so"), !declared, "{shown}");
        assert!(matches!(
            digit(&mut app, '2'),
            Some(Effect::Call(Call::NotWaiting(..)))
        ));
    }
}

#[test]
fn what_volee_asks_of_the_settings_of_an_agent_keeps_no_question_from_being_set_aside() {
    let mut snapshot = night();
    let card = snapshot.decisions.remove(2);
    let mut settings = card.clone();
    settings.id = format!("{}1", volee_proto::tune::CARD_PREFIX);
    snapshot.decisions.push(settings);
    let since = card.created_at;
    let mut agents = snapshot.agents.iter_mut();
    let asks = agents.find(|a| a.session_id == "birds-nests").unwrap();
    (asks.alive, asks.background) = (false, false);
    let asks = asks.clone();
    snapshot.lapsed = vec![Lapsed {
        card,
        at: NOW - 60_000,
        only_there: None,
        typed: BTreeMap::new(),
        lost: None,
    }];
    let app = inbox(snapshot);
    assert_eq!(app.may_set_aside(&asks), Some(since));
}

#[test]
fn a_question_whose_session_ended_can_be_set_aside() {
    for (only_there, alive) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut snapshot = night();
        let card = snapshot.decisions.remove(2);
        let since = card.created_at;
        let mut agents = snapshot.agents.iter_mut();
        let asks = agents.find(|a| a.session_id == "birds-nests").unwrap();
        (asks.alive, asks.background) = (alive, false);
        snapshot.lapsed = vec![Lapsed {
            card,
            at: NOW - 60_000,
            only_there: only_there.then(|| "Its terminal asks.".to_owned()),
            typed: BTreeMap::new(),
            lost: None,
        }];
        let mut app = inbox(snapshot);
        select(&mut app, "birds-nests");
        let shown = screen(&mut app, SIZES[1]);
        let words = " It does not wait for me";
        assert_eq!(shown.contains(words), !alive, "{shown}");
        // What can still be answered keeps its digits for the answers.
        let row = shown.lines().find(|line| line.contains(words));
        let its = if only_there { " 2 " } else { " x " };
        assert!(row.is_none_or(|row| row.contains(its)), "{shown}");
        let aside = Some(Effect::Call(Call::NotWaiting(
            "birds-nests".to_owned(),
            since,
        )));
        let mut by_digit = app.clone();
        assert_eq!(
            digit(&mut by_digit, '2') == aside,
            only_there && !alive,
            "{only_there} {alive}"
        );
        let by_letter = key(&mut app, KeyCode::Char('x'));
        assert_eq!(
            by_letter == aside,
            !alive,
            "{only_there} {alive} {by_letter:?} {:?}",
            app.note
        );
    }
}

#[test]
fn a_session_that_ends_under_a_key_is_not_set_aside_by_it() {
    let mut app = inbox(in_words(false));
    select(&mut app, "review-daemon");
    for c in ['1', '2', 'x'] {
        let mut app = app.clone();
        let mut ended = in_words(false);
        ended.agents[3].alive = false;
        ended.agents[3].background = false;
        app.take(ended);
        screen(&mut app, SIZES[1]);
        assert_eq!(key(&mut app, KeyCode::Char(c)), None, "{c}");
        later(&mut app, GUARD_MS);
        let aside = key(&mut app, KeyCode::Char(c));
        let aside = matches!(aside, Some(Effect::Call(Call::NotWaiting(..))));
        assert_eq!(aside, c != '1', "{c}");
    }
}

#[test]
fn enter_for_the_part_before_does_not_open_the_agent() {
    // The first part is ticked, the second one has a single answer.
    let mut snapshot = two_parts(true).snapshot;
    snapshot.decisions[2].questions[1]["multiSelect"] = serde_json::json!(false);
    let mut app = inbox(snapshot);
    select(&mut app, "birds-nests");
    digit(&mut app, '1');
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(screen(&mut app, SIZES[1]).contains("Which nest?"));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(app.act.mode, Mode::None);
    later(&mut app, GUARD_MS);
    let opens = key(&mut app, KeyCode::Enter);
    assert!(opens.is_some(), "read, it opens the agent");
    // Nor the line that takes the place of the one just answered.
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    assert!(key(&mut app, KeyCode::Char('2')).is_some());
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    // Where the person went themselves, it does not wait.
    later(&mut app, GUARD_MS);
    key(&mut app, KeyCode::Char('j'));
    assert!(key(&mut app, KeyCode::Enter).is_some());
}

#[test]
fn a_question_is_never_cut() {
    let rest = "The first one is the old oak by the river, and the second one is the birch near \
                the house, which lost a branch in the storm of last week.";
    let why = "its session ended before it could read it, so nobody has your words there";
    let mut snapshot = night();
    let mut card = snapshot.decisions.remove(2);
    card.questions[0]["question"] = serde_json::json!(format!("Which tree?\n{rest}"));
    snapshot.lapsed = vec![Lapsed {
        card,
        at: NOW - 60_000,
        only_there: None,
        typed: BTreeMap::new(),
        lost: Some(Lost {
            why: why.to_owned(),
            at: NOW - 1_000,
        }),
    }];
    let mut app = inbox(snapshot);
    select(&mut app, "birds-nests");
    let size = (48, 24);
    let mut seen = screen(&mut app, size);
    for _ in 0..40 {
        key(&mut app, KeyCode::Char('J'));
        seen.push_str(&screen(&mut app, size));
    }
    for word in rest.split(' ').chain(why.split(' ')) {
        assert!(seen.contains(word), "{word}: {seen}");
    }
}

#[test]
fn the_second_request_of_an_agent_opens_and_not_the_one_just_answered() {
    let mut snapshot = night();
    let mut second = snapshot.decisions[1].clone();
    second.id = "d-second".to_owned();
    snapshot.decisions.push(second);
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert_eq!(digit(&mut app, '1'), None);
    assert_eq!(app.selected.as_deref(), Some("actions-daemon"));
    key(&mut app, KeyCode::Char('o'));
    assert_eq!(app.act.mode, Mode::Request("d-second".to_owned()));
}

#[test]
fn a_digit_past_the_answers_does_nothing_and_says_so() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    assert_eq!(digit(&mut app, '9'), None);
    assert_eq!(app.view, View::Messages);
    assert!(!app.can_undo());
    let shown = screen(&mut app, SIZES[1]);
    let last = app.inbox_item().unwrap().choices.len();
    assert!(
        shown.contains(&format!("Its last answer is {last}: q goes")),
        "{shown}"
    );
}

#[test]
fn q_goes_to_the_tree_with_a_filter_too() {
    for between in [false, true] {
        let mut app = inbox(night());
        app.filter = "api".to_owned();
        if between {
            key(&mut app, KeyCode::Char('l'));
        }
        // `esc` clears the filter first.
        let mut cleared = app.clone();
        key(&mut cleared, KeyCode::Esc);
        assert_eq!(
            (cleared.view, cleared.filter.as_str()),
            (View::Messages, "")
        );
        assert_eq!(key(&mut app, KeyCode::Char('q')), None);
        assert_eq!(app.view, View::Tree);
        assert_eq!(app.filter, "api");
    }
}

#[test]
fn the_screens_of_the_night() {
    for size in SIZES {
        let (width, height) = size;
        let mut app = inbox(night());
        select(&mut app, "volee-0-25-0");
        insta::assert_snapshot!(
            format!("night_question_{width}x{height}"),
            screen(&mut app, size)
        );
        select(&mut app, "actions-daemon");
        insta::assert_snapshot!(
            format!("night_permission_{width}x{height}"),
            screen(&mut app, size)
        );
        let mut app = inbox(nothing_to_do());
        insta::assert_snapshot!(
            format!("nothing_to_do_{width}x{height}"),
            screen(&mut app, size)
        );
    }
}

#[test]
fn volee_does_not_say_that_one_that_may_go_on_elsewhere_ended() {
    for doubt in [true, false] {
        let mut snapshot = in_words(false);
        let agent = &mut snapshot.agents[3];
        (agent.alive, agent.background) = (false, false);
        agent.doubt = doubt.then(volee_proto::ui::Doubt::default);
        let mut app = inbox(snapshot);
        select(&mut app, "review-daemon");
        assert_eq!(digit(&mut app, '1'), None);
        let said = app.note.clone().unwrap_or_default();
        assert_eq!(said.contains("It ended"), !doubt, "{said}");
        assert!(said.contains("no conversation to open"), "{said}");
    }
}

/// ADR 0063: volee does not know where it went on, and only the person says it.
#[test]
fn an_agent_that_may_go_on_elsewhere_says_which_commands_settle_it() {
    let mut snapshot = in_words(false);
    let agent = &mut snapshot.agents[3];
    (agent.alive, agent.background) = (false, false);
    agent.doubt = Some(volee_proto::ui::Doubt {
        session: Some("9e2c2f32-3d14".to_owned()),
        pid: None,
    });
    let why = volee_proto::mission::doubt_of(agent).unwrap();
    assert!(why.contains("volee link 9e2c2f32 alone"), "{why}");
    agent.waits_for_person.as_mut().unwrap().why = why.clone();
    let mut app = inbox(snapshot);
    select(&mut app, "review-daemon");
    let item = app.item(app.selected.as_deref().unwrap()).unwrap();
    assert_eq!(item.why, "");
    // Copied with a line break in it, a command would open volee.
    let commands = why.split('`').skip(1).step_by(2);
    let mut whole = 0;
    for command in commands {
        assert!(item.ask.lines().any(|line| line == command), "{}", item.ask);
        for size in &SIZES[..2] {
            let shown = screen(&mut app, *size);
            assert!(shown.contains(command), "{command}\n{shown}");
            whole += 1;
        }
    }
    assert_eq!(whole, 4);
}
