//! « For you » by its keys, on the state and on its screens.

use std::collections::BTreeMap;

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use volee_proto::act::{Acted, Decision};
use volee_proto::prepare::{Phase, Preparation};
use volee_proto::questions::{FeedbackAnswer, FeedbackCard};
use volee_proto::ui::{DecisionCard, DecisionKind, Snapshot};
use volee_proto::waits::{Lapsed, Lost};
use volee_proto::work::Change;

use super::items::action_line;
use super::night::{
    asked_above, in_words, interrupted, journal, night, nobody_came, nothing_to_do,
};
use super::*;
use crate::act::{Call, GUARD_MS, Reply, asked};
use crate::draw::draw;
use crate::drawer::{Drawer, Press, Shape};
use crate::fixture::NOW;
use crate::live::ViewMode;
use crate::saver::{Saver, Waits};

/// The four sizes the screen was made for.
pub(super) const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];
/// The one the tests look at when the size does not matter.
pub(super) const USUAL: (u16, u16) = SIZES[2];
const SMALL: (u16, u16) = SIZES[3];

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
    screen(&mut app, USUAL);
    key(&mut app, KeyCode::Char('M'));
    app.reply(Reply::Journal(journal()));
    later(&mut app, READ_MS);
    app
}

pub(super) fn later(app: &mut App, ms: i64) {
    screen(app, USUAL);
    app.now += ms;
    screen(app, USUAL);
}

pub(super) fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    let effect = app.key(KeyEvent::new(code, KeyModifiers::NONE));
    screen(app, USUAL);
    effect
}

/// Chooses with `c`, and lets the screen show it.
fn digit(app: &mut App, c: char) -> Option<Effect> {
    let effect = key(app, KeyCode::Char(c));
    later(app, GUARD_MS);
    effect
}

/// Chooses with `c`, then sends.
pub(super) fn answer(app: &mut App, c: char) -> Option<Effect> {
    assert_eq!(digit(app, c), None, "choosing sends nothing");
    key(app, KeyCode::Enter)
}

/// Goes on to the next request, and reads it.
fn next(app: &mut App) {
    assert_eq!(key(app, KeyCode::Enter), None);
    later(app, READ_MS);
}

fn nothing_left(app: &mut App) {
    assert!(!app.can_undo());
    app.now += 60_000;
    assert_eq!(app.answer_due(), None);
}

#[allow(clippy::unnecessary_wraps)] // Compared with what a key returns.
fn decided(id: &str, decision: Decision) -> Option<Effect> {
    Some(Effect::Call(Call::Decide(id.to_owned(), decision)))
}

fn allow() -> Decision {
    Decision::Allow { suggestion: None }
}

pub(super) fn select(app: &mut App, session: &str) {
    // A finished work is a line of To review, the rest of Messages.
    let review = crate::drawer::Drawer::ToReview;
    if app.window_of(session) == review && !app.drawn(review) {
        app.open_drawer(review);
    }
    app.come_to(Some(session.to_owned()));
    later(app, READ_MS);
}

#[test]
fn a_digit_chooses_and_enter_sends_then_goes_on() {
    let mut app = inbox(night());
    assert_eq!(app.requests().len(), 3);
    assert_eq!(
        app.to_review().len(),
        2,
        "the finished work is in its own window"
    );
    select(&mut app, "volee-0-25-0");
    assert_eq!(digit(&mut app, '1'), None);
    assert_eq!(app.requests().len(), 3, "nothing is sent");
    assert!(!app.can_undo());
    assert_eq!(key(&mut app, KeyCode::Enter), None, "it can be taken back");
    assert!(app.can_undo());
    assert_eq!(app.requests().len(), 2);
    assert_eq!(app.selected.as_deref(), Some("volee-0-25-0"), "it is shown");
    next(&mut app);
    let item = app.inbox_item().unwrap();
    assert_ne!(item.line, "volee-0-25-0");
    assert_eq!(item.chosen(), Chosen::Nothing, "nothing is chosen there");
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

fn opinion(id: i64, session: Option<&str>) -> FeedbackCard {
    FeedbackCard {
        id,
        session_id: session.map(str::to_owned),
        asked_by: "shop-design".to_owned(),
        text: "Which of the two covers do you prefer?".to_owned(),
        about: Some("The cover of the page".to_owned()),
        answers: vec!["The oak".to_owned(), "The birch".to_owned()],
        look: Some("https://example.com/covers".to_owned()),
        since: NOW - 600_000,
        lost: None,
        typed: None,
    }
}

/// One screen for each kind of request, by its name.
fn every_kind() -> Vec<(&'static str, App)> {
    use volee_core::state::{AgentState, InputRequest};
    let on = |snapshot: Snapshot, line: &str| {
        let mut app = inbox(snapshot);
        select(&mut app, line);
        assert_eq!(
            app.inbox_item().map(|item| item.line),
            Some(line.to_owned())
        );
        app
    };
    let late = |only_there: Option<&str>| {
        let mut snapshot = night();
        let card = snapshot.decisions.remove(2);
        snapshot.lapsed = vec![Lapsed {
            card,
            at: NOW - 60_000,
            only_there: only_there.map(str::to_owned),
            typed: BTreeMap::new(),
            lost: None,
        }];
        snapshot
    };
    let mut elsewhere = in_words(false);
    elsewhere.agents[3].waits_for_person = None;
    elsewhere.agents[3].state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let mut thinks = inbox(night());
    thinks.opinions = vec![opinion(7, Some("shop-design"))];
    select(&mut thinks, &opinion_numbered(7));
    vec![
        ("question", on(night(), "volee-0-25-0")),
        ("permission", on(night(), "actions-daemon")),
        ("two questions", two_parts(false)),
        ("several answers", two_parts(true)),
        ("late", on(late(None), "birds-nests")),
        (
            "late, there",
            on(late(Some("Its terminal asks.")), "birds-nests"),
        ),
        ("in words", on(in_words(false), "review-daemon")),
        ("said", on(in_words(true), "review-daemon")),
        ("above", on(asked_above(), "review-daemon")),
        ("interrupted", on(interrupted(), "review-daemon")),
        ("nobody", on(nobody_came(), &action_line("birds-nests", 1))),
        ("elsewhere", on(elsewhere, "review-daemon")),
        ("to read", on(night(), "absent-birds")),
        ("opinion", thinks),
    ]
}

/// Point 7 of ADR 0071, for every kind of request and every key that chooses.
#[test]
fn no_key_but_enter_ever_sends() {
    let mut keys: Vec<KeyCode> = "123456789yathjkl ".chars().map(KeyCode::Char).collect();
    keys.extend([KeyCode::Up, KeyCode::Down, KeyCode::Left, KeyCode::Right]);
    for (kind, app) in every_kind() {
        for code in &keys {
            let mut app = app.clone();
            let before = app.requests();
            // On a finished work `a` opens the review window, as ↵ does: it
            // reads, and has a test of its own.
            if kind == "to read" && *code == KeyCode::Char('a') {
                continue;
            }
            for _ in 0..3 {
                // Reading what the next finished work is sends nothing.
                let effect = key(&mut app, *code);
                let reads = matches!(effect, Some(Effect::Call(Call::Summary(_))));
                assert!(effect.is_none() || reads, "{kind}: {code:?}: {effect:?}");
                later(&mut app, READ_MS);
            }
            assert_eq!(app.requests(), before, "{kind}: {code:?}");
            assert_eq!(app.act.mode, Mode::None, "{kind}: {code:?}");
            nothing_left(&mut app);
        }
    }
}

#[test]
fn enter_with_nothing_chosen_sends_nothing_and_says_so() {
    for (kind, mut app) in every_kind() {
        // On a finished work `Enter` opens its change, which sends nothing either:
        // `enter_with_nothing_chosen_opens_the_change_of_the_work_to_read`.
        if kind == "to read" {
            continue;
        }
        let before = app.requests();
        for _ in 0..3 {
            assert_eq!(key(&mut app, KeyCode::Enter), None, "{kind}");
            let said = app.note.clone().unwrap_or_default();
            assert!(said.contains("sends nothing"), "{kind}: {said}");
            later(&mut app, READ_MS);
        }
        assert_eq!(app.requests(), before, "{kind}");
        nothing_left(&mut app);
    }
}

/// A half choice, a tick, words, and which question was on screen.
#[test]
fn going_to_another_request_and_back_loses_nothing() {
    let mut app = inbox(two_parts(true).snapshot);
    select(&mut app, "birds-nests");
    digit(&mut app, '2');
    key(&mut app, KeyCode::Char('l'));
    later(&mut app, READ_MS);
    digit(&mut app, '1');
    select(&mut app, "volee-0-25-0");
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Char('i'));
    slowly(&mut app, "after lunch");
    key(&mut app, KeyCode::Esc);
    let (choice, words) = (app.inbox_item().unwrap(), "after lunch");
    assert_eq!(choice.chosen(), Chosen::Words(words.to_owned()));
    key(&mut app, KeyCode::Char('n'));
    later(&mut app, READ_MS);
    select(&mut app, "birds-nests");
    let item = app.inbox_item().unwrap();
    assert_eq!((item.step, item.chosen()), (1, Chosen::Several(vec![0])));
    key(&mut app, KeyCode::Char('h'));
    let item = app.inbox_item().unwrap();
    assert_eq!((item.step, item.chosen()), (0, Chosen::Several(vec![1])));
    select(&mut app, "volee-0-25-0");
    assert_eq!(app.inbox_item(), Some(choice));
    // The words are left for a choice, and are there all the same.
    digit(&mut app, '1');
    let item = app.inbox_item().unwrap();
    assert_eq!((item.chosen(), &*item.words), (Chosen::One(0), words));
    nothing_left(&mut app);
}

