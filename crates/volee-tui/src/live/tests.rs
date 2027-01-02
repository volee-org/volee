//! What the view shows and what keys do in it.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use volee_live::{Cell, Code, Frame, History, Input, Key, Update};

use super::{Early, LiveView, Moved, NOT_SENT, Phase, Progress, Said, Sight, Snapshot, ViewMode};
use crate::app::{App, Effect, Overlay, Report};
use crate::draw::draw;
use crate::drawer::Shape;
use crate::fixture::{NOW, snapshot};

fn app() -> App {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.inside = Some("rex");
    app.take(snapshot());
    app.selected = Some("api-orders".to_owned());
    app
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) -> Option<Effect> {
    app.key(KeyEvent::new(code, modifiers))
}

/// A pane of `columns` by `rows` whose line `n` starts with `line n`, the
/// cursor on the third line from the bottom.
fn frame(columns: u16, rows: u16) -> Frame {
    let mut cells = Vec::new();
    for row in 0..rows {
        let text = format!("line {row} {}", "─".repeat(usize::from(columns)));
        cells.extend(text.chars().take(usize::from(columns)).map(|c| Cell {
            text: c.to_string(),
            ..Cell::default()
        }));
    }
    Frame {
        columns,
        rows,
        cells,
        cursor: Some((2, rows - 3)),
        ..Frame::default()
    }
}

/// In INSERT, on a pane of that size.
fn viewing(columns: u16, rows: u16) -> App {
    opened_by(KeyCode::Char('i'), columns, rows)
}

/// In NORMAL, on a pane of that size.
fn reading(columns: u16, rows: u16) -> App {
    opened_by(KeyCode::Enter, columns, rows)
}

fn opened_by(code: KeyCode, columns: u16, rows: u16) -> App {
    let mut app = app();
    assert_eq!(
        press(&mut app, code, KeyModifiers::NONE),
        Some(Effect::View("api-orders".to_owned()))
    );
    app.live_said(Said::Found("Rex"));
    app.live_said(Said::Update(Update::Frame(Box::new(frame(columns, rows)))));
    app
}

#[allow(clippy::unnecessary_wraps)] // Compared with what a key returns.
fn key(code: Code, shift: bool, ctrl: bool) -> Option<Effect> {
    Some(Effect::Relay(Input::Key(Key {
        code,
        shift,
        ctrl,
        alt: false,
    })))
}

#[test]
fn every_key_goes_to_the_agent_but_the_back_key() {
    let mut app = viewing(80, 24);
    // Keys that are volee's own elsewhere, and the ones Claude Code uses.
    for (code, held, sent) in [
        (
            KeyCode::Char('q'),
            KeyModifiers::NONE,
            key(Code::Char('q'), false, false),
        ),
        (
            KeyCode::Char('p'),
            KeyModifiers::NONE,
            key(Code::Char('p'), false, false),
        ),
        (
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
            key(Code::Char('c'), false, true),
        ),
        (
            KeyCode::Esc,
            KeyModifiers::NONE,
            key(Code::Esc, false, false),
        ),
        (
            KeyCode::Enter,
            KeyModifiers::SHIFT,
            key(Code::Enter, true, false),
        ),
        (
            KeyCode::BackTab,
            KeyModifiers::SHIFT,
            key(Code::Tab, true, false),
        ),
    ] {
        assert_eq!(press(&mut app, code, held), sent, "{code:?}");
    }
    assert_eq!(
        app.paste("a\r\nb\rc"),
        Some(Effect::Relay(Input::Paste("a\nb\nc".to_owned())))
    );
    // `ctrl+space` is the agent's like any other key, as a NUL too.
    for code in [KeyCode::Char(' '), KeyCode::Null] {
        assert_eq!(
            press(&mut app, code, KeyModifiers::CONTROL),
            key(Code::Char(' '), false, true)
        );
    }
    assert_eq!(
        press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL),
        None
    );
    assert_eq!(mode(&app), Some(ViewMode::Normal), "first back to NORMAL");
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.live.is_none());
}

#[test]
fn the_back_key_is_a_setting() {
    let mut app = viewing(80, 24);
    app.act.settings.back = "f12".to_owned();
    assert_eq!(
        press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL),
        key(Code::Char('q'), false, true)
    );
    assert!(screen(&mut app, 100, 30).contains("f12 stop writing   esc goes to the agent"));
    for left in [false, true] {
        press(&mut app, KeyCode::F(12), KeyModifiers::NONE);
        assert_eq!(app.live.is_none(), left);
    }
    // Where the system leaves it, `ctrl+space` can still be chosen: some
    // terminals send it as a NUL.
    let mut app = viewing(80, 24);
    app.act.settings.back = "ctrl+space".to_owned();
    for left in [false, true] {
        press(&mut app, KeyCode::Null, KeyModifiers::NONE);
        assert_eq!(app.live.is_none(), left);
    }
}

#[test]
fn keys_typed_while_the_pane_is_found_are_not_lost() {
    let mut app = app();
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    assert_eq!(
        press(&mut app, KeyCode::Char('h'), KeyModifiers::NONE),
        key(Code::Char('h'), false, false)
    );
}

#[test]
fn a_pane_larger_than_the_view_is_cut_around_its_bottom() {
    let mut app = viewing(200, 50);
    insta::assert_snapshot!("live_cut_100x30", screen(&mut app, 100, 30));
    // The wheel is told where it is in the pane.
    let pane = app.live.as_ref().unwrap().pane();
    let turned = app.mouse(MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: pane.x + 4,
        row: pane.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(
        turned,
        Some(Effect::Relay(Input::Wheel {
            up: true,
            column: 4,
            row: 25
        }))
    );
}

#[test]
fn a_smaller_pane_is_framed_until_rex_gives_its_size() {
    let mut app = viewing(60, 12);
    insta::assert_snapshot!("live_small_100x30", screen(&mut app, 100, 30));
}

#[test]
fn a_rex_pane_takes_the_size_of_the_view_and_a_tmux_pane_does_not() {
    let rex = viewing(80, 24);
    assert!(rex.live.as_ref().is_some_and(LiveView::takes_the_size));
    let mut tmux = app();
    press(&mut tmux, KeyCode::Enter, KeyModifiers::NONE);
    tmux.live_said(Said::Found("tmux"));
    tmux.live_said(Said::Update(Update::Frame(Box::new(frame(60, 12)))));
    assert!(tmux.live.as_ref().is_some_and(|v| !v.takes_the_size()));
    assert!(screen(&mut tmux, 100, 30).contains("volee does not resize a tmux pane"));
}

#[test]
fn a_view_that_lost_the_agent_says_so_and_sends_nothing() {
    for (name, update) in [
        (
            "live_gone_100x30",
            Update::Gone("Rex closed the pane (block closed).".into()),
        ),
        (
            "live_left_100x30",
            Update::Left("The agent's process ended.".into()),
        ),
        (
            "live_unreachable_100x30",
            Update::Unreachable("Rex does not answer on its socket: connection refused".into()),
        ),
    ] {
        let mut app = reading(80, 24);
        app.live_said(Said::Update(update));
        insta::assert_snapshot!(name, screen(&mut app, 100, 30));
        assert_eq!(
            press(&mut app, KeyCode::Char('a'), KeyModifiers::NONE),
            None
        );
        assert_eq!(app.paste("x"), None);
        // In the middle of a word, an Enter closes nothing.
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(app.live.is_some(), "{name}");
        pause(&mut app);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(app.live.is_none(), "{name}");
    }
}

#[test]
fn an_unreachable_multiplexer_can_be_tried_again() {
    let mut app = reading(80, 24);
    app.live_said(Said::Update(Update::Unreachable("down".into())));
    pause(&mut app);
    assert_eq!(
        press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE),
        Some(Effect::View("api-orders".to_owned()))
    );
}

#[test]
fn an_agent_without_a_view_is_told_about_as_before() {
    let mut app = app();
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    let report = Report {
        title: "see api-orders".to_owned(),
        lines: vec!["✓ api-orders is on screen".to_owned()],
    };
    app.live_said(Said::Instead(report.clone()));
    assert!(app.live.is_none());
    assert_eq!(app.overlay, Some(Overlay::Told(report)));
}

/// Types `text` slowly: no letter of it does anything.
fn nothing_acts(app: &mut App, text: &str, said: &str) {
    let before = (app.whats_on(), app.selected.clone(), app.act.mode.clone());
    for c in text.chars() {
        app.now += 400;
        let effect = press(app, KeyCode::Char(c), KeyModifiers::NONE);
        assert_eq!(effect, None, "{c}, {said}");
        screen(app, 100, 30);
    }
    let after = (app.whats_on(), app.selected.clone(), app.act.mode.clone());
    assert_eq!(after, before, "{said}");
    assert!(app.live.is_none() && app.asks.is_none(), "{said}");
}

#[test]
fn a_sentence_after_an_enter_that_opened_nothing_does_nothing() {
    use crate::act::Mode;
    use volee_proto::prepare::{Phase, Preparation};
    for origin in ["tree", "all", "birds", "its work", "ended", "prepares"] {
        let mut app = app();
        let mut agents = app.snapshot.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == "api-orders").unwrap();
        match origin {
            "ended" => (agent.alive, agent.background) = (false, false),
            "prepares" => {
                agent.preparation = Some(Preparation {
                    launch: "l1".to_owned(),
                    phase: Phase::Asks,
                    ..Preparation::default()
                });
            }
            "all" => app.put_shape(Shape::List),
            "birds" => {
                app.open_birds();
            }
            "its work" => app.act.mode = Mode::Work("api-orders".to_owned()),
            _ => {}
        }
        if !matches!(origin, "ended" | "prepares") {
            app.lost();
        }
        screen(&mut app, 100, 30);
        pause(&mut app);
        let asked = press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(asked, None, "{origin}");
        nothing_acts(&mut app, "yes, quit any 2, i would", origin);
        assert_eq!(app.birds_shown(), origin == "birds");
        // After a pause, the keys of what is there work again.
        pause(&mut app);
        press(&mut app, KeyCode::Char('?'), KeyModifiers::NONE);
        assert!(!app.guarded(), "{origin}");
    }
}

