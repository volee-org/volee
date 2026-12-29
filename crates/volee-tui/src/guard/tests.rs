//! A key typed for what was there never acts on what replaced it.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use serde_json::json;
use volee_core::state::AgentState;
use volee_live::Update;
use volee_proto::act::{Acted, Decision, WorktreeList};
use volee_proto::ui::{DecisionCard, DecisionKind};

use super::*;
use crate::act::{Call, GUARD_MS, Mode, Reply};
use crate::app::{Effect, Report, Zone};
use crate::drawer::{Drawer, Shape};
use crate::fixture::{NOW, snapshot};
use crate::live::Said;
use crate::messages::{READ_MS, UNDO_MS};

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
    app.view_agent(selected.to_owned(), crate::live::ViewMode::Insert);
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
        ..volee_live::Frame::default()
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

/// The request in front was looked at for long enough.
fn read(app: &mut App) {
    screen(app);
    app.now += READ_MS;
}

/// Allows it, and lets the time of the answer come.
fn allows(app: &mut App) -> Option<Effect> {
    read(app);
    assert_eq!(press(app, KeyCode::Char('y')), None, "it chooses");
    screen(app);
    assert_eq!(press(app, KeyCode::Enter), None, "it can be taken back");
    app.now += UNDO_MS;
    app.answer_due()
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
            app
        } else {
            let mut app = app("web-checkout", cards);
            press(&mut app, KeyCode::Char('o'));
            app
        };
        read(&mut app);
        press(&mut app, KeyCode::Char('i'));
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
    read(&mut app);
    press(&mut app, KeyCode::Char('i'));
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
    read(&mut app);
    leaves(&mut app, "p1");
    typing_does_nothing(&mut app, "qoqy");
    assert!(app.asks.is_some(), "still open, on the other one");
    assert!(matches!(app.act.mode, Mode::None));
    // After a pause the keys are those of that one.
    app.now += GUARD_MS;
    assert!(matches!(
        allows(&mut app),
        Some(Effect::Call(Call::Decide(id, _))) if id == "p2"
    ));
}

#[test]
fn a_request_opened_by_f2_must_be_seen_before_a_key_answers_it() {
    for card in [
        question("q1", "web-checkout"),
        permission("p1", "web-checkout"),
    ] {
        // It was the selected one under the view, for a long time.
        let mut app = viewing("lead-shop", vec![card]);
        app.selected = Some("web-checkout".to_owned());
        app.arm();
        app.now += 60_000;
        press(&mut app, KeyCode::F(2));
        screen(&mut app);
        let answers = |app: &mut App| {
            for code in [KeyCode::Char('1'), KeyCode::Enter] {
                assert_eq!(press(app, code), None);
            }
            app.can_undo()
        };
        assert!(!answers(&mut app), "too soon");
        // Long enough, but a window that was never drawn is not read either.
        press(&mut app, KeyCode::F(2));
        app.now += 1_000;
        press(&mut app, KeyCode::F(2));
        app.now += READ_MS;
        assert!(!answers(&mut app), "not drawn");
        app.now += 60_000;
        read(&mut app);
        assert!(answers(&mut app), "seen");
    }
}

#[test]
fn f2_answers_a_permission_from_a_view_opened_over_between_agents() {
    let mut app = viewing("lead-shop", vec![permission("p1", "web-checkout")]);
    app.put_drawer(Drawer::Messages);
    app.talk.on = true;
    app.zone = Zone::View;
    press(&mut app, KeyCode::F(2));
    let shown = screen(&mut app);
    assert!(shown.contains("1 Allow, this time only"), "{shown}");
    assert_eq!(
        allows(&mut app),
        Some(Effect::Call(Call::Decide(
            "p1".to_owned(),
            Decision::Allow { suggestion: None }
        )))
    );
}

#[test]
fn a_view_that_cannot_open_does_not_leave_its_window_behind() {
    let mut app = app("lead-shop", vec![permission("p1", "web-checkout")]);
    app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert);
    screen(&mut app);
    press(&mut app, KeyCode::F(2));
    screen(&mut app);
    let report = Report {
        title: "view".to_owned(),
        lines: vec!["It runs in a terminal tab.".to_owned()],
    };
    app.by_itself(|app| app.live_said(Said::Instead(report)));
    // The request is still there to answer.
    assert!(screen(&mut app).contains("1 Allow, this time only"));
    app.now += GUARD_MS;
    assert!(allows(&mut app).is_some());
    press(&mut app, KeyCode::Enter);
    app.now += 1_000;
    // Under it the person was writing: what they type stays a text.
    assert!(app.asks.is_none() && app.live.is_some());
    assert!(screen(&mut app).contains("It runs in a terminal tab."));
    app.now += 5_000;
    press(&mut app, KeyCode::Char('q'));
    assert!(app.live.is_some());
    press(&mut app, KeyCode::Esc);
    assert!(app.live.is_none() && app.overlay.is_none());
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
        // However long the person stops.
        app.now += 60_000;
        typing_does_nothing(&mut app, "quit it");
        assert!(app.live.is_some() && app.dropped_words().is_none());
        assert_eq!(app.snapshot.decisions.len(), 1);
        assert!(matches!(app.act.mode, Mode::None));
    }
}