#[test]
fn an_answer_is_taken_back_until_it_leaves() {
    for c in ['1', '2'] {
        // A refusal waits as long as a yes.
        let mut app = inbox(night());
        select(&mut app, "actions-daemon");
        assert_eq!(answer(&mut app, c), None);
        let sent = app.now;
        let shown = screen(&mut app, USUAL);
        assert!(shown.contains("leaves in 5 s"), "{shown}");
        app.now = sent + 4_900;
        assert_eq!(app.answer_due(), None);
        assert!(app.can_undo());
        key(&mut app, KeyCode::Char('u'));
        assert_eq!(app.selected.as_deref(), Some("actions-daemon"));
        let at = usize::from(c == '2');
        assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::One(at));
        assert!(app.requests().contains(&"actions-daemon".to_owned()));
        nothing_left(&mut app);
        // Sent again, and too late.
        later(&mut app, READ_MS);
        assert_eq!(key(&mut app, KeyCode::Enter), None);
        app.now += 5_100;
        assert!(!app.can_undo());
        key(&mut app, KeyCode::Char('u'));
        let said = app.note.clone().unwrap_or_default();
        assert!(said.contains("not taken back"), "{said}");
        let id = "d-push";
        let decision = if c == '1' {
            allow()
        } else {
            Decision::Deny { message: None }
        };
        assert_eq!(app.answer_due(), decided(id, decision));
    }
}

#[test]
fn the_screen_says_when_an_answer_cannot_be_taken_back_any_more() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '1');
    app.now += UNDO_MS;
    assert!(app.answer_due().is_some());
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("on its way"), "{shown}");
    app.reply(sent("d-push", true));
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("cannot be taken back"), "{shown}");
}

/// What the daemon says of the answer to `id`.
fn sent(id: &str, ok: bool) -> Reply {
    Reply::Sent {
        title: "decision",
        about: id.to_owned(),
        acted: Acted {
            ok,
            message: if ok { "" } else { "the daemon is gone" }.to_owned(),
        },
    }
}

/// Each answer keeps its own five seconds, and `u` takes the last one first.
#[test]
fn several_answers_wait_each_for_its_own_time() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '1');
    let first = app.now;
    select(&mut app, "birds-nests");
    answer(&mut app, '1');
    assert_eq!(app.on_their_way(), 2, "another answer sends none");
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("2 answers wait to leave"), "{shown}");
    assert_eq!(
        app.leaving().map(|(name, _)| name).as_deref(),
        Some("birds-nests")
    );
    key(&mut app, KeyCode::Char('u'));
    assert_eq!(app.selected.as_deref(), Some("birds-nests"));
    assert_eq!(app.on_their_way(), 1);
    // Nor does another screen.
    key(&mut app, KeyCode::Esc);
    assert!(app.uncovered(Shape::Tree));
    assert_eq!(app.answer_due(), None);
    assert!(app.can_undo());
    app.now = first + UNDO_MS;
    assert_eq!(app.answer_due(), decided("d-push", allow()));
    assert_eq!(app.answer_due(), None);
}

#[test]
fn quitting_sends_what_waits() {
    let mut app = inbox(night());
    app.opinions = vec![opinion(7, Some("shop-design"))];
    select(&mut app, "actions-daemon");
    answer(&mut app, '1');
    select(&mut app, &opinion_numbered(7));
    answer(&mut app, '2');
    assert_eq!(app.answer_left(), decided("d-push", allow()));
    let words = FeedbackAnswer {
        id: 7,
        answer: "The birch".to_owned(),
    };
    assert_eq!(app.answer_left(), Some(Effect::Call(Call::Opinion(words))));
    assert_eq!(app.answer_left(), None);
}

#[test]
fn a_request_about_to_end_is_answered_at_once_and_says_so_before() {
    for (left, now) in [(6_000, true), (30_000, false)] {
        let mut snapshot = night();
        snapshot.decisions[1].expires_at = NOW + left;
        let mut app = inbox(snapshot);
        select(&mut app, "actions-daemon");
        digit(&mut app, '1');
        let shown = screen(&mut app, USUAL);
        assert_eq!(shown.contains("leaves at once"), now, "{shown}");
        let effect = key(&mut app, KeyCode::Enter);
        assert_eq!(effect == decided("d-push", allow()), now);
        assert_eq!(app.can_undo(), !now);
    }
}

#[test]
fn what_is_typed_as_a_request_arrives_answers_nothing() {
    let mut app = inbox(nothing_to_do());
    assert_eq!(app.inbox_item(), None);
    app.take(night());
    screen(&mut app, USUAL);
    for code in [
        KeyCode::Char('1'),
        KeyCode::Down,
        KeyCode::Enter,
        KeyCode::Char('1'),
    ] {
        assert_eq!(key(&mut app, code), None);
        assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::Nothing);
    }
    assert_eq!(app.requests().len(), 3);
    nothing_left(&mut app);
}

/// `1` and `Enter` again and again, faster than anyone reads: one answer goes.
#[test]
fn a_burst_of_keys_answers_one_request_only() {
    let mut app = inbox(night());
    select(&mut app, "volee-0-25-0");
    for _ in 0..12 {
        for code in [KeyCode::Char('1'), KeyCode::Enter] {
            assert_eq!(key(&mut app, code), None);
            app.now += 25;
        }
    }
    assert_eq!(app.on_their_way(), 1);
    assert_eq!(app.requests().len(), 2);
    let next = app.inbox_item();
    assert!(next.is_none_or(|item| item.chosen() == Chosen::Nothing));
    // The same when the change comes from the machine.
    let mut app = inbox(night());
    select(&mut app, "volee-0-25-0");
    digit(&mut app, '1');
    let mut gone = night();
    gone.decisions.remove(0);
    app.by_itself(|app| app.take(gone));
    screen(&mut app, USUAL);
    for _ in 0..6 {
        for code in [KeyCode::Enter, KeyCode::Char('1')] {
            assert_eq!(key(&mut app, code), None);
            app.now += 25;
        }
    }
    assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::Nothing);
    nothing_left(&mut app);
}

#[test]
fn a_request_answered_elsewhere_while_one_chooses_is_said_and_sends_nothing() {
    for words in [false, true] {
        let mut app = inbox(night());
        select(&mut app, "birds-nests");
        if words {
            key(&mut app, KeyCode::Char('i'));
            slowly(&mut app, "the old oak");
        } else {
            digit(&mut app, '1');
        }
        let mut gone = night();
        gone.decisions.remove(2);
        app.by_itself(|app| app.take(gone));
        let shown = screen(&mut app, USUAL);
        assert!(shown.contains("That request is gone"), "{shown}");
        // What was written is given back whole.
        assert_eq!(kept(&app), words.then_some("the old oak"));
        assert_eq!(key(&mut app, KeyCode::Enter), None);
        nothing_left(&mut app);
    }
}

#[test]
fn a_request_gone_before_its_answer_left_is_said() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '1');
    let mut gone = night();
    gone.decisions.remove(1);
    app.take(gone);
    app.now += UNDO_MS;
    assert_eq!(app.answer_due(), None);
    assert!(app.note.is_some_and(|note| note.contains("not sent")));
}

#[test]
fn a_refused_answer_comes_back_with_what_was_chosen() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '1');
    app.now += UNDO_MS;
    assert!(app.answer_due().is_some());
    assert!(!app.requests().contains(&"actions-daemon".to_owned()));
    app.reply(sent("d-push", false));
    assert!(app.requests().contains(&"actions-daemon".to_owned()));
    let item = app.item("actions-daemon").unwrap();
    assert_eq!(item.chosen(), Chosen::One(0));
}

