//! What a person selects, over screens drawn for the test and over volee's.

use std::collections::BTreeMap;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Style;
use volee_config::MouseSettings;
use volee_live::{Cell, Update};

use super::desk::{self, Done, Way};
use super::text::checked;
use super::*;
use crate::app::App;
use crate::draw::{Frame, boxed, put, windows::wrap};
use crate::fixture::{NOW, snapshot};
use crate::live::Said;

const LEFT: MouseButton = MouseButton::Left;

fn event(kind: MouseEventKind, (column, row): (u16, u16)) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

/// Presses, drags and releases.
fn drag(select: &mut Select, from: (u16, u16), to: (u16, u16)) -> Act {
    select.tap = None;
    select.mouse(event(MouseEventKind::Down(LEFT), from), NOW);
    select.mouse(event(MouseEventKind::Drag(LEFT), to), NOW);
    select.mouse(event(MouseEventKind::Up(LEFT), to), NOW)
}

fn click(select: &mut Select, at: (u16, u16), now: i64) -> Act {
    select.mouse(event(MouseEventKind::Down(LEFT), at), now);
    select.mouse(event(MouseEventKind::Up(LEFT), at), now)
}

fn asked(select: &mut Select, at: (u16, u16)) -> Act {
    let mut down = event(MouseEventKind::Down(LEFT), at);
    down.modifiers = KeyModifiers::CONTROL;
    select.mouse(down, NOW);
    select.mouse(event(MouseEventKind::Up(LEFT), at), NOW)
}

fn copied(text: &str) -> Act {
    Act::Copy(text.to_owned())
}

/// Shows what `draw` writes; returns the screen as it ends up.
fn shown(select: &mut Select, draw: impl FnOnce(&mut Buffer)) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 12));
    map::clear();
    draw(&mut buffer);
    select.show(&mut buffer, map::taken());
    buffer
}

/// Two panels side by side, 20 columns each.
fn two(buffer: &mut Buffer, left: &[&str], right: &[&str]) {
    for (x, title, lines) in [(0, "left", left), (20, "right", right)] {
        let inside = boxed(buffer, Rect::new(x, 0, 20, 12), title, Frame::Plain);
        for (line, y) in lines.iter().zip(inside.y..) {
            put(buffer, inside.x + 1, y, 16, line, Style::new());
        }
    }
}