#[test]
fn a_long_sentence_whose_view_closed_by_itself_never_reaches_the_tree() {
    let report = Report {
        title: "view".to_owned(),
        lines: vec!["Not here.".to_owned()],
    };
    let mut app = viewing("web-checkout", vec![permission("p1", "web-checkout")]);
    assert!(press(&mut app, KeyCode::Char('a')).is_some());
    app.by_itself(|app| app.live_said(Said::Instead(report)));
    // Fourteen seconds of it.
    let long = "quit, then merge 2 of them if you may do it today ".repeat(2);
    typing_does_nothing(&mut app, &long);
    assert!(app.uncovered(Shape::Tree));
    assert_eq!(app.snapshot.decisions.len(), 1);
    assert!(matches!(app.act.mode, Mode::None));
    assert!(app.live.is_some() && !app.filtering);
}

#[test]
fn a_request_opens_no_conversation_over_a_text_not_sent() {
    let refused = "Not opened: your text is not sent. esc closes it first.";
    let request = |text: &str| {
        let mut app = viewing("lead-shop", vec![permission("p1", "web-checkout")]);
        app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
        for c in text.chars() {
            press(&mut app, KeyCode::Char(c));
        }
        app.now += 1_000;
        press(&mut app, KeyCode::F(2));
        screen(&mut app);
        app.now += 1_000;
        app
    };
    let session = |app: &App| app.live.as_ref().unwrap().session.clone();
    let open = KeyCode::Char('o');
    let mut app = request("my text");
    assert_eq!(press(&mut app, open), None);
    assert!(sized(&mut app, 80, 24).contains(refused));
    assert_eq!(session(&app), "lead-shop");
    // A sentence for that agent, slowly typed, answers nothing.
    for c in "no yes".chars() {
        app.now += 400;
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    // The request can still be answered.
    app.now += 1_000;
    assert!(app.asks.is_some());
    assert!(allows(&mut app).is_some());
    assert_eq!(app.live.as_ref().unwrap().text.text(), "my text");
    // With nothing written it opens.
    let mut app = request("");
    assert!(matches!(press(&mut app, open), Some(Effect::View(_))));
    assert_eq!(session(&app), "web-checkout");
    // The same from the list, for one that asks in its own terminal.
    for text in ["my text", ""] {
        let mut app = viewing("lead-shop", Vec::new());
        let mut next = app.snapshot.clone();
        for agent in &mut next.agents {
            if agent.session_id == "web-checkout" {
                agent.state = Some(AgentState::NeedsInput {
                    request: volee_core::state::InputRequest::Question,
                });
            }
        }
        app.take(next);
        app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
        app.paste(text);
        press(&mut app, KeyCode::F(2));
        read(&mut app);
        press(&mut app, KeyCode::Char('1'));
        let opened = press(&mut app, KeyCode::Enter);
        assert_eq!(opened.is_none(), !text.is_empty());
        assert_eq!(app.asks.is_some(), !text.is_empty());
        assert_eq!(sized(&mut app, 80, 24).contains(refused), !text.is_empty());
    }
}

#[test]
fn what_waits_for_an_agent_is_said_lost_when_a_request_opens_another() {
    let mut app = app("lead-shop", vec![permission("p1", "web-checkout")]);
    app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert);
    app.now += 1_000;
    press(&mut app, KeyCode::Char('x'));
    press(&mut app, KeyCode::F(2));
    read(&mut app);
    let opened = press(&mut app, KeyCode::Char('o'));
    assert!(matches!(opened, Some(Effect::View(_))));
    assert_eq!(app.live.as_ref().unwrap().session, "web-checkout");
    assert!(screen(&mut app).contains(crate::live::NOT_SENT));
}

#[test]
fn an_agent_that_opens_by_itself_gets_no_end_of_a_sentence_without_its_beginning() {
    let mut app = app("lead-shop", Vec::new());
    app.by_itself(|app| app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert));
    // Nobody was typing before it: only what comes at once is dropped.
    app.now += GUARD_MS;
    assert!(press(&mut app, KeyCode::Char('h')).is_some());

    let mut app = self::app("lead-shop", Vec::new());
    press(&mut app, KeyCode::Null);
    app.now += 100;
    app.by_itself(|app| app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert));
    typing_does_nothing(&mut app, "please fix it");
    assert!(screen(&mut app).contains("keys wait: this just changed"));
    // An esc would interrupt it.
    assert_eq!(press(&mut app, KeyCode::Esc), None);
    assert!(app.live.is_some());
    app.now += GUARD_MS;
    assert!(press(&mut app, KeyCode::Char('p')).is_some());
}

/// `session`, whose view just ended while the person was typing.
fn just_ended(session: &str) -> App {
    let mut app = viewing(session, Vec::new());
    press(&mut app, KeyCode::Char('a'));
    app.now += 50;
    app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
    app
}

#[test]
fn the_keys_that_leave_are_never_dropped() {
    let mut app = just_ended("web-checkout");
    assert_eq!(chord(&mut app, 'q', KeyModifiers::CONTROL), None);
    assert!(app.live.is_none(), "the back key left");
    assert_eq!(chord(&mut app, 'q', KeyModifiers::CONTROL), None);

    let mut app = just_ended("web-checkout");
    press(&mut app, KeyCode::Esc);
    assert!(app.live.is_none(), "esc left");
    assert_eq!(
        chord(&mut app, 'c', KeyModifiers::CONTROL),
        Some(Effect::Quit)
    );
}

