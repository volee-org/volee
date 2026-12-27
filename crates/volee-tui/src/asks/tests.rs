//! The badge, its window, and above all where each key goes.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent};
use serde_json::json;
use volee_core::state::{AgentState, InputRequest};
use volee_live::{Code, Input, Key};
use volee_proto::act::Decision;
use volee_proto::ui::{DecisionCard, Settled};

use super::*;
use crate::act::Call;
use crate::fixture::{NOW, snapshot};
use crate::live::Said;

const SIZES: [(u16, u16); 3] = [(80, 24), (100, 30), (190, 50)];

fn question(id: &str, session: &str) -> DecisionCard {
    DecisionCard {
        id: id.to_owned(),
        kind: DecisionKind::Question,
        session_id: session.to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: "Which color?".to_owned(),
        questions: json!([{
            "question": "Which color?",
            "header": "Color",
            "options": [{"label": "blue"}, {"label": "red"}],
        }]),
        created_at: NOW - 60_000,
        ..permission("", "")
    }
}

fn permission(id: &str, session: &str) -> DecisionCard {
    DecisionCard {
        id: id.to_owned(),
        kind: DecisionKind::Permission,
        session_id: session.to_owned(),
        tool_name: "Bash".to_owned(),
        summary: "Bash: rm build/cache".to_owned(),
        tool_input: json!({"command": "rm build/cache"}),
        suggestions: Vec::new(),
        questions: serde_json::Value::Null,
        created_at: NOW - 120_000,
        expires_at: NOW + 600_000,
        asked_by: None,
    }
}

fn hold(app: &mut App, cards: Vec<DecisionCard>) {
    let mut next = app.snapshot.clone();
    next.decisions = cards;
    app.take(next);
}