#[test]
fn a_command_cut_by_the_screen_is_read_before_it_is_answered() {
    let mut snapshot = night();
    let command: Vec<String> = (1..60).map(|n| format!("echo {n}")).collect();
    snapshot.decisions[1].tool_input = serde_json::json!({ "command": command.join("\n") });
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert_eq!(answer(&mut app, '2'), None);
    assert!(!app.can_undo());
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("ctrl-d"), "{said}");
    // Choosing went down to the choice: what is above it is read too.
    for up in [true, false] {
        for _ in 0..30 {
            turn(&mut app, if up { 'u' } else { 'd' });
        }
    }
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(app.can_undo());
}

/// `ctrl` and `c`, then the screen.
fn turn(app: &mut App, c: char) {
    app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    screen(app, USUAL);
}

#[test]
fn an_answer_in_words_is_typed_under_the_request() {
    let mut app = inbox(night());
    select(&mut app, "birds-nests");
    assert_eq!(key(&mut app, KeyCode::Char('i')), None);
    for c in "the old oak".chars() {
        key(&mut app, KeyCode::Char(c));
    }
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("the old oak"), "{shown}");
    assert!(shown.contains("The great oak"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(app.act.mode, Mode::None);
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
    assert_eq!(app.act.mode, Mode::None);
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
            digit(&mut app, '2');
            assert_ne!(key(&mut app, KeyCode::Enter), aside);
        } else {
            assert_eq!(answer(&mut app, '2'), aside);
        }
        assert_eq!(shown.contains("volee thinks so"), !declared, "{shown}");
    }
}

/// Another agent has it first: it is seen, with who, and calls nobody.
#[test]
fn a_question_for_the_agent_above_is_a_line_and_no_call() {
    let mut app = inbox(asked_above());
    let agent = app.agent("review-daemon").unwrap().clone();
    let status = app.own_status(&agent);
    assert_eq!(status, crate::app::Status::AsksAbove);
    assert!(!status.waits_for_you() && !status.is_to_read());
    let above = app.above_it(&agent);
    assert_eq!(app.words(&agent, status), format!("asked {above}"));
    let lines = app.requests();
    let at = lines
        .iter()
        .position(|line| line == "review-daemon")
        .unwrap();
    let waits = |line: &String| app.item(line).is_some_and(|item| item.waits());
    assert!(
        !lines[at..].iter().any(waits),
        "after what waits: {lines:?}"
    );
    select(&mut app, "review-daemon");
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("ANOTHER AGENT ANSWERS · 1"), "{shown}");
    assert!(shown.contains("has it first"), "{shown}");
    assert!(!shown.contains("to answer"), "{shown}");
}

/// The one above did not answer: it is the person's, it is said to be a question
/// and not a guess, and that it waits too long once it does.
#[test]
fn a_question_nobody_above_answered_says_so_and_when_it_waits_too_long() {
    let shown = |long: bool| {
        let mut snapshot = in_words(false);
        let agent = snapshot.agents.get_mut(3).unwrap();
        agent.parent = Some("volee-0-25-0".to_owned());
        agent.unanswered_above = Some(volee_proto::ui::UnansweredAbove { long });
        let mut app = inbox(snapshot);
        let agent = app.agent("review-daemon").unwrap().clone();
        let item = app.item("review-daemon").unwrap();
        let above = app.above_it(&agent);
        assert!(item.waits());
        assert!(item.why.contains(&format!("It asked {above}")), "{item:?}");
        // Its card and its line say that it waits, not that it seems to: nothing
        // was guessed. `x` is still the person's.
        let status = app.own_status(&agent);
        assert_eq!(status, crate::app::Status::InWords { declared: true });
        assert_eq!(app.words(&agent, status), "waits for you");
        assert!(app.may_set_aside(&agent).is_some());
        assert!(!item.why.contains("volee thinks so"), "{item:?}");
        select(&mut app, "review-daemon");
        (item.why, screen(&mut app, SIZES[0]))
    };
    let (why, screen) = shown(false);
    assert!(!why.contains("too long"), "{why}");
    assert!(screen.contains("never set aside"), "{screen}");
    let (why, _) = shown(true);
    assert!(why.starts_with("It has waited too long."), "{why}");
}

/// It is said, and one answer starts it again. The other takes the line away.
#[test]
fn an_agent_whose_turn_was_cut_is_told_to_go_on() {
    let mut app = inbox(interrupted());
    let agent = app.agent("review-daemon").unwrap().clone();
    let status = app.own_status(&agent);
    assert_eq!(status, crate::app::Status::Interrupted);
    assert!(status.waits_for_you());
    select(&mut app, "review-daemon");
    let shown = screen(&mut app, SIZES[0]);
    assert!(shown.contains("TO ANSWER · 1"), "{shown}");
    assert!(shown.contains("it did not go on after what"), "{shown}");
    assert_eq!(answer(&mut app.clone(), '2'), {
        let since = agent.interrupted.unwrap();
        Some(Effect::Call(Call::NotWaiting(
            "review-daemon".to_owned(),
            since,
        )))
    });
    let Some(Effect::Call(Call::Write(session, words, _))) = answer(&mut app, '1') else {
        panic!("nothing is sent");
    };
    assert_eq!(session, "review-daemon");
    assert!(words.contains("Go on"), "{words}");
    // It goes on: that line was not answered elsewhere, and something was sent.
    app.note = None;
    app.take(night());
    later(&mut app, READ_MS);
    assert!(app.item("review-daemon").is_none());
    let said = app.note.clone().unwrap_or_default();
    assert!(!said.contains("That request is gone"), "{said}");
}

/// The change asked of the daemon for the mission of the birds.
fn change(effect: Option<Effect>) -> Change {
    let Some(Effect::Call(Call::Act(asked))) = effect else {
        panic!("nothing is asked: {effect:?}");
    };
    assert_eq!(asked.mission, "birds-nests");
    asked.what
}

/// It holds nobody and calls nobody, and it is not left in silence (ADR 0061).
#[test]
fn an_action_nobody_has_is_a_line_with_what_to_do_of_it() {
    let line = action_line("birds-nests", 1);
    let mut app = inbox(nobody_came());
    let lost: Vec<String> = app.unassigned().collect();
    let all = [1, 2, 3].map(|id| action_line("birds-nests", id));
    assert_eq!(lost, all, "the fourth only waits");
    assert!(app.requests().starts_with(&all));
    assert!(!app.item(&line).unwrap().waits());
    assert_eq!(app.whose_line(&line).as_deref(), Some("birds-nests"));
    assert_eq!(app.inbox_line("birds-nests"), Some(line.clone()));
    select(&mut app, &line);
    for size in [SIZES[0], SIZES[1]] {
        let shown = screen(&mut app, size);
        assert!(shown.contains("◌ 3 actions nobody does"), "{shown}");
        assert!(shown.contains("NOBODY DOES IT · 3"), "{shown}");
        assert!(shown.contains("nobody does: Draw the nests"), "{shown}");
        // The start of the words the daemon has for it (`NEVER_CAME`).
        assert!(
            shown.contains("volee has not heard from the new"),
            "{shown}"
        );
        assert!(!shown.contains("TO ANSWER"), "{shown}");
    }
    let labels = |app: &App, id: u32| {
        let item = app.item(&action_line("birds-nests", id)).unwrap();
        let labels = item.choices.into_iter().map(|choice| choice.label);
        labels.collect::<Vec<_>>()
    };
    let give = "Give it to absent-birds, which is free";
    assert_eq!(
        labels(&app, 1),
        ["Launch a new agent for it", "Drop it", give]
    );
    // Nobody runs on the model it names.
    assert_eq!(labels(&app, 2), ["Launch a new agent for it", "Drop it"]);
    assert_eq!(labels(&app, 3), ["Look at the release again"]);
    for c in ['o', 'x', 'i'] {
        assert_eq!(key(&mut app.clone(), KeyCode::Char(c)), None, "{c}");
    }
}