#[test]
fn a_letter_held_down_after_a_refused_enter_moves_and_the_others_still_wait() {
    let refused = || {
        let mut app = app();
        // A list: in the Tree, nothing may be under the selection.
        app.put_shape(Shape::List);
        app.lost();
        pause(&mut app);
        assert_eq!(press(&mut app, KeyCode::Enter, KeyModifiers::NONE), None);
        app
    };
    let held = |app: &mut App, code: KeyCode, times: u32| {
        for _ in 0..times {
            app.now += 40;
            assert_eq!(press(app, code, KeyModifiers::NONE), None);
        }
    };
    // Not twice, which a word may have; then it moves as long as it is held.
    let mut app = refused();
    let on = app.selected.clone();
    held(&mut app, KeyCode::Char('j'), 2);
    assert_eq!(app.selected, on);
    held(&mut app, KeyCode::Char('j'), 1);
    let next = app.selected.clone();
    assert_ne!(next, on);
    held(&mut app, KeyCode::Char('j'), 1);
    assert_ne!(app.selected, next);
    // What else is typed is still a sentence.
    nothing_acts(&mut app, "no, quit jj any 2", "after a held key");

    // An arrow is in no sentence: it waits half a second, however it is held.
    let mut app = refused();
    held(&mut app, KeyCode::Down, 12);
    assert_eq!(app.selected, on);
    held(&mut app, KeyCode::Down, 1);
    assert_ne!(app.selected, on);

    // Any other letter held down waits: `y` would answer, `q` would quit.
    for c in ['y', 'q', 'n', 'h'] {
        let mut app = refused();
        held(&mut app, KeyCode::Char(c), 40);
        assert_eq!(app.selected, on, "{c}");
        assert!(app.asks.is_none(), "{c}");
    }
}

#[test]
fn a_conversation_that_fails_to_open_later_holds_what_was_for_its_agent() {
    let gone = || Said::Update(Update::Gone("claude ended".to_owned()));
    for (end, closes) in [(instead(), true), (gone(), false)] {
        let mut app = app();
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        app.now += 2_000;
        app.by_itself(|app| app.live_said(end));
        assert_eq!(app.live.is_none(), closes);
        for c in "please, quit any 2".chars() {
            app.now += 400;
            let effect = press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
            assert_eq!(effect, None, "{c}");
        }
        assert_eq!(app.live.is_none(), closes);
        pause(&mut app);
        press(&mut app, KeyCode::Char('q'), KeyModifiers::NONE);
        assert!(app.live.is_none());
    }
    // A tool being typed in over it keeps its text.
    let mut app = app();
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    app.open_tool(crate::popup::Tool::for_tests());
    pause(&mut app);
    app.by_itself(|app| app.live_said(instead()));
    assert!(!app.guarded());
}

#[test]
fn a_conversation_that_opens_late_gets_the_whole_sentence() {
    for every in [40, 400] {
        let mut app = app();
        let view = press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(matches!(view, Some(Effect::View(_))));
        app.now += every;
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        let mut sent = burst(&mut app, "quit any", every);
        app.by_itself(|app| {
            app.live_said(Said::Found("Rex"));
            app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 24)))));
        });
        sent += &burst(&mut app, " 2, yes\n", every);
        assert_eq!(sent, "quit any 2, yes\n", "every {every} ms");
    }
}

#[test]
fn view_in_the_multiplexer_is_offered_only_where_it_applies() {
    let mut app = app();
    assert!(!screen(&mut app, 100, 30).contains("view in"));
    // `p` still answers: it looks, then says why not.
    assert_eq!(
        press(&mut app, KeyCode::Char('p'), KeyModifiers::NONE),
        Some(Effect::Where("api-orders".to_owned()))
    );
    app.there = Some(("api-orders".to_owned(), "Rex"));
    insta::assert_snapshot!("there_100x30", screen(&mut app, 100, 30));
    assert_eq!(
        press(&mut app, KeyCode::Char('p'), KeyModifiers::NONE),
        Some(Effect::See("api-orders".to_owned()))
    );
    // Said of one agent, not of the next one selected.
    app.selected = Some("web-checkout".to_owned());
    assert!(!screen(&mut app, 100, 30).contains("view in"));
}

#[test]
fn shift_enter_is_p_and_enter_always_opens_in_volee() {
    let mut app = app();
    app.there = Some(("api-orders".to_owned(), "tmux"));
    assert_eq!(
        press(&mut app, KeyCode::Enter, KeyModifiers::SHIFT),
        Some(Effect::See("api-orders".to_owned()))
    );
    assert_eq!(
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE),
        Some(Effect::View("api-orders".to_owned()))
    );
    app.live = None;
    // Where text is typed it stays an Enter.
    press(&mut app, KeyCode::Char('/'), KeyModifiers::NONE);
    press(&mut app, KeyCode::Enter, KeyModifiers::SHIFT);
    assert!(!app.filtering && app.filter.is_empty());
}

#[test]
fn p_says_why_view_in_does_not_apply() {
    let sight = |found, silent, background| Sight {
        found,
        there: None,
        silent,
        background,
    };
    let mut said = Vec::new();
    for (inside, seen) in [
        (Some("tmux"), sight(Some(("Rex", true)), false, false)),
        (None, sight(Some(("Rex", true)), false, false)),
        (Some("tmux"), sight(Some(("tmux", true)), false, false)),
        (Some("rex"), sight(Some(("herdr", true)), false, false)),
        (Some("rex"), sight(Some(("Rex", false)), false, false)),
        (Some("rex"), sight(None, true, false)),
        (None, sight(None, false, true)),
        (Some("rex"), sight(None, false, false)),
    ] {
        let mut app = app();
        app.inside = inside;
        assert_eq!(app.located("api-orders", Ok(seen)), None);
        said.push(app.note.expect("an answer"));
    }
    insta::assert_snapshot!("why_not", said.join("\n"));
}

#[test]
fn the_answer_to_p_takes_the_bottom_line_until_the_next_key() {
    let mut app = app();
    app.inside = Some("tmux");
    let sight = Sight {
        found: Some(("Rex", true)),
        ..Sight::default()
    };
    app.located("api-orders", Ok(sight));
    let said = screen(&mut app, 190, 50);
    assert!(
        said.contains("volee-dev runs in tmux, the agent is in Rex. ↵ views it here."),
        "{said}"
    );
    // The card knows the pane now.
    assert!(said.contains("where    Rex"), "{said}");
    // `↵` acts at once: no window to close first.
    assert_eq!(
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE),
        Some(Effect::View("api-orders".to_owned()))
    );
    assert_eq!(app.note, None);
}

#[test]
fn p_goes_there_when_the_look_says_it_can() {
    let mut app = app();
    let sight = Sight {
        found: Some(("Rex", true)),
        there: Some("Rex"),
        ..Sight::default()
    };
    assert_eq!(
        app.located("api-orders", Ok(sight)),
        Some(Effect::See("api-orders".to_owned()))
    );
    assert_eq!(app.note, None);
    // An answer about an agent no longer selected is dropped.
    app.selected = Some("web-checkout".to_owned());
    assert_eq!(app.located("api-orders", Ok(sight)), None);
}

#[test]
fn the_card_takes_the_multiplexer_the_view_found() {
    let mut app = app();
    assert!(screen(&mut app, 190, 50).contains("where    a terminal"));
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    app.live_said(Said::Found("tmux"));
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(screen(&mut app, 190, 50).contains("where    tmux"));
    // A multiplexer that did not answer says nothing against it.
    app.seen(
        "api-orders",
        Sight {
            silent: true,
            ..Sight::default()
        },
    );
    assert!(screen(&mut app, 190, 50).contains("where    tmux"));
    app.seen("api-orders", Sight::default());
    assert!(screen(&mut app, 190, 50).contains("where    a terminal"));
}

fn own_terminal(app: &mut App) -> Effect {
    let attach = crate::terminal::attach_background(
        "/bin/claude",
        "1a2b3c4d",
        std::path::Path::new("/code/api"),
        "api-orders",
        Some("api-orders".to_owned()),
    );
    app.open_terminal(attach, None)
}

#[test]
fn a_terminal_of_volee_s_own_opens_over_everything_and_the_back_key_closes_it() {
    let mut app = app();
    let Effect::Terminal(attach, None) = own_terminal(&mut app) else {
        panic!("it should open a terminal");
    };
    assert_eq!(attach.program.argv, ["/bin/claude", "attach", "1a2b3c4d"]);
    assert!(app.live.as_ref().is_some_and(|view| view.own));
    app.live_said(Said::Own);
    app.live_said(Said::Update(Update::Frame(Box::new(frame(100, 28)))));
    insta::assert_snapshot!("live_own_100x30", screen(&mut app, 100, 30));
    assert_eq!(
        key_effect(&mut app, 'i'),
        Some(Effect::Relay(Input::Follow))
    );
    // Keys go to the program, but the back key, which closes the view.
    assert_eq!(
        key_effect(&mut app, 'a'),
        key(Code::Char('a'), false, false)
    );
    assert_eq!(
        press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL),
        None
    );
    assert_eq!(mode(&app), Some(ViewMode::Normal), "first back to NORMAL");
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert!(app.live.is_none());
}

fn key_effect(app: &mut App, c: char) -> Option<Effect> {
    press(app, KeyCode::Char(c), KeyModifiers::NONE)
}

#[test]
fn a_program_that_ended_in_volee_s_own_terminal_says_so() {
    let mut app = app();
    own_terminal(&mut app);
    app.live_said(Said::Own);
    app.live_said(Said::Update(Update::Frame(Box::new(frame(100, 28)))));
    app.live_said(Said::Update(Update::Gone(
        "the program ended (exit status: 0)".into(),
    )));
    insta::assert_snapshot!("live_own_ended_100x30", screen(&mut app, 100, 30));
    assert_eq!(key_effect(&mut app, 'a'), None);
    pause(&mut app);
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.live.is_none());
}

/// The top line of the view of `name`, at three widths.
fn top_lines(name: &str, multiplexer: Option<&'static str>) -> String {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.take(crate::fixture::missions());
    app.live = Some(LiveView::own(name, name));
    app.live_said(multiplexer.map_or(Said::Own, Said::Found));
    app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 22)))));
    if let (Some(name), Some(view)) = (multiplexer, app.live.as_mut()) {
        view.own = false;
        view.multiplexer = name;
    }
    [80, 100, 190]
        .map(|width| {
            screen(&mut app, width, 24)
                .lines()
                .next()
                .unwrap()
                .to_owned()
        })
        .join("\n")
}

#[test]
fn the_top_line_says_what_each_of_its_names_is() {
    let all = [
        ("a lead", top_lines("lead", None)),
        ("one of several", top_lines("index", None)),
        ("alone in its mission", top_lines("checkout-slow", None)),
        ("that wrote nothing", top_lines("login-times", None)),
        ("in tmux", top_lines("jumps", Some("tmux"))),
    ]
    .map(|(what, lines)| format!("{what}\n{lines}"));
    insta::assert_snapshot!("top_lines", all.join("\n"));
}

#[test]
fn a_conversation_says_the_name_its_mission_was_given_since() {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    let mut machine = crate::fixture::missions();
    for card in &mut machine.missions {
        card.shown = (card.name == "checkout-slow").then(|| "faster-checkout".to_owned());
    }
    app.take(machine);
    app.live = Some(LiveView::own("checkout-slow", "checkout-slow"));
    app.live_said(Said::Own);
    app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 22)))));
    let shown = screen(&mut app, 190, 24);
    let top = shown.lines().next().unwrap();
    assert!(top.contains("faster-checkout"), "{top}");
}

fn mode(app: &App) -> Option<ViewMode> {
    app.live.as_ref().map(|view| view.mode)
}

