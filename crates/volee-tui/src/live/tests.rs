//! What the view shows and what keys do in it.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use volee_live::{Cell, Code, Frame, Input, Key, Update};

use super::{Said, Sight};
use crate::app::{App, Effect, Overlay, Report};
use crate::draw::draw;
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

fn viewing(columns: u16, rows: u16) -> App {
    let mut app = app();
    assert_eq!(
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE),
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
    assert!(screen(&mut app, 100, 30).contains("f12 back to volee"));
    press(&mut app, KeyCode::F(12), KeyModifiers::NONE);
    assert!(app.live.is_none());
    // Where the system leaves it, `ctrl+space` can still be chosen: some
    // terminals send it as a NUL.
    let mut app = viewing(80, 24);
    app.act.settings.back = "ctrl+space".to_owned();
    press(&mut app, KeyCode::Null, KeyModifiers::NONE);
    assert!(app.live.is_none());
}

#[test]
fn keys_typed_while_the_pane_is_found_are_not_lost() {
    let mut app = app();
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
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
    let turned = app.mouse(MouseEvent {
        kind: MouseEventKind::ScrollUp,
        column: 4,
        row: 1,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(
        turned,
        Some(Effect::Relay(Input::Wheel {
            up: true,
            column: 4,
            row: 22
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
    assert!(
        rex.live
            .as_ref()
            .is_some_and(super::LiveView::takes_the_size)
    );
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
        let mut app = viewing(80, 24);
        app.live_said(Said::Update(update));
        insta::assert_snapshot!(name, screen(&mut app, 100, 30));
        assert_eq!(
            press(&mut app, KeyCode::Char('a'), KeyModifiers::NONE),
            None
        );
        assert_eq!(app.paste("x"), None);
        press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
        assert!(app.live.is_none(), "{name}");
    }
}

#[test]
fn an_unreachable_multiplexer_can_be_tried_again() {
    let mut app = viewing(80, 24);
    app.live_said(Said::Update(Update::Unreachable("down".into())));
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
    // Keys go to the program, but the back key, which closes the view.
    assert_eq!(
        key_effect(&mut app, 'a'),
        key(Code::Char('a'), false, false)
    );
    assert_eq!(
        press(&mut app, KeyCode::Char('q'), KeyModifiers::CONTROL),
        None
    );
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
    press(&mut app, KeyCode::Enter, KeyModifiers::NONE);
    assert!(app.live.is_none());
}

/// The top line of the view of `name`, at three widths.
fn top_lines(name: &str, multiplexer: Option<&'static str>) -> String {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.take(crate::fixture::missions());
    app.live = Some(super::LiveView::own(name, name));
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