/// The coordinator was just told: it can settle the action by itself.
#[test]
fn whoever_is_above_an_action_nobody_has_gets_it_first() {
    use volee_proto::waits::ABOVE_FIRST_MS;
    let mut snapshot = nobody_came();
    for action in &mut snapshot.missions[0].actions {
        action.nobody_at = Some(NOW);
    }
    let mut app = inbox(snapshot.clone());
    assert_eq!(app.unassigned().count(), 0);
    let shown = screen(&mut app, SIZES[0]);
    assert!(!shown.contains("nobody does"), "{shown}");
    app.now = NOW + ABOVE_FIRST_MS - 1;
    assert_eq!(app.unassigned().count(), 0);
    app.now += 1;
    assert_eq!(app.unassigned().count(), 3);
    // It is not told yet: its time did not begin, however old the launch is.
    let mut untold = snapshot.clone();
    for action in &mut untold.missions[0].actions {
        action.nobody_at = None;
    }
    assert_eq!(inbox(untold).unassigned().count(), 0);
    // It ended: nobody else settles it.
    let above = snapshot.agents.iter_mut();
    for agent in above.filter(|agent| agent.session_id == "birds-nests") {
        agent.alive = false;
    }
    assert_eq!(inbox(snapshot.clone()).unassigned().count(), 3);
    // Nobody coordinates it, and the person asked for it.
    snapshot
        .agents
        .retain(|agent| agent.session_id != "birds-nests");
    snapshot.missions[0].no_session = true;
    assert_eq!(inbox(snapshot.clone()).unassigned().count(), 3);
    // A lead did.
    snapshot.missions[0].parent = Some("lead".to_owned());
    assert_eq!(inbox(snapshot).unassigned().count(), 0);
}

#[test]
fn what_is_chosen_for_an_action_nobody_has_is_asked_of_the_daemon() {
    let start = |now| Change::Start {
        id: 1,
        model: None,
        effort: None,
        now,
        untested: false,
    };
    let mut app = inbox(nobody_came());
    select(&mut app, &action_line("birds-nests", 1));
    assert_eq!(change(answer(&mut app.clone(), '1')), start(true));
    assert_eq!(
        change(answer(&mut app.clone(), '2')),
        Change::Drop { id: 1 }
    );
    assert_eq!(change(answer(&mut app, '3')), start(false));
    // It is given: the line goes, and nothing says that somebody else answered.
    app.act.asking = false;
    app.note = None;
    let mut given = nobody_came();
    given.missions[0].actions[0].missed = None;
    app.take(given);
    later(&mut app, READ_MS);
    let said = app.note.clone().unwrap_or_default();
    assert!(!said.contains("That request is gone"), "{said}");
}

/// Its agent goes to work while the line is on screen: the digits do not move.
#[test]
fn an_answer_that_goes_leaves_the_others_their_digits() {
    let mut app = inbox(nobody_came());
    select(&mut app, &action_line("birds-nests", 1));
    assert_eq!(digit(&mut app, '3'), None);
    let mut busy = nobody_came();
    let agents = busy.agents.iter_mut();
    for agent in agents.filter(|agent| agent.session_id == "absent-birds") {
        agent.state = Some(volee_core::AgentState::Working);
        agent.finished = false;
    }
    app.take(busy);
    later(&mut app, READ_MS);
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        None,
        "nothing is chosen any more"
    );
    assert_eq!(change(answer(&mut app, '2')), Change::Drop { id: 1 });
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
    assert_eq!(answer(&mut app, '1'), None);
    app.now += UNDO_MS;
    assert!(matches!(
        app.answer_due(),
        Some(Effect::Call(Call::Decide(id, _))) if id == "d-tree"
    ));
    let mut app = lapsed(Some("It asks in its terminal, which volee cannot reach."));
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("volee cannot reach"), "{shown}");
    digit(&mut app, '2');
    key(&mut app, KeyCode::Enter);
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
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("did not arrive"), "{shown}");
    key(&mut app, KeyCode::Char('i'));
    assert_eq!(app.inbox_item().unwrap().words, "As a tree");
}

/// So does an opinion, long after its answer left: it is asked for again, says why,
/// and no line says that the answer arrived.
#[test]
fn an_opinion_whose_answer_was_lost_is_asked_for_again() {
    let with = |cards: Vec<FeedbackCard>| Snapshot {
        opinions: cards,
        ..night()
    };
    let line = opinion_numbered(7);
    let mut app = inbox(with(vec![opinion(7, Some("shop-design"))]));
    select(&mut app, &line);
    answer(&mut app, '1');
    app.now += UNDO_MS;
    assert!(matches!(
        app.answer_due(),
        Some(Effect::Call(Call::Opinion(_)))
    ));
    let taken = Acted {
        ok: true,
        message: "Answered.".to_owned(),
    };
    app.answer_said(&line, &taken);
    app.take(with(Vec::new()));
    app.now += 60_000;
    app.take(with(Vec::new()));
    assert!(!app.requests().contains(&line));
    let back = FeedbackCard {
        lost: Some(Lost {
            why: "its session ended".to_owned(),
            at: app.now,
        }),
        typed: Some("The oak".to_owned()),
        ..opinion(7, Some("shop-design"))
    };
    app.take(with(vec![back]));
    assert!(app.requests().contains(&line));
    assert_eq!(app.inbox.out.given(&line), None);
    select(&mut app, &line);
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("did not arrive"), "{shown}");
    key(&mut app, KeyCode::Char('i'));
    assert_eq!(app.inbox_item().unwrap().words, "The oak");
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
    let there = |app: &App| app.requests().contains(&"birds-nests".to_owned());
    let mut app = inbox(night(None));
    // The same reason twice: each loss brings it back, and none does it twice.
    for (before, after) in [(None, NOW + 1), (Some(NOW + 1), NOW + 2)] {
        select(&mut app, "birds-nests");
        answer(&mut app, '1');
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
fn a_click_chooses_and_another_sends_or_takes_back() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    let line = || "actions-daemon".to_owned();
    click(&mut app, &Click::Choice(line(), 0));
    assert!(!app.can_undo(), "it chooses");
    assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::One(0));
    later(&mut app, GUARD_MS);
    click(&mut app, &Click::Send(line()));
    assert!(app.can_undo());
    click(&mut app, &Click::Undo);
    assert!(!app.can_undo());
    assert_eq!(app.selected.as_deref(), Some("actions-daemon"));
    click(&mut app, &Click::Tab(true));
    assert!(app.talk.on);
    click(&mut app, &Click::Tab(false));
    assert!(!app.talk.on);
}

fn click(app: &mut App, wanted: &Click) {
    let hits = app.inbox.hits.clone();
    let (area, _) = hits.iter().find(|(_, click)| click == wanted).unwrap();
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.x + 1,
        row: area.y,
        modifiers: KeyModifiers::NONE,
    });
    screen(app, USUAL);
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

/// Clicks on what does `wanted`, on a wide screen: there is room beside the
/// window there.
fn click_on(app: &mut App, wanted: &Press) {
    screen(app, SIZES[0]);
    let presses = app.presses.clone();
    let on = presses.iter().rev().find(|(_, press)| press == wanted);
    let (area, _) = on.unwrap_or_else(|| panic!("{wanted:?} is not on the screen"));
    click_at(app, area.x, area.y);
}

fn click_at(app: &mut App, column: u16, row: u16) {
    screen(app, SIZES[0]);
    for kind in [MouseEventKind::Down, MouseEventKind::Up] {
        let modifiers = KeyModifiers::NONE;
        app.mouse(MouseEvent {
            kind: kind(MouseButton::Left),
            column,
            row,
            modifiers,
        });
    }
    screen(app, USUAL);
}

/// Opens a conversation from the tree, then the requests over it.
fn over_a_conversation(app: &mut App) {
    if app.live.is_none() {
        app.view_agent("volee-0-25-0".to_owned(), ViewMode::Normal);
        screen(app, USUAL);
    }
    key(app, KeyCode::F(2));
    assert!(app.asks.is_some(), "the requests are over the conversation");
}

/// Nobody touches anything until the birds come.
fn birds_came(app: &mut App) {
    let waits = Waits {
        trial: Some(3_000),
        ..Waits::default()
    };
    app.saver = Saver::new(waits, app.now);
    app.now += 3_000;
    app.idles();
    screen(app, USUAL);
    assert!(app.birds_shown());
}

/// `Enter` on what is there, then on the request of `actions-daemon`: whatever
/// was chosen for it before the window closed, nothing leaves.
fn enter_sends_nothing(app: &mut App, how: &str) {
    later(app, READ_MS);
    let effect = key(app, KeyCode::Enter);
    assert_eq!((effect, app.can_undo()), (None, false), "{how}");
    select(app, "actions-daemon");
    let item = app.inbox_item().unwrap();
    assert_eq!(item.chosen(), Chosen::Nothing, "{how}");
    let effect = key(app, KeyCode::Enter);
    assert_eq!((effect, app.can_undo()), (None, false), "{how}");
}