/// What is lit, row by row.
fn lit(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .filter(|x| buffer[(*x, y)].modifier.contains(Modifier::REVERSED))
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

#[test]
fn a_drag_stays_in_its_panel_without_the_frame_nor_the_blanks_at_the_end() {
    let mut select = Select::default();
    let draw = |buffer: &mut Buffer| two(buffer, &["one two", "", "  three"], &["other"; 5]);
    shown(&mut select, draw);
    // From « two » to far in the other panel.
    assert_eq!(
        drag(&mut select, (6, 1), (35, 3)),
        copied("two\n\n   three")
    );
    let screen = shown(&mut select, draw);
    assert_eq!(lit(&screen), ["two", "   three"]);
    // Backwards, and out by the top and by the left.
    assert_eq!(drag(&mut select, (4, 1), (0, 0)), copied(" one"));
    // A press on the frame itself selects nothing.
    assert_eq!(drag(&mut select, (0, 5), (5, 1)), Act::Kept);
    // The words in the frame are a line of their own.
    assert_eq!(drag(&mut select, (22, 0), (39, 5)), copied(" right"));
}

#[test]
fn a_click_is_the_one_it_was_and_two_take_the_word_three_the_line() {
    let mut select = Select::default();
    let draw = |buffer: &mut Buffer| two(buffer, &["see src/a_b.rs:12, ok"], &[]);
    shown(&mut select, draw);
    let down = event(MouseEventKind::Down(LEFT), (8, 1));
    assert_eq!(click(&mut select, (8, 1), NOW), Act::Pass(down));
    assert!(!select.any());
    shown(&mut select, draw);
    // Shortened by the panel: what is not on screen is not copied.
    assert_eq!(click(&mut select, (8, 1), NOW + 200), copied("src/a_b.rs"));
    assert_eq!(
        click(&mut select, (8, 1), NOW + 400),
        copied("see src/a_b.rs:…")
    );
}

#[test]
fn the_word_ends_before_the_punctuation_of_the_sentence() {
    let mut select = Select::default();
    shown(&mut select, |b| two(b, &["in feat/x, (é漢)"], &[]));
    for (at, word) in [((6, 1), "feat/x"), ((14, 1), "é漢"), ((16, 1), "é漢")] {
        select.tap = None;
        click(&mut select, at, NOW);
        assert_eq!(click(&mut select, at, NOW), copied(word), "{at:?}");
    }
    // Twice on a blank: the first click was the click, and that is all.
    select.tap = None;
    click(&mut select, (15, 8), NOW);
    assert_eq!(click(&mut select, (15, 8), NOW), Act::Kept);
    // Too slow for a double click.
    select.tap = None;
    click(&mut select, (6, 1), NOW);
    assert!(matches!(
        click(&mut select, (6, 1), NOW + 900),
        Act::Pass(_)
    ));
}

#[test]
fn a_drag_after_a_double_click_goes_by_words() {
    let mut select = Select::default();
    shown(&mut select, |b| two(b, &["one two three"], &[]));
    click(&mut select, (7, 1), NOW);
    select.mouse(event(MouseEventKind::Down(LEFT), (7, 1)), NOW + 100);
    select.mouse(event(MouseEventKind::Drag(LEFT), (12, 1)), NOW + 100);
    let up = event(MouseEventKind::Up(LEFT), (12, 1));
    assert_eq!(select.mouse(up, NOW + 200), copied("two three"));
    click(&mut select, (7, 1), NOW + 2_000);
    select.mouse(event(MouseEventKind::Down(LEFT), (7, 1)), NOW + 2_100);
    select.mouse(event(MouseEventKind::Drag(LEFT), (3, 1)), NOW + 2_100);
    let up = event(MouseEventKind::Up(LEFT), (3, 1));
    assert_eq!(select.mouse(up, NOW + 2_200), copied("one two"));
}

#[test]
fn a_wide_character_is_taken_whole_from_either_half() {
    let mut select = Select::default();
    let draw = |b: &mut Buffer| two(b, &["a漢字b"], &[]);
    shown(&mut select, draw);
    // `漢` is on columns 3 and 4, `字` on 5 and 6.
    assert_eq!(drag(&mut select, (4, 1), (5, 1)), copied("漢字"));
    let screen = shown(&mut select, draw);
    for x in 3..=6 {
        assert!(screen[(x, 1)].modifier.contains(Modifier::REVERSED), "{x}");
    }
    assert_eq!(drag(&mut select, (6, 1), (7, 1)), copied("字b"));
}

#[test]
fn a_text_the_panel_folded_comes_back_in_one_line() {
    let mut select = Select::default();
    let text = "a sentence cut at its spaces\nnext/0123456789abcdefghij/end";
    let lines = wrap(text, 16);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let screen = shown(&mut select, |b| two(b, &lines, &[]));
    // The marks are never written.
    assert!(
        screen
            .content()
            .iter()
            .all(|cell| !cell.symbol().contains([map::SPACE, map::CUT]))
    );
    assert_eq!(
        drag(&mut select, (1, 1), (18, 11)),
        copied(&format!(" {}", text.replace('\n', "\n ")))
    );
    // The whole line, from any of its rows, and a word through a cut.
    for (row, line) in [(1, 0), (2, 0), (3, 1), (4, 1)] {
        select.tap = None;
        click(&mut select, (3, row), NOW);
        click(&mut select, (3, row), NOW);
        let expected = text.lines().nth(line).unwrap();
        assert_eq!(click(&mut select, (3, row), NOW), copied(expected), "{row}");
    }
    select.tap = None;
    click(&mut select, (3, 4), NOW);
    assert_eq!(
        click(&mut select, (3, 4), NOW),
        copied("next/0123456789abcdefghij/end")
    );
}

#[test]
fn a_panel_that_moves_during_the_drag_is_held_still_and_the_rest_goes_on() {
    let mut select = Select::default();
    shown(&mut select, |b| two(b, &["first", "second"], &["10 s"]));
    select.mouse(event(MouseEventKind::Down(LEFT), (2, 1)), NOW);
    select.mouse(event(MouseEventKind::Drag(LEFT), (7, 2)), NOW);
    // Its lines went up by one meanwhile.
    let screen = shown(&mut select, |b| two(b, &["second", "third"], &["11 s"]));
    assert_eq!(lit(&screen), ["first", " second"]);
    assert_eq!(screen[(23, 1)].symbol(), "1");
    let up = event(MouseEventKind::Up(LEFT), (7, 2));
    assert_eq!(select.mouse(up, NOW), copied("first\n second"));
    // Released, it goes on, and what is lit is not something else.
    let screen = shown(&mut select, |b| two(b, &["second", "third"], &["11 s"]));
    assert_eq!(lit(&screen).len(), 0);
    assert_eq!(screen[(2, 1)].symbol(), "s");
}

#[test]
fn a_window_that_opens_during_the_drag_is_seen_and_not_selected() {
    let mut select = Select::default();
    shown(&mut select, |b| two(b, &["first", "second"], &[]));
    select.mouse(event(MouseEventKind::Down(LEFT), (2, 1)), NOW);
    select.mouse(event(MouseEventKind::Drag(LEFT), (7, 3)), NOW);
    let screen = shown(&mut select, |b| {
        two(b, &["first", "second"], &[]);
        let inside = boxed(b, Rect::new(4, 0, 30, 6), "for you", Frame::Waiting);
        put(
            b,
            inside.x,
            inside.y,
            20,
            "allow this?        ",
            Style::new(),
        );
    });
    assert_eq!(screen[(5, 1)].symbol(), "a");
    assert_eq!(lit(&screen), ["fi", " se"]);
    // A panel that is gone takes its selection with it.
    shown(&mut select, |b| {
        boxed(b, Rect::new(0, 0, 40, 12), "", Frame::Plain);
    });
    assert!(!select.any());
    let up = event(MouseEventKind::Up(LEFT), (7, 3));
    assert_eq!(select.mouse(up, NOW), Act::Kept);
}

#[test]
fn a_window_over_a_drawing_keeps_its_text() {
    let mut select = Select::default();
    let draw = |b: &mut Buffer| {
        put(b, 0, 0, 40, &"▀".repeat(40), Style::new());
        map::bare(b.area);
        map::mark(b.area);
        let inside = boxed(b, Rect::new(4, 2, 20, 4), "", Frame::Plain);
        put(b, inside.x, inside.y, 10, "a name", Style::new());
    };
    shown(&mut select, draw);
    assert_eq!(drag(&mut select, (0, 0), (39, 0)), Act::Kept);
    assert_eq!(drag(&mut select, (5, 3), (22, 3)), copied("a name"));
}

#[test]
fn a_key_ends_the_selection_and_acts_on_nothing_held_still() {
    let mut select = Select::default();
    let draw = |b: &mut Buffer| two(b, &["first"], &[]);
    shown(&mut select, draw);
    select.mouse(event(MouseEventKind::Down(LEFT), (2, 1)), NOW);
    assert!(select.typed(), "the key is dropped");
    let up = event(MouseEventKind::Up(LEFT), (4, 1));
    assert_eq!(select.mouse(up, NOW), Act::Kept);
    // Once released, a key goes on and what is lit goes out.
    drag(&mut select, (2, 1), (4, 1));
    assert_eq!(lit(&shown(&mut select, draw)), ["fir"]);
    assert!(!select.typed());
    assert_eq!(lit(&shown(&mut select, draw)).len(), 0);
}

#[test]
fn the_wheel_waits_and_a_lost_release_is_one() {
    let mut select = Select::default();
    shown(&mut select, |b| two(b, &["first"], &[]));
    select.mouse(event(MouseEventKind::Down(LEFT), (2, 1)), NOW);
    select.mouse(event(MouseEventKind::Drag(LEFT), (4, 1)), NOW);
    let wheel = event(MouseEventKind::ScrollUp, (4, 1));
    assert_eq!(select.mouse(wheel, NOW), Act::Kept);
    let moved = event(MouseEventKind::Moved, (30, 8));
    assert_eq!(select.mouse(moved, NOW), copied("fir"));
    assert_eq!(select.mouse(wheel, NOW), Act::Pass(wheel));
}

#[test]
fn an_address_opens_only_with_the_modifier_whole_and_plain() {
    let mut select = Select::default();
    let rows = [
        "(http://a.fr/b).",
        "HTTPS://b.fr/é",
        "file:///etc/x",
        "https://a@b.fr/",
        "https://раy.fr/",
        "http://c.fr/0123456789",
    ];
    shown(&mut select, |b| two(b, &rows, &[]));
    assert!(matches!(click(&mut select, (6, 1), NOW), Act::Pass(_)));
    let open = |address: &str| Act::Open(address.to_owned());
    assert_eq!(asked(&mut select, (6, 1)), open("http://a.fr/b"));
    assert_eq!(asked(&mut select, (6, 2)), open("https://b.fr/%C3%A9"));
    assert_eq!(asked(&mut select, (6, 3)), Act::Say("no web address here"));
    for row in [4, 5, 6] {
        let Act::Say(why) = asked(&mut select, (6, row)) else {
            panic!("row {row} was opened");
        };
        assert!(why.ends_with("not opened"), "{why}");
    }
    // The bracket around it is not a part of it.
    assert_eq!(asked(&mut select, (2, 1)), Act::Say("no web address here"));
}

#[test]
fn an_address_the_panel_folded_opens_whole() {
    let mut select = Select::default();
    let address = "https://example.com/a/long/path?x=1&y=2";
    let lines = wrap(address, 16);
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    shown(&mut select, |b| two(b, &lines, &[]));
    for row in 1..=3 {
        assert_eq!(
            asked(&mut select, (4, row)),
            Act::Open(address.to_owned()),
            "{row}"
        );
    }
}

#[test]
fn an_address_is_data_and_never_a_command() {
    for wrong in [
        "javascript:alert(1)",
        "ftp://a.fr/x",
        "https://",
        "https:///x",
        "http://a b.fr",
        "http://a.fr\\@b.fr/",
        "http://[::1]@b.fr",
        "--flag://a",
    ] {
        assert!(checked(wrong).is_err(), "{wrong}");
    }
    assert!(checked(&format!("http://a.fr/{}", "x".repeat(5_000))).is_err());
    assert_eq!(
        checked("http://a.fr/$(id);`x`|y\u{202e}\n").unwrap(),
        "http://a.fr/$(id);`x`|y%E2%80%AE%0A"
    );
    assert_eq!(checked("http://[::1]:80/").unwrap(), "http://[::1]:80/");
}

// ---- over volee's own screens -------------------------------------------------

fn app() -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(snapshot());
    app
}