/// Types `text` `every` ms, and returns what went to the agent.
fn burst(app: &mut App, text: &str, every: i64) -> String {
    let mut sent = String::new();
    for c in text.chars() {
        app.now += every;
        let code = if c == '\n' {
            KeyCode::Enter
        } else {
            KeyCode::Char(c)
        };
        match press(app, code, KeyModifiers::NONE) {
            Some(Effect::Relay(Input::Key(Key { code, .. }))) => match code {
                Code::Char(c) => sent.push(c),
                Code::Enter => sent.push('\n'),
                other => panic!("{other:?}"),
            },
            Some(Effect::Relay(Input::Follow)) | None => {}
            // The first of them, on its own, may open the one beside.
            Some(Effect::View(_)) if text.starts_with(c) => {}
            other => panic!("{c:?} did {other:?}"),
        }
    }
    sent
}

/// A pause long enough for the next key to be on its own.
fn pause(app: &mut App) {
    app.now += 1_000;
}

#[test]
fn a_conversation_opens_in_normal_and_no_key_goes_to_the_agent() {
    let mut app = reading(80, 24);
    assert_eq!(mode(&app), Some(ViewMode::Normal));
    for code in [
        KeyCode::Char('x'),
        KeyCode::Char('1'),
        KeyCode::Enter,
        KeyCode::Tab,
        KeyCode::Backspace,
        KeyCode::Left,
        KeyCode::F(5),
    ] {
        pause(&mut app);
        assert_eq!(press(&mut app, code, KeyModifiers::NONE), None, "{code:?}");
        assert_eq!(mode(&app), Some(ViewMode::Normal), "{code:?}");
    }
    for c in ['c', 'z', 'r', 'i'] {
        pause(&mut app);
        assert_eq!(
            press(&mut app, KeyCode::Char(c), KeyModifiers::CONTROL),
            None,
            "ctrl+{c}"
        );
        assert_eq!(mode(&app), Some(ViewMode::Normal), "ctrl+{c}");
    }
    pause(&mut app);
    screen(&mut app, 100, 30);
    assert_eq!(app.live.as_ref().unwrap().cursor, None, "none in NORMAL");
}

#[test]
fn esc_and_q_close_in_normal_and_the_back_key_too() {
    for (code, held) in [
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char('q'), KeyModifiers::NONE),
        (KeyCode::Char('q'), KeyModifiers::CONTROL),
    ] {
        let mut app = reading(80, 24);
        pause(&mut app);
        assert_eq!(press(&mut app, code, held), None);
        assert!(app.live.is_none(), "{code:?}");
    }
}

#[test]
fn all_that_follows_an_i_goes_to_the_agent_in_order() {
    // From the tree, before the pane is even reached; from NORMAL; and right
    // after the Enter that opened it.
    let text = "in quiet, do not quit\nyes";
    for every in [0, 1, 120, 400] {
        let mut app = app();
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        assert_eq!(burst(&mut app, text, every), text, "every {every} ms");

        let mut app = reading(80, 24);
        pause(&mut app);
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        assert_eq!(burst(&mut app, text, every), text, "every {every} ms");

        let mut app = self::app();
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(burst(&mut app, &format!("i{text}"), every), text);
    }
}

#[test]
fn no_part_of_a_burst_in_normal_acts_or_reaches_the_agent() {
    for text in [
        "please fix it, and do not quit",
        "xi",
        "xq",
        "xd",
        "xn",
        "jim",
        "kid",
        "yes i do\nin main",
        "[link]",
    ] {
        for every in [0, 1, 120] {
            let mut app = reading(80, 24);
            pause(&mut app);
            assert_eq!(burst(&mut app, text, every), "", "{text:?}");
            assert_eq!(mode(&app), Some(ViewMode::Normal), "{text:?}");
            assert!(app.asks.is_none() && app.popup.is_none() && app.overlay.is_none());
            let shown = screen(&mut app, 100, 30);
            assert!(shown.contains("went to nobody"), "{text:?}\n{shown}");
            // A pause later the keys are commands again.
            pause(&mut app);
            press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
            assert_eq!(burst(&mut app, "ok", every), "ok");
        }
    }
}

#[test]
fn a_long_text_typed_in_normal_never_becomes_a_command() {
    let mut app = reading(80, 24);
    pause(&mut app);
    let text = "x if in doubt quit and do nothing, i did not mean it ".repeat(4);
    assert_eq!(burst(&mut app, &text, 100), "");
    assert_eq!(mode(&app), Some(ViewMode::Normal));
}

#[test]
fn a_text_typed_in_the_tree_opens_no_conversation_for_its_end() {
    let mut app = app();
    for c in "xi please".chars() {
        app.now += 20;
        assert_eq!(press(&mut app, KeyCode::Char(c), KeyModifiers::NONE), None);
    }
    assert!(app.live.is_none());
    // An Enter in the middle opens it in NORMAL, and the rest acts on nothing.
    let mut app = self::app();
    let mut opened = 0;
    for code in "x\ninside".chars().map(|c| match c {
        '\n' => KeyCode::Enter,
        c => KeyCode::Char(c),
    }) {
        app.now += 20;
        match press(&mut app, code, KeyModifiers::NONE) {
            Some(Effect::View(_)) => opened += 1,
            None => {}
            other => panic!("{other:?}"),
        }
    }
    assert_eq!((opened, mode(&app)), (1, Some(ViewMode::Normal)));
}

/// An `i` that is dropped, as a letter of a word, was still for the agent: what
/// is typed slowly after it is no command, there or in NORMAL.
#[test]
fn a_slow_text_after_an_i_dropped_in_a_word_does_nothing() {
    let dropped = |app: &mut App| {
        for c in ['x', 'i'] {
            app.now += 100;
            let effect = press(app, KeyCode::Char(c), KeyModifiers::NONE);
            assert_eq!(effect, None, "{c}");
        }
        assert!(app.dropped_words().is_some());
    };
    let mut tree = app();
    pause(&mut tree);
    dropped(&mut tree);
    nothing_acts(&mut tree, "quit any 2, i would", "in the tree");

    let mut normal = reading(100, 30);
    pause(&mut normal);
    dropped(&mut normal);
    for c in "quit f ] i would".chars() {
        normal.now += 400;
        let effect = press(&mut normal, KeyCode::Char(c), KeyModifiers::NONE);
        assert_eq!(effect, None, "{c}");
        assert_eq!(mode(&normal), Some(ViewMode::Normal), "{c}");
    }
    // After a pause, `i` writes again.
    pause(&mut normal);
    press(&mut normal, KeyCode::Char('i'), KeyModifiers::NONE);
    assert_eq!(mode(&normal), Some(ViewMode::Insert));
}

#[test]
fn moves_just_before_enter_do_not_hold_the_i_after_it() {
    let mut app = app();
    for code in [
        KeyCode::Char('j'),
        KeyCode::Char('k'),
        KeyCode::Enter,
        KeyCode::Char('i'),
    ] {
        app.now += 60;
        press(&mut app, code, KeyModifiers::NONE);
    }
    assert_eq!(mode(&app), Some(ViewMode::Insert));
    assert_eq!(burst(&mut app, "hello", 60), "hello");
}

#[test]
fn the_rest_of_a_word_whose_q_closed_the_conversation_is_not_for_the_tree() {
    let mut app = reading(80, 24);
    pause(&mut app);
    assert_eq!(burst(&mut app, "quiet please, do it", 60), "");
    assert!(app.live.is_none());
    assert!(matches!(app.act.mode, crate::act::Mode::None));
    // On its own, the next key is the tree's.
    pause(&mut app);
    press(&mut app, KeyCode::Char('/'), KeyModifiers::NONE);
    assert!(app.filtering);
}

#[test]
fn a_paste_goes_to_the_agent_in_insert_only_and_is_said_otherwise() {
    let mut app = reading(80, 24);
    pause(&mut app);
    assert_eq!(app.paste("i quit"), None);
    assert_eq!(mode(&app), Some(ViewMode::Normal));
    assert!(screen(&mut app, 100, 30).contains("that paste went to nobody"));
    pause(&mut app);
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    assert_eq!(
        app.paste("i quit"),
        Some(Effect::Relay(Input::Paste("i quit".to_owned())))
    );
}

#[test]
fn what_was_typed_for_an_agent_never_reached_is_said_not_sent() {
    let unreachable = || Said::Update(Update::Unreachable("down".to_owned()));
    // Back in NORMAL when it ends: said, not shown.
    let mut app = app();
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    burst(&mut app, "hello", 50);
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    app.by_itself(|app| app.live_said(unreachable()));
    assert!(screen(&mut app, 100, 30).contains(NOT_SENT));
    // The same when there is nothing to view at all.
    let mut app = self::app();
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    burst(&mut app, "hello", 50);
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    app.by_itself(|app| app.live_said(instead()));
    assert!(screen(&mut app, 100, 30).contains(NOT_SENT));
    // Nothing was typed, or it went: nothing to say.
    let mut app = self::app();
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    app.by_itself(|app| app.live_said(unreachable()));
    assert!(!screen(&mut app, 100, 30).contains(NOT_SENT));
    let mut app = viewing(80, 24);
    burst(&mut app, "hello", 50);
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    app.by_itself(|app| app.live_said(unreachable()));
    assert!(!screen(&mut app, 100, 30).contains(NOT_SENT));
}

/// There is no view of the agent.
fn instead() -> Said {
    Said::Instead(Report {
        title: "view".to_owned(),
        lines: vec!["Not here.".to_owned(), String::new(), "Try p.".to_owned()],
    })
}

/// Every way an agent goes away under its conversation.
fn ends() -> [Said; 4] {
    [
        Said::Update(Update::Left("claude ended".to_owned())),
        Said::Update(Update::Gone("closed".to_owned())),
        Said::Update(Update::Unreachable("down".to_owned())),
        instead(),
    ]
}

/// The text kept in the window.
fn kept(app: &App) -> &str {
    app.live.as_ref().unwrap().text.text()
}

/// Nothing of volee's moved: the conversation is in front, in INSERT.
fn still_there(app: &App) {
    assert_eq!(mode(app), Some(ViewMode::Insert));
    assert!(app.live.as_ref().is_some_and(LiveView::bereft));
    assert!(app.asks.is_none() && app.overlay.is_none() && app.popup.is_none());
    assert!(app.uncovered(Shape::Tree));
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
}

const SENTENCE: &str = "quit\nrd n?] [i\nq";