/// A tool that died while it was typed in.
fn tool_died() -> App {
    let mut app = app("web-checkout", Vec::new());
    app.open_tool(crate::popup::Tool::for_tests());
    press(&mut app, KeyCode::Char('a'));
    app.now += 50;
    app.by_itself(|app| app.popup_said(Said::Update(Update::Left("killed".to_owned()))));
    app
}

#[test]
fn keys_are_not_dropped_for_ever() {
    // A sentence is waited for as long as it goes on, slowly typed too, and
    // said all along; a pause ends it.
    for every in [100, 300, 450] {
        let mut app = tool_died();
        for key in "quit it\nr y 2 m d ".chars().cycle().take(100) {
            app.now += every;
            let code = match key {
                '\n' => KeyCode::Enter,
                key => KeyCode::Char(key),
            };
            assert_eq!(press(&mut app, code), None, "{key} every {every} ms");
            assert!(app.live.is_none() && app.guarded(), "every {every} ms");
        }
        assert!(app.dropped_words().is_some());
        app.now += GUARD_MS;
        assert!(!app.guarded());
        press(&mut app, KeyCode::Enter);
        assert!(app.live.is_some(), "a key on its own acts again");
    }
    // A key that writes nothing is not a sentence.
    let mut app = tool_died();
    app.now += 400;
    press(&mut app, KeyCode::Down);
    app.now += 100;
    assert!(!app.guarded());
    // Nor are the letters typed where nothing was being written.
    let mut app = self::app("web-checkout", Vec::new());
    press(&mut app, KeyCode::Char('j'));
    let mut next = app.snapshot.clone();
    let on = app.selected.clone().unwrap();
    next.agents.retain(|agent| agent.session_id != on);
    app.by_itself(|app| app.take(next));
    app.now += 400;
    press(&mut app, KeyCode::Char('j'));
    app.now += 100;
    assert!(!app.guarded());
}

/// `w`, `f`, `r`, a free answer: when no line opens for them, the text that
/// follows is typed all the same.
#[test]
fn a_sentence_after_a_key_that_opened_no_text_does_nothing() {
    let comes = |app: &mut App, card: DecisionCard| {
        let mut next = app.snapshot.clone();
        next.decisions.push(card);
        app.take(next);
        screen(app);
    };
    let request = || permission("p1", "web-checkout");
    for every in [100, 200, 300] {
        // Nothing to fix there: a `y` would allow what waits.
        let mut fix = app("web-checkout", vec![request()]);
        assert_eq!(press(&mut fix, KeyCode::Char('f')), None);
        // The permission just came: no reason is taken yet.
        let mut reason = app("web-checkout", Vec::new());
        comes(&mut reason, request());
        assert_eq!(press(&mut reason, KeyCode::Char('r')), None);
        // The same over a view.
        let mut over = viewing("lead-shop", vec![request()]);
        press(&mut over, KeyCode::F(2));
        screen(&mut over);
        assert_eq!(press(&mut over, KeyCode::Char('r')), None);
        assert!(over.asks.is_some() && !over.writes());
        // One's own words, before the question was read.
        let mut answer = app("web-checkout", Vec::new());
        comes(&mut answer, question("q1", "web-checkout"));
        press(&mut answer, KeyCode::Char('o'));
        screen(&mut answer);
        assert_eq!(press(&mut answer, KeyCode::Char('i')), None);
        assert!(answer.on_the_inbox() && !answer.act.typing());
        // The daemon left.
        let mut write = app("web-checkout", vec![request()]);
        write.lost();
        assert_eq!(press(&mut write, KeyCode::Char('w')), None);

        for (case, mut app) in [
            ("fix", Box::new(fix)),
            ("reason", Box::new(reason)),
            ("over", Box::new(over)),
            ("answer", Box::new(answer)),
            ("write", Box::new(write)),
        ] {
            assert!(!app.writes(), "{case}");
            let was = (app.whats_on(), app.act.mode.clone(), app.asks.is_some());
            for c in "yes 1, no 2: merge a quiet one, ok".chars() {
                app.now += every;
                assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{case}: {c}");
                screen(&mut app);
            }
            let is = (app.whats_on(), app.act.mode.clone(), app.asks.is_some());
            assert_eq!(is, was, "{case}, every {every} ms");
            assert!(app.overlay.is_none() && !app.filtering, "{case}");
            // A pause gives the keys back.
            app.now += GUARD_MS;
            assert!(!app.guarded(), "{case}");
            if case == "over" {
                assert!(allows(&mut app).is_some(), "{case}");
            }
        }
    }
}