fn drawn(select: &mut Select, app: &mut App, width: u16, height: u16) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
    select.show(&mut buffer, map::taken());
    buffer
}

#[test]
fn the_links_between_the_cards_are_a_drawing() {
    let mut app = app();
    let mut select = Select::default();
    let screen = drawn(&mut select, &mut app, 190, 50);
    let mut links = 0;
    for y in 0..50 {
        for x in 0..190 {
            if !["┈", "┊"].contains(&screen[(x, y)].symbol()) {
                continue;
            }
            links += 1;
            assert_eq!(drag(&mut select, (x, y), (x + 1, y)), Act::Kept);
            click(&mut select, (x, y), NOW);
            assert_eq!(click(&mut select, (x, y), NOW), Act::Kept, "{x},{y}");
        }
    }
    assert!(links > 10, "{links}");
}

/// In every view and size, whatever is dragged over: no frame, and the panel
/// is never left.
#[test]
fn no_view_gives_its_frames() {
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        for view in '1'..='5' {
            let mut app = app();
            app.key(KeyEvent::new(KeyCode::Char(view), KeyModifiers::NONE));
            let mut select = Select::default();
            drawn(&mut select, &mut app, width, height);
            let mut any = 0;
            for y in (0..height).step_by(3) {
                for x in (0..width).step_by(7) {
                    if let Act::Copy(text) = drag(&mut select, (x, y), (width - 1, height - 1)) {
                        any += 1;
                        assert!(
                            !text.contains(['╮', '╯', '┃', '┓', '┛']),
                            "{view} {width}x{height} at {x},{y}:\n{text}"
                        );
                    }
                }
            }
            assert!(any > 5, "{view} {width}x{height}: {any}");
        }
    }
}