#[test]
fn an_agent_that_goes_away_in_insert_leaves_no_letter_that_is_a_command() {
    for reached in [false, true] {
        for end in ends() {
            let said = format!("{end:?}, reached: {reached}");
            let elsewhere = matches!(end, Said::Instead(_));
            let mut app = if reached {
                viewing(80, 24)
            } else {
                let mut app = app();
                press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
                app
            };
            pause(&mut app);
            assert_eq!(burst(&mut app, "please ", 100), "please ");
            assert!(app.paste("a\r\nb ").is_some());
            app.by_itself(|app| app.live_said(end));
            // Slow or fast, and after any pause.
            for every in [20, 300, 4_000] {
                assert_eq!(burst(&mut app, SENTENCE, every), "", "{said}");
                still_there(&app);
                assert_eq!(app.paste("q\rr"), None);
                assert!(app.dropped_words().is_none(), "nothing is dropped: {said}");
            }
            // What waited is there, and what went is not claimed.
            let before = if reached { "" } else { "please a\nb " };
            let after = format!("{SENTENCE}q\nr").repeat(3);
            assert_eq!(kept(&app), format!("{before}{after}"), "{said}");
            let shown = screen(&mut app, 100, 30);
            assert_eq!(shown.contains("may be lost too"), reached, "{shown}");
            // Where there is no view, opening it again gives nothing.
            assert!(shown.contains("esc closes"), "{shown}");
            let again = shown.contains("then ↵ opens it again");
            assert_eq!(again, !elsewhere, "{shown}");
            // A screen that would come late gives the keys back to nobody.
            app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 24)))));
            still_there(&app);
        }
    }
}

#[test]
fn only_a_key_nobody_types_in_a_text_leaves_it() {
    let written = || {
        let mut app = viewing(80, 24);
        app.act.settings.back = "alt+x".to_owned();
        app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
        pause(&mut app);
        burst(&mut app, "so quit", 100);
        app
    };
    // The chords of an editor or of an agent do nothing, `ctrl+c` included.
    let mut app = written();
    for (code, held) in [
        (KeyCode::Char('c'), KeyModifiers::CONTROL),
        (KeyCode::Char('q'), KeyModifiers::CONTROL),
        (KeyCode::Char('d'), KeyModifiers::CONTROL),
        (KeyCode::Char('b'), KeyModifiers::ALT),
        (KeyCode::Left, KeyModifiers::NONE),
        (KeyCode::Up, KeyModifiers::NONE),
        (KeyCode::F(5), KeyModifiers::NONE),
    ] {
        pause(&mut app);
        assert_eq!(press(&mut app, code, held), None, "{code:?}");
        still_there(&app);
        assert_eq!(kept(&app), "so quit", "{code:?}");
    }
    press(&mut app, KeyCode::Backspace, KeyModifiers::NONE);
    press(&mut app, KeyCode::Enter, KeyModifiers::SHIFT);
    assert_eq!(kept(&app), "so qui\n");
    for (code, held) in [
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char('x'), KeyModifiers::ALT),
    ] {
        let mut app = written();
        app.now += 100;
        press(&mut app, code, held);
        assert!(app.live.is_none(), "{code:?} leaves at once");
        // The end of the sentence is still not for the tree.
        assert_eq!(burst(&mut app, "\nquit 2 r", 100), "");
        assert!(app.live.is_none() && app.uncovered(Shape::Tree));
        // And once the person stopped, it opens it again.
        pause(&mut app);
        assert!(matches!(
            press(&mut app, KeyCode::Enter, KeyModifiers::NONE),
            Some(Effect::View(session)) if session == "api-orders"
        ));
    }
}

#[test]
fn an_agent_that_goes_away_under_a_window_is_said_once_it_closes() {
    for (at, end) in ends().into_iter().enumerate() {
        let mut app = viewing(80, 24);
        let mut next = app.snapshot.clone();
        next.agents
            .iter_mut()
            .find(|agent| agent.session_id == "lead-shop")
            .unwrap()
            .state = Some(volee_core::state::AgentState::NeedsInput {
            request: volee_core::state::InputRequest::Question,
        });
        app.take(next);
        press(&mut app, KeyCode::F(2), KeyModifiers::NONE);
        assert!(app.asks.is_some());
        app.by_itself(|app| app.live_said(end));
        assert!(app.asks.is_some(), "the window is still used");
        pause(&mut app);
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.asks.is_none());
        // No letter opens it again: none is offered.
        let shown = screen(&mut app, 80, 24);
        let bottom = shown.lines().last().unwrap();
        assert!(bottom.contains("FOR YOU") && shown.contains("esc closes"));
        assert!(!bottom.contains(" n opens"), "{bottom}");
        // From the first letter, at once.
        assert_eq!(burst(&mut app, SENTENCE, 50), "");
        still_there(&app);
        assert_eq!(kept(&app), SENTENCE, "{at}");
        assert!(app.unheard.is_empty(), "its reason is in that window");
    }
}

#[test]
fn what_was_not_sent_is_in_sight_and_can_be_copied() {
    let long = "The orders are counted twice when the page is loaded again: \
                look at the total first, then quit the shop and tell me.\n\n    \
                let total = 2;\nand do it";
    for (columns, rows) in [(80, 24), (100, 30)] {
        let mut app = app();
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        burst(&mut app, "Hello. ", 50);
        app.paste(long);
        app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
        insta::assert_snapshot!(
            format!("unsent_{columns}x{rows}"),
            screen(&mut app, columns, rows)
        );
        // A drag over the whole window gives the text, in one piece.
        assert_eq!(copied(&mut app, columns, rows), format!("Hello. {long}"));
        // Full rows of characters made of several, too.
        let hearts = "❤️".repeat(50) + " a" + &"👩‍👩‍👧".repeat(40);
        app.paste(&format!("\n{hearts}"));
        let whole = format!("Hello. {long}\n{hearts}");
        assert_eq!(copied(&mut app, columns, rows), whole);
        // Nothing typed yet, and one that ran.
        let mut app = viewing(80, 24);
        let why = "The agent's process ended.".to_owned();
        app.by_itself(|app| app.live_said(Said::Update(Update::Left(why))));
        insta::assert_snapshot!(
            format!("unsent_nothing_{columns}x{rows}"),
            screen(&mut app, columns, rows)
        );
        // More than the window holds, and more than is kept.
        app.paste(&"one more line\n".repeat(40));
        insta::assert_snapshot!(
            format!("unsent_long_{columns}x{rows}"),
            screen(&mut app, columns, rows)
        );
        app.paste(&"x".repeat(30_000));
        let shown = screen(&mut app, columns, rows);
        assert!(
            shown.contains("Cut: only the first 20000 characters"),
            "{shown}"
        );
    }
}

/// What a drag over the text not sent copies.
fn copied(app: &mut App, columns: u16, rows: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, columns, rows));
    draw(app, &mut buffer);
    let row = |y: u16| -> String { (0..columns).map(|x| buffer[(x, y)].symbol()).collect() };
    let first = (0..rows).find(|y| row(*y).contains("Not sent,")).unwrap();
    let left = row(first)
        .split("Not sent,")
        .next()
        .unwrap()
        .chars()
        .count();
    let (left, first) = (u16::try_from(left).unwrap(), first + 1);
    let last = (first..rows)
        .find(|y| row(*y).contains("esc closes"))
        .unwrap()
        - 2;
    let mut select = crate::select::Select::default();
    select.show(&mut buffer, crate::select::map::taken());
    let mut act = |kind, column, row| {
        let mouse = MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        select.mouse(mouse, 0)
    };
    act(MouseEventKind::Down(MouseButton::Left), left, first);
    act(MouseEventKind::Drag(MouseButton::Left), columns - 1, last);
    match act(MouseEventKind::Up(MouseButton::Left), columns - 1, last) {
        crate::select::Act::Copy(text) => text,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_next_and_the_previous_agent_open_in_normal_with_nothing_left_for_them() {
    let mut app = viewing(80, 24);
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    let mut seen = Vec::new();
    assert!(app.with_a_screen().contains(&"api-orders".to_owned()));
    loop {
        pause(&mut app);
        let Some(Effect::View(next)) = press(&mut app, KeyCode::Char(']'), KeyModifiers::NONE)
        else {
            panic!("another agent opens");
        };
        assert_eq!(mode(&app), Some(ViewMode::Normal));
        assert_eq!(app.live.as_ref().unwrap().session, next);
        assert_eq!(app.selected.as_ref(), Some(&next));
        // What is typed at once is a word: not for the new one.
        assert_eq!(burst(&mut app, "in", 10), "");
        if next == "api-orders" {
            break;
        }
        seen.push(next);
        assert!(seen.len() < 50, "it comes back around");
    }
    assert!(seen.len() > 1);
    pause(&mut app);
    let back = press(&mut app, KeyCode::Char('['), KeyModifiers::NONE);
    assert_eq!(back, seen.pop().map(Effect::View));
}

#[test]
fn the_terminal_of_the_agent_has_the_size_of_what_is_shown() {
    for (width, height) in [(80, 24), (99, 40), (100, 30), (120, 29), (190, 50)] {
        for full in [false, true] {
            let mut app = viewing(80, 24);
            app.kept.full = full;
            let whole = Rect::new(0, 0, width, height);
            let room = super::draw::room(whole, full);
            let sized = frame(room.width, room.height);
            app.live_said(Said::Update(Update::Frame(Box::new(sized))));
            screen(&mut app, width, height);
            let view = app.live.as_ref().unwrap();
            assert_eq!(view.pane(), room, "all of it, nothing cut nor framed");
            let small = width < 100 || height < 30;
            assert_eq!(view.window.is_none(), full || small, "{width}x{height}");
            assert!(room.height == height - 2 || view.window.is_some());
        }
    }
}

/// The line that gives the keys of the conversation, and the one that says whose they
/// are: the border of its window and the last line, or the last line and its title.
fn foot(app: &mut App, width: u16, height: u16) -> (String, String) {
    let shown = screen(app, width, height);
    let row = |y: u16| shown.lines().nth(usize::from(y)).unwrap().to_owned();
    match app.live.as_ref().unwrap().window {
        Some(at) => (row(at.bottom() - 1), row(height - 1)),
        None => (row(height - 1), row(0)),
    }
}

const LONG: &str = "a-very-long-name-that-somebody-gave-to-the-agent-of-the-refunds-of-the-shop";

/// In NORMAL, on a small pane whose terminal kept some lines.
fn scrolls() -> App {
    let mut app = reading(60, 12);
    if let Some(frame) = app.live.as_mut().and_then(|view| view.frame.as_mut()) {
        frame.history = History::Kept {
            above: 40,
            below: 0,
        };
    }
    app
}

/// `app` with a long name for the agent in front.
fn renamed(mut app: App) -> App {
    LONG.clone_into(&mut app.live.as_mut().unwrap().name);
    app
}

/// The three lines that say where the person is, at three sizes, for `app`.
fn told(app: &App) -> String {
    let mut lines = Vec::new();
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let mut app = app.clone();
        let shown = screen(&mut app, width, height);
        let at = app.live.as_ref().unwrap().window;
        let edges = at.map_or([0, height - 2], |at| [at.y, at.bottom() - 1]);
        for y in edges.into_iter().chain([height - 1]) {
            lines.push(shown.lines().nth(usize::from(y)).unwrap().to_owned());
        }
    }
    lines.join("\n")
}