/// The same on an open request, once the daemon left.
#[test]
fn a_sentence_after_a_key_on_a_request_nobody_can_take_does_nothing() {
    let cards = || {
        [
            permission("p1", "web-checkout"),
            question("q1", "web-checkout"),
        ]
    };
    for card in cards() {
        for code in [KeyCode::Enter, KeyCode::Char('i')] {
            let mut app = app("web-checkout", vec![card.clone()]);
            press(&mut app, KeyCode::Char('o'));
            read(&mut app);
            press(&mut app, KeyCode::Char('1'));
            screen(&mut app);
            app.lost();
            assert_eq!(press(&mut app, code), None);
            let was = app.page_here();
            assert!(was.is_some());
            for c in "no, quit any 2: ok".chars() {
                app.now += 400;
                assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{code:?} {c}");
            }
            assert_eq!((app.page_here(), app.can_undo()), (was, false), "{code:?}");
        }
    }
}

/// A key held down repeats for as long as it is down, and no longer.
#[test]
fn a_letter_held_down_gives_the_keys_back_once_released() {
    let refused = || {
        let mut app = app("web-checkout", vec![permission("p1", "web-checkout")]);
        assert_eq!(press(&mut app, KeyCode::Char('f')), None);
        for _ in 0..150 {
            app.now += 33;
            assert_eq!(press(&mut app, KeyCode::Char('y')), None);
            let shown = sized(&mut app, 48, 24);
            let last = shown.lines().last().unwrap_or_default();
            assert!(
                last.contains("keys wait for a pause: nothing opened"),
                "{shown}"
            );
        }
        app
    };
    let mut app = refused();
    app.now += GUARD_MS - 1;
    assert!(app.guarded());
    app.now += 1;
    assert!(!app.guarded());
    let shown = sized(&mut app, 48, 24);
    assert!(
        shown.contains("that key was dropped: nothing opened"),
        "{shown}"
    );
    press(&mut app, KeyCode::Char('v'));
    assert!(app.uncovered(Shape::List));
    // Those that leave never wait.
    let mut app = refused();
    assert_eq!(
        chord(&mut app, 'c', KeyModifiers::CONTROL),
        Some(Effect::Quit)
    );
}

/// `w`, `f` or `r` dropped because another agent had just come under the cursor:
/// the text that follows it answers nothing there.
#[test]
fn a_sentence_after_a_key_that_was_dropped_does_nothing() {
    let asked = || {
        let agents = snapshot().agents;
        let ids = agents.iter().map(|agent| agent.session_id.as_str());
        let others = ids.filter(|id| *id != "web-checkout");
        let cards = others
            .map(|id| permission(&format!("p-{id}"), id))
            .collect();
        app("web-checkout", cards)
    };
    // From the views, and from the menu opened before the change.
    for typed in ["w", "f", "r", " as", " gf"] {
        for every in [300, 400] {
            let mut app = asked();
            let (before, last) = typed.split_at(typed.len() - 1);
            for c in before.chars() {
                press(&mut app, KeyCode::Char(c));
            }
            selected_leaves(&mut app);
            app.now += 100;
            screen(&mut app);
            let last = last.chars().next().unwrap();
            assert_eq!(press(&mut app, KeyCode::Char(last)), None);
            let shown = screen(&mut app);
            assert!(shown.contains("keys wait: this just changed"), "{shown}");
            assert!(app.overlay.is_none() && app.act.mode == Mode::None);
            let was = (app.whats_on(), app.selected.clone());
            for c in "yes 1, no 2: merge a quiet one, ok".chars() {
                app.now += every;
                let done = press(&mut app, KeyCode::Char(c));
                assert_eq!(done, None, "{typed:?} every {every} ms: {c}");
                screen(&mut app);
            }
            assert_eq!((app.whats_on(), app.selected.clone()), was, "{typed:?}");
            assert_eq!(app.act.mode, Mode::None, "{typed:?}");
            app.now += GUARD_MS;
            assert!(!app.guarded(), "{typed:?}");
        }
    }
}

/// The others wait no longer than before.
#[test]
fn a_key_that_asks_for_no_text_holds_nothing_more() {
    let changed = || {
        let mut app = app("web-checkout", Vec::new());
        selected_leaves(&mut app);
        app.now += 100;
        app
    };
    // What moves or leaves does at once what it does after a pause.
    let mut moved = 0;
    for code in [
        KeyCode::Char('j'),
        KeyCode::Char('k'),
        KeyCode::Down,
        KeyCode::Up,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Char('v'),
        KeyCode::Char('q'),
    ] {
        let (mut app, mut rested) = (changed(), changed());
        rested.now += GUARD_MS;
        let was = app.selected.clone();
        assert_eq!(press(&mut app, code), press(&mut rested, code), "{code:?}");
        assert_eq!(
            (app.whats_on(), &app.selected),
            (rested.whats_on(), &rested.selected)
        );
        assert!(app.dropped_words().is_none(), "{code:?}");
        moved += u8::from(app.selected != was);
    }
    assert!(moved > 0);
    // One that is dropped takes the rest of its burst, and no more.
    for (c, free) in [('d', true), ('m', true), ('w', false)] {
        let mut app = changed();
        app.now += GUARD_MS - 101;
        assert_eq!(press(&mut app, KeyCode::Char(c)), None);
        app.now += 250;
        press(&mut app, KeyCode::Char('v'));
        assert_eq!(app.uncovered(Shape::List), free, "{c}");
    }
}

#[test]
fn a_dropped_paste_is_said() {
    let mut app = tool_died();
    assert_eq!(app.paste("a long text"), None);
    app.now += GUARD_MS;
    let shown = screen(&mut app);
    assert!(shown.contains("that paste was dropped"), "{shown}");
    assert!(app.pace_ms().is_some(), "drawn again, to take it away");
    app.now += 1_500;
    assert!(!screen(&mut app).contains("dropped"));
}

