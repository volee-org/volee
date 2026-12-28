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

/// ADR 0065: an agent that waits in its text is never idle.
#[test]
fn an_agent_that_waits_in_its_text_is_counted_listed_and_called() {
    let mut app = viewing(Vec::new());
    let session = {
        let agents = &app.snapshot.agents;
        let other = |a: &&volee_proto::ui::UiAgent| a.session_id != "lead-shop" && a.alive;
        agents.iter().find(other).unwrap().session_id.clone()
    };
    let before = app.counts().0;
    let mut next = app.snapshot.clone();
    let agent = next.agents.iter_mut().find(|a| a.session_id == session);
    let agent = agent.unwrap();
    agent.state = Some(AgentState::Idle);
    agent.finished = true;
    agent.waits_for_person = Some(volee_proto::ui::WaitsForPerson {
        since: NOW - 60_000,
        why: "your go to publish".to_owned(),
        declared: false,
    });
    app.take(next.clone());
    let status = app.own_status(app.agent(&session).unwrap());
    assert_eq!(status, Status::InWords { declared: false });
    assert_eq!(status.words(), "seems to wait");
    assert_eq!(app.counts().0, before + 1);
    let waiting = app.asks_waiting();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].summary, "your go to publish");
    // Claude Code stops a session that rested for hours: it still waits.
    let agent = next.agents.iter_mut().find(|a| a.session_id == session);
    agent.unwrap().alive = false;
    app.take(next);
    assert_eq!(app.counts().0, before + 1);
    assert_eq!(app.asks_waiting().len(), 1);
}

/// A question whose hold ended is answered with the same keys, wherever volee
/// can still carry the answer.
#[test]
fn a_question_whose_hold_ended_is_answered_like_another() {
    let mut app = viewing(Vec::new());
    let session = {
        let agents = &app.snapshot.agents;
        let other = |a: &&volee_proto::ui::UiAgent| a.session_id != "lead-shop" && a.alive;
        agents.iter().find(other).unwrap().session_id.clone()
    };
    let before = app.counts().0;
    let lapsed = |only_there: Option<&str>| volee_proto::waits::Lapsed {
        card: DecisionCard {
            expires_at: 0,
            ..question("lapsed:x:1", &session)
        },
        at: NOW - 1_000,
        only_there: only_there.map(str::to_owned),
        typed: BTreeMap::new(),
        lost: None,
    };
    let mut next = app.snapshot.clone();
    let agent = next.agents.iter_mut().find(|a| a.session_id == session);
    agent.unwrap().alive = false;
    next.lapsed = vec![lapsed(None)];
    app.take(next.clone());
    assert_eq!(app.counts().0, before + 1);
    let waiting = app.asks_waiting();
    assert!(waiting.len() == 1 && waiting[0].held);
    app.open_asks();
    assert!(matches!(&app.act.mode, Mode::Request(id) if id == "lapsed:x:1"));
    app.close_asks(KeyCode::Esc.into());
    // Its dialog is still open in its terminal: only that one closes it.
    let agent = next.agents.iter_mut().find(|a| a.session_id == session);
    let agent = agent.unwrap();
    agent.alive = true;
    agent.state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    next.lapsed = vec![lapsed(Some("its dialog is open"))];
    app.take(next);
    app.now += ANSWERED_MS;
    let waiting = app.asks_waiting();
    assert!(waiting.len() == 1 && !waiting[0].held);
    assert!(waiting[0].summary.starts_with("Which color? (asked in"));
}

/// The viewed lead, and one agent under it that rests and waits in its words since
/// a minute.
fn waiting_in_words(declared: bool) -> (App, String) {
    let mut app = viewing(Vec::new());
    let mut next = app.snapshot.clone();
    let other = |a: &&mut volee_proto::ui::UiAgent| a.session_id != "lead-shop" && a.alive;
    let agent = next.agents.iter_mut().find(other).unwrap();
    agent.state = Some(AgentState::Idle);
    agent.waits_for_person = Some(volee_proto::ui::WaitsForPerson {
        since: NOW - 60_000,
        why: "your go to publish".to_owned(),
        declared,
    });
    let session = agent.session_id.clone();
    app.take(next);
    (app, session)
}