#[test]
fn a_conversation_says_its_keys_and_whose_they_are_at_every_size() {
    let all = [
        ("reading", told(&scrolls())),
        ("writing", told(&viewing(60, 12))),
        ("reading, a long name", told(&renamed(scrolls()))),
        ("writing, a long name", told(&renamed(viewing(60, 12)))),
    ]
    .map(|(what, lines)| format!("{what}\n{lines}"));
    insta::assert_snapshot!("foot", all.join("\n"));
}

#[test]
fn a_long_name_is_cut_and_never_a_key() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for full in [false, true] {
            let mut app = renamed(scrolls());
            app.kept.full = full;
            let (keys, last) = foot(&mut app, width, height);
            for key in ["i write", "esc back to volee", "? all keys"] {
                assert!(keys.contains(key), "{key}: {keys}");
            }
            assert!(last.contains("a-very-long"), "{last}");
            assert!(last.contains("your keys are volee's"), "{last}");
            let mut app = renamed(viewing(60, 12));
            app.kept.full = full;
            let (keys, last) = foot(&mut app, width, height);
            let out = "ctrl+q stop writing   esc goes to the agent   ctrl+q again closes";
            assert!(keys.contains(out), "{keys}");
            assert!(last.contains("every key goes to it"), "{last}");
        }
    }
}

#[test]
fn in_a_narrow_window_the_way_out_and_the_way_to_write_stay() {
    let shown = |width| foot(&mut scrolls(), width, 24).0;
    let order = ["d diff", "j k scroll back", "S settings", "? all keys"];
    let there = |line: &str| order.map(|key| line.contains(key));
    let mut before = [true; 4];
    for width in (42..=100).rev() {
        let line = shown(width);
        assert!(line.contains("i write"), "{width}: {line}");
        assert!(line.contains("esc back to volee"), "{width}: {line}");
        let now = there(&line);
        // One that left does not come back, and each leaves before the next one.
        assert!((0..4).all(|at| before[at] || !now[at]), "{width}: {line}");
        assert!((0..3).all(|at| !now[at] || now[at + 1]), "{width}: {line}");
        before = now;
    }
    // Everything at 100 columns, and the settings stay after the diff and the history.
    assert_eq!(there(&shown(100)), [true; 4]);
    let stays = |width| there(&shown(width)) == [false, false, true, true];
    assert!((42..=100).any(stays));
    assert_eq!(before, [false; 4]);
    // While the person writes: the way out, then that esc is none.
    let (out, esc, again) = ("ctrl+q stop writing", "esc interrupts", "again closes");
    for width in 34..=80 {
        let mut app = viewing(80, 24);
        app.snapshot.decisions.clear();
        for agent in &mut app.snapshot.agents {
            agent.state = Some(volee_core::state::AgentState::Working);
        }
        let line = foot(&mut app, width, 24).0;
        assert!(line.contains(out), "{width}: {line}");
        assert!(line.contains(esc) || !line.contains(again), "{line}");
        assert_eq!(line.contains(esc), width >= 59, "{width}: {line}");
    }
}

#[test]
fn an_answer_typed_in_the_screen_of_an_agent_goes_alone_and_the_way_back_sends_nothing() {
    for kind in ["Rex", "tmux", "tuios", "herdr", "volee"] {
        let mut app = app();
        if kind == "volee" {
            own_terminal(&mut app);
            app.live_said(Said::Own);
            press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        } else {
            press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
            app.live_said(Said::Found(kind));
        }
        app.live_said(Said::Update(Update::Frame(Box::new(frame(93, 25)))));
        let mut sent = Vec::new();
        for (code, held) in [
            (KeyCode::Down, KeyModifiers::NONE),
            (KeyCode::Enter, KeyModifiers::NONE),
            (KeyCode::Char('q'), KeyModifiers::CONTROL),
            (KeyCode::Char('q'), KeyModifiers::CONTROL),
        ] {
            app.now += 400;
            sent.extend(press(&mut app, code, held));
            screen(&mut app, 100, 30);
        }
        let answer = [
            key(Code::Down, false, false),
            key(Code::Enter, false, false),
        ];
        assert_eq!(sent, answer.map(Option::unwrap), "{kind}");
        assert!(app.live.is_none(), "{kind}: closed");
    }
}

#[test]
fn only_the_keys_that_do_something_are_on_the_border() {
    // An agent that changed nothing has no diff, and a program may keep no history.
    let mut app = reading(80, 24);
    for agent in &mut app.snapshot.agents {
        agent.changes = None;
    }
    if let Some(frame) = app.live.as_mut().and_then(|view| view.frame.as_mut()) {
        frame.history = History::None("it keeps none");
    }
    let keys = foot(&mut app, 190, 50).0;
    assert!(!keys.contains("diff") && !keys.contains("j k"), "{keys}");
    assert!(keys.contains("i write   S settings   esc back to volee   ? all keys"));
    // A window over the conversation has the keys.
    pause(&mut app);
    press(&mut app, KeyCode::Char('?'), KeyModifiers::NONE);
    let (keys, last) = foot(&mut app, 190, 50);
    assert!(!keys.contains("i write"), "{keys}");
    assert!(last.contains("a window over api-orders: it has your keys"));
    // Once it ended, the way out, and one more key where it does something.
    let mut app = reading(80, 24);
    app.live_said(Said::Update(Update::Gone("closed".into())));
    let (keys, last) = foot(&mut app, 80, 24);
    assert_eq!(keys.trim(), "GONE   esc back to volee");
    assert!(last.contains("nothing you type is sent · last screen"));
    let (keys, last) = foot(&mut app, 100, 30);
    assert!(keys.contains("═ esc back to volee ═"), "{keys}");
    assert!(last.contains("GONE   nothing you type is sent to api-orders"));
    let mut app = reading(80, 24);
    app.live_said(Said::Update(Update::Unreachable("down".into())));
    let keys = foot(&mut app, 80, 24).0;
    assert!(keys.contains("r try again   esc back to volee"), "{keys}");
    // Written to when it went: every letter is a text.
    let mut app = viewing(80, 24);
    app.live_said(Said::Update(Update::Gone("closed".into())));
    let keys = foot(&mut app, 80, 24).0;
    assert!(
        keys.ends_with("GONE   esc closes, then ↵ opens it again"),
        "{keys}"
    );
}

#[test]
fn a_screen_that_is_cut_says_which_key_shows_more_of_it_and_no_size() {
    let first = |app: &mut App, width, height| {
        let shown = screen(app, width, height);
        let y = app.live.as_ref().unwrap().window.map_or(0, |at| at.y);
        shown.lines().nth(usize::from(y)).unwrap().to_owned()
    };
    let words = "part of its screen · f shows more";
    let line = first(&mut reading(200, 50), 100, 30);
    assert!(line.contains(words), "{line}");
    // There, `f` is a letter for the agent.
    let line = first(&mut viewing(200, 50), 100, 30);
    let words = "part of its screen · ctrl+q f shows more";
    assert!(line.contains(words), "{line}");
    // With the whole screen, nothing shows more.
    for (width, height, full) in [(80, 24, false), (100, 30, true)] {
        let mut app = reading(200, 50);
        app.kept.full = full;
        let line = first(&mut app, width, height);
        let words = "part of its screen · no room for more";
        assert!(line.contains(words), "{line}");
        assert!(line.contains("api-orders"), "{line}");
    }
    // Said even beside a long name, which is cut for it.
    let line = first(&mut renamed(reading(200, 50)), 80, 24);
    assert!(line.contains("part of its screen"), "{line}");
    assert!(line.contains('…'), "{line}");
    // No size anywhere, whatever the pane is.
    for (columns, rows) in [(200, 50), (60, 12), (93, 25)] {
        for (width, height) in [(80, 24), (100, 30), (190, 50)] {
            let shown = screen(&mut reading(columns, rows), width, height);
            let size = format!("{columns}x{rows}");
            assert!(!shown.contains(&size), "{shown}");
        }
    }
}

#[test]
fn f_gives_the_whole_screen_and_it_is_remembered() {
    let mut app = reading(80, 24);
    screen(&mut app, 190, 50);
    assert!(app.live.as_ref().unwrap().window.is_some());
    pause(&mut app);
    press(&mut app, KeyCode::Char('f'), KeyModifiers::NONE);
    screen(&mut app, 190, 50);
    assert!(app.kept.full && app.live.as_ref().unwrap().window.is_none());
    app.live = None;
    pause(&mut app);
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    screen(&mut app, 190, 50);
    assert!(
        app.live.as_ref().unwrap().window.is_none(),
        "the next one too"
    );
}

#[test]
fn the_mode_is_told_by_a_label_a_color_and_the_cursor() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        // Boxed: two interfaces side by side are a large array on the stack.
        for (mut app, label, color, writes) in [
            (
                Box::new(reading(60, 12)),
                " NORMAL ",
                crate::theme::MAUVE,
                false,
            ),
            (
                Box::new(viewing(60, 12)),
                " INSERT ",
                crate::theme::GREEN,
                true,
            ),
        ] {
            let shown = screen(&mut app, width, height);
            let labels = shown.matches(label).count();
            assert_eq!(labels, if width == 80 { 2 } else { 1 }, "{shown}");
            let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
            draw(&mut app, &mut buffer);
            let view = app.live.as_ref().unwrap();
            assert_eq!(view.cursor.is_some(), writes);
            let at = view.window.map_or((width - 1, 0), |at| (at.x, at.y));
            assert_eq!(buffer[at].fg, color.into(), "the frame");
        }
    }
}

#[test]
fn a_wheel_turn_scrolls_in_both_modes_and_changes_neither() {
    #[allow(clippy::large_stack_arrays)] // Two screens, in a test.
    for mut app in [reading(80, 24), viewing(80, 24)] {
        let before = mode(&app);
        screen(&mut app, 100, 30);
        let pane = app.live.as_ref().unwrap().pane();
        let mut does = |kind| {
            app.mouse(MouseEvent {
                kind,
                column: pane.x + 4,
                row: pane.y + 3,
                modifiers: KeyModifiers::NONE,
            })
        };
        assert!(matches!(
            does(MouseEventKind::ScrollUp),
            Some(Effect::Relay(Input::Wheel { up: true, .. }))
        ));
        let left = MouseButton::Left;
        assert_eq!(does(MouseEventKind::Down(left)), None);
        assert_eq!(does(MouseEventKind::Up(left)), None);
        assert_eq!(mode(&app), before);
        // Where the terminal kept the lines, volee moves in them.
        let mut kept = frame(80, 24);
        kept.history = History::Kept {
            above: 90,
            below: 12,
        };
        app.live_said(Said::Update(Update::Frame(Box::new(kept))));
        let turned = app.mouse(MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: pane.x + 4,
            row: pane.y + 3,
            modifiers: KeyModifiers::NONE,
        });
        let scroll = Input::Scroll { up: true, lines: 3 };
        assert_eq!(turned, Some(Effect::Relay(scroll)));
        assert!(screen(&mut app, 100, 30).contains("12 lines below"));
    }
}