/// In the view of `lead-shop`, its screen on, with these requests held.
fn viewing(cards: Vec<DecisionCard>) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    // Nobody asks anything but what the test holds.
    let mut start = snapshot();
    for agent in &mut start.agents {
        if matches!(agent.state, Some(AgentState::NeedsInput { .. })) {
            agent.state = Some(AgentState::Working);
        }
    }
    app.take(start);
    app.selected = Some("lead-shop".to_owned());
    hold(&mut app, cards);
    app.view_agent("lead-shop".to_owned(), ViewMode::Insert);
    app.live_said(Said::Own);
    let cell = volee_live::Cell {
        text: "x".to_owned(),
        ..volee_live::Cell::default()
    };
    app.live_said(Said::Update(volee_live::Update::Frame(Box::new(
        volee_live::Frame {
            columns: 80,
            rows: 22,
            cells: vec![cell; 80 * 22],
            cursor: Some((2, 20)),
            ..volee_live::Frame::default()
        },
    ))));
    screen(&mut app, 100, 30);
    app
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn bottom(app: &mut App, width: u16) -> String {
    screen(app, width, 24)
        .lines()
        .last()
        .unwrap_or_default()
        .to_owned()
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn typed(c: char) -> Effect {
    let code = Code::Char(c);
    Effect::Relay(Input::Key(Key {
        code,
        shift: false,
        ctrl: false,
        alt: false,
    }))
}

fn relayed(effect: Option<&Effect>) -> bool {
    matches!(effect, Some(Effect::Relay(_)))
}

const F2: KeyCode = KeyCode::F(2);

#[test]
fn nothing_is_shown_and_the_key_is_the_agent_s_while_nothing_waits() {
    let mut app = viewing(Vec::new());
    let line = bottom(&mut app, 100);
    assert!(!line.contains("FOR YOU") && !line.contains("f2"), "{line}");
    assert!(line.contains("keys go to lead-shop"), "{line}");
    assert!(relayed(press(&mut app, F2).as_ref()));
    assert!(app.asks.is_none());
}

#[test]
fn the_badge_counts_what_waits_elsewhere_and_only_that() {
    let own = question("q-own", "lead-shop");
    let mut app = viewing(vec![own.clone()]);
    assert!(
        !bottom(&mut app, 100).contains("FOR YOU"),
        "its own request"
    );

    hold(
        &mut app,
        vec![
            own,
            question("q1", "web-checkout"),
            permission("p1", "api-orders"),
        ],
    );
    assert!(bottom(&mut app, 190).contains("● 2 FOR YOU"));

    // A question its lead has first is not the person's until it is due.
    let mut next = app.snapshot.clone();
    next.lead_first.insert("q1".to_owned(), app.now + 60_000);
    app.take(next);
    assert!(bottom(&mut app, 190).contains("● 1 FOR YOU"));
    assert_eq!(app.pace_ms(), Some(1000), "drawn again when it is due");
    app.now += 60_000;
    assert!(bottom(&mut app, 190).contains("● 2 FOR YOU"));
}

#[test]
fn finished_work_is_not_in_the_badge() {
    let app = viewing(Vec::new());
    assert!(app.snapshot.agents.iter().any(|agent| agent.finished));
    assert_eq!(app.asks_waiting(), []);
}

#[test]
fn who_just_asked_is_said_for_a_few_seconds() {
    let mut app = viewing(vec![permission("p1", "api-orders")]);
    let line = bottom(&mut app, 190);
    assert!(!line.contains("api-orders"), "it waited before: {line}");
    hold(
        &mut app,
        vec![
            permission("p1", "api-orders"),
            question("q1", "web-checkout"),
        ],
    );
    assert!(bottom(&mut app, 190).contains("web-checkout: question"));
    app.now += NEWS_MS;
    let line = bottom(&mut app, 190);
    assert!(
        line.contains("2 FOR YOU") && !line.contains("web-checkout"),
        "{line}"
    );
}

#[test]
fn on_a_narrow_screen_the_badge_stays_and_the_words_go() {
    let mut app = viewing(Vec::new());
    hold(&mut app, vec![question("q1", "web-checkout")]);
    for width in 30..=120 {
        let line = bottom(&mut app, width);
        assert!(line.contains("● 1 FOR YOU"), "{width}: {line}");
    }
    let line = bottom(&mut app, 80);
    assert!(
        line.contains("ctrl+q n opens") && line.contains("ctrl+q back"),
        "{line}"
    );
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("badge_{width}x{height}"), shown);
    }
}

#[test]
fn who_just_asked_is_said_before_the_way_back_where_both_do_not_hold() {
    let mut app = viewing(Vec::new());
    for agent in &mut app.snapshot.agents {
        if agent.session_id == "web-checkout" {
            agent.name = Some("vj-b5b876-asker".to_owned());
        }
    }
    hold(&mut app, vec![question("q1", "web-checkout")]);
    let line = bottom(&mut app, 80);
    for said in [
        "INSERT",
        "● 1 FOR YOU  ctrl+q n opens",
        "vj-b5b876-asker: question",
    ] {
        assert!(line.contains(said), "{said}: {line}");
    }
    app.now += NEWS_MS;
    let line = bottom(&mut app, 80);
    assert!(line.contains("ctrl+q back to NORMAL"), "{line}");
}

#[test]
fn the_window_at_three_sizes() {
    for (width, height) in SIZES {
        let mut app = viewing(vec![
            question("q1", "web-checkout"),
            permission("p1", "api-orders"),
        ]);
        press(&mut app, F2);
        let shown = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("list_{width}x{height}"), shown);
        press(&mut app, KeyCode::Enter);
        let shown = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("question_{width}x{height}"), shown);
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        let shown = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("permission_{width}x{height}"), shown);
        assert_eq!(app.live.as_ref().unwrap().cursor, None);
    }
}

