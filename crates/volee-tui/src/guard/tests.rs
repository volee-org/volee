//! A key typed for what was there never acts on what replaced it.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use serde_json::json;
use volee_core::state::AgentState;
use volee_live::Update;
use volee_proto::act::{Acted, Decision};
use volee_proto::ui::{DecisionCard, DecisionKind};

use super::*;
use crate::act::{Call, GUARD_MS, Mode, Reply};
use crate::app::{Effect, Overlay, Report, View, Zone};
use crate::fixture::{NOW, snapshot};
use crate::live::Said;

fn card(id: &str, session: &str, kind: DecisionKind) -> DecisionCard {
    DecisionCard {
        id: id.to_owned(),
        kind,
        session_id: session.to_owned(),
        tool_name: "Bash".to_owned(),
        summary: "Bash: rm build".to_owned(),
        tool_input: json!({"command": "rm build"}),
        suggestions: Vec::new(),
        questions: json!([{
            "question": "Which color?",
            "header": "Color",
            "options": [{"label": "blue"}, {"label": "red"}],
        }]),
        created_at: NOW - 60_000,
        expires_at: NOW + 600_000,
        asked_by: None,
    }
}

fn permission(id: &str, session: &str) -> DecisionCard {
    card(id, session, DecisionKind::Permission)
}

fn question(id: &str, session: &str) -> DecisionCard {
    card(id, session, DecisionKind::Question)
}

fn screen(app: &mut App) -> String {
    sized(app, 100, 30)
}

fn sized(app: &mut App, width: u16, height: u16) -> String {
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

/// The interface with these requests held, `selected` in front.
fn app(selected: &str, cards: Vec<DecisionCard>) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    let mut next = snapshot();
    next.decisions = cards;
    // Nobody asks anything but what the test holds.
    for agent in &mut next.agents {
        if matches!(agent.state, Some(AgentState::NeedsInput { .. })) {
            agent.state = Some(AgentState::Working);
        }
    }
    app.take(next);
    app.selected = Some(selected.to_owned());
    screen(&mut app);
    app.now += 5_000;
    app
}

/// The same, in the live view of that agent.
fn viewing(selected: &str, cards: Vec<DecisionCard>) -> App {
    let mut app = app(selected, cards);
    app.view_agent(selected.to_owned());
    app.live_said(Said::Own);
    app.live_said(frame());
    app.now += 5_000;
    screen(&mut app);
    app
}

fn frame() -> Said {
    Said::Update(Update::Frame(Box::new(volee_live::Frame {
        columns: 80,
        rows: 22,
        cells: vec![volee_live::Cell::default(); 80 * 22],
        cursor: None,
    })))
}