#[test]
fn an_ordinary_snapshot_holds_no_key() {
    let mut app = app("lead-shop", vec![permission("p1", "web-checkout")]);
    press(&mut app, KeyCode::Null);
    let mut next = app.snapshot.clone();
    next.agents.reverse();
    next.agents.retain(|agent| agent.session_id != "docs-api");
    next.decisions.push(permission("p2", "api-orders"));
    app.by_itself(|app| app.take(next.clone()));
    assert!(!app.guarded());
    // The same over a view.
    let mut app = viewing("lead-shop", Vec::new());
    press(&mut app, KeyCode::Char('a'));
    app.by_itself(|app| app.take(next));
    assert!(!app.guarded());
}

#[test]
fn a_row_that_slides_under_the_cursor_does_not_take_the_key() {
    let mut app = app("lead-shop", Vec::new());
    let mut list = WorktreeList {
        rows: vec![
            crate::act::tests::worktree_row("busy"),
            crate::act::tests::worktree_row("done"),
            crate::act::tests::worktree_row("last"),
        ],
        ..WorktreeList::default()
    };
    app.put_drawer(Drawer::Worktrees);
    app.by_itself(|app| app.reply(Reply::Worktrees(list.clone())));
    assert!(!app.guarded(), "read for the first time");
    app.list_to(1);
    app.by_itself(|app| app.reply(Reply::Worktrees(list.clone())));
    assert!(!app.guarded(), "the same rows");
    list.rows.remove(1);
    app.by_itself(|app| app.reply(Reply::Worktrees(list)));
    assert!(app.guarded());
}