#[test]
fn a_question_is_answered_over_the_conversation_and_the_keys_go_back() {
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    // What is typed before the key is the agent's, what follows is not.
    assert_eq!(press(&mut app, KeyCode::Char('h')), Some(typed('h')));
    assert_eq!(press(&mut app, F2), None);
    screen(&mut app, 100, 30);
    app.now += GUARD_MS;
    assert_eq!(press(&mut app, KeyCode::Char('2')), None);
    let answer = press(&mut app, KeyCode::Enter);
    let Some(Effect::Call(Call::Decide(id, Decision::Answer { answers }))) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(
        (id.as_str(), answers["Which color?"].as_str()),
        ("q1", "red")
    );
    assert!(app.asks.is_none() && app.live.is_some());
    // A second Enter, pressed at once, is not sent to the agent.
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    app.now += LATE_MS;
    assert_eq!(press(&mut app, KeyCode::Char('i')), Some(typed('i')));
}

#[test]
fn no_key_reaches_the_agent_while_the_window_is_open() {
    let keys = [
        KeyCode::Enter,
        KeyCode::Tab,
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Backspace,
        KeyCode::F(5),
        KeyCode::Null,
    ];
    let letters = (' '..='~').map(KeyCode::Char);
    let cards = || {
        vec![
            question("q1", "web-checkout"),
            permission("p1", "api-orders"),
        ]
    };
    // From the list, from an open question, from an open permission.
    for before in [
        vec![F2],
        vec![F2, KeyCode::Enter],
        vec![F2, KeyCode::Down, KeyCode::Enter],
    ] {
        for code in keys.into_iter().chain(letters.clone()) {
            for held in [KeyModifiers::NONE, KeyModifiers::CONTROL, KeyModifiers::ALT] {
                let mut app = viewing(cards());
                for key in &before {
                    press(&mut app, *key);
                }
                screen(&mut app, 100, 30);
                app.now += GUARD_MS;
                let effect = app.key(KeyEvent::new(code, held));
                assert!(!relayed(effect.as_ref()), "{before:?} {code:?} {held:?}");
                assert_ne!(effect, Some(Effect::Quit), "{before:?} {code:?}");
                assert!(!matches!(effect, Some(Effect::See(_) | Effect::Where(_))));
                // Nor the next one, when that one closed the window. After an
                // `i` it is for the agent it opened, which is the one that asks,
                // and after `ctrl+q`, which only leaves, for the one in front.
                if app.asks.is_none() {
                    let view = app.live.as_ref().expect("a conversation");
                    let opened = view.typing() && view.session != "lead-shop";
                    assert!(!opened || (code == KeyCode::Char('i') && held.is_empty()));
                    let left =
                        matches!(code, KeyCode::Char('q' | 'Q')) && held == KeyModifiers::CONTROL;
                    let next = press(&mut app, KeyCode::Char('x'));
                    let wanted = (opened || left).then(|| typed('x'));
                    assert_eq!(next, wanted, "{before:?} {code:?} {held:?}");
                }
            }
        }
        let mut app = viewing(cards());
        for key in &before {
            press(&mut app, *key);
        }
        assert!(!relayed(app.paste("rm -rf\n").as_ref()));
        let wheel = MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: 40,
            row: 10,
            modifiers: KeyModifiers::NONE,
        };
        assert!(!relayed(app.mouse(wheel).as_ref()));
    }
}

#[test]
fn a_request_that_leaves_as_its_key_is_pressed_sends_nothing_to_the_agent() {
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    hold(&mut app, Vec::new());
    assert!(!bottom(&mut app, 100).contains("FOR YOU"));
    app.now += 500;
    // The person saw the badge: the key and the answer after it stay here.
    assert_eq!(press(&mut app, F2), None);
    for code in [KeyCode::Char('1'), KeyCode::Enter] {
        assert_eq!(press(&mut app, code), None);
    }
    assert!(screen(&mut app, 100, 30).contains("Nothing waits for you any more"));
    press(&mut app, KeyCode::Esc);
    app.now += LINGER_MS;
    // Long after, the key is the agent's again.
    assert!(relayed(press(&mut app, F2).as_ref()));
}