#[test]
fn j_k_and_their_like_move_in_the_history_or_say_why_not() {
    let with = |history| {
        let mut app = reading(80, 24);
        let mut frame = frame(80, 24);
        frame.history = history;
        app.live_said(Said::Update(Update::Frame(Box::new(frame))));
        screen(&mut app, 80, 26);
        pause(&mut app);
        app
    };
    let kept = History::Kept { above: 9, below: 0 };
    for history in [History::Program, kept] {
        for (code, held, up, lines) in [
            (KeyCode::Char('k'), KeyModifiers::NONE, true, 1),
            (KeyCode::Char('j'), KeyModifiers::NONE, false, 1),
            (KeyCode::Up, KeyModifiers::NONE, true, 1),
            (KeyCode::Char('u'), KeyModifiers::CONTROL, true, 12),
            (KeyCode::Char('d'), KeyModifiers::CONTROL, false, 12),
        ] {
            let mut app = with(history);
            let scroll = Input::Scroll { up, lines };
            // Held down, it goes on.
            for _ in 0..5 {
                app.now += 30;
                assert_eq!(
                    press(&mut app, code, held),
                    Some(Effect::Relay(scroll.clone()))
                );
            }
        }
    }
    let mut app = with(History::None("This program keeps no history."));
    assert_eq!(
        press(&mut app, KeyCode::Char('k'), KeyModifiers::NONE),
        None
    );
    assert!(screen(&mut app, 100, 30).contains("This program keeps no history."));
}

#[test]
fn help_and_the_diff_open_over_the_conversation_and_give_it_back() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let mut app = reading(width - 2, height - 4);
        pause(&mut app);
        press(&mut app, KeyCode::Char('?'), KeyModifiers::NONE);
        insta::assert_snapshot!(
            format!("help_{width}x{height}"),
            screen(&mut app, width, height)
        );
        // No key reaches the agent, nor quits.
        for code in [KeyCode::Char('j'), KeyCode::Char('q')] {
            pause(&mut app);
            assert_eq!(press(&mut app, code, KeyModifiers::NONE), None);
        }
        assert!(app.overlay.is_none());
        assert_eq!(mode(&app), Some(ViewMode::Normal));
    }
    let mut app = reading(80, 24);
    pause(&mut app);
    // Another one is selected meanwhile: the diff is of the one in front.
    app.selected = Some("lead-shop".to_owned());
    let effect = press(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    assert!(
        matches!(&effect, Some(Effect::Open(crate::act::Open::Diff { name, .. })) if name == "api-orders"),
        "{effect:?}"
    );
    assert_eq!(mode(&app), Some(ViewMode::Normal));
}

#[test]
fn a_word_that_starts_with_a_command_answers_nothing_in_what_it_opened() {
    let long = "no, i would not say yes to any of this, why do you ask, y y y yes".to_owned();
    for (every, birds) in [(1, false), (120, false), (240, false), (120, true)] {
        let mut app = reading(80, 24);
        app.selected = Some("lead-shop".to_owned());
        app.live = None;
        if birds {
            app.open_birds();
        } else {
            app.view_agent("lead-shop".to_owned(), ViewMode::Normal);
            app.live_said(Said::Own);
            app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 22)))));
        }
        assert!(!app.asks_waiting().is_empty(), "one waits in the fixture");
        pause(&mut app);
        for c in long.chars() {
            app.now += every;
            screen(&mut app, 100, 30);
            assert_eq!(
                press(&mut app, KeyCode::Char(c), KeyModifiers::NONE),
                None,
                "{c} every {every} ms"
            );
        }
        assert!(app.asks.is_some(), "only the first letter did something");
    }
    // `d` opens the diff, and nothing is typed in its tool.
    let mut app = reading(80, 24);
    pause(&mut app);
    let open = press(&mut app, KeyCode::Char('d'), KeyModifiers::NONE);
    assert!(matches!(open, Some(Effect::Open(_))));
    app.open_tool(crate::popup::Tool::for_tests());
    for c in "o it, do not discard".chars() {
        app.now += 100;
        assert_eq!(
            press(&mut app, KeyCode::Char(c), KeyModifiers::NONE),
            None,
            "{c}"
        );
    }
    pause(&mut app);
    assert!(matches!(
        press(&mut app, KeyCode::Char('q'), KeyModifiers::NONE),
        Some(Effect::ToTool(_))
    ));
}

#[test]
fn a_conversation_moved_to_another_session_takes_no_key_with_it() {
    let moved = |app: &mut App| {
        let to = app.move_the_view("api-orders", "api-orders-2");
        assert_eq!(to, Moved::Opens(Effect::View("api-orders-2".to_owned())));
        let view = app.live.as_ref().unwrap();
        assert_eq!(view.session, "api-orders-2");
        assert_eq!(view.name, "api-orders", "the same agent");
        assert_eq!(view.mode, ViewMode::Normal);
        assert_eq!(app.selected.as_deref(), Some("api-orders-2"));
    };
    // What is typed as it moves is neither sent nor a command.
    let mut app = reading(80, 24);
    pause(&mut app);
    moved(&mut app);
    assert_eq!(burst(&mut app, "quit, no d ] [ i", 100), "");
    assert_eq!(mode(&app), Some(ViewMode::Normal));
    assert_eq!(app.live.as_ref().unwrap().session, "api-orders-2");
    assert_eq!(app.paste("the end"), None);
    assert!(app.dropped_words().is_some(), "it is said");
    // After a pause, an `i` writes to the new one.
    pause(&mut app);
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    assert_eq!(mode(&app), Some(ViewMode::Insert));

    // What waited for the old one is lost with it, and that is said.
    let mut app = self::app();
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('x'), KeyModifiers::NONE);
    press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
    moved(&mut app);
    assert_eq!(app.note.as_deref(), Some(NOT_SENT));

    // Not the one in front, or none: nothing moves.
    let mut app = viewing(80, 24);
    assert_eq!(app.move_the_view("lead-shop", "other"), Moved::NotInFront);
    assert_eq!(app.live.as_ref().unwrap().session, "api-orders");
    app.live = None;
    assert_eq!(app.move_the_view("api-orders", "other"), Moved::NotInFront);
    assert!(app.live.is_none());
}

/// ADR 0063: the same agent, under another session.
#[test]
fn a_conversation_stays_the_agent_s_when_its_session_changes() {
    // In the same program after a `/clear`, in another one after the left arrow.
    for same in [true, false] {
        for insert in [true, false] {
            let mut app = if insert {
                viewing(80, 24)
            } else {
                reading(80, 24)
            };
            pause(&mut app);
            if insert {
                assert_eq!(burst(&mut app, "go ", 100), "go ");
            }
            let mut next = app.snapshot.clone();
            let agent = next
                .agents
                .iter_mut()
                .find(|a| a.session_id == "api-orders");
            let agent = agent.unwrap();
            agent.session_id = "api-orders-2".to_owned();
            agent.pid = Some(700);
            agent.earlier = vec![volee_proto::ui::Earlier {
                session: "api-orders".to_owned(),
                pid: Some(if same { 700 } else { 600 }),
            }];
            next.decisions
                .retain(|card| card.session_id != "api-orders");
            app.by_itself(|app| app.take(next));
            // Not a letter is held, and the view was not opened again.
            if insert {
                assert_eq!(burst(&mut app, "on", 100), "on");
            }
            let view = app.live.as_ref().unwrap();
            assert_eq!(view.session, "api-orders");
            assert!(view.on());
            assert_eq!(app.selected.as_deref(), Some("api-orders-2"));
            let shown = screen(&mut app, 100, 30);
            assert!(!shown.contains("◌ gone"), "{shown}");
            assert_eq!(shown.contains("◌ goes on elsewhere"), !same, "{shown}");
            let said = app.note.as_deref().unwrap_or_default();
            assert_eq!(said.contains("goes on in another terminal"), !same);
            // What it asks is not among those of the others, unless it is.
            let mut next = app.snapshot.clone();
            let agent = next
                .agents
                .iter_mut()
                .find(|a| a.session_id == "api-orders-2");
            agent.unwrap().state = Some(volee_core::state::AgentState::NeedsInput {
                request: volee_core::state::InputRequest::Question,
            });
            app.by_itself(|app| app.take(next));
            let mut asks = app.asks_waiting().into_iter();
            assert_eq!(asks.any(|ask| ask.is_of("api-orders-2")), !same);
        }
    }
}

/// The daemon lists `to` in place of `from`, in the program `pid`. `proven` is
/// whether it knows that it is the same agent, which ran in the program `was`.
fn goes_on(app: &mut App, from: &str, to: &str, pid: u32, proven: Option<u32>) {
    let mut next = app.snapshot.clone();
    next.decisions.retain(|card| card.session_id != from);
    let mut agents = next.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == from || a.session_id == to);
    let agent = agent.unwrap();
    agent.session_id = to.to_owned();
    agent.pid = Some(pid);
    let earlier = proven.map(|was| volee_proto::ui::Earlier {
        session: from.to_owned(),
        pid: Some(was),
    });
    agent.earlier = earlier.into_iter().collect();
    // It waits for nobody: the list has others to select first.
    agent.state = Some(volee_core::state::AgentState::Idle);
    agent.waits_for_person = None;
    app.by_itself(|app| app.take(next));
}

/// `/resume` brings back a session the agent had before a `/clear`.
#[test]
fn a_conversation_follows_its_agent_back_to_an_earlier_session() {
    for insert in [true, false] {
        let mut app = if insert {
            viewing(80, 24)
        } else {
            reading(80, 24)
        };
        pause(&mut app);
        let steps = [("api-orders", "second"), ("second", "api-orders")];
        for (from, to) in steps.into_iter().chain(steps) {
            // Listed a moment before the daemon can tell that it is the same.
            for proven in [None, Some(700)] {
                goes_on(&mut app, from, to, 700, proven);
                if insert {
                    assert_eq!(burst(&mut app, "ok", 100), "ok", "{from} {to}");
                }
            }
            let view = app.live.as_ref().unwrap();
            assert_eq!(view.agent_session(), to);
            assert!(view.on() && !view.went_elsewhere());
            assert_eq!(app.selected.as_deref(), Some(to));
            let shown = screen(&mut app, 100, 30);
            assert!(!shown.contains("◌ gone"), "{shown}");
        }
    }
    // Back from the background, where it went by the left arrow.
    let mut app = viewing(80, 24);
    pause(&mut app);
    goes_on(&mut app, "api-orders", "second", 800, Some(700));
    assert!(app.live.as_ref().unwrap().went_elsewhere());
    goes_on(&mut app, "second", "api-orders", 700, Some(800));
    let view = app.live.as_ref().unwrap();
    assert!(!view.went_elsewhere());
    assert_eq!(view.agent_session(), "api-orders");
}