/// A pane showing `rows`, of `columns` columns.
fn pane(columns: u16, rows: &[&str], mouse: bool, wrapped: Vec<u16>) -> Said {
    let mut cells = Vec::new();
    for row in rows {
        let mut row = row.chars();
        cells.extend((0..columns).map(|_| Cell {
            text: row.next().unwrap_or(' ').to_string(),
            ..Cell::default()
        }));
    }
    Said::Update(Update::Frame(Box::new(volee_live::Frame {
        columns,
        rows: u16::try_from(rows.len()).unwrap(),
        cells,
        mouse,
        wrapped,
        ..volee_live::Frame::default()
    })))
}

#[test]
fn the_screen_of_an_agent_is_a_panel_and_its_wrapped_lines_are_one() {
    let mut app = app();
    app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert);
    app.live_said(Said::Own);
    let full = "x".repeat(79) + " ";
    let mut rows = vec![""; 22];
    rows[0] = "said";
    rows[2] = &full;
    rows[3] = "https://a.fr/b";
    app.live_said(pane(80, &rows, false, vec![2]));
    let mut select = Select::default();
    let screen = drawn(&mut select, &mut app, 80, 24);
    let last = |buffer: &Buffer| -> String { (0..80).map(|x| buffer[(x, 23)].symbol()).collect() };
    assert!(!last(&screen).contains("drag selects"));
    // The blank at the end of a row the terminal wrapped is the text's.
    let whole = format!("said\n\n{full}https://a.fr/b");
    assert_eq!(drag(&mut select, (0, 1), (79, 23)), copied(&whole));
    // A program that reads the mouse changes nothing, and volee says so.
    app.live_said(pane(80, &rows, true, Vec::new()));
    assert!(last(&drawn(&mut select, &mut app, 80, 24)).contains("FOR YOU"));
    app.snapshot.decisions.clear();
    for agent in &mut app.snapshot.agents {
        agent.state = None;
    }
    let bottom = last(&drawn(&mut select, &mut app, 80, 24));
    assert!(bottom.contains("drag selects"), "{bottom}");
    assert_eq!(drag(&mut select, (0, 1), (3, 1)), copied("said"));
    assert_eq!(
        asked(&mut select, (3, 4)),
        Act::Open("https://a.fr/b".into())
    );
}