#[test]
fn a_request_answered_elsewhere_leaves_the_window_open_and_says_how() {
    let mut app = viewing(vec![
        question("q1", "web-checkout"),
        permission("p1", "api-orders"),
    ]);
    press(&mut app, F2);
    press(&mut app, KeyCode::Enter);
    app.now += GUARD_MS;
    let mut next = app.snapshot.clone();
    next.decisions.remove(0);
    next.settled.push(Settled {
        id: "q1".to_owned(),
        session_id: "web-checkout".to_owned(),
        kind: DecisionKind::Question,
        how: "answered by the lead boss".to_owned(),
    });
    app.take(next);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("answered by the lead boss"), "{shown}");
    // The answer on its way opens nothing else and answers nothing else.
    for code in [KeyCode::Char('1'), KeyCode::Enter, KeyCode::Char('y')] {
        assert_eq!(press(&mut app, code), None);
    }
    assert!(matches!(app.act.mode, Mode::None) && app.asks.is_some());
    // Once seen, the other one opens.
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Enter);
    assert!(matches!(&app.act.mode, Mode::Request(id) if id == "p1"));
}

#[test]
fn a_permission_needs_to_have_been_read_and_a_reason_can_be_typed() {
    let mut app = viewing(vec![permission("p1", "api-orders")]);
    press(&mut app, F2);
    assert_eq!(press(&mut app, KeyCode::Char('y')), None, "too soon");
    app.now += GUARD_MS;
    screen(&mut app, 100, 30);
    press(&mut app, KeyCode::Char('r'));
    for c in "no qp?".chars() {
        assert_eq!(press(&mut app, KeyCode::Char(c)), None);
    }
    app.paste(" thanks");
    assert_eq!(
        press(&mut app, KeyCode::Enter),
        Some(Effect::Call(Call::Decide(
            "p1".to_owned(),
            Decision::Deny {
                message: Some("no qp? thanks".to_owned())
            }
        )))
    );
    assert!(app.asks.is_none() && app.live.is_some());
}

#[test]
fn what_was_open_under_the_view_is_found_again() {
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    app.act.mode = Mode::Work("docs-api".to_owned());
    app.act.scroll = 3;
    press(&mut app, F2);
    app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
    assert!(
        app.asks.is_none() && app.live.is_some(),
        "back to the agent"
    );
    assert!(matches!(&app.act.mode, Mode::Work(session) if session == "docs-api"));
    assert_eq!(app.act.scroll, 3);
    // The same key once more, at once, does not leave the agent too.
    app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
    assert!(app.live.is_some());
}

#[test]
fn a_click_on_the_badge_opens_it_and_the_key_is_a_setting() {
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    let at = app.watch.at.expect("the badge is on screen");
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at.x + 1,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    });
    assert!(app.asks.is_some());

    let mut app = viewing(vec![question("q1", "web-checkout")]);
    app.act.settings.requests = "alt+a".to_owned();
    assert!(bottom(&mut app, 100).contains("alt+a opens"));
    assert!(relayed(press(&mut app, F2).as_ref()));
    app.key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::ALT));
    assert!(app.asks.is_some());

    // Someone already leaves the view with `f2`.
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    app.act.settings.back = "f2".to_owned();
    assert!(bottom(&mut app, 100).contains("f2 n opens"));
    press(&mut app, F2);
    assert!(app.live.as_ref().is_some_and(|view| !view.typing()));
    press(&mut app, F2);
    assert!(app.live.is_none());
}

#[test]
fn a_request_volee_does_not_hold_opens_the_agent_that_asks() {
    let mut app = viewing(Vec::new());
    let mut next = app.snapshot.clone();
    for agent in &mut next.agents {
        if agent.session_id == "web-checkout" {
            agent.state = Some(AgentState::NeedsInput {
                request: InputRequest::Question,
            });
        }
    }
    app.take(next);
    press(&mut app, F2);
    assert!(screen(&mut app, 100, 30).contains("asked in its own terminal"));
    app.now += GUARD_MS;
    assert_eq!(
        press(&mut app, KeyCode::Enter),
        Some(Effect::View("web-checkout".to_owned()))
    );
    assert!(app.asks.is_none());
    assert_eq!(app.live.as_ref().unwrap().session, "web-checkout");
}