/// ADR 0065: `x` sets aside what volee guessed, from the window over a
/// conversation too, and never goes to the agent under it.
#[test]
fn x_sets_a_guess_aside_and_nothing_else_and_never_reaches_the_agent() {
    let aside = |session: &str| {
        let call = Call::NotWaiting(session.to_owned(), NOW - 60_000);
        Some(Effect::Call(call))
    };
    let (mut app, session) = waiting_in_words(false);
    press(&mut app, F2);
    assert!(screen(&mut app, 100, 30).contains("x it does not wait for me"));
    // The line may just have come under the cursor.
    app.asks.as_mut().unwrap().changed = Some(app.now);
    assert_eq!(press(&mut app, KeyCode::Char('x')), None);
    app.now += GUARD_MS;
    assert_eq!(press(&mut app, KeyCode::Char('x')), aside(&session));
    assert!(app.live.is_some());

    // What it says itself stands, and so does a question.
    let (mut declared, _) = waiting_in_words(true);
    press(&mut declared, F2);
    assert!(!screen(&mut declared, 100, 30).contains("x it does not wait"));
    declared.now += GUARD_MS;
    assert_eq!(press(&mut declared, KeyCode::Char('x')), None);
    assert!(declared.asks.is_some());

    // Once its session ended, nobody may be there to answer any more.
    declared.close_asks(KeyCode::Esc.into());
    let mut next = declared.snapshot.clone();
    for agent in &mut next.agents {
        agent.alive &= agent.session_id != session;
    }
    declared.take(next);
    declared.now += 5_000;
    press(&mut declared, F2);
    assert!(screen(&mut declared, 100, 30).contains("x it does not wait"));
    declared.now += GUARD_MS;
    assert_eq!(press(&mut declared, KeyCode::Char('x')), aside(&session));

    // The same in the views, on the selected agent.
    for (guess, expected) in [(false, aside(&session)), (true, None)] {
        let (mut app, session) = waiting_in_words(guess);
        app.live = None;
        app.selected = Some(session);
        let shown = screen(&mut app, 190, 50);
        assert_eq!(shown.contains("x It does not wait for me"), !guess);
        app.now += 5_000;
        assert_eq!(press(&mut app, KeyCode::Char('x')), expected);
    }
}

/// ADR 0064 and 0065: one that waits in its words is written to with `i`, and no
/// letter of a sentence sets it aside.
#[test]
fn an_agent_that_waits_in_its_words_is_written_to_from_the_list() {
    let listed = || {
        let (mut app, session) = waiting_in_words(false);
        press(&mut app, F2);
        for (width, height) in SIZES {
            assert!(screen(&mut app, width, height).contains("i write   x it does"));
        }
        app.now += GUARD_MS;
        (app, session)
    };
    let (mut app, session) = listed();
    let view = Some(Effect::View(session.clone()));
    assert_eq!(press(&mut app, KeyCode::Char('i')), view);
    for c in "go, publish next".chars() {
        app.now += 40;
        assert_eq!(press(&mut app, KeyCode::Char(c)), Some(typed(c)));
    }
    let shown = screen(&mut app, 100, 30);
    let title = shown.lines().find(|line| line.contains("◉ seems to wait"));
    assert!(title.is_some_and(|line| line.contains('═')), "{shown}");

    let (mut app, _) = listed();
    for c in "next".chars() {
        app.now += 40;
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    assert!(app.asks.is_some());

    // Over a text that was not sent: `x` works, and nothing takes its place.
    let (mut app, session) = waiting_in_words(false);
    app.by_itself(|app| {
        app.live_said(Said::Update(volee_live::Update::Gone("closed".to_owned())));
    });
    app.paste("my text");
    press(&mut app, F2);
    app.now += GUARD_MS;
    assert_eq!(press(&mut app, KeyCode::Char('i')), None);
    assert!(screen(&mut app, 100, 30).contains("your text is not sent"));
    app.now += 5_000;
    let aside = Some(Effect::Call(Call::NotWaiting(session, NOW - 60_000)));
    assert_eq!(press(&mut app, KeyCode::Char('x')), aside);
    let view = app.live.as_ref().unwrap();
    assert_eq!(
        (view.session.as_str(), view.text.text()),
        ("lead-shop", "my text")
    );
}

/// `i` on a request volee holds is what it is in Messages: the field for one's
/// own words, which has every letter.
#[test]
fn a_held_request_is_answered_in_words_from_the_list() {
    let words = "no, use a temp dir";
    for second in [false, true] {
        let mut app = viewing(vec![
            question("q1", "web-checkout"),
            permission("p1", "api-orders"),
        ]);
        press(&mut app, F2);
        for (width, height) in SIZES {
            assert!(screen(&mut app, width, height).contains("↵ open   i write"));
        }
        if second {
            press(&mut app, KeyCode::Down);
        }
        app.now += GUARD_MS;
        let opened = press(&mut app, KeyCode::Char('i'));
        let extends = Some(Effect::Call(Call::Extend("q1".to_owned())));
        assert_eq!(opened, if second { None } else { extends });
        for c in words.chars() {
            app.now += 40;
            assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
        }
        assert!(screen(&mut app, 100, 30).contains(words));
        let sent = press(&mut app, KeyCode::Enter);
        let Some(Effect::Call(Call::Decide(id, decision))) = sent else {
            panic!("{sent:?}");
        };
        if second {
            let message = Some(words.to_owned());
            assert_eq!((id.as_str(), decision), ("p1", Decision::Deny { message }));
        } else {
            let answers = [("Which color?".to_owned(), words.to_owned())].into();
            assert_eq!(
                (id.as_str(), decision),
                ("q1", Decision::Answer { answers })
            );
        }
    }
}

/// As in Messages, a reason leaves only once the request was whole on screen:
/// it is above the field, or it opens and the words wait.
#[test]
fn a_reason_written_from_the_list_waits_until_its_request_is_read() {
    let listed = |command: &str| {
        let mut card = permission("p1", "api-orders");
        card.tool_input = json!({ "command": command });
        let mut app = viewing(vec![card, question("q1", "web-checkout")]);
        press(&mut app, F2);
        screen(&mut app, 80, 24);
        app.now += GUARD_MS;
        assert_eq!(press(&mut app, KeyCode::Char('i')), None);
        app
    };
    let denied = |message: Option<&str>| {
        let message = message.map(str::to_owned);
        Some(Effect::Call(Call::Decide(
            "p1".to_owned(),
            Decision::Deny { message },
        )))
    };
    // `↵` at once is no answer.
    let mut app = listed("rm build/cache");
    app.now += 50;
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("rm build/cache") && shown.contains("deny with a reason"));
    app.now += GUARD_MS;
    assert_eq!(press(&mut app, KeyCode::Enter), denied(None));

    let long: Vec<String> = (1..=60).map(|n| format!("rm part-{n}")).collect();
    let mut app = listed(&long.join("\n"));
    screen(&mut app, 80, 24);
    for c in "not all".chars() {
        app.now += 100;
        assert_eq!(press(&mut app, KeyCode::Char(c)), None);
        screen(&mut app, 80, 24);
    }
    app.now += GUARD_MS;
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert!(matches!(&app.act.mode, Mode::Request(id) if id == "p1"));
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("rm part-1 "), "{shown}");
    assert!(shown.contains("Read it to its end first"), "{shown}");
    app.now += GUARD_MS;
    for _ in 0..60 {
        app.now += 600;
        assert_eq!(press(&mut app, KeyCode::Down), None);
        screen(&mut app, 80, 24);
    }
    assert_eq!(press(&mut app, KeyCode::Char('r')), None);
    assert!(screen(&mut app, 80, 24).contains("not all"));
    assert_eq!(press(&mut app, KeyCode::Enter), denied(Some("not all")));
}