fn press(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn chord(app: &mut App, c: char, held: KeyModifiers) -> Option<Effect> {
    app.key(KeyEvent::new(KeyCode::Char(c), held))
}

/// Types as a person does, a letter every 120 ms; nothing may come of it.
fn typing_does_nothing(app: &mut App, words: &str) {
    for c in words.chars() {
        app.now += 120;
        assert_eq!(press(app, KeyCode::Char(c)), None, "{c} of {words:?}");
        screen(app);
    }
}

/// The request `id` was answered elsewhere.
fn leaves(app: &mut App, id: &str) {
    let mut next = app.snapshot.clone();
    next.decisions.retain(|card| card.id != id);
    app.by_itself(|app| app.take(next));
    screen(app);
}

const SENTENCE: &str = "no, ask me before you quit or remove any of my files";

#[test]
fn a_reason_stays_when_its_request_leaves_and_its_letters_decide_nothing() {
    for in_a_view in [true, false] {
        let cards = vec![
            permission("p1", "web-checkout"),
            permission("p2", "api-orders"),
        ];
        let mut app = if in_a_view {
            let mut app = viewing("lead-shop", cards);
            press(&mut app, KeyCode::F(2));
            press(&mut app, KeyCode::Enter);
            app
        } else {
            let mut app = app("web-checkout", cards);
            press(&mut app, KeyCode::Char('o'));
            app
        };
        screen(&mut app);
        app.now += GUARD_MS;
        press(&mut app, KeyCode::Char('r'));
        typing_does_nothing(&mut app, "first ");
        leaves(&mut app, "p1");
        typing_does_nothing(&mut app, SENTENCE);
        let shown = screen(&mut app);
        assert!(shown.contains("is gone"), "{shown}");
        assert!(
            shown.contains("first ") && shown.contains("any of my files"),
            "{shown}"
        );
        for (width, height) in [(80, 24), (100, 30), (190, 50)] {
            let over = if in_a_view { "view" } else { "tree" };
            let name = format!("gone_{over}_{width}x{height}");
            insta::assert_snapshot!(name, sized(&mut app, width, height));
        }
        // Nothing is sent, and only esc closes.
        assert_eq!(press(&mut app, KeyCode::Enter), None);
        assert!(screen(&mut app).contains("any of my files"));
        press(&mut app, KeyCode::Esc);
        assert!(!screen(&mut app).contains("any of my files"));
        assert_eq!(app.live.is_some(), in_a_view);
        assert_eq!(app.snapshot.decisions.len(), 1);
    }
}

#[test]
fn an_answer_typed_stays_when_its_question_leaves() {
    let mut app = viewing("lead-shop", vec![question("q1", "web-checkout")]);
    press(&mut app, KeyCode::F(2));
    screen(&mut app);
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('3'));
    press(&mut app, KeyCode::Enter);
    typing_does_nothing(&mut app, "teal");
    leaves(&mut app, "q1");
    // The esc that was on its way does not throw the text away.
    press(&mut app, KeyCode::Esc);
    typing_does_nothing(&mut app, " or quite like it");
    assert!(screen(&mut app).contains("teal or quite like it"));
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Esc);
    // Nothing else waits: back to the agent.
    assert!(app.asks.is_none() && app.live.is_some());
}

#[test]
fn letters_meant_for_a_request_that_left_do_not_reach_the_list_nor_the_agent() {
    let mut app = viewing(
        "lead-shop",
        vec![
            permission("p1", "web-checkout"),
            permission("p2", "api-orders"),
        ],
    );
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Enter);
    screen(&mut app);
    app.now += GUARD_MS;
    leaves(&mut app, "p1");
    typing_does_nothing(&mut app, "qoqyqoy");
    assert!(app.asks.is_some(), "still open, on its list");
    assert!(matches!(app.act.mode, Mode::None));
    // After a pause the keys are the list's.
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('o'));
    assert!(matches!(&app.act.mode, Mode::Request(id) if id == "p2"));
}

#[test]
fn a_request_opened_by_f2_must_be_seen_before_a_key_answers_it() {
    for (card, keys) in [
        (question("q1", "web-checkout"), [KeyCode::Enter; 2]),
        (permission("p1", "web-checkout"), [KeyCode::Char('y'); 2]),
    ] {
        // It was the selected one under the view, for a long time.
        let mut app = viewing("lead-shop", vec![card]);
        app.selected = Some("web-checkout".to_owned());
        app.arm();
        app.now += 60_000;
        press(&mut app, KeyCode::F(2));
        screen(&mut app);
        for key in keys {
            assert_eq!(press(&mut app, key), None, "too soon");
        }
        // Long enough, but a window that was never drawn is not read either.
        press(&mut app, KeyCode::F(2));
        app.now += 1_000;
        press(&mut app, KeyCode::F(2));
        app.now += GUARD_MS;
        assert_eq!(press(&mut app, keys[0]), None, "not drawn");
        screen(&mut app);
        app.now += GUARD_MS;
        assert!(press(&mut app, keys[0]).is_some(), "seen");
    }
}