/// Every way out of the window, by every way back (ADR 0071): what was chosen
/// and not sent is forgotten, and `Enter` sends nothing.
#[test]
fn a_choice_does_not_outlive_its_window() {
    type Way = (&'static str, fn(&mut App));
    let ways_out: [Way; 11] = [
        ("esc", |app| drop(key(app, KeyCode::Esc))),
        ("q", |app| drop(key(app, KeyCode::Char('q')))),
        ("M", |app| drop(key(app, KeyCode::Char('M')))),
        ("J", |app| drop(key(app, KeyCode::Char('J')))),
        ("W", |app| drop(key(app, KeyCode::Char('W')))),
        ("a click on esc close", |app| click_on(app, &Press::Close)),
        ("a click beside", |app| click_at(app, 0, 40)),
        ("a click on J Journal", |app| {
            click_on(app, &Press::Drawer(Drawer::Journal));
        }),
        ("o, then ctrl+q", |app| {
            select(app, "volee-0-25-0");
            key(app, KeyCode::Char('o'));
            assert!(app.live.is_some());
            later(app, GUARD_MS);
            while app.live.is_some() {
                app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
            }
            screen(app, USUAL);
        }),
        ("the birds, by their key", |app| {
            key(app, KeyCode::Char('b'));
            assert!(app.birds_shown());
            key(app, KeyCode::Esc);
            assert!(!app.birds_shown() && app.drawn(Drawer::Messages));
        }),
        ("the birds, come by themselves", |app| {
            birds_came(app);
            // What sends them away does nothing else, even the key that sends.
            assert!(app.touched(&Event::Key(KeyCode::Enter.into())));
            assert!(!app.birds_shown() && app.drawn(Drawer::Messages));
            assert!(!app.can_undo());
        }),
    ];
    let ways_back: [Way; 4] = [
        ("M", |app| {
            if !app.drawn(Drawer::Messages) {
                key(app, KeyCode::Char('M'));
            }
        }),
        ("a click on its name", |app| {
            click_on(app, &Press::Request("actions-daemon".to_owned()));
        }),
        ("n", |app| drop(key(app, KeyCode::Char('n')))),
        ("over a conversation", over_a_conversation),
    ];
    for (out, leave) in ways_out {
        for (back, come_back) in ways_back {
            let how = format!("out by {out}, back by {back}");
            let mut app = inbox(night());
            select(&mut app, "actions-daemon");
            key(&mut app, KeyCode::Down);
            let item = app.inbox_item().unwrap();
            assert_eq!(item.chosen(), Chosen::One(0), "{how}");
            leave(&mut app);
            app.now += 60_000;
            come_back(&mut app);
            enter_sends_nothing(&mut app, &how);
            nothing_left(&mut app);
        }
    }
}

/// The same from the window over a conversation, and with no drawing between
/// the keys.
#[test]
fn a_choice_does_not_outlive_the_window_over_a_conversation() {
    for back_in_messages in [false, true] {
        let mut app = inbox(night());
        key(&mut app, KeyCode::Esc);
        over_a_conversation(&mut app);
        select(&mut app, "actions-daemon");
        key(&mut app, KeyCode::Down);
        assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::One(0));
        key(&mut app, KeyCode::Esc);
        assert!(app.asks.is_none());
        app.now += 60_000;
        if back_in_messages {
            while app.live.is_some() {
                app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
            }
            screen(&mut app, USUAL);
            key(&mut app, KeyCode::Char('M'));
        } else {
            over_a_conversation(&mut app);
        }
        enter_sends_nothing(&mut app, "from over a conversation");
        nothing_left(&mut app);
    }
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    for c in ['1', 'M', 'M'] {
        app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    assert!(app.drawn(Drawer::Messages));
    enter_sends_nothing(&mut app, "closed and opened in one burst");
}

/// The request, the question, the words and the answers that `Enter` kept.
#[test]
fn what_was_written_and_kept_outlives_the_window() {
    for birds in [false, true] {
        written_and_kept(birds);
    }
}

fn written_and_kept(birds: bool) {
    let mut app = two_parts(true);
    answer(&mut app, '1');
    later(&mut app, READ_MS);
    digit(&mut app, '2');
    key(&mut app, KeyCode::Char('i'));
    slowly(&mut app, "near the lead");
    key(&mut app, KeyCode::Esc);
    let words = "Two, near the lead";
    assert_eq!(app.inbox_item().unwrap().said(), words);
    if birds {
        birds_came(&mut app);
        assert!(app.touched(&Event::Key(KeyCode::Enter.into())));
        app.now += 60_000;
    } else {
        key(&mut app, KeyCode::Esc);
        assert!(!app.drawn(Drawer::Messages));
        app.now += 60_000;
        key(&mut app, KeyCode::Char('M'));
    }
    later(&mut app, READ_MS);
    let item = app.inbox_item().unwrap();
    assert_eq!((&*item.line, item.step), ("birds-nests", 1));
    assert_eq!(item.tabs[0].answer.as_deref(), Some("One"));
    assert_eq!(
        item.chosen(),
        Chosen::Nothing,
        "the words are no answer yet"
    );
    assert_eq!(item.words, "near the lead");
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("i [ ] near the lead"), "{shown}");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(app.inbox_item().unwrap().step, 1, "nothing is kept either");
    // A tick alone does not take them up again: `i` does.
    digit(&mut app, '2');
    assert_eq!(app.inbox_item().unwrap().said(), "Two");
    key(&mut app, KeyCode::Char('i'));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.inbox_item().unwrap().said(), words);
}

/// All the answers were read again, and one `Enter` was left to press: after the
/// window closed it takes two, so that one alone never sends.
#[test]
fn the_last_look_does_not_outlive_the_window() {
    let mut app = two_parts(false);
    for c in ['1', '2'] {
        answer(&mut app, c);
        later(&mut app, READ_MS);
    }
    assert!(app.inbox_item().unwrap().recap());
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Char('M'));
    later(&mut app, READ_MS);
    let item = app.inbox_item().unwrap();
    assert_eq!((item.step, item.chosen()), (1, Chosen::One(1)));
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(!app.can_undo() && app.inbox_item().unwrap().recap());
    later(&mut app, READ_MS);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(app.can_undo(), "the last one sends them");
}

/// An answer on its way when the window closes: `u` shows it again with its
/// choice, and a refusal comes back with none.
#[test]
fn an_answer_on_its_way_keeps_its_choice_for_u_only() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '2');
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Char('u'));
    assert!(app.drawn(Drawer::Messages));
    let item = app.inbox_item().unwrap();
    assert_eq!(
        (&*item.line, item.chosen()),
        ("actions-daemon", Chosen::One(1))
    );
    // Closed on it, it is a choice like another.
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Char('M'));
    enter_sends_nothing(&mut app, "taken back, then closed");

    answer(&mut app, '1');
    key(&mut app, KeyCode::Esc);
    app.now += UNDO_MS;
    assert!(app.answer_due().is_some());
    app.reply(sent("d-push", false));
    key(&mut app, KeyCode::Char('M'));
    enter_sends_nothing(&mut app, "refused after the window closed");
}

/// Messages opens where it was closed, or on the agent chosen in the tree since.
#[test]
fn messages_opens_again_on_the_request_it_was_closed_on() {
    let mut app = inbox(night());
    select(&mut app, "volee-0-25-0");
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Char('M'));
    assert_eq!(app.selected.as_deref(), Some("volee-0-25-0"));
    key(&mut app, KeyCode::Esc);
    app.selected = Some("birds-nests".to_owned());
    key(&mut app, KeyCode::Char('M'));
    assert_eq!(app.selected.as_deref(), Some("birds-nests"));
}

/// Three keys and a last look: `Enter` keeps each answer, then sends them all.
#[test]
fn the_answers_to_several_questions_leave_together() {
    let mut app = two_parts(false);
    assert_eq!(answer(&mut app, '1'), None);
    assert!(!app.can_undo(), "the second one has no answer");
    // What just came takes no key.
    for code in [KeyCode::Char('1'), KeyCode::Enter] {
        assert_eq!(key(&mut app, code), None);
    }
    let item = app.inbox_item().unwrap();
    assert_eq!((item.step, item.chosen()), (1, Chosen::Nothing));
    assert!(screen(&mut app, USUAL).contains("Which nest?"));
    later(&mut app, READ_MS);
    assert_eq!(answer(&mut app, '2'), None);
    assert!(!app.can_undo(), "they are read again first");
    let shown = screen(&mut app, USUAL);
    for words in ["Which tree?", "One", "Which nest?", "Two"] {
        assert!(shown.contains(words), "{words}: {shown}");
    }
    later(&mut app, READ_MS);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(app.can_undo());
    app.now += UNDO_MS;
    let answers = [("Which tree?", "One"), ("Which nest?", "Two")];
    let answers = answers.map(|(ask, said)| (ask.to_owned(), said.to_owned()));
    let answers = BTreeMap::from(answers);
    assert_eq!(
        app.answer_due(),
        decided("d-tree", Decision::Answer { answers })
    );
}