#[test]
fn what_volee_writes_over_a_cut_pane_is_not_the_agents() {
    let mut app = app();
    app.view_agent("lead-shop".to_owned(), crate::live::ViewMode::Insert);
    app.live_said(Said::Found("tmux"));
    let long = "https://a.fr/".to_owned() + &"y".repeat(200);
    let mut rows = vec![""; 40];
    rows[0] = &long;
    rows[39] = "end";
    app.live_said(pane(200, &rows, false, Vec::new()));
    let mut select = Select::default();
    let screen = drawn(&mut select, &mut app, 80, 24);
    assert_eq!(screen[(0, 2)].symbol(), "⋯");
    let Act::Copy(text) = drag(&mut select, (0, 1), (79, 22)) else {
        panic!("nothing was selected");
    };
    assert_eq!(text, format!("{}\n\nend", &long[..79]));
    let why = Act::Say("this address may be cut at the edge: not opened");
    assert_eq!(asked(&mut select, (3, 1)), why);
}

// ---- the clipboard ------------------------------------------------------------

fn env(names: &[&str]) -> BTreeMap<String, String> {
    names
        .iter()
        .map(|name| ((*name).to_owned(), "x".to_owned()))
        .collect()
}

#[test]
fn the_system_clipboard_comes_first_and_the_terminals_far_from_it() {
    let program = |argv: &[&str]| Way::Program(argv.iter().map(|w| (*w).to_owned()).collect());
    let xclip = ["xclip", "-selection", "clipboard"];
    for (names, there, expected) in [
        (&[][..], &["pbcopy"][..], program(&["pbcopy"])),
        (&["TMUX"], &["pbcopy"], program(&["pbcopy"])),
        (&["SSH_TTY"], &["pbcopy"], Way::Terminal),
        (&["SSH_CONNECTION", "TMUX"], &["pbcopy"], Way::Tmux),
        (&["DISPLAY"], &["xclip", "xsel"], program(&xclip)),
        (
            &["DISPLAY", "WAYLAND_DISPLAY"],
            &["wl-copy", "xclip"],
            program(&["wl-copy"]),
        ),
        // A program that has no screen to reach is no way.
        (&[], &["wl-copy", "xclip"], Way::Terminal),
        (&[], &[], Way::Terminal),
    ] {
        let env = env(names);
        let far = desk::remote(&env, None);
        let way = desk::way(None, &env, far, &|name| there.contains(&name));
        assert_eq!(way, Ok(expected), "{names:?} {there:?}");
    }
    // tmux knows its last client better than the pane knows its birth.
    assert!(!desk::remote(&env(&["SSH_TTY"]), Some(false)));
    assert!(desk::remote(&env(&[]), Some(true)));
    // What the person chose is used, near or far.
    let chosen = |command| desk::way(Some(command), &env(&["SSH_TTY"]), true, &|_| true);
    assert_eq!(chosen("my copy"), Ok(program(&["my", "copy"])));
    assert_eq!(chosen("terminal"), Ok(Way::Terminal));
}