/// When no field opens, the sentence neither opens the request with its `o` nor
/// answers it with its `a`, its `t` or its `x`, however slowly it is typed.
#[test]
fn a_sentence_after_an_i_that_opened_no_field_does_nothing() {
    let slowly = |app: &mut App| {
        for c in "no, take a text box, 2 q".chars() {
            app.now += 400;
            assert_eq!(press(app, KeyCode::Char(c)), None, "{c}");
            screen(app, 100, 30);
        }
    };
    let listed = || {
        let mut app = viewing(vec![
            permission("p1", "api-orders"),
            question("q1", "web-checkout"),
        ]);
        press(&mut app, F2);
        screen(&mut app, 100, 30);
        app.now += GUARD_MS;
        app
    };
    // The line just came under the cursor.
    let mut app = listed();
    app.asks.as_mut().unwrap().changed = Some(app.now);
    assert_eq!(press(&mut app, KeyCode::Char('i')), None);
    slowly(&mut app);
    assert!(app.asks.is_some() && matches!(app.act.mode, Mode::None));
    // Nobody can take the answer.
    let mut app = listed();
    app.lost();
    assert_eq!(press(&mut app, KeyCode::Char('i')), None);
    assert!(screen(&mut app, 190, 50).contains(crate::can::UNREACHABLE));
    slowly(&mut app);
    assert!(app.asks.is_some() && matches!(app.act.mode, Mode::None));
    // Nothing is left in the list.
    let mut app = listed();
    hold(&mut app, Vec::new());
    app.now += GUARD_MS;
    assert_eq!(press(&mut app, KeyCode::Char('i')), None);
    slowly(&mut app);
    assert!(app.asks.is_some());
    // An open question that was not read yet; once it was, `i` is its field.
    let mut app = viewing(vec![question("q1", "web-checkout")]);
    press(&mut app, F2);
    screen(&mut app, 100, 30);
    app.now += 300;
    assert_eq!(press(&mut app, KeyCode::Char('i')), None);
    slowly(&mut app);
    assert!(matches!(app.act.mode, Mode::Request(_)) && !app.act.typing());
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('i'));
    assert!(app.act.typing());
}