#[test]
fn an_agent_just_answered_is_not_counted_while_claude_code_still_says_it_asks() {
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    let mut next = app.snapshot.clone();
    next.decisions.clear();
    for agent in &mut next.agents {
        if agent.session_id == "web-checkout" {
            agent.state = Some(AgentState::NeedsInput {
                request: InputRequest::Question,
            });
        }
    }
    app.take(next);
    assert!(!bottom(&mut app, 100).contains("FOR YOU"));
    // Handed to its own terminal instead, it still waits there.
    app.now += ANSWERED_MS;
    assert!(bottom(&mut app, 100).contains("● 1 FOR YOU"));
}

#[test]
fn an_i_on_a_request_writes_to_the_agent_that_asks_from_the_first_letter() {
    let sentence = "yes, but keep the old cache until quite sure of it";
    // Typed at once or slowly, for longer than any wait of the window closed.
    for every in [1, 40, 120, 400] {
        let mut app = viewing(vec![permission("p1", "api-orders")]);
        press(&mut app, F2);
        screen(&mut app, 100, 30);
        app.now += GUARD_MS;
        assert_eq!(
            press(&mut app, KeyCode::Char('i')),
            Some(Effect::View("api-orders".to_owned()))
        );
        assert!(app.asks.is_none());
        for c in sentence.chars() {
            app.now += every;
            assert_eq!(press(&mut app, KeyCode::Char(c)), Some(typed(c)));
        }
    }
    // A paste too.
    let mut app = viewing(vec![permission("p1", "api-orders")]);
    press(&mut app, F2);
    screen(&mut app, 100, 30);
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('i'));
    assert!(relayed(app.paste("all of it").as_ref()));
}

/// The window over `lead-shop` in INSERT, on one permission, read.
fn asked() -> App {
    let mut app = viewing(vec![permission("p1", "api-orders")]);
    press(&mut app, F2);
    screen(&mut app, 100, 30);
    app.now += GUARD_MS;
    app
}

#[test]
fn what_is_written_once_the_window_was_left_reaches_the_agent_whole() {
    let ctrl_q = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
    for leaving in [KeyEvent::from(KeyCode::Esc), ctrl_q] {
        for every in [1, 40, 120] {
            let mut app = asked();
            assert_eq!(app.key(leaving), None);
            assert!(app.asks.is_none());
            // The same key once more would interrupt the agent, or leave it.
            app.now += every;
            assert_eq!(app.key(leaving), None);
            assert!(app.live.as_ref().is_some_and(LiveView::typing));
            for c in "yes, go on".chars() {
                app.now += every;
                assert_eq!(press(&mut app, KeyCode::Char(c)), Some(typed(c)));
            }
        }
        let mut app = asked();
        app.key(leaving);
        assert!(relayed(app.paste("all of it").as_ref()));
    }
    // A moment later `esc` is the agent's again.
    let mut app = asked();
    press(&mut app, KeyCode::Esc);
    app.now += LATE_MS;
    assert!(relayed(press(&mut app, KeyCode::Esc).as_ref()));
}

#[test]
fn what_follows_an_answer_at_once_is_not_for_the_agent() {
    for answer in ['y', 'n'] {
        let mut app = asked();
        let sent = press(&mut app, KeyCode::Char(answer));
        assert!(matches!(sent, Some(Effect::Call(Call::Decide(..)))));
        assert!(app.asks.is_none());
        assert_eq!(app.paste("all of it"), None);
        // With all that goes on from it without a pause.
        for c in "es, go on with it".chars() {
            app.now += 40;
            assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{answer} {c}");
        }
        app.now += LATE_MS;
        assert_eq!(press(&mut app, KeyCode::Char('g')), Some(typed('g')));
    }
}