#[test]
fn the_terminal_gets_the_text_in_base64() {
    for (text, coded) in [
        ("", ""),
        ("a", "YQ=="),
        ("ab", "YWI="),
        ("abc", "YWJj"),
        ("é漢\n", "w6nmvKIK"),
    ] {
        assert_eq!(desk::sequence(text), format!("\x1b]52;c;{coded}\x07"));
    }
}

#[test]
fn a_command_gets_the_text_or_the_address_and_no_shell_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("got");
    let settings = |program: &str| MouseSettings {
        copy: Some(format!("{program} {}", file.display())),
        open: Some(format!("{program} -a {}", file.display())),
    };
    let text = "$(id) `x` 'é'\n漢";
    let done = desk::copy(&settings("tee"), &env(&[]), text);
    assert_eq!(done, Done::Said("copied".to_owned()));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    // `tee -a <file> <address>` would write a file of that name: `false`
    // says enough, with what the person reads.
    let done = desk::open(&settings("false"), &env(&[]), "http://a.fr");
    let Done::Said(said) = done else {
        panic!("{done:?}")
    };
    assert!(said.starts_with("not opened: false failed"), "{said}");
    let missing = MouseSettings {
        copy: Some("volee-no-such-program".to_owned()),
        open: None,
    };
    let Done::Said(said) = desk::copy(&missing, &env(&[]), "x") else {
        panic!("written")
    };
    assert!(said.starts_with("not copied: cannot run"), "{said}");
    // Far from the browser, the address is copied instead.
    let far = MouseSettings {
        open: None,
        ..settings("tee")
    };
    let Done::Said(said) = desk::open(&far, &env(&["SSH_TTY"]), "http://a.fr/") else {
        panic!("written")
    };
    assert!(said.contains("another machine: address copied"), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "http://a.fr/");
}