/// The same after an `↵` whose conversation does not open: the sentence goes
/// neither to a command nor to the agent under the window.
#[test]
fn a_sentence_after_an_enter_that_opened_nothing_does_nothing() {
    for lost in [true, false] {
        let (mut app, _) = waiting_in_words(true);
        press(&mut app, F2);
        screen(&mut app, 100, 30);
        app.now += GUARD_MS;
        if lost {
            app.lost();
        } else {
            app.asks.as_mut().unwrap().changed = Some(app.now);
        }
        assert_eq!(press(&mut app, KeyCode::Enter), None);
        for c in "no, quit any 2, i would".chars() {
            app.now += 400;
            assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}, {lost}");
            screen(&mut app, 100, 30);
        }
        assert_eq!(app.asks.is_some(), !lost);
        assert!(app.live.as_ref().is_some_and(|v| v.session == "lead-shop"));
    }
}

/// ADR 0065: a question is answered, unless its session ended: it may never be
/// there again to take an answer.
#[test]
fn x_sets_aside_a_question_only_once_its_session_ended() {
    for (alive, held) in [(true, false), (false, false), (false, true)] {
        let (mut app, session) = waiting_in_words(false);
        let mut next = app.snapshot.clone();
        let agent = next.agents.iter_mut().find(|a| a.session_id == session);
        let agent = agent.unwrap();
        agent.alive = alive;
        agent.waits_for_person = None;
        let card: DecisionCard = serde_json::from_value(serde_json::json!({
            "id": "late", "kind": "question", "session_id": session,
            "tool_name": "AskUserQuestion", "summary": "Which tree?", "tool_input": {},
            "suggestions": [], "created_at": 7, "expires_at": 0,
            "questions": [{"question": "Which tree?", "options": [{"label": "Oak"}]}]
        }))
        .unwrap();
        if held {
            next.decisions = vec![card];
        } else {
            next.lapsed = vec![volee_proto::waits::Lapsed {
                card,
                at: 8,
                only_there: None,
                typed: BTreeMap::new(),
                lost: None,
            }];
        }
        app.take(next);
        press(&mut app, F2);
        // The only one: it is open already.
        let shown = screen(&mut app, 100, 30);
        assert!(shown.contains("Which tree?"), "{shown}");
        assert_eq!(
            shown.contains("x it does not wait"),
            !alive && !held,
            "{shown}"
        );
        app.now += 5_000;
        let expected =
            (!alive && !held).then(|| Effect::Call(Call::NotWaiting(session.clone(), 7)));
        assert_eq!(
            press(&mut app, KeyCode::Char('x')),
            expected,
            "{alive} {held}"
        );
        app.close_asks(KeyCode::Esc.into());
        app.live = None;
        app.selected = Some(session);
        app.now += 5_000;
        assert_eq!(
            press(&mut app, KeyCode::Char('x')),
            expected,
            "{alive} {held}"
        );
    }
}

/// The daemon refuses anything but its two answers: no text is offered nor taken.
#[test]
fn a_request_about_settings_takes_no_words() {
    let mut card = question("", "web-checkout");
    card.id = format!("{}web-checkout:1", volee_proto::tune::CARD_PREFIX);
    let mut app = viewing(vec![card, permission("p1", "api-orders")]);
    press(&mut app, F2);
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("↵ open   esc back"), "{shown}");
    }
    let nothing_goes = |app: &mut App| {
        for c in "ido it, 3 ".chars() {
            app.now += 40;
            assert_eq!(press(app, KeyCode::Char(c)), None, "{c}");
        }
        app.now += 5_000;
    };
    app.now += GUARD_MS;
    nothing_goes(&mut app);
    assert!(screen(&mut app, 100, 30).contains("choose an answer"));
    press(&mut app, KeyCode::Enter);
    let shown = screen(&mut app, 100, 30);
    assert!(
        shown.contains("2 red") && !shown.contains("Other answer"),
        "{shown}"
    );
    app.now += 5_000;
    nothing_goes(&mut app);
    for _ in 0..3 {
        press(&mut app, KeyCode::Down);
    }
    screen(&mut app, 100, 30);
    app.now += 5_000;
    let sent = press(&mut app, KeyCode::Enter);
    let answers = [("Which color?".to_owned(), "red".to_owned())].into();
    assert!(
        matches!(&sent, Some(Effect::Call(Call::Decide(_, Decision::Answer { answers: said }))) if *said == answers),
        "{sent:?}"
    );
}