#[test]
fn f2_answers_a_permission_from_a_view_opened_over_between_agents() {
    let mut app = viewing("lead-shop", vec![permission("p1", "web-checkout")]);
    app.view = View::Messages;
    app.talk.on = true;
    app.zone = Zone::View;
    press(&mut app, KeyCode::F(2));
    let shown = screen(&mut app);
    assert!(shown.contains("y allow once"), "{shown}");
    app.now += GUARD_MS;
    assert_eq!(
        press(&mut app, KeyCode::Char('y')),
        Some(Effect::Call(Call::Decide(
            "p1".to_owned(),
            Decision::Allow { suggestion: None }
        )))
    );
}

#[test]
fn a_view_that_cannot_open_does_not_leave_its_window_behind() {
    let mut app = app("lead-shop", vec![permission("p1", "web-checkout")]);
    app.view_agent("lead-shop".to_owned());
    screen(&mut app);
    press(&mut app, KeyCode::F(2));
    screen(&mut app);
    let report = Report {
        title: "view".to_owned(),
        lines: vec!["It runs in a terminal tab.".to_owned()],
    };
    app.by_itself(|app| app.live_said(Said::Instead(report)));
    // The request is still there to answer.
    assert!(screen(&mut app).contains("y allow once"));
    app.now += GUARD_MS;
    assert!(press(&mut app, KeyCode::Char('y')).is_some());
    app.now += 1_000;
    // And the keys are not swallowed for ever.
    press(&mut app, KeyCode::Esc);
    assert!(app.asks.is_none() && app.live.is_none());
    assert!(screen(&mut app).contains("It runs in a terminal tab."));
}

#[test]
fn what_was_being_typed_to_an_agent_is_not_a_command_when_its_view_ends() {
    let gone = || Said::Update(Update::Gone("the pane closed".to_owned()));
    let left = || Said::Update(Update::Left("claude ended".to_owned()));
    let instead = || {
        Said::Instead(Report {
            title: "view".to_owned(),
            lines: vec!["Not here.".to_owned()],
        })
    };
    for end in [gone(), left(), instead()] {
        let mut app = viewing("web-checkout", vec![permission("p1", "web-checkout")]);
        app.now += 100;
        assert!(press(&mut app, KeyCode::Char('a')).is_some());
        app.by_itself(|app| app.live_said(end));
        screen(&mut app);
        app.now += 120;
        assert_eq!(press(&mut app, KeyCode::Enter), None);
        typing_does_nothing(&mut app, "yes quit, merge my work");
        assert_eq!(app.snapshot.decisions.len(), 1);
        assert!(matches!(app.act.mode, Mode::None));
    }
}

#[test]
fn a_view_that_opens_by_itself_does_not_lose_what_is_typed_after_a_look() {
    let mut app = app("lead-shop", Vec::new());
    app.now += 5_000;
    app.by_itself(|app| app.view_agent("lead-shop".to_owned()));
    // Nobody was typing: only what comes at once is dropped.
    app.now += GUARD_MS - 1;
    assert_eq!(press(&mut app, KeyCode::Char('h')), None);
    app.now += 1;
    assert!(press(&mut app, KeyCode::Char('i')).is_some());
}

#[test]
fn a_y_typed_as_the_merge_window_opens_does_not_merge() {
    let mut app = app("docs-api", Vec::new());
    app.act.mode = Mode::Work("docs-api".to_owned());
    app.now += 100;
    assert!(press(&mut app, KeyCode::Char('m')).is_some());
    app.now += 100;
    let mut work = crate::act::tests::work();
    work.session_id = "docs-api".to_owned();
    work.tip = Some("abc1234".to_owned());
    app.by_itself(|app| app.reply(Reply::MergeWork(Box::new(work))));
    assert!(matches!(app.act.mode, Mode::Merge { .. }));
    assert_eq!(press(&mut app, KeyCode::Char('y')), None);
    assert!(matches!(app.act.mode, Mode::Merge { .. }));
    app.now += GUARD_MS;
    assert!(matches!(
        press(&mut app, KeyCode::Char('y')),
        Some(Effect::Call(Call::Merge(..)))
    ));
}