#[test]
fn a_conversation_written_in_does_not_move_to_another_session() {
    let opening = || {
        let mut app = app();
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        app
    };
    #[allow(clippy::large_stack_arrays)] // Two screens, in a test.
    for (app, waited) in [(opening(), "so "), (viewing(80, 24), "")] {
        for ended in [false, true] {
            let mut app = app.clone();
            pause(&mut app);
            assert_eq!(burst(&mut app, "so ", 100), "so ");
            let gone = || Said::Update(Update::Gone("closed".to_owned()));
            if ended {
                app.by_itself(|app| app.live_said(gone()));
            }
            let mut next = app.snapshot.clone();
            let mut again = app.agent("api-orders").unwrap().clone();
            again.session_id = "api-orders-2".to_owned();
            next.agents.retain(|agent| agent.session_id != "api-orders");
            next.agents.push(again);
            let to = app.move_the_view("api-orders", "api-orders-2");
            assert_eq!(to, Moved::Written);
            app.by_itself(|app| app.take(next));
            // The old terminal ends, before or after.
            if !ended {
                app.by_itself(|app| app.live_said(gone()));
            }
            assert_eq!(burst(&mut app, SENTENCE, 4_000), "");
            assert_eq!(mode(&app), Some(ViewMode::Insert));
            assert_eq!(app.live.as_ref().unwrap().session, "api-orders");
            assert!(app.asks.is_none() && app.overlay.is_none());
            assert_eq!(kept(&app), format!("{waited}{SENTENCE}"));
            // The way to the new one is said, and is the one.
            let shown = screen(&mut app, 100, 30);
            assert!(
                shown.contains("esc closes, then ↵ opens it again"),
                "{shown}"
            );
            press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
            pause(&mut app);
            assert_eq!(
                press(&mut app, KeyCode::Enter, KeyModifiers::NONE),
                Some(Effect::View("api-orders-2".to_owned()))
            );
        }
    }
}

#[test]
fn what_is_typed_before_the_agent_is_reached_waits_for_it_or_is_said_lost() {
    let typed = || {
        let mut app = app();
        let mut early = Early::default();
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        for c in "yes".chars() {
            let sent = press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
            let Some(Effect::Relay(input)) = sent else {
                panic!("{sent:?}");
            };
            early.push(input);
            assert_eq!(early.ready(app.live.as_ref()), [], "not reached yet");
        }
        (app, early)
    };
    // Reached: all of it, in order, once.
    let (mut app, mut early) = typed();
    app.live_said(Said::Found("Rex"));
    app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 24)))));
    let sent: Vec<_> = early
        .ready(app.live.as_ref())
        .into_iter()
        .map(|input| Some(Effect::Relay(input)))
        .collect();
    let keys = ['y', 'e', 's'].map(|c| key(Code::Char(c), false, false));
    assert_eq!(sent, keys);
    assert_eq!(early.ready(app.live.as_ref()), []);
    assert_ne!(app.note.as_deref(), Some(NOT_SENT));
    // Left before: lost, and said, by the back key or by `q`.
    for (code, held) in [
        (KeyCode::Char('q'), KeyModifiers::CONTROL),
        (KeyCode::Char('q'), KeyModifiers::NONE),
        (KeyCode::Esc, KeyModifiers::NONE),
        (KeyCode::Char(']'), KeyModifiers::NONE),
    ] {
        let (mut app, mut early) = typed();
        press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
        assert_eq!(mode(&app), Some(ViewMode::Normal));
        pause(&mut app);
        let opened = press(&mut app, code, held);
        assert_eq!(app.note.as_deref(), Some(NOT_SENT), "{code:?}");
        if matches!(opened, Some(Effect::View(_))) {
            early.clear();
            app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 24)))));
        }
        assert_eq!(early.ready(app.live.as_ref()), [], "{code:?}");
    }
    // Never reached.
    let (mut app, mut early) = typed();
    app.live_said(Said::Update(Update::Unreachable("no".to_owned())));
    assert_eq!(early.ready(app.live.as_ref()), []);
    app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 24)))));
    assert_eq!(early.ready(app.live.as_ref()), [], "it does not come back");
}

#[test]
fn the_filter_of_the_list_hides_nobody_from_the_conversations() {
    let mut app = app();
    app.filter = "api-orders".into();
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    pause(&mut app);
    let opened = press(&mut app, KeyCode::Char(']'), KeyModifiers::NONE);
    let front = app.live.as_ref().unwrap().session.clone();
    assert_ne!(front, "api-orders");
    assert_eq!(opened, Some(Effect::View(front.clone())));
    // Closed, the list is on the one that was in front.
    pause(&mut app);
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert_eq!(app.selected.as_ref(), Some(&front));
    assert!(app.shown(app.agent(&front).unwrap()));
}

#[test]
fn an_i_that_opens_nothing_makes_no_command_of_what_follows() {
    // The daemon does not answer: no conversation can open.
    let mut app = app();
    app.connection = crate::app::Connection::Offline(NOW);
    assert_eq!(
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE),
        None
    );
    assert!(app.live.is_none());
    for c in "quit it, no d y m".chars() {
        app.now += 100;
        assert_eq!(
            press(&mut app, KeyCode::Char(c), KeyModifiers::NONE),
            None,
            "{c}"
        );
        assert!(app.live.is_none(), "{c}");
    }
    assert_eq!(app.act.mode, crate::act::Mode::None);
}

#[test]
fn no_conversation_is_left_for_one_that_cannot_open() {
    let mut app = reading(80, 24);
    app.connection = crate::app::Connection::Offline(NOW);
    pause(&mut app);
    assert_eq!(
        press(&mut app, KeyCode::Char(']'), KeyModifiers::NONE),
        None
    );
    let view = app.live.as_ref().unwrap();
    assert_eq!(view.session, "api-orders", "the same one, still there");
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
    assert!(app.overlay.is_some(), "why is said");
}

#[test]
fn what_waits_gives_the_conversation_back_in_the_mode_it_had() {
    for (insert, open) in [
        (false, KeyCode::Char('n')),
        (false, KeyCode::F(2)),
        (true, KeyCode::F(2)),
    ] {
        let mut app = app();
        app.selected = Some("lead-shop".to_owned());
        let kind = if insert {
            ViewMode::Insert
        } else {
            ViewMode::Normal
        };
        app.view_agent("lead-shop".to_owned(), kind);
        app.live_said(Said::Update(Update::Frame(Box::new(frame(80, 22)))));
        assert!(!app.asks_waiting().is_empty(), "one waits in the fixture");
        pause(&mut app);
        assert_eq!(press(&mut app, open, KeyModifiers::NONE), None);
        assert!(app.asks.is_some(), "{open:?}");
        pause(&mut app);
        let back = press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL);
        assert_eq!(back, None);
        assert!(app.asks.is_none());
        assert_eq!(mode(&app), Some(kind), "{open:?}");
    }
}

#[test]
fn a_word_typed_once_the_view_ended_does_one_thing_at_most() {
    // `r` tries again, and the `i` after it writes to nobody.
    let ended = |update| {
        let mut app = reading(80, 24);
        app.live_said(Said::Update(update));
        pause(&mut app);
        app
    };
    let mut app = ended(Update::Unreachable("down".to_owned()));
    let mut opened = 0;
    for c in "rien, quit it".chars() {
        app.now += 60;
        match press(&mut app, KeyCode::Char(c), KeyModifiers::NONE) {
            Some(Effect::View(_)) => opened += 1,
            None => {}
            other => panic!("{c}: {other:?}"),
        }
        assert_eq!(mode(&app), Some(ViewMode::Normal), "{c}");
    }
    assert_eq!(opened, 1);
    // In the middle of a word none of its keys acts.
    let mut app = ended(Update::Unreachable("down".to_owned()));
    assert_eq!(burst(&mut app, "so quit\nr", 60), "");
    assert!(app.live.is_some());
    // An Enter closes it, and what follows is not for the tree.
    let mut app = ended(Update::Gone("closed".to_owned()));
    assert_eq!(burst(&mut app, "\nquit, 2 of them", 60), "");
    assert!(app.live.is_none() && app.uncovered(Shape::Tree));
}

#[test]
fn a_terminal_of_volee_s_own_is_not_resized_to_the_size_it_starts_at() {
    let size = |columns, rows| volee_live::Size { columns, rows };
    let mut app = app();
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    app.live.as_mut().unwrap().started(size(95, 26));
    app.live_said(Said::Own);
    let view = app.live.as_mut().unwrap();
    assert_eq!(view.new_size(size(95, 26)), None, "it has it");
    assert_eq!(view.new_size(size(100, 28)), Some(size(100, 28)));
    assert_eq!(view.new_size(size(100, 28)), None, "told once");
    // A Rex pane was there before: it is told, and tmux never is.
    for (multiplexer, told) in [("Rex", Some(size(95, 26))), ("tmux", None), ("tuios", None)] {
        let mut app = self::app();
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        app.live.as_mut().unwrap().started(size(95, 26));
        app.live_said(Said::Found(multiplexer));
        let view = app.live.as_mut().unwrap();
        assert_eq!(view.new_size(size(95, 26)), told, "{multiplexer}");
    }
}

#[test]
fn what_is_typed_for_a_program_that_ends_without_a_screen_is_said_not_sent() {
    let mut app = app();
    let mut early = Early::default();
    press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
    app.live_said(Said::Own);
    for c in "hello".chars() {
        let sent = press(&mut app, KeyCode::Char(c), KeyModifiers::NONE);
        let Some(Effect::Relay(input)) = sent else {
            panic!("{sent:?}");
        };
        early.push(input);
        assert_eq!(early.ready(app.live.as_ref()), []);
    }
    let gone = Update::Gone("the program ended (exit status: 1)".to_owned());
    app.by_itself(|app| app.live_said(Said::Update(gone)));
    assert_eq!(early.ready(app.live.as_ref()), []);
    assert_eq!(kept(&app), "hello");
}

#[test]
fn what_is_typed_waits_until_the_program_shown_reads_its_terminal() {
    let shown = |waits| {
        let frame = Frame {
            waits,
            ..frame(95, 26)
        };
        Said::Update(Update::Frame(Box::new(frame)))
    };
    let typed = || {
        let (mut app, mut early) = (app(), Early::default());
        press(&mut app, KeyCode::Char('i'), KeyModifiers::NONE);
        app.live_said(Said::Own);
        app.live_said(shown(true));
        let sent = press(&mut app, KeyCode::Char('x'), KeyModifiers::NONE);
        let Some(Effect::Relay(input)) = sent else {
            panic!("{sent:?}");
        };
        early.push(input);
        let screen = screen(&mut app, 100, 30);
        assert!(
            screen.contains("opening api-orders: what you type waits"),
            "{screen}"
        );
        assert_eq!(early.ready(app.live.as_ref()), []);
        (app, early)
    };
    // It was only the reason why it ended.
    let (mut app, mut early) = typed();
    let gone = Update::Gone("the program ended (exit status: 1)".to_owned());
    app.by_itself(|app| app.live_said(Said::Update(gone)));
    assert!(app.live.as_ref().is_some_and(LiveView::unsent));
    assert_eq!(early.ready(app.live.as_ref()), []);
    assert_eq!(kept(&app), "x");
    // It reads now.
    let (mut app, mut early) = typed();
    app.live_said(shown(false));
    assert_eq!(early.ready(app.live.as_ref()).len(), 1);
}