#[test]
fn a_tool_that_dies_while_it_is_typed_in_leaves_no_letter_behind() {
    let ended = |last: KeyCode| {
        let mut app = app("web-checkout", Vec::new());
        app.open_tool(crate::popup::Tool::for_tests());
        press(&mut app, last);
        app.now += 100;
        let left = Said::Update(Update::Left("killed".to_owned()));
        app.by_itself(|app| app.popup_said(left));
        app
    };
    typing_does_nothing(&mut ended(KeyCode::Char('a')), "quit yes");
    // The person's own q: only its short delay.
    let mut app = ended(KeyCode::Char('q'));
    app.now += 300;
    assert!(!app.guarded());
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
    // And it is said, not dropped in silence.
    assert!(screen(&mut app).contains("that key was dropped"));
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
    assert!(shown.contains("o its conversation"), "{shown}");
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

fn refusal(title: &'static str, about: &str) -> Reply {
    Reply::Sent {
        title,
        about: about.to_owned(),
        acted: Acted {
            ok: false,
            message: "busy".to_owned(),
        },
    }
}

/// The text is there, no letter closes it, and `esc` does.
fn given_back(app: &mut App, text: &str) {
    typing_does_nothing(app, " qy");
    let shown = screen(app);
    assert!(shown.contains(&format!("{text} qy")), "{shown}");
    assert!(shown.contains("busy"), "{shown}");
    app.now += GUARD_MS;
    press(app, KeyCode::Esc);
    assert!(!screen(app).contains(text));
}

#[test]
fn a_text_that_was_refused_late_is_given_back() {
    // A reason.
    let mut app = app("web-checkout", vec![permission("p1", "web-checkout")]);
    press(&mut app, KeyCode::Char('o'));
    read(&mut app);
    press(&mut app, KeyCode::Char('i'));
    typing_does_nothing(&mut app, "use the other folder");
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    app.now += UNDO_MS;
    assert!(app.answer_due().is_some());
    // Its request takes an answer again, and has the words.
    app.by_itself(|app| app.reply(refusal("decision", "p1")));
    let shown = screen(&mut app);
    assert!(shown.contains("use the other folder"), "{shown}");
    assert!(shown.contains("busy"), "{shown}");
    assert!(app.requests().contains(&"web-checkout".to_owned()));

    // A fix request: back to the work it was about.
    let mut app = self::app("docs-api", Vec::new());
    app.act.mode = Mode::Fix {
        session: "docs-api".to_owned(),
        text: "name the test".to_owned(),
    };
    assert!(press(&mut app, KeyCode::Enter).is_some());
    app.by_itself(|app| app.reply(refusal("fix request", "name the test")));
    given_back(&mut app, "name the test");
    assert!(matches!(&app.act.mode, Mode::Work(session) if session == "docs-api"));

    // The closing line of a mission.
    let mut app = self::app("lead-shop", Vec::new());
    app.act.sent.push(crate::act::Sent {
        title: "close",
        about: "checkout".to_owned(),
        text: "all merged".to_owned(),
    });
    app.by_itself(|app| app.reply(refusal("close", "checkout")));
    given_back(&mut app, "all merged");

    // The task of an agent that did not start, once the hands are free.
    let mut app = self::app("lead-shop", Vec::new());
    app.filtering = true;
    let report = Report {
        title: "new worker".to_owned(),
        lines: vec!["busy".to_owned()],
    };
    let task = Some("write the page".to_owned());
    app.by_itself(|app| app.launch_said("first", report, task));
    assert!(screen(&mut app).contains("new worker: busy"));
    press(&mut app, KeyCode::Esc);
    given_back(&mut app, "write the page");
}

#[test]
fn only_esc_closes_a_kept_text_over_a_view_and_an_empty_one_is_not_kept() {
    for written in ["because", ""] {
        let mut app = viewing("lead-shop", vec![permission("p1", "web-checkout")]);
        press(&mut app, KeyCode::F(2));
        read(&mut app);
        press(&mut app, KeyCode::Char('i'));
        typing_does_nothing(&mut app, written);
        leaves(&mut app, "p1");
        app.now += GUARD_MS;
        if written.is_empty() {
            assert!(matches!(app.act.mode, Mode::None));
            continue;
        }
        press(&mut app, KeyCode::F(2));
        chord(&mut app, 'q', KeyModifiers::CONTROL);
        assert!(screen(&mut app).contains("because"));
        press(&mut app, KeyCode::Esc);
        assert!(app.asks.is_none() && app.live.is_some());
    }
}

#[test]
fn the_first_screen_of_the_setup_is_left_at_once() {
    let mut app = App::new("volee");
    app.now = NOW;
    let (wizard, _) = crate::setup::Wizard::new();
    app.setup = Some(Box::new(wizard));
    let step = |app: &mut App, to| app.by_itself(|app| app.setup.as_mut().unwrap().step = to);
    // Its Enter only goes on.
    step(&mut app, Step::Found);
    assert!(!app.guarded());
    // One that ticks and writes is seen first.
    app.setup.as_mut().unwrap().step = Step::Following;
    step(&mut app, Step::Projects);
    assert!(app.guarded());
}

/// The agent selected leaves the list by itself, and the selection moves.
fn selected_leaves(app: &mut App) {
    let on = app.selected.clone().unwrap();
    let mut next = app.snapshot.clone();
    next.agents.retain(|agent| agent.session_id != on);
    app.by_itself(|app| app.take(next));
    assert_ne!(app.selected, Some(on));
}

#[test]
fn a_filter_typed_while_the_list_moves_is_whole_and_commands_nothing() {
    // In one go, as a script or a fast hand, and at a usual pace.
    for pace in [0, 15, 120] {
        for moment in 0..=6 {
            for before in [0, 100, 400] {
                let mut app = app("web-checkout", Vec::new());
                app.now += before;
                for (at, c) in "/drone".chars().enumerate() {
                    if at == moment {
                        selected_leaves(&mut app);
                    }
                    app.now += pace;
                    assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
                }
                if moment == 6 {
                    selected_leaves(&mut app);
                }
                assert!(app.filtering, "moment {moment}, pace {pace}");
                assert_eq!(app.filter, "drone".into(), "moment {moment}, pace {pace}");
                assert_eq!(press(&mut app, KeyCode::Enter), None);
                assert!(!app.filtering);
            }
        }
    }
}

#[test]
fn what_commits_nothing_is_never_held_as_a_list_moves() {
    let moved = || {
        let mut app = app("web-checkout", Vec::new());
        selected_leaves(&mut app);
        app
    };
    assert_eq!(press(&mut moved(), KeyCode::Char('q')), Some(Effect::Quit));
    let mut app = moved();
    press(&mut app, KeyCode::Esc);
    assert_eq!(press(&mut app, KeyCode::Char('q')), Some(Effect::Quit));
    let mut app = moved();
    press(&mut app, KeyCode::Char('J'));
    assert!(app.drawn(Drawer::Journal));
    let mut app = moved();
    press(&mut app, KeyCode::Char('?'));
    assert!(matches!(app.overlay, Some(Overlay::Help)));
    let mut app = moved();
    let on = app.selected.clone();
    press(&mut app, KeyCode::Char('v'));
    press(&mut app, KeyCode::Down);
    assert_ne!(app.selected, on);
    // What acts on the row is held, through a move and through the menu too.
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert!(app.live.is_none());
    let mut app = moved();
    for c in [' ', 'a', 'k'] {
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    assert!(app.overlay.is_none() && matches!(app.act.mode, Mode::None));
    assert!(screen(&mut app).contains("keys wait"));
    // The menu was open when the list moved.
    let mut app = self::app("web-checkout", Vec::new());
    press(&mut app, KeyCode::Char(' '));
    press(&mut app, KeyCode::Char('a'));
    selected_leaves(&mut app);
    assert_eq!(press(&mut app, KeyCode::Char('k')), None);
    assert!(matches!(app.act.mode, Mode::None));
    // What is not about the row goes on.
    let mut app = moved();
    for c in [' ', 'u', 't'] {
        press(&mut app, KeyCode::Char(c));
    }
    assert!(matches!(app.overlay, Some(Overlay::Themes(_))));
}

#[test]
fn a_name_typed_after_a_refused_rename_does_nothing() {
    let mut app = app("web-checkout", Vec::new());
    app.snapshot.missions.clear();
    for c in [' ', 'a', 'n'] {
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    assert!(matches!(app.act.mode, Mode::None), "it is refused");
    // `4` would change the view, `/` open the filter.
    for c in "4-fixes/2".chars() {
        app.now += 200;
        assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
    }
    assert!(app.uncovered(Shape::Tree));
    assert!(app.overlay.is_none() && !app.filtering);
}

#[test]
fn a_held_key_holds_the_rest_of_its_burst() {
    // `f` would ask for a fix of the new row: its text acts on nothing.
    for before in [0, 300, 480] {
        let mut app = app("web-checkout", Vec::new());
        selected_leaves(&mut app);
        app.now += before;
        for c in "fquit 4 days/".chars() {
            app.now += 15;
            assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
        }
        assert!(app.uncovered(Shape::Tree));
        assert!(app.overlay.is_none() && !app.filtering);
        // A pause ends it: that of a sentence, since `f` asks for one.
        app.now += GUARD_MS;
        assert_eq!(press(&mut app, KeyCode::Char('q')), Some(Effect::Quit));
    }
}

#[test]
fn a_filter_typed_as_a_tool_closes_is_whole() {
    let mut app = app("web-checkout", Vec::new());
    app.open_tool(crate::popup::Tool::for_tests());
    press(&mut app, KeyCode::Char('q'));
    app.now += 100;
    let left = Said::Update(Update::Left("exit 0".to_owned()));
    app.by_itself(|app| app.popup_said(left));
    // The second `q` of an impatient hand still goes nowhere.
    assert_eq!(press(&mut app, KeyCode::Char('q')), None);
    app.now += 260;
    for c in "/drone".chars() {
        assert_eq!(press(&mut app, KeyCode::Char(c)), None);
    }
    assert_eq!(app.filter, "drone".into());
}

#[test]
fn the_end_of_a_filter_does_not_open_the_row_that_just_came() {
    let mut app = app("web-checkout", Vec::new());
    press(&mut app, KeyCode::Char('/'));
    selected_leaves(&mut app);
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert!(!app.filtering);
    assert_eq!(press(&mut app, KeyCode::Enter), None);
    assert!(app.live.is_none() && app.dropped_words().is_some());
}

#[test]
fn no_key_answers_the_request_that_just_came() {
    let mut app = app("docs-api", Vec::new());
    // Nothing is left to read: the request comes to an empty window.
    app.snapshot
        .agents
        .iter_mut()
        .for_each(|a| a.finished = false);
    press(&mut app, KeyCode::Char('M'));
    app.now += 5_000;
    let mut next = app.snapshot.clone();
    next.decisions.push(permission("p1", "web-checkout"));
    app.by_itself(|app| app.take(next));
    screen(&mut app);
    for code in [
        KeyCode::Down,
        KeyCode::Enter,
        KeyCode::Char('y'),
        KeyCode::Char('1'),
        KeyCode::Char('j'),
    ] {
        app.guard.burst = 0;
        assert_eq!(press(&mut app, code), None, "{code:?}");
        assert!(!app.can_undo(), "{code:?}");
        assert_eq!(app.act.mode, Mode::None, "{code:?}");
    }
}

#[test]
fn a_letter_that_changes_a_value_is_not_a_move() {
    let mut app = app("docs-api", Vec::new());
    app.by_itself(|app| app.act.mode = Mode::Words("ask-1".to_owned()));
    for code in [KeyCode::Char('g'), KeyCode::Left, KeyCode::Tab] {
        assert!(
            app.drops(KeyEvent::new(code, KeyModifiers::NONE)),
            "{code:?}"
        );
        app.guard.burst = 0;
    }
    assert!(!app.drops(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE)));
}

#[test]
fn a_filter_typed_before_the_first_agent_comes_is_whole() {
    for moment in 0..=6 {
        let full = app("web-checkout", Vec::new());
        let mut app = App::new("volee");
        let mut empty = full.snapshot.clone();
        empty.agents.clear();
        app.now = full.now;
        app.by_itself(|app| app.take(empty));
        for (at, c) in "/drone ".chars().enumerate() {
            if at == moment {
                let next = full.snapshot.clone();
                app.by_itself(|app| app.take(next));
            }
            app.now += 15;
            assert_eq!(press(&mut app, KeyCode::Char(c)), None, "{c}");
        }
        assert_eq!(app.picker.word, "drone ", "moment {moment}");
        assert_eq!(app.filter, "drone".into(), "moment {moment}");
    }
}

#[test]
fn an_esc_in_the_middle_of_a_sentence_does_not_make_commands_of_the_rest() {
    let mut app = App::new("volee");
    for (key, held) in [
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char('q'), KeyModifiers::CONTROL),
    ] {
        app = just_ended("web-checkout");
        // Written for longer than what the end of the agent held.
        app.now += 5_000;
        typing_does_nothing(&mut app, "no, ");
        app.now += 120;
        app.key(KeyEvent::new(key, held));
        assert!(app.live.is_none(), "{key:?} left");
        typing_does_nothing(&mut app, "quit, merge 2 of it");
        assert!(app.uncovered(Shape::Tree));
        assert!(app.overlay.is_none() && matches!(app.act.mode, Mode::None));
    }
    // After a pause the keys are volee's.
    app.now += GUARD_MS;
    press(&mut app, KeyCode::Char('v'));
    assert!(app.uncovered(Shape::List));
    // The same for who only watched, and pressed esc to interrupt the agent.
    for wait in [0, 5_000] {
        let mut app = viewing("web-checkout", Vec::new());
        app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
        app.now += wait;
        press(&mut app, KeyCode::Esc);
        assert!(app.live.is_none());
        typing_does_nothing(&mut app, "quit that, 2 of it");
        assert!(app.uncovered(Shape::Tree));
        app.now += GUARD_MS;
        press(&mut app, KeyCode::Char('v'));
        assert!(app.uncovered(Shape::List));
    }
    // In NORMAL an esc with nothing held leaves the keys free at once.
    let mut app = viewing("web-checkout", Vec::new());
    chord(&mut app, 'q', KeyModifiers::CONTROL);
    app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
    app.now += 5_000;
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('v'));
    assert!(app.uncovered(Shape::List));
}

