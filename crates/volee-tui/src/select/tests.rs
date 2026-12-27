//! What a person selects, over screens drawn for the test and over volee's.

use std::borrow::Cow;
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

/// A click on an address, some time after the last one.
fn asked(select: &mut Select, at: (u16, u16)) -> Act {
    select.tap = None;
    asked_again(select, at)
}

fn asked_again(select: &mut Select, at: (u16, u16)) -> Act {
    asked_at(select, at, NOW)
}

fn asked_at(select: &mut Select, at: (u16, u16), now: i64) -> Act {
    let mut down = event(MouseEventKind::Down(LEFT), at);
    down.modifiers = KeyModifiers::CONTROL;
    select.mouse(down, now);
    select.mouse(event(MouseEventKind::Up(LEFT), at), now)
}

/// What the first click on an address over several rows says.
fn offered(address: &str) -> Act {
    Act::Say(format!("the same click again opens all that is lit: {address}").into())
}

fn say(why: &'static str) -> Act {
    Act::Say(why.into())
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
        let second = click(&mut select, at, NOW + 100);
        assert_eq!(second, copied(word), "{at:?}");
    }
    // Twice on a blank: the first click was the click, and that is all.
    select.tap = None;
    click(&mut select, (15, 8), NOW);
    assert_eq!(click(&mut select, (15, 8), NOW + 100), Act::Kept);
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
        click(&mut select, (3, row), NOW + 100);
        let expected = text.lines().nth(line).unwrap();
        assert_eq!(
            click(&mut select, (3, row), NOW + 200),
            copied(expected),
            "{row}"
        );
    }
    select.tap = None;
    click(&mut select, (3, 4), NOW);
    assert_eq!(
        click(&mut select, (3, 4), NOW + 100),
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
    assert_eq!(asked(&mut select, (6, 3)), say("no web address here"));
    for row in [4, 5, 6] {
        let Act::Say(why) = asked(&mut select, (6, row)) else {
            panic!("row {row} was opened");
        };
        assert!(why.ends_with("not opened"), "{why}");
    }
    // The bracket around it is not a part of it.
    assert_eq!(asked(&mut select, (2, 1)), say("no web address here"));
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

/// One panel of 40 columns holding what a program printed.
fn printed(buffer: &mut Buffer, rows: &[&str]) {
    map::screen(buffer.area, 40);
    for (row, y) in rows.iter().zip(0..) {
        put(buffer, 0, y, 40, row, Style::new());
    }
}

const SPLIT: Act = Act::Say(Cow::Borrowed(
    "this address may go on on another row: not opened",
));

/// What a program that indents by 2 and keeps a margin does to an address.
const BROKEN: [&str; 3] = [
    "● See https://example.com/a/long/pat",
    "  h/that/goes/on/and/on/for/ever/and",
    "  /ever?x=1 for more.",
];
const WHOLE: &str = "https://example.com/a/long/path/that/goes/on/and/on/for/ever/and/ever?x=1";

#[test]
fn an_address_the_program_broke_is_never_opened_in_part() {
    let mut select = Select::default();
    shown(&mut select, |b| printed(b, &BROKEN));
    for at in [(10, 0), (5, 1), (4, 2)] {
        assert_eq!(asked(&mut select, at), offered(WHOLE), "{at:?}");
    }
    assert_eq!(asked(&mut select, (13, 2)), say("no web address here"));
    // Cut after a full stop, which would end a sentence.
    let rows = ["  https://example.com/a/long/index.", "  html"];
    shown(&mut select, |b| printed(b, &rows));
    let whole = offered("https://example.com/a/long/index.html");
    assert_eq!(asked(&mut select, (6, 0)), whole);
    // In a box.
    let rows = ["│ https://a.fr/01234 │ x │", "│ 567                │   │"];
    shown(&mut select, |b| printed(b, &rows));
    assert_eq!(asked(&mut select, (6, 0)), offered("https://a.fr/01234567"));
    assert_eq!(asked(&mut select, (3, 1)), offered("https://a.fr/01234567"));
    // In a column of a table with no box, where a program breaks at a dash:
    // both words of the row under it could be the rest.
    let rows = ["one  https://a.fr/some-  three", "two  thing-long"];
    shown(&mut select, |b| printed(b, &rows));
    assert_eq!(asked(&mut select, (8, 0)), SPLIT);
    // On the last row in sight, against the margin.
    let mut rows = vec![""; 12];
    rows[11] = "  https://example.com/a/long/path/of/";
    shown(&mut select, |b| printed(b, &rows));
    assert_eq!(asked(&mut select, (6, 11)), SPLIT);
}

#[test]
fn a_second_click_opens_the_rows_that_were_lit() {
    let mut select = Select::default();
    let open = Act::Open(WHOLE.into());
    shown(&mut select, |b| printed(b, &BROKEN));
    assert_eq!(asked_at(&mut select, (10, 0), NOW), offered(WHOLE));
    // All of it is lit, and nothing else.
    let screen = shown(&mut select, |b| printed(b, &BROKEN));
    let rows = [&BROKEN[0]["● See ".len()..], &BROKEN[1][2..], "/ever?x=1"];
    assert_eq!(lit(&screen), rows);
    assert_eq!(asked_at(&mut select, (10, 0), NOW + 1_000), open);
    // That was for once.
    assert_eq!(
        asked_at(&mut select, (10, 0), NOW + 2_000),
        offered(WHOLE)
    );
    // From one of the rows under the first, with a hand that trembles.
    assert_eq!(asked_at(&mut select, (4, 2), NOW + 10_000), offered(WHOLE));
    assert_eq!(asked_at(&mut select, (5, 2), NOW + 11_000), open);
}

#[test]
fn a_bounce_or_a_double_click_is_not_the_second_click() {
    let mut select = Select::default();
    shown(&mut select, |b| printed(b, &BROKEN));
    let mut at = |after: i64| asked_at(&mut select, (10, 0), NOW + after);
    assert_eq!(at(0), offered(WHOLE));
    // The contact of the button: it neither opens nor takes back the offer.
    assert_eq!(at(20), Act::Kept);
    // Nobody read it yet.
    assert_eq!(at(300), offered(WHOLE));
    assert_eq!(at(1_000), Act::Open(WHOLE.into()));
    // And after a while it is said again.
    assert_eq!(at(10_000), offered(WHOLE));
    assert_eq!(at(16_000), offered(WHOLE));
    // A bounce of the first click, then the second one.
    assert_eq!(at(16_010), Act::Kept);
    assert_eq!(at(17_000), Act::Open(WHOLE.into()));
}

#[test]
fn what_changes_between_the_two_clicks_cancels_the_first() {
    let first = |select: &mut Select| {
        shown(select, |b| printed(b, &BROKEN));
        select.tap = None;
        assert_eq!(asked_at(select, (10, 0), NOW), offered(WHOLE));
    };
    let mut select = Select::default();
    // Another place, on the same address.
    first(&mut select);
    assert_eq!(asked_at(&mut select, (5, 1), NOW + 1_000), offered(WHOLE));
    // Something else elsewhere changes nothing.
    first(&mut select);
    let rows = [BROKEN[0], BROKEN[1], BROKEN[2], "", "more"];
    shown(&mut select, |b| printed(b, &rows));
    let second = asked_at(&mut select, (10, 0), NOW + 1_000);
    assert_eq!(second, Act::Open(WHOLE.into()));
    // One letter of what was lit, even when it came back since.
    let other = [BROKEN[0], BROKEN[1], "  /ever?x=2 for more."];
    first(&mut select);
    shown(&mut select, |b| printed(b, &other));
    let second = asked_at(&mut select, (10, 0), NOW + 1_000);
    assert_eq!(second, offered(&WHOLE.replace("x=1", "x=2")));
    first(&mut select);
    shown(&mut select, |b| printed(b, &other));
    shown(&mut select, |b| printed(b, &BROKEN));
    let second = asked_at(&mut select, (10, 0), NOW + 1_000);
    assert_eq!(second, offered(WHOLE));
    // A key, a plain click, the wheel, another size.
    let turn = event(MouseEventKind::ScrollUp, (10, 0));
    let cancels: [&dyn Fn(&mut Select); 4] = [
        &|select| assert!(!select.typed()),
        &|select| {
            click(select, (30, 8), NOW + 500);
        },
        &|select| assert_eq!(select.mouse(turn, NOW + 500), Act::Pass(turn)),
        &|select| {
            select.resized();
            shown(select, |b| printed(b, &BROKEN));
        },
    ];
    for (which, cancel) in cancels.iter().enumerate() {
        first(&mut select);
        cancel(&mut select);
        let second = asked_at(&mut select, (10, 0), NOW + 1_000);
        assert_eq!(second, offered(WHOLE), "{which}");
    }
}

#[test]
fn rows_that_read_together_in_two_ways_are_not_offered() {
    let mut select = Select::default();
    let mut none = |rows: &[&str], at: (u16, u16)| {
        shown(&mut select, |b| printed(b, rows));
        assert_eq!(asked(&mut select, at), SPLIT, "{rows:?}");
    };
    // The second row stops near the margin: it may end the address or not.
    let rows = [BROKEN[0], "  h/that/goes/on/and/on/for/ever/a", "  nd/more"];
    none(&rows, (10, 0));
    none(&rows, (5, 1));
    // Two addresses that the same text could end.
    let rows = ["https://a.fr/one/  https://a.fr/two/x", "rest"];
    none(&rows, (3, 0));
    none(&rows, (25, 0));
    none(&rows, (1, 1));
    // What is under it is an address of its own.
    let rows = [
        "https://example.com/a/long/path/to-b",
        "https://example.com/other",
    ];
    none(&rows, (10, 0));
}

#[test]
fn rows_read_together_are_checked_like_any_address() {
    let mut select = Select::default();
    // A name before the host, cut in the middle.
    let rows = ["  https://example.com.a.long.host.na", "  me@b.fr/x"];
    shown(&mut select, |b| printed(b, &rows));
    let refused = say("this address hides a name before its host: not opened");
    for now in [NOW, NOW + 1_000] {
        assert_eq!(asked_at(&mut select, (10, 0), now), refused);
    }
    // The program says where a part of it leads: that is no offer of volee's.
    shown(&mut select, |b| {
        printed(b, &BROKEN);
        for x in 2..11 {
            map::link(x, 2, &"https://b.fr/".into());
        }
    });
    assert_eq!(asked(&mut select, (10, 0)), SPLIT);
}

#[test]
fn an_address_with_room_after_it_is_whole() {
    let mut select = Select::default();
    let rows = [
        "- https://a.fr/one",
        "- https://a.fr/two",
        "  https://example.com/a/long/path/to-b",
        "",
        "  https://a.fr/three, then a text that",
        "  goes on. https://a.fr/four",
        "│ https://a.fr/five          │ x │",
        "│ a word                     │   │",
    ];
    shown(&mut select, |b| printed(b, &rows));
    for (row, end) in [
        (0, "a.fr/one"),
        (1, "a.fr/two"),
        (2, "example.com/a/long/path/to-b"),
        (4, "a.fr/three"),
        (6, "a.fr/five"),
    ] {
        let open = Act::Open(format!("https://{end}"));
        assert_eq!(asked(&mut select, (8, row)), open, "{row}");
    }
    let four = Act::Open("https://a.fr/four".into());
    assert_eq!(asked(&mut select, (15, 5)), four);
}

#[test]
fn an_address_broken_over_rows_opens_when_the_program_says_it_is_one() {
    let rows = [
        "● See https://example.com/a/long/pat",
        "  h/that/goes/on for more, or this page",
    ];
    let link = |target: &str| {
        for x in 6..36 {
            map::link(x, 0, &target.into());
        }
        for x in 2..16 {
            map::link(x, 1, &target.into());
        }
    };
    let whole = "https://example.com/a/long/path/that/goes/on";
    let mut select = Select::default();
    shown(&mut select, |b| {
        printed(b, &rows);
        link(whole);
        for x in 30..39 {
            map::link(x, 1, &"https://b.fr/".into());
        }
    });
    let open = Act::Open(whole.into());
    assert_eq!(asked(&mut select, (10, 0)), open);
    assert_eq!(asked(&mut select, (4, 1)), open);
    // A text that is not an address: where it leads is said, nothing opens.
    let leads = say("it leads to https://b.fr/: not opened");
    assert_eq!(asked(&mut select, (33, 1)), leads);
    // Another host than the one that is read.
    let other = "https://exarnple.com/a/long/path/that/goes/on";
    shown(&mut select, |b| {
        printed(b, &rows);
        link(other);
    });
    let leads = Act::Say(format!("it leads to {other}: not opened").into());
    assert_eq!(asked(&mut select, (10, 0)), leads);
    assert_eq!(asked(&mut select, (4, 1)), leads);
}

#[test]
fn a_link_opens_only_when_it_reads_as_its_target() {
    let mut select = Select::default();
    let mut look = |text: &str, target: &str| {
        shown(&mut select, |b| {
            printed(b, &[&format!("{text} {text}")]);
            let width = u16::try_from(text.chars().count()).unwrap();
            for x in (0..width).chain((width + 1)..=(2 * width)) {
                map::link(x, 0, &target.into());
            }
        });
        asked(&mut select, (3, 0))
    };
    let open = |address: &str| Act::Open(address.into());
    assert_eq!(look("http://a.fr", "http://a.fr"), open("http://a.fr"));
    assert_eq!(look("http://a.fr", "http://a.fr/"), open("http://a.fr"));
    // The scheme alone may be missing.
    assert_eq!(look("a.fr/b", "https://a.fr/b"), open("https://a.fr/b"));
    for (text, target, said) in [
        ("http://a.fr", "http://b.fr", "http://b.fr"),
        ("http://a.fr", "https://a.fr", "https://a.fr"),
        ("http://a.fr", "http://a.fr/more", "http://a.fr/more"),
        ("a.fr/b", "https://a.fr@b.fr/b", "https://a.fr@b.fr/b"),
        // A letter that passes for another one.
        ("http://a.fr", "http://\u{430}.fr", "http://%D0%B0.fr"),
        ("a.rs:12", "file:///x/a.rs", "file:///x/a.rs"),
    ] {
        let leads = Act::Say(format!("it leads to {said}: not opened").into());
        assert_eq!(look(text, target), leads, "{text} {target}");
    }
    // What is refused as written stays refused through a link.
    let Act::Say(why) = look("https://a@b.fr/", "https://a@b.fr/") else {
        panic!("opened")
    };
    assert!(why.ends_with("not opened"), "{why}");
}

#[test]
fn an_address_without_its_scheme_is_said_to_be_one() {
    let mut select = Select::default();
    let rows = [
        "github.com/a/b",
        "www.a.fr",
        "localhost:3000",
        "src/a.rs",
        "a.rs:12",
    ];
    shown(&mut select, |b| printed(b, &rows));
    let bare = say("no http:// or https:// before it: not opened");
    for row in 0..3 {
        assert_eq!(asked(&mut select, (3, row)), bare, "{row}");
    }
    for row in 3..5 {
        let none = say("no web address here");
        assert_eq!(asked(&mut select, (3, row)), none, "{row}");
    }
}

#[test]
fn a_hand_that_trembles_still_opens_the_address() {
    let mut select = Select::default();
    let rows = ["see https://a.fr/b ok"];
    let open = Act::Open("https://a.fr/b".into());
    let mut go = |to: (u16, u16)| {
        shown(&mut select, |b| printed(b, &rows));
        select.tap = None;
        for (kind, at) in [
            (MouseEventKind::Down(LEFT), (8, 0)),
            (MouseEventKind::Drag(LEFT), to),
            (MouseEventKind::Up(LEFT), to),
        ] {
            let mut event = event(kind, at);
            event.modifiers = KeyModifiers::ALT;
            let act = select.mouse(event, NOW);
            if kind == MouseEventKind::Up(LEFT) {
                return act;
            }
        }
        unreachable!()
    };
    assert_eq!(go((9, 0)), open);
    assert_eq!(go((7, 1)), open);
    // Further is a selection.
    assert_eq!(go((11, 0)), copied("s://"));
}

#[test]
fn a_button_that_bounces_is_one_click() {
    let mut select = Select::default();
    let draw = |b: &mut Buffer| printed(b, &["see https://a.fr/b ok"]);
    shown(&mut select, draw);
    assert!(matches!(asked(&mut select, (8, 0)), Act::Open(_)));
    // The same instant: the contact of the button, not a second click.
    assert_eq!(asked_again(&mut select, (8, 0)), Act::Kept);
    select.tap = None;
    assert!(matches!(click(&mut select, (1, 0), NOW), Act::Pass(_)));
    assert_eq!(click(&mut select, (1, 0), NOW + 2), Act::Kept);
    // A real double click after it is still one.
    assert_eq!(click(&mut select, (1, 0), NOW + 200), copied("see"));
    // A drag that starts with a bounce selects.
    select.tap = None;
    click(&mut select, (0, 0), NOW + 2_000);
    select.mouse(event(MouseEventKind::Down(LEFT), (0, 0)), NOW + 2_002);
    select.mouse(event(MouseEventKind::Drag(LEFT), (4, 0)), NOW + 2_100);
    let up = event(MouseEventKind::Up(LEFT), (4, 0));
    assert_eq!(select.mouse(up, NOW + 2_200), copied("see h"));
}

#[test]
fn a_ctrl_click_the_terminal_calls_a_right_click_opens_too() {
    const RIGHT: MouseButton = MouseButton::Right;
    let mut select = Select::default();
    shown(&mut select, |b| printed(b, &["see https://a.fr/b ok"]));
    let mut right = |at, modifiers| {
        select.tap = None;
        let mut down = event(MouseEventKind::Down(RIGHT), at);
        down.modifiers = modifiers;
        let first = select.mouse(down, NOW);
        let last = select.mouse(event(MouseEventKind::Up(RIGHT), at), NOW);
        (first, last)
    };
    let open = Act::Open("https://a.fr/b".into());
    assert_eq!(right((8, 0), KeyModifiers::CONTROL), (Act::Kept, open));
    // The terminal kept ctrl to itself: volee cannot tell, and says what works.
    let say = say("this terminal sent a right click: alt+click opens an address");
    assert_eq!(right((8, 0), KeyModifiers::NONE), (Act::Kept, say));
    let (first, _) = right((1, 0), KeyModifiers::NONE);
    assert!(matches!(first, Act::Pass(_)));
    // An address over several rows takes two of them too.
    shown(&mut select, |b| printed(b, &BROKEN));
    let mut right = |now: i64| {
        let mut down = event(MouseEventKind::Down(RIGHT), (10, 0));
        down.modifiers = KeyModifiers::CONTROL;
        assert_eq!(select.mouse(down, now), Act::Kept);
        select.mouse(event(MouseEventKind::Up(RIGHT), (10, 0)), now)
    };
    assert_eq!(right(NOW), offered(WHOLE));
    assert_eq!(right(NOW + 20), offered(WHOLE));
    assert_eq!(right(NOW + 1_000), Act::Open(WHOLE.into()));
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
            let second = click(&mut select, (x, y), NOW + 100);
            assert_eq!(second, Act::Kept, "{x},{y}");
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
    let why = say("this address may be cut at the edge: not opened");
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