#[test]
fn the_closing_line_stays_when_the_mission_cannot_be_closed() {
    let mut app = app("lead-shop", Vec::new());
    app.act.mode = Mode::CloseMission {
        name: "checkout".to_owned(),
        text: String::new(),
        plan: None,
    };
    typing_does_nothing(&mut app, "all merged");
    let why = vec!["api-orders works.".to_owned()];
    app.by_itself(|app| app.can_close("checkout", Err(why)));
    typing_does_nothing(&mut app, " and quite done");
    let shown = screen(&mut app);
    assert!(shown.contains("api-orders works."), "{shown}");
    assert!(shown.contains("all merged and quite done"), "{shown}");
}

#[test]
fn a_mission_is_closed_only_once_what_it_does_was_shown() {
    let mut app = app("lead-shop", Vec::new());
    app.act.mode = Mode::CloseMission {
        name: "checkout".to_owned(),
        text: "done".to_owned(),
        plan: None,
    };
    app.by_itself(|app| app.can_close("checkout", Ok(crate::close::Plan::default())));
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert!(matches!(app.act.mode, Mode::CloseMission { .. }));
}

#[test]
fn the_keys_of_the_window_act_on_the_request_shown() {
    // The selection under the view has ended: it has no screen.
    let mut app = viewing("lead-shop", vec![permission("p1", "web-checkout")]);
    app.snapshot
        .agents
        .iter_mut()
        .filter(|agent| agent.session_id == "lead-shop")
        .for_each(|agent| {
            agent.alive = false;
            agent.background = false;
        });
    press(&mut app, KeyCode::F(2));
    let shown = screen(&mut app);
    assert!(shown.contains("↵ view the agent"), "{shown}");
}

#[test]
fn the_selection_that_moves_by_itself_does_not_take_the_key_of_the_other() {
    let mut app = app("web-checkout", Vec::new());
    let mut next = app.snapshot.clone();
    next.agents
        .retain(|agent| agent.session_id != "web-checkout");
    press(&mut app, KeyCode::Null);
    app.by_itself(|app| app.take(next));
    assert_ne!(app.selected.as_deref(), Some("web-checkout"));
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert!(app.live.is_none());
}

#[test]
fn a_command_key_is_never_a_letter() {
    for held in [KeyModifiers::SUPER, KeyModifiers::HYPER, KeyModifiers::META] {
        let mut app = app("web-checkout", vec![permission("p1", "web-checkout")]);
        assert_eq!(chord(&mut app, 'q', held), None);
        press(&mut app, KeyCode::Char('o'));
        screen(&mut app);
        app.now += GUARD_MS;
        assert_eq!(chord(&mut app, 'y', held), None);
        let mut app = viewing("lead-shop", Vec::new());
        assert_eq!(chord(&mut app, 'c', held), None);
    }
}

#[test]
fn a_text_that_was_refused_late_is_given_back() {
    let mut app = app("web-checkout", vec![permission("p1", "web-checkout")]);
    press(&mut app, KeyCode::Char('o'));
    screen(&mut app);
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('r'));
    typing_does_nothing(&mut app, "use the other folder");
    assert!(press(&mut app, KeyCode::Enter).is_some());
    app.by_itself(|app| {
        app.reply(Reply::Acted {
            title: "decision",
            acted: Acted {
                ok: false,
                message: "this request is gone".to_owned(),
            },
        })
    });
    let shown = screen(&mut app);
    assert!(shown.contains("use the other folder"), "{shown}");
    // Once only.
    app.overlay = None;
    app.reply(Reply::Failed("busy".to_owned()));
    assert!(matches!(&app.overlay, Some(Overlay::Told(told)) if told.lines.len() == 1));
}