#[test]
fn a_ctrl_c_does_not_interrupt_an_agent_that_opens_by_itself() {
    let mut app = app("lead-shop", Vec::new());
    app.by_itself(|app| app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert));
    app.now += 100;
    assert_eq!(chord(&mut app, 'c', KeyModifiers::CONTROL), None);
    assert!(app.live.is_some());
    app.now += GUARD_MS;
    assert!(matches!(
        chord(&mut app, 'c', KeyModifiers::CONTROL),
        Some(Effect::Relay(_))
    ));
    // One the person opened hears it at once.
    let mut app = self::app("lead-shop", Vec::new());
    app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert);
    assert!(matches!(
        chord(&mut app, 'c', KeyModifiers::CONTROL),
        Some(Effect::Relay(_))
    ));
}

#[test]
fn two_texts_refused_in_a_row_each_come_back_with_their_own_refusal() {
    let fix = |app: &mut App, text: &str| {
        app.act.mode = Mode::Fix {
            session: "docs-api".to_owned(),
            text: text.to_owned(),
        };
        assert!(press(app, KeyCode::Enter).is_some());
    };
    let refused = |about: &str, why: &str| Reply::Sent {
        title: "fix request",
        about: about.to_owned(),
        acted: Acted {
            ok: false,
            message: why.to_owned(),
        },
    };
    let mut app = app("docs-api", Vec::new());
    fix(&mut app, "name the test");
    fix(&mut app, "drop the flag");
    // The second is answered first.
    app.by_itself(|app| app.reply(refused("drop the flag", "too late")));
    app.by_itself(|app| app.reply(refused("name the test", "no session")));
    for (text, why) in [
        ("drop the flag", "too late"),
        ("name the test", "no session"),
    ] {
        let shown = screen(&mut app);
        assert!(
            matches!(&app.act.mode, Mode::Gone { text: kept, lines, .. }
            if kept == text && lines == &[why.to_owned()]),
            "{shown}"
        );
        app.now += GUARD_MS;
        press(&mut app, KeyCode::Esc);
    }
    assert!(matches!(app.act.mode, Mode::Work(_)));
    assert_eq!(app.act.sent, []);
    // One that was taken is not given back by the refusal of another.
    fix(&mut app, "one");
    fix(&mut app, "two");
    app.reply(Reply::Sent {
        title: "fix request",
        about: "one".to_owned(),
        acted: Acted {
            ok: true,
            message: String::new(),
        },
    });
    app.reply(refused("two", "busy"));
    assert!(matches!(&app.act.mode, Mode::Gone { text, .. } if text == "two"));
}