/// `S` in NORMAL: the settings of the agent in front, whoever is selected under it.
#[test]
fn the_settings_of_an_agent_open_over_its_conversation() {
    use crate::act::Call;
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let mut app = reading(width, height);
        app.selected = Some("lead-shop".to_owned());
        pause(&mut app);
        let opened = press(&mut app, KeyCode::Char('S'), KeyModifiers::NONE);
        let read = Effect::Call(Call::Tuning("api-orders".to_owned()));
        assert_eq!(opened, Some(read.clone()));
        let shown = screen(&mut app, width, height);
        // A window of its own: its title is the agent, and no tab leads elsewhere.
        assert!(shown.contains("═ api-orders · settings ═"), "{shown}");
        assert!(!shown.contains("settings of volee"), "{shown}");
        assert!(!shown.contains("tab volee"), "{shown}");
        // What follows at once was written for something else.
        assert_eq!(burst(&mut app, "quit", 20), "");
        pause(&mut app);
        assert!(matches!(app.overlay, Some(Overlay::AgentSettings(_))));
        // Its own keys, none of the conversation.
        app.tuning_read("api-orders", Err("busy".to_owned()));
        let again = press(&mut app, KeyCode::Char('r'), KeyModifiers::NONE);
        assert_eq!(again, Some(read));
        // `q` closes it, and leaves neither the conversation nor volee.
        pause(&mut app);
        assert_eq!(
            press(&mut app, KeyCode::Char('q'), KeyModifiers::NONE),
            None
        );
        assert!(app.overlay.is_none());
        assert_eq!(mode(&app), Some(ViewMode::Normal));
        // The key that opened it closes it too.
        pause(&mut app);
        press(&mut app, KeyCode::Char('S'), KeyModifiers::NONE);
        pause(&mut app);
        assert!(matches!(app.overlay, Some(Overlay::AgentSettings(_))));
        press(&mut app, KeyCode::Char('S'), KeyModifiers::NONE);
        assert!(app.overlay.is_none());
        assert_eq!(mode(&app), Some(ViewMode::Normal));
    }
    // In INSERT both are letters of the text.
    let mut app = viewing(80, 24);
    assert_eq!(burst(&mut app, ",S", 1_000), ",S");
    assert!(app.overlay.is_none());
}

/// `,` in NORMAL is what it is everywhere: the settings of volee, never those of the
/// agent, and where they went is said behind `tab`, where 0.32 had them.
#[test]
fn the_comma_opens_the_settings_of_volee_over_a_conversation() {
    let mut app = reading(100, 30);
    app.snapshot.settings = crate::settings::invented();
    pause(&mut app);
    assert_eq!(
        press(&mut app, KeyCode::Char(','), KeyModifiers::NONE),
        None
    );
    assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("═ settings of volee ═"), "{shown}");
    assert!(!shown.contains("settings of api-orders"), "{shown}");
    pause(&mut app);
    press(&mut app, KeyCode::Tab, KeyModifiers::NONE);
    let shown = screen(&mut app, 100, 30);
    let moved = "The settings of an agent moved: esc, then S opens those of api-orders.";
    assert!(shown.contains(moved), "{shown}");
    assert!(matches!(app.overlay, Some(Overlay::Settings(_))));
    pause(&mut app);
    press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
    assert!(app.overlay.is_none());
    assert_eq!(mode(&app), Some(ViewMode::Normal));
}

/// The next snapshot, with `api-orders` in `session` at that point of a change.
fn changing(app: &App, session: &str, progress: Progress) -> Snapshot {
    use volee_proto::tune::{Change, Wanted};
    let mut next = app.snapshot.clone();
    let mut agents = next.agents.iter_mut();
    let agent = agents
        .find(|a| a.launch.as_deref() == Some("l-api"))
        .unwrap();
    session.clone_into(&mut agent.session_id);
    agent.change = Some(Change {
        wanted: Wanted::default(),
        by: None,
        asked_at: 1,
        since: 1,
        progress,
        doubt: None,
        gone: false,
    });
    next
}
fn back(session: &str) -> Progress {
    Progress::Back {
        session_id: session.to_owned(),
        model_to_confirm: false,
    }
}

fn failed(restored: bool) -> Progress {
    Progress::Failed {
        why: "refused".to_owned(),
        restored,
    }
}

fn launched(mut app: App) -> App {
    let mut next = app.snapshot.clone();
    let mut agents = next.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == "api-orders").unwrap();
    agent.launch = Some("l-api".to_owned());
    app.by_itself(|app| app.take(next));
    app
}

/// Its agent stopped for the change, its screen closed with it or not yet.
fn stopped(mut app: App, ended: bool) -> App {
    let next = changing(&app, "api-orders", Progress::Stopped);
    assert_eq!(app.by_itself(|app| app.take(next)), None);
    if ended {
        app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
    }
    app
}

/// ADR 0067: volee stops the agent in front and starts it again, in a copy or under
/// the same id.
#[test]
fn a_conversation_opens_again_when_its_agent_is_back_from_a_change() {
    for ended in [false, true] {
        for (to, over) in [
            ("api-orders", back("api-orders")),
            ("api-orders-2", back("api-orders-2")),
            ("api-orders", failed(true)),
        ] {
            let mut app = stopped(launched(reading(80, 24)), ended);
            let next = changing(&app, to, over.clone());
            let opened = app.by_itself(|app| app.take(next));
            assert_eq!(opened, Some(Effect::View(to.to_owned())), "{over:?}");
            assert_eq!(app.then, None);
            let view = app.live.as_ref().unwrap();
            assert!(view.phase == Phase::Opening && view.session == to);
            assert_eq!(mode(&app), Some(ViewMode::Normal));
            assert_eq!(app.selected.as_deref(), Some(to));
            assert_eq!(app.note, None, "it went to no other terminal");
            // Once: the next snapshot says the same.
            let next = app.snapshot.clone();
            assert_eq!(app.by_itself(|app| app.take(next)), None);

            // With the window of its settings over it, that is read again as well.
            let mut app = launched(reading(80, 24));
            pause(&mut app);
            press(&mut app, KeyCode::Char('S'), KeyModifiers::NONE);
            let mut app = stopped(app, ended);
            app.then = None;
            let next = changing(&app, to, over);
            let opened = app.by_itself(|app| app.take(next));
            assert_eq!(opened, Some(Effect::View(to.to_owned())));
            assert!(matches!(app.overlay, Some(Overlay::AgentSettings(_))));
            if to != "api-orders" {
                let read = crate::act::Call::Tuning(to.to_owned());
                assert_eq!(app.then, Some(Effect::Call(read)));
            }

            // Written in, it stays, and says the way to the agent.
            let mut app = stopped(launched(viewing(80, 24)), ended);
            assert_eq!(burst(&mut app, "so ", 100), if ended { "" } else { "so " });
            let next = changing(&app, to, back(to));
            assert_eq!(app.by_itself(|app| app.take(next)), None);
            if !ended {
                app.by_itself(|app| app.live_said(Said::Update(Update::Gone("closed".to_owned()))));
            }
            let shown = screen(&mut app, 100, 30);
            assert!(
                shown.contains("esc closes, then ↵ opens it again"),
                "{shown}"
            );
            press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
            pause(&mut app);
            assert_eq!(
                press(&mut app, KeyCode::Enter, KeyModifiers::NONE),
                Some(Effect::View(to.to_owned()))
            );
        }
    }
}

/// The session a copy was made of stays listed, stopped.
#[test]
fn the_session_the_agent_left_hides_its_copy_in_no_order() {
    for old_first in [true, false] {
        for change_stays in [true, false] {
            let mut app = stopped(launched(reading(80, 24)), true);
            let mut agents = app.snapshot.agents.iter();
            let old = agents.find(|a| a.session_id == "api-orders").unwrap();
            let mut old = old.clone();
            old.alive = false;
            if !change_stays {
                old.change = None;
            }
            let mut next = changing(&app, "api-orders-2", back("api-orders-2"));
            let at = if old_first { 0 } else { next.agents.len() };
            next.agents.insert(at, old);
            let opened = app.by_itself(|app| app.take(next));
            let copy = Some(Effect::View("api-orders-2".to_owned()));
            assert_eq!(opened, copy, "{old_first} {change_stays}");
            assert_eq!(app.selected.as_deref(), Some("api-orders-2"));
        }
    }
}

#[test]
fn no_conversation_opens_for_an_agent_that_did_not_come_back_or_was_left() {
    // One that does not run, or closed by the person: nothing opens.
    let mut app = stopped(launched(reading(80, 24)), true);
    let next = changing(&app, "api-orders", failed(false));
    assert_eq!(app.by_itself(|app| app.take(next)), None);
    let mut app = stopped(launched(reading(80, 24)), true);
    app.live = None;
    let next = changing(&app, "api-orders", back("api-orders"));
    assert_eq!(app.by_itself(|app| app.take(next)), None);
    assert!(app.live.is_none());
}

/// Every key goes to the diff: the last line gives none of the conversation's.
#[test]
fn under_a_diff_the_last_line_gives_the_keys_of_the_diff() {
    let compared = crate::act::diff::Compared {
        dir: "/code/shop".into(),
        base: "main".to_owned(),
        branch: Some("feat/orders".to_owned()),
        name: "api-orders".to_owned(),
    };
    for size in [(280, 84), (200, 56), (120, 40), (100, 30), (80, 24)] {
        let mut app = app();
        let mut machine = app.snapshot.clone();
        let mut other = machine.decisions[0].clone();
        "elsewhere".clone_into(&mut other.id);
        "web-checkout".clone_into(&mut other.session_id);
        machine.decisions.push(other);
        app.take(machine);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        app.live_said(Said::Found("Rex"));
        app.live_said(Said::Update(Update::Frame(Box::new(frame(size.0, size.1)))));
        let last = |app: &mut App| {
            let shown = screen(app, size.0, size.1);
            shown.lines().last().unwrap().to_owned()
        };
        let before = last(&mut app);
        assert!(before.contains("FOR YOU"), "{size:?}: {before}");
        assert!(app.watch.at.is_some(), "{size:?}");
        app.diff_asked(compared.clone(), crate::act::diff::Installed::default());
        assert!(app.popup.is_some());
        let line = last(&mut app);
        let covered = size.0 < 100;
        assert_eq!(line.contains("q closes it"), covered, "{size:?}: {line}");
        assert!(line.contains("every key goes to"), "{size:?}: {line}");
        for other in ["FOR YOU", "NORMAL", "writes to", "back", "opens"] {
            assert!(!line.contains(other), "{size:?}: {other}: {line}");
        }
        assert_eq!(app.watch.at, None, "{size:?}: nothing to click");
        if size == (100, 30) {
            insta::assert_snapshot!("live_diff_100x30", screen(&mut app, 100, 30));
        }
        app.popup = None;
        assert_eq!(last(&mut app), before, "{size:?}");
    }
}