/// The words beside what is ticked are one more answer.
#[test]
fn several_answers_and_words_leave_in_one() {
    let mut snapshot = two_parts(true).snapshot;
    let one = snapshot.decisions[2].questions[0].clone();
    snapshot.decisions[2].questions = serde_json::json!([one]);
    let mut app = inbox(snapshot);
    select(&mut app, "birds-nests");
    assert_eq!(digit(&mut app, '2'), None);
    assert_eq!(digit(&mut app, '1'), None);
    assert_eq!(digit(&mut app, '1'), None, "ticked, then not");
    assert_eq!(digit(&mut app, '1'), None);
    write_an_answer(&mut app, "and the birch");
    app.now += UNDO_MS;
    let answers = [(
        "Which tree?".to_owned(),
        "One, Two, and the birch".to_owned(),
    )];
    let answers = BTreeMap::from(answers);
    assert_eq!(
        app.answer_due(),
        decided("d-tree", Decision::Answer { answers })
    );
}

#[test]
fn what_is_ticked_is_kept_for_one_part_only() {
    let mut app = two_parts(true);
    assert_eq!(answer(&mut app, '1'), None);
    later(&mut app, READ_MS);
    assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::Nothing);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(!app.can_undo());
}

#[test]
fn a_key_meant_for_a_request_sets_no_other_line_aside() {
    let mut snapshot = in_words(false);
    snapshot.decisions = vec![night().decisions.remove(1)];
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert_eq!(answer(&mut app, '2'), None, "denied, in a moment");
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert_eq!(app.selected.as_deref(), Some("review-daemon"));
    for code in [KeyCode::Char('2'), KeyCode::Enter, KeyCode::Char('x')] {
        assert_eq!(key(&mut app, code), None);
    }
    assert_eq!(app.requests().first().unwrap(), "review-daemon");
    later(&mut app, READ_MS);
    assert!(matches!(
        answer(&mut app, '2'),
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
fn the_words_of_an_answer_taken_back_are_there_again() {
    let mut app = inbox(night());
    select(&mut app, "birds-nests");
    write_an_answer(&mut app, "the old oak");
    key(&mut app, KeyCode::Char('u'));
    let item = app.inbox_item().unwrap();
    assert_eq!(item.chosen(), Chosen::Words("the old oak".to_owned()));
    assert_eq!(kept(&app), None);
    // Changed, then sent.
    later(&mut app, READ_MS);
    write_an_answer(&mut app, " tree");
    app.now += UNDO_MS;
    assert!(matches!(
        app.answer_due(),
        Some(Effect::Call(Call::Decide(_, Decision::Answer { answers })))
            if answers.values().any(|words| words == "the old oak tree")
    ));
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
    let shown = screen(&mut app, USUAL);
    assert!(shown.contains("not sent"), "{shown}");
}

#[test]
fn an_answer_leaves_before_a_program_takes_the_terminal() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '1');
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
            app.turn_text(true);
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
    let shown = screen(&mut app, USUAL);
    assert!(
        shown.contains("       echo one") && shown.contains(" $ for f"),
        "{shown}"
    );
}

/// On the smallest screen, all of it can be read, and is before it is sent.
#[test]
fn what_an_answer_does_is_never_cut() {
    let mut snapshot = night();
    let long = "It merges, then publishes, then installs. ".repeat(20) + "Nobody waits meanwhile.";
    snapshot.decisions[0].questions[0]["options"][2]["description"] = serde_json::json!(long);
    let mut app = inbox(snapshot);
    app.come_to(Some("volee-0-25-0".to_owned()));
    let mut seen = screen(&mut app, SMALL);
    app.now += READ_MS;
    let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
    app.key(plain(KeyCode::Char('3')));
    seen.push_str(&screen(&mut app, SMALL));
    for _ in 0..30 {
        app.turn_text(true);
        seen.push_str(&screen(&mut app, SMALL));
    }
    assert!(seen.contains("waits meanwhile."), "{seen}");
    app.key(plain(KeyCode::Enter));
    assert!(app.can_undo(), "{seen}");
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
        for code in [KeyCode::Enter, KeyCode::Char('o')] {
            let mut app = inbox(snapshot.clone());
            select(&mut app, "review-daemon");
            let shown = screen(&mut app, USUAL);
            assert!(shown.contains(words), "{shown}");
            assert!(!shown.contains("own words"), "{shown}");
            assert!(!shown.contains("i write"), "{shown}");
            digit(&mut app, '1');
            assert_eq!(app.act.mode, Mode::None);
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
    for code in [KeyCode::Char('o'), KeyCode::Enter, KeyCode::Char('i')] {
        let mut snapshot = in_words(false);
        let agent = &mut snapshot.agents[3];
        agent.waits_for_person = None;
        agent.state = Some(AgentState::NeedsInput {
            request: InputRequest::Question,
        });
        let mut app = inbox(snapshot);
        select(&mut app, "review-daemon");
        let shown = screen(&mut app, USUAL);
        assert!(shown.contains("i write"), "{shown}");
        let view = Some(Effect::View("review-daemon".to_owned()));
        if code == KeyCode::Enter {
            digit(&mut app, '1');
        }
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
        assert!(app.drawn(Drawer::Messages));
        assert_eq!(app.selected.as_deref(), Some("review-daemon"));
        // What is there again is read before it is acted on.
        assert_eq!(key(&mut app, KeyCode::Enter), None);
        later(&mut app, READ_MS);
        assert_eq!(answer(&mut app, '1'), view);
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
    #[allow(clippy::large_stack_arrays)] // Two screens, in a test.
    for mut app in [just_come, inbox(nothing_to_do())] {
        let (lines, on) = (app.requests(), app.selected.clone());
        assert_eq!(key(&mut app, KeyCode::Char('i')), None);
        assert_eq!(app.act.mode, Mode::None);
        slowly(&mut app, "yes 1, merge it now q");
        assert_eq!((app.requests(), app.selected.clone()), (lines, on));
        assert_eq!(
            (app.drawer(), &app.act.mode),
            (Some(Drawer::Messages), &Mode::None)
        );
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
        screen(&mut app, USUAL);
        assert_eq!(key(&mut app, KeyCode::Char('i')), None);
        let (lines, on) = (app.requests(), app.selected.clone());
        for c in "yes 1, no 2: merge a quiet one".chars() {
            app.now += every;
            assert_eq!(key(&mut app, KeyCode::Char(c)), None, "{c}");
        }
        assert_eq!((app.requests(), app.selected.clone()), (lines, on));
        assert_eq!(
            (app.drawer(), &app.act.mode),
            (Some(Drawer::Messages), &Mode::None)
        );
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
        digit(&mut app, '1');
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
            0 | 3 => key(&mut app, KeyCode::Char('o')),
            1 | 4 => key(&mut app, KeyCode::Enter),
            _ => {
                let effect = app.inbox_click(Click::Send("review-daemon".to_owned()));
                app.carry_the_hold();
                effect.expect("a click of this screen")
            }
        };
        assert_eq!(asked, None, "{case}");
        assert!(app.live.is_none(), "{case}");
        let before = (app.whats_on(), app.selected.clone(), app.act.mode.clone());
        slowly(&mut app, "yes, quit any 2, i would");
        let after = (app.whats_on(), app.selected.clone(), app.act.mode.clone());
        assert_eq!(after, before, "{case}");
        // After a pause its keys work again.
        later(&mut app, GUARD_MS);
        key(&mut app, KeyCode::Char('q'));
        assert!(!app.drawn(Drawer::Messages), "{case}");
    }
}

/// The same for a click on the line that `i` is written on.
#[test]
fn a_sentence_after_a_click_that_was_refused_does_nothing() {
    let on = |app: &mut App| {
        select(app, "birds-nests");
        app.selected = Some("actions-daemon".to_owned());
        app.arm();
        screen(app, USUAL);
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
        let (lines, on) = (app.requests(), app.selected.clone());
        assert_eq!(app.act.mode, Mode::None, "{case}");
        slowly(&mut app, "yes, n, a quiet 1 or 2");
        assert_eq!(
            (app.requests(), app.selected.clone()),
            (lines, on),
            "{case}"
        );
        assert_eq!(
            (app.drawer(), &app.act.mode),
            (Some(Drawer::Messages), &Mode::None)
        );
        assert!(!app.can_undo() && app.overlay.is_none(), "{case}");
    }
    // One that is taken opens the field, which has the first letter.
    let mut app = inbox(night());
    let mouse = on(&mut app);
    later(&mut app, READ_MS);
    app.pressed(mouse);
    app.mouse(mouse);
    slowly(&mut app, "no");
    assert_eq!(app.act.mode, Mode::Words("d-push".to_owned()));
    assert_eq!(app.inbox_item().unwrap().words, "no");
}

#[test]
fn a_session_that_ended_has_no_conversation_to_open() {
    for declared in [true, false] {
        let mut snapshot = in_words(declared);
        snapshot.agents[3].alive = false;
        snapshot.agents[3].background = false;
        let mut app = inbox(snapshot);
        select(&mut app, "review-daemon");
        let shown = screen(&mut app, USUAL);
        assert!(!shown.contains("Open its conversation"), "{shown}");
        assert_eq!(digit(&mut app, '1'), None);
        assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::Nothing);
        // Declared or not: nobody is there any more to say it again.
        assert!(shown.contains("2 It does not wait for me"), "{shown}");
        assert!(shown.contains("2 choose"), "{shown}");
        assert_eq!(shown.contains("volee thinks so"), !declared, "{shown}");
        assert!(matches!(
            answer(&mut app, '2'),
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
        let shown = screen(&mut app, USUAL);
        // What can still be answered keeps its digits for the answers.
        let words = "2 It does not wait for me";
        assert_eq!(shown.contains(words), only_there && !alive, "{shown}");
        assert_eq!(shown.contains("x it does not"), !alive, "{shown}");
        let aside = Some(Effect::Call(Call::NotWaiting(
            "birds-nests".to_owned(),
            since,
        )));
        let mut by_digit = app.clone();
        assert_eq!(
            answer(&mut by_digit, '2') == aside,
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
        digit(&mut app, c.min('2'));
        let mut ended = in_words(false);
        ended.agents[3].alive = false;
        ended.agents[3].background = false;
        app.take(ended);
        screen(&mut app, USUAL);
        let code = if c == 'x' {
            KeyCode::Char('x')
        } else {
            KeyCode::Enter
        };
        assert_eq!(key(&mut app, code), None, "{c}");
        later(&mut app, READ_MS);
        assert_eq!(app.inbox_item().unwrap().chosen(), Chosen::Nothing);
        if c != 'x' {
            digit(&mut app, c);
        }
        let aside = key(&mut app, code);
        let aside = matches!(aside, Some(Effect::Call(Call::NotWaiting(..))));
        assert_eq!(aside, c != '1', "{c}");
    }
}

/// `Enter` twice, or once too many: the second one does nothing of its own.
#[test]
fn enter_for_what_was_there_before_does_nothing() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    answer(&mut app, '2');
    for _ in 0..4 {
        assert_eq!(key(&mut app, KeyCode::Enter), None);
    }
    assert_ne!(app.selected.as_deref(), Some("actions-daemon"));
    assert_eq!(app.on_their_way(), 1);
    assert_eq!((&app.act.mode, app.live.is_none()), (&Mode::None, true));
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
    let mut seen = screen(&mut app, SMALL);
    for _ in 0..40 {
        app.turn_text(true);
        seen.push_str(&screen(&mut app, SMALL));
    }
    for word in rest.split(' ').chain(why.split(' ')) {
        assert!(seen.contains(word), "{word}: {seen}");
    }
}

#[test]
fn the_second_request_of_an_agent_is_not_the_one_just_answered() {
    let mut snapshot = night();
    let mut second = snapshot.decisions[1].clone();
    second.id = "d-second".to_owned();
    snapshot.decisions.push(second);
    let mut app = inbox(snapshot);
    select(&mut app, "actions-daemon");
    assert_eq!(answer(&mut app, '1'), None);
    assert!(app.requests().contains(&"actions-daemon".to_owned()));
    select(&mut app, "actions-daemon");
    let item = app.inbox_item().unwrap();
    assert_eq!(item.card.as_deref(), Some("d-second"));
    assert_eq!(item.chosen(), Chosen::Nothing);
}

#[test]
fn an_opinion_is_answered_set_aside_and_never_counted() {
    let ready = || {
        let mut app = inbox(night());
        app.opinions = vec![opinion(7, Some("shop-design")), opinion(8, None)];
        app
    };
    let mut app = ready();
    // After what waits, before what is to read.
    let lines = app.requests();
    assert_eq!(lines[3..5], [opinion_numbered(7), opinion_numbered(8)]);
    let waits = lines.iter().filter(|line| app.item(line).unwrap().waits());
    assert_eq!(waits.count(), 3);
    for line in &lines[3..5] {
        select(&mut app, line);
        for size in SIZES {
            let shown = screen(&mut app, size);
            assert!(shown.contains("asks your opinion, and goes on"), "{shown}");
            assert!(shown.contains("https://example.com/covers"), "{shown}");
        }
    }
    // One of the answers it offers, as the agent wrote it, then words.
    select(&mut app, &opinion_numbered(7));
    assert_eq!(answer(&mut app, '2'), None);
    select(&mut app, &opinion_numbered(8));
    write_an_answer(&mut app, "neither");
    app.now += UNDO_MS;
    for (id, words) in [(7, "The birch"), (8, "neither")] {
        let answer = FeedbackAnswer {
            id,
            answer: words.to_owned(),
        };
        assert_eq!(app.answer_due(), Some(Effect::Call(Call::Opinion(answer))));
    }
    let mut app = ready();
    select(&mut app, &opinion_numbered(7));
    let look = Effect::Look("https://example.com/covers".to_owned());
    assert_eq!(key(&mut app, KeyCode::Char('e')), Some(look));
    let aside = key(&mut app, KeyCode::Char('x'));
    assert_eq!(aside, Some(Effect::Call(Call::OpinionAside(7))));
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("Nothing is sent"), "{said}");
    assert!(!app.requests().contains(&opinion_numbered(7)));
}

/// An opinion has a line of its own, which is no agent of the tree.
#[test]
fn leaving_an_opinion_selects_its_agent_in_the_tree() {
    for session in [Some("shop-design"), None] {
        let mut app = inbox(night());
        key(&mut app, KeyCode::Esc);
        let before = app.selected.clone();
        app.opinions = vec![opinion(7, session)];
        app.go_to(&opinion_numbered(7));
        assert_eq!(app.selected.as_deref(), Some(&*opinion_numbered(7)));
        key(&mut app, KeyCode::Esc);
        assert!(app.uncovered(Shape::Tree));
        let on = session.map(str::to_owned).or(before);
        assert_eq!(app.selected, on);
    }
}

#[test]
fn a_digit_past_the_answers_does_nothing_and_says_so() {
    let mut app = inbox(night());
    select(&mut app, "actions-daemon");
    assert_eq!(digit(&mut app, '9'), None);
    assert!(app.drawn(Drawer::Messages));
    assert!(!app.can_undo());
    let shown = screen(&mut app, USUAL);
    let last = app.inbox_item().unwrap().choices.len();
    assert!(
        shown.contains(&format!("the last one is {last}")),
        "{shown}"
    );
}

#[test]
fn q_goes_to_the_tree_with_a_filter_too() {
    for between in [false, true] {
        let mut app = inbox(night());
        app.filter = "api".into();
        if between {
            key(&mut app, KeyCode::Tab);
        }
        // So does `esc`: only the tree takes the filter away.
        let mut closed = app.clone();
        key(&mut closed, KeyCode::Esc);
        assert!(closed.uncovered(Shape::Tree));
        assert_eq!(closed.filter, "api".into());
        assert_eq!(key(&mut app, KeyCode::Char('q')), None);
        assert!(app.uncovered(Shape::Tree));
        assert_eq!(app.filter, "api".into());
    }
}

#[test]
fn the_screens_of_the_night() {
    for size in SIZES {
        let (width, height) = size;
        let named = |name: &str| format!("{name}_{width}x{height}");
        let mut app = inbox(night());
        app.opinions = vec![opinion(7, Some("shop-design"))];
        select(&mut app, "volee-0-25-0");
        insta::assert_snapshot!(named("night_question"), screen(&mut app, size));
        digit(&mut app, '1');
        insta::assert_snapshot!(named("night_chosen"), screen(&mut app, size));
        key(&mut app, KeyCode::Enter);
        insta::assert_snapshot!(named("night_answered"), screen(&mut app, size));
        select(&mut app, "actions-daemon");
        insta::assert_snapshot!(named("night_permission"), screen(&mut app, size));
        select(&mut app, &opinion_numbered(7));
        insta::assert_snapshot!(named("night_opinion"), screen(&mut app, size));
        select(&mut app, "absent-birds");
        insta::assert_snapshot!(named("night_to_read"), screen(&mut app, size));
        let mut app = two_parts(true);
        digit(&mut app, '1');
        insta::assert_snapshot!(named("several"), screen(&mut app, size));
        let mut app = inbox(nothing_to_do());
        insta::assert_snapshot!(named("nothing_to_do"), screen(&mut app, size));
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
        assert_eq!(key(&mut app, KeyCode::Char('1')), None);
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
        for size in &SIZES[..3] {
            let shown = screen(&mut app, *size);
            assert!(shown.contains(command), "{command}\n{shown}");
            whole += 1;
        }
    }
    assert_eq!(whole, 6);
}

#[test]
fn what_an_opinion_shows_is_checked_before_it_opens() {
    let opens = |look: &str| {
        let mut app = inbox(night());
        let card = FeedbackCard {
            look: Some(look.to_owned()),
            ..opinion(7, Some("web-checkout"))
        };
        app.by_itself(|app| app.opinions = vec![card]);
        select(&mut app, &opinion_numbered(7));
        let effect = key(&mut app, KeyCode::Char('e'));
        let said = app.overlay.is_some() || app.note.is_some();
        (effect, said)
    };
    let shown = |what: &str| Some(Effect::Look(what.to_owned()));
    assert_eq!(
        opens("HTTPS://example.com/covers").0,
        shown("https://example.com/covers")
    );
    assert_eq!(
        opens("/work/shop/cover.png").0,
        shown("/work/shop/cover.png")
    );
    for refused in [
        "https://example.com@elsewhere.test/",
        "file:///work/shop/cover.png",
        "--args.png",
        "cover.png",
    ] {
        assert_eq!(opens(refused), (None, true), "{refused}");
    }
}

/// `e` and `E` open a folder elsewhere: on an opinion, only what it shows opens.
#[test]
fn an_opinion_opens_no_folder() {
    for session in [Some("web-checkout"), None] {
        for (look, code) in [(false, 'e'), (false, 'E'), (true, 'E')] {
            let mut app = inbox(night());
            let mut card = opinion(7, session);
            card.look = card.look.filter(|_| look);
            app.by_itself(|app| app.opinions = vec![card]);
            select(&mut app, &opinion_numbered(7));
            assert_eq!(
                key(&mut app, KeyCode::Char(code)),
                None,
                "{code} {session:?}"
            );
            let said = app.note.clone().unwrap_or_default();
            let words = format!("{code} opens nothing here");
            assert!(said.starts_with(&words), "{said}");
            assert!(app.drawn(Drawer::Messages), "{code} {session:?}");
        }
    }
}

/// Finished work, or a result, in the place of the request: nobody reads it there.
#[test]
fn nothing_answers_a_request_under_another_view() {
    let mut next = crate::missions::window::Next::default();
    next.session = "actions-daemon".to_owned();
    for over in [Mode::Work("absent-birds".to_owned()), Mode::Next(next)] {
        let mut app = inbox(night());
        select(&mut app, "actions-daemon");
        digit(&mut app, '1');
        app.by_itself(|app| app.act.mode = over.clone());
        app.arm();
        later(&mut app, 60_000);
        assert!(!app.answers_here(), "{over:?}");
        for code in "1ya".chars().map(KeyCode::Char).chain([KeyCode::Enter]) {
            key(&mut app, code);
            assert!(!app.can_undo(), "{over:?}: {code:?}");
            app.act.mode = over.clone();
            // Enter there opens the conversation of its agent.
            app.live = None;
        }
        // Back on it, it is read again before a key answers it.
        app.by_itself(|app| app.act.mode = Mode::None);
        app.arm();
        assert!(!app.armed_for(&app.page_here().unwrap(), READ_MS));
        // What took its place closed it: what was chosen is forgotten.
        enter_sends_nothing(&mut app, &format!("{over:?}"));
        answer(&mut app, '1');
        assert!(app.can_undo(), "{over:?}");
    }
}

#[test]
fn quitting_the_demo_sends_nothing_to_the_daemon() {
    let mut app = crate::demo::app("volee", NOW);
    app.by_itself(|app| app.opinions = vec![opinion(1, None)]);
    key(&mut app, KeyCode::Char('M'));
    select(&mut app, &opinion_numbered(1));
    assert_eq!(answer(&mut app, '1'), None);
    assert!(app.can_undo());
    assert_eq!(app.last_answers(), []);
    assert!(!app.can_undo());
    // The real one sends it.
    let mut app = inbox(night());
    app.by_itself(|app| app.opinions = vec![opinion(7, None)]);
    select(&mut app, &opinion_numbered(7));
    answer(&mut app, '1');
    assert!(matches!(app.last_answers()[..], [Call::Opinion(_)]));
}

/// The top line, the window and `n` agree on who still waits.
#[test]
fn who_was_answered_waits_no_more_until_the_answer_is_taken_back() {
    for size in SIZES {
        let mut app = inbox(night());
        let top = |app: &mut App| {
            let shown = screen(app, size);
            shown.lines().next().unwrap_or_default().to_owned()
        };
        assert!(top(&mut app).contains("◉ 3 wait for you"), "{size:?}");
        select(&mut app, "volee-0-25-0");
        digit(&mut app, '1');
        assert!(top(&mut app).contains("◉ 3 wait for you"), "only chosen");
        key(&mut app, KeyCode::Enter);
        let shown = screen(&mut app, size);
        assert!(top(&mut app).contains("◉ 2 wait for you"), "{shown}");
        assert!(shown.contains("2 to answer"), "{shown}");
        for _ in 0..6 {
            key(&mut app, KeyCode::Char('n'));
            assert_ne!(app.selected.as_deref(), Some("volee-0-25-0"));
        }
        key(&mut app, KeyCode::Char('u'));
        let shown = screen(&mut app, size);
        assert!(top(&mut app).contains("◉ 3 wait for you"), "{shown}");
        assert!(shown.contains("3 to answer"), "{shown}");
    }
}

/// Claude Code shows its own dialog while volee holds the request.
#[test]
fn a_held_request_says_that_its_terminal_asks_too() {
    for size in SIZES {
        let mut app = inbox(night());
        select(&mut app, "actions-daemon");
        let shown = screen(&mut app, size);
        assert!(shown.contains("its terminal asks too"), "{shown}");
        let ends = app.inbox_item().and_then(|item| item.ends).unwrap();
        app.now = ends - 40_000;
        let shown = screen(&mut app, size);
        assert!(shown.contains("40 s"), "{shown}");
        assert!(!shown.contains("asks too"), "{shown}");
        // An agent that asked with `ask_human` has no dialog.
        select(&mut app, "volee-0-25-0");
        let shown = screen(&mut app, size);
        assert!(!shown.contains("asks too"), "{shown}");
    }
}

/// `S` opens the settings of the agent that asked, from the line of its opinion,
/// which is not a session; the comma opens those of volee, and no tab leads back.
#[test]
fn from_an_opinion_the_settings_go_to_those_of_its_agent() {
    let mut app = inbox(night());
    app.snapshot.settings = crate::settings::invented();
    app.by_itself(|app| app.opinions = vec![opinion(7, Some("volee-0-25-0"))]);
    select(&mut app, &opinion_numbered(7));
    let whose = app.whose_line(&opinion_numbered(7)).unwrap();
    assert!(app.agent(&whose).is_some(), "{whose}");
    assert_eq!(key(&mut app, KeyCode::Char(',')), None);
    let text = screen(&mut app, USUAL);
    assert!(!text.contains("settings of volee-0-25-0"), "{text}");
    // Where 0.32 had them: said, and the window of volee stays.
    assert_eq!(key(&mut app, KeyCode::Tab), None);
    let text = screen(&mut app, USUAL);
    assert!(
        text.contains("esc, then S opens those of volee-0-25-0."),
        "{text}"
    );
    assert!(matches!(
        app.overlay,
        Some(crate::app::Overlay::Settings(_))
    ));
    key(&mut app, KeyCode::Esc);
    let read = key(&mut app, KeyCode::Char('S'));
    assert_eq!(read, Some(Effect::Call(Call::Tuning(whose))));
    assert!(matches!(
        app.overlay,
        Some(crate::app::Overlay::AgentSettings(_))
    ));
    // Nobody is there to change.
    key(&mut app, KeyCode::Esc);
    app.by_itself(|app| app.opinions = vec![opinion(8, None)]);
    select(&mut app, &opinion_numbered(8));
    assert_eq!(key(&mut app, KeyCode::Char('S')), None);
    assert!(app.overlay.is_none(), "{:?}", app.overlay);
    key(&mut app, KeyCode::Char(','));
    assert_eq!(key(&mut app, KeyCode::Tab), None);
    let text = screen(&mut app, USUAL);
    assert!(!text.contains("The settings of an agent moved"), "{text}");
    assert!(matches!(
        app.overlay,
        Some(crate::app::Overlay::Settings(_))
    ));
}