#[test]
fn a_row_that_changes_in_the_narrow_rail_does_not_take_the_enter() {
    let mut app = app("web-checkout", Vec::new());
    sized(&mut app, 80, 24);
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.overlay, Some(Overlay::Rail));
    // The first line is the heading of the leads, the second one a lead.
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Char('j'));
    let on = app.selected.clone().unwrap();
    app.now += 5_000;
    let mut next = app.snapshot.clone();
    next.agents.retain(|agent| agent.session_id != on);
    app.by_itself(|app| app.take(next));
    sized(&mut app, 80, 24);
    assert_ne!(app.selected.as_deref(), Some(on.as_str()));
    press(&mut app, KeyCode::Enter);
    assert!(app.overlay.is_some(), "the enter chose nothing");
    // A move goes through, and esc leaves.
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Esc);
    assert!(app.overlay.is_none());
}

#[test]
fn what_is_typed_at_once_after_f2_closed_the_window_is_for_the_agent() {
    let mut app = viewing("lead-shop", vec![permission("p1", "web-checkout")]);
    press(&mut app, KeyCode::F(2));
    screen(&mut app);
    app.now += 40;
    press(&mut app, KeyCode::F(2));
    assert!(app.asks.is_none());
    for c in "go on".chars() {
        app.now += 20;
        assert!(press(&mut app, KeyCode::Char(c)).is_some(), "{c}");
    }
    // It closes even while a change holds the other keys.
    press(&mut app, KeyCode::F(2));
    press(&mut app, KeyCode::Esc);
    let cards = vec![
        permission("p1", "web-checkout"),
        permission("p2", "api-orders"),
    ];
    let mut app = viewing("lead-shop", cards);
    press(&mut app, KeyCode::F(2));
    leaves(&mut app, "p1");
    press(&mut app, KeyCode::F(2));
    assert!(app.asks.is_none());
    assert!(press(&mut app, KeyCode::Char('g')).is_some());
}
