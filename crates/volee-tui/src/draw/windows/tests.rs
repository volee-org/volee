//! One style for every window: its own frame, and the screen behind it faded.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier};

use crate::app::App;
use crate::draw::draw;
use crate::fixture::NOW;
use crate::live::Said;
use volee_live::Color as LiveColor;

/// The windows of the demo, by the agent selected and the keys that open them.
const WINDOWS: [(&str, &str, &str); 12] = [
    ("help", "docs-fix", "?"),
    ("menu", "docs-fix", " "),
    ("menu of the agents", "docs-fix", " a"),
    ("launch", "docs-fix", " aw"),
    ("themes", "docs-fix", " ut"),
    ("sound", "docs-fix", " un"),
    ("link", "notes", "L"),
    ("write", "docs-fix", "w"),
    ("projects", "docs-fix", "P"),
    ("ignore", "docs-fix", "Z"),
    ("end", "docs-fix", " ak"),
    // An agent still at work: on finished work `d` opens the review, a screen of its own.
    ("diff", "refunds-web", "d"),
];

fn drawn(app: &mut App, width: u16, height: u16) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    buffer
}

fn opened(who: &str, keys: &str, width: u16, height: u16) -> (App, Buffer, Buffer) {
    let mut app = crate::demo::app("volee", NOW);
    // What pulses would change by itself.
    app.act.settings.animations = false;
    drawn(&mut app, width, height);
    app.selected = Some(who.to_owned());
    let before = drawn(&mut app, width, height);
    for key in keys.chars() {
        app.key(KeyEvent::new(KeyCode::Char(key), KeyModifiers::NONE));
        // What was just opened takes no key for half a second.
        app.now += 1_000;
    }
    let after = drawn(&mut app, width, height);
    (app, before, after)
}

/// Where the window is, by the corners of its frame.
fn window_of(buffer: &Buffer) -> Option<Rect> {
    let find = |symbol: &str| {
        buffer
            .area
            .positions()
            .filter(|at| buffer[*at].symbol() == symbol)
            .collect::<Vec<_>>()
    };
    // The one on top, which may be inside another. The card of a lead has a double
    // frame too: the title of a window is a label, written on a ground.
    let labelled = |at: &Position| {
        let title = (at.x + 3 < buffer.area.right()).then(|| &buffer[(at.x + 3, at.y)]);
        // Without colors the label is in reverse video.
        title.is_some_and(|c| c.bg != Color::Reset || c.modifier.contains(Modifier::REVERSED))
    };
    let from = *find("╔").iter().rfind(|at| labelled(at))?;
    let ink = buffer[from].fg;
    let ends = find("╝");
    let to = *ends
        .iter()
        .find(|at| at.x > from.x && at.y > from.y && buffer[**at].fg == ink)?;
    Some(Rect::new(
        from.x,
        from.y,
        to.x + 1 - from.x,
        to.y + 1 - from.y,
    ))
}

fn light(color: Color) -> u32 {
    match color {
        Color::Rgb(r, g, b) => u32::from(r) + u32::from(g) + u32::from(b),
        _ => 0,
    }
}

#[test]
fn every_window_has_the_same_frame_that_no_panel_has() {
    for (width, height) in [(80, 24), (120, 40), (190, 50)] {
        for (name, who, keys) in WINDOWS {
            let (_, before, after) = opened(who, keys, width, height);
            assert_eq!(window_of(&before), None, "{name}");
            let at = window_of(&after).unwrap_or_else(|| panic!("{name} at {width}x{height}"));
            let corner = &after[(at.x, at.y)];
            assert!(
                after
                    .area
                    .positions()
                    .filter(|p| !at.contains(*p) && "━┃─│".contains(after[*p].symbol()))
                    .all(|p| after[p].fg != corner.fg),
                "{name}: a panel has the color of its frame"
            );
            // The title is a label: written on a ground.
            assert_ne!(after[(at.x + 3, at.y)].bg, Color::Reset, "{name}");
        }
    }
}

#[test]
fn the_screen_behind_a_window_fades_and_its_last_line_does_not() {
    for (name, who, keys) in WINDOWS {
        let (_, before, after) = opened(who, keys, 120, 40);
        let at = window_of(&after).expect(name);
        for position in after.area.positions() {
            let (was, is) = (&before[position], &after[position]);
            // A label is dark on its ground: it is the ground that fades.
            let label = was.bg != Color::Reset;
            if at.contains(position) || position.y == 39 || was.fg == Color::Reset || label {
                continue;
            }
            // The colors of a theme being looked at are the point.
            if name == "themes" {
                assert_eq!(was.fg, is.fg, "{name} {position}");
            } else if was.symbol() == is.symbol() && was.symbol() != " " {
                assert!(light(is.fg) < light(was.fg), "{name} {position}");
                assert!(!is.modifier.contains(Modifier::BOLD), "{name} {position}");
            }
        }
    }
}

#[test]
fn a_window_has_air_that_goes_when_the_screen_is_small() {
    let blank = |buffer: &Buffer, at: Rect, y: u16| {
        (at.x + 1..at.right() - 1).all(|x| buffer[(x, y)].symbol() == " ")
    };
    for (name, who, keys) in WINDOWS {
        let (_, _, after) = opened(who, keys, 190, 50);
        let at = window_of(&after).expect(name);
        assert!(blank(&after, at, at.y + 1), "{name}");
        assert!(blank(&after, at, at.bottom() - 2), "{name}");
        // The keys are the last thing written.
        assert!(!blank(&after, at, at.bottom() - 3), "{name}");
    }
    // The help is longer than the screen: no line of it is given to air.
    let (_, _, after) = opened("docs-fix", "?", 80, 24);
    let at = window_of(&after).unwrap();
    assert_eq!(at.height, 22);
    assert!(!blank(&after, at, at.y + 1) && !blank(&after, at, at.bottom() - 2));
}

#[test]
fn red_is_for_a_window_that_asks_to_confirm_a_loss() {
    let color = |app: &mut App, name: &str| {
        let buffer = drawn(app, 120, 40);
        let at = window_of(&buffer).expect(name);
        (buffer[(at.x, at.y)].fg, buffer[(at.x + 3, at.y)].bg)
    };
    let red = Color::from(crate::theme::RED);
    for (name, who, keys) in WINDOWS {
        let (mut app, ..) = opened(who, keys, 120, 40);
        assert_ne!(color(&mut app, name).0, red, "{name}");
    }
    // Its turn stops there: that is lost.
    let (mut app, ..) = opened("docs-fix", " ak", 120, 40);
    for agent in &mut app.snapshot.agents {
        agent.state = Some(volee_core::state::AgentState::Working);
        agent.finished = false;
    }
    assert_eq!(color(&mut app, "end"), (red, red));
}

/// A line of an agent's screen in every kind of color there is.
fn agents_screen(columns: u16, rows: u16) -> volee_live::Frame {
    let kinds = [
        LiveColor::Default,
        LiveColor::Indexed(3),
        LiveColor::Indexed(208),
        LiveColor::Rgb(250, 240, 230),
    ];
    let cell = |at: usize| volee_live::Cell {
        text: "x".to_owned(),
        style: volee_live::Style {
            fg: kinds[at % 4],
            bg: kinds[at / 4 % 4],
            bold: at.is_multiple_of(3),
            ..volee_live::Style::default()
        },
        ..volee_live::Cell::default()
    };
    volee_live::Frame {
        columns,
        rows,
        cells: (0..usize::from(columns) * usize::from(rows))
            .map(cell)
            .collect(),
        ..volee_live::Frame::default()
    }
}

/// In the view of an agent, with something held for the person.
fn viewing(width: u16, height: u16) -> App {
    let mut app = crate::demo::app("volee", NOW);
    app.demo = None;
    drawn(&mut app, width, height);
    app.view_agent("docs-fix".to_owned(), crate::live::ViewMode::Insert);
    app.live_said(Said::Own);
    let room = crate::live::draw::room(Rect::new(0, 0, width, height), false);
    let screen = agents_screen(room.width, room.height);
    app.live_said(Said::Update(volee_live::Update::Frame(Box::new(screen))));
    app
}

fn requests(app: &mut App) {
    app.key(KeyEvent::new(KeyCode::F(2), KeyModifiers::NONE));
    app.now += 1_000;
}

/// Every cell behind the window is nearer to `ground` than it was.
fn faded(before: &Buffer, after: &Buffer, at: Rect, ground: (u8, u8, u8)) {
    faded_in(before.area, before, after, at, ground);
}

/// The same for what is in `shown`: the rest was faded already.
fn faded_in(shown: Rect, before: &Buffer, after: &Buffer, at: Rect, ground: (u8, u8, u8)) {
    let far = |color: Color| match color {
        Color::Rgb(r, g, b) => {
            u32::from(r.abs_diff(ground.0))
                + u32::from(g.abs_diff(ground.1))
                + u32::from(b.abs_diff(ground.2))
        }
        other => panic!("not faded: {other:?}"),
    };
    let last = before.area.bottom() - 1;
    for p in shown.positions() {
        if at.contains(p) || p.y == last {
            continue;
        }
        let (was, is) = (&before[p], &after[p]);
        assert!(far(is.fg) < 330, "{p}: {:?} is {:?}", was.fg, is.fg);
        if let Color::Rgb(..) = was.fg {
            assert!(far(is.fg) <= far(was.fg), "{p}: {:?} {:?}", was.fg, is.fg);
        }
        assert_eq!(was.bg == Color::Reset, is.bg == Color::Reset, "{p}");
        assert!(!is.modifier.contains(Modifier::BOLD), "{p}");
    }
}

#[test]
fn the_screen_of_an_agent_fades_whatever_its_colors() {
    for (width, height) in [(80, 24), (120, 40)] {
        let mut app = viewing(width, height);
        let before = drawn(&mut app, width, height);
        requests(&mut app);
        let after = drawn(&mut app, width, height);
        let at = window_of(&after).expect("the requests");
        let conversation = app.live.as_ref().and_then(|view| view.window);
        assert_eq!(conversation.is_some(), width > 80);
        let shown = conversation.unwrap_or(before.area);
        faded_in(shown, &before, &after, at, (0x1e, 0x1e, 0x2e));
    }
}

#[test]
fn under_a_light_theme_the_dark_screen_of_an_agent_fades_toward_the_dark() {
    let mut app = viewing(100, 30);
    app.look.theme = "catppuccin-latte".to_owned();
    assert!(app.look.painted());
    requests(&mut app);
    let after = drawn(&mut app, 100, 30);
    let at = window_of(&after).expect("the requests");
    // Plain text of the pane, on a ground that stays the terminal's.
    let pane = app.live.as_ref().expect("the conversation").pane();
    let cell = &after[(pane.x, pane.y)];
    assert!(!at.contains(Position::new(pane.x, pane.y)));
    assert_eq!(cell.bg, Color::Reset);
    assert!(light(cell.fg) < 330, "{:?}", cell.fg);
    // The window has the theme's ground.
    assert_eq!(
        after[(at.x + 1, at.y + 1)].bg,
        app.look.palette().base,
        "the window is painted"
    );
}

#[test]
fn a_window_over_the_birds_fades_them_too() {
    for (keys, name) in [(KeyCode::Char('?'), "help"), (KeyCode::F(2), "requests")] {
        let mut app = crate::demo::app("volee", NOW);
        app.aviary.terminal = crate::aviary::Terminal {
            colors: true,
            octants: true,
        };
        drawn(&mut app, 120, 40);
        app.key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE));
        let before = drawn(&mut app, 120, 40);
        assert_ne!(before[(0, 0)].bg, Color::Reset, "the sky is drawn");
        app.key(KeyEvent::new(keys, KeyModifiers::NONE));
        let after = drawn(&mut app, 120, 40);
        let at = window_of(&after).expect(name);
        faded(&before, &after, at, (0x1e, 0x1e, 0x2e));
    }
}

#[test]
fn without_color_bold_stays_and_the_rest_is_dimmed() {
    let mut app = crate::demo::app("volee", NOW);
    app.look.colorless = true;
    let plain = drawn(&mut app, 120, 40);
    // A color, even none, would be written as a sequence that ends bold.
    let colorless = |buffer: &Buffer| {
        buffer
            .content
            .iter()
            .all(|cell| cell.fg == Color::Reset && cell.bg == Color::Reset)
    };
    assert!(colorless(&plain));
    assert!(plain[(2, 0)].modifier.contains(Modifier::BOLD));
    app.key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
    let after = drawn(&mut app, 120, 40);
    assert!(colorless(&after));
    let at = window_of(&after).expect("help");
    assert!(after[(2, 0)].modifier.contains(Modifier::DIM));
    let title = after[(at.x + 3, at.y)].modifier;
    assert!(title.contains(Modifier::BOLD | Modifier::REVERSED));
    // What ratatui writes for it, read as a terminal would.
    let mut out = Vec::new();
    let mut backend = ratatui::backend::CrosstermBackend::new(&mut out);
    let cells = after.area.positions().map(|p| (p.x, p.y, &after[p]));
    ratatui::backend::Backend::draw(&mut backend, cells).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("\u{1b}[1m"), "bold is written");
    let end = out.rfind("\u{1b}[39").unwrap_or(out.len());
    assert!(!out[..end].contains("\u{1b}[;m"), "nothing ends it");
}

/// Nothing is given to the style on a small screen: a question longer than it
/// shows as many lines as it can, and its keys.
#[test]
fn a_long_window_gives_its_room_to_the_text_and_keeps_its_keys() {
    let mut app = crate::demo::app("volee", NOW);
    let options: Vec<_> = (1..=9)
        .map(|n| serde_json::json!({"label": format!("answer {n}"), "description": format!("what {n} does")}))
        .collect();
    let mut next = app.snapshot.clone();
    next.decisions.retain(|card| card.id == "question");
    next.decisions[0].questions = serde_json::json!([
        {"question": "Which one?", "header": "One", "multiSelect": false, "options": options}
    ]);
    app.take(next);
    app.selected = Some("search-spike".to_owned());
    drawn(&mut app, 80, 24);
    app.key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
    let text = |buffer: &Buffer| -> Vec<String> {
        let at = window_of(buffer).expect("the question");
        (at.y + 1..at.bottom() - 1)
            .map(|y| {
                (at.x + 1..at.right() - 1)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim()
                    .to_owned()
            })
            .collect()
    };
    let lines = text(&drawn(&mut app, 80, 24));
    // The screen but its first and last lines, and the frame, which has the keys.
    assert_eq!(lines.len(), 19, "{lines:#?}");
    assert!(lines.iter().any(|line| line == "9 answer 9"), "{lines:#?}");
    // Down to the last answer, each says what it does.
    let mut seen = lines;
    app.now += crate::messages::READ_MS;
    for _ in 0..9 {
        app.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        seen.extend(text(&drawn(&mut app, 80, 24)));
    }
    for n in 1..=9 {
        assert!(
            seen.iter()
                .any(|line| line.contains(&format!("answer {n}")))
        );
        assert!(seen.iter().any(|line| line == &format!("what {n} does")));
    }
}

/// What a frame costs with an agent's screen that changes each time, to run by
/// hand: `cargo test --release -p volee-tui --lib drawing_costs -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a measure, not a check"]
#[allow(clippy::print_stderr)]
fn drawing_costs() {
    for (width, height) in [(80, 24), (190, 50)] {
        let mut app = viewing(width, height);
        for window in [false, true] {
            if window {
                requests(&mut app);
            }
            let screens: Vec<_> = (0..500)
                .map(|n| {
                    let mut screen = agents_screen(width, height - 2);
                    screen.cells.rotate_left(n % 7);
                    screen
                })
                .collect();
            let mut spent = Vec::new();
            for screen in screens {
                let said = Said::Update(volee_live::Update::Frame(Box::new(screen)));
                let start = std::time::Instant::now();
                app.live_said(said);
                std::hint::black_box(drawn(&mut app, width, height));
                spent.push(start.elapsed());
            }
            spent.sort_unstable();
            eprintln!(
                "{width}x{height} window={window}: median {:?}, 99% {:?}",
                spent[250], spent[495]
            );
        }
    }
}

#[test]
fn a_line_is_as_wide_as_what_it_shows() {
    use unicode_width::UnicodeWidthStr;

    let text = format!(
        "echo \"{}\" && rm -rf src été 👍🏽 e\u{301}",
        "字é".repeat(40)
    );
    let plain = |text: &str| text.replace([' ', '\u{200b}', '\u{2060}'], "");
    for width in 2..90 {
        let lines = super::wrap(&text, width);
        for line in &lines {
            assert!(line.width() <= width, "{width}: {line}");
        }
        assert_eq!(plain(&lines.concat()), plain(&text), "{width}");
    }
    // Even where a character has no room, it ends.
    assert_eq!(super::wrap("字字", 1).len(), 2);
    assert_eq!(super::wrap("字字", 0), ["字字"]);
}

#[test]
fn every_key_of_a_pair_stands_out_and_not_what_it_does() {
    for (one, keys) in [
        ("j k scroll back", "j k"),
        ("] [ agents", "] ["),
        ("y yes, I let it", "y"),
        ("esc back to volee", "esc"),
        ("ctrl+q again closes", "ctrl+q"),
        ("↓ ↑ move", "↓ ↑"),
        ("esc", "esc"),
    ] {
        assert_eq!(&one[..super::keys_end(one)], keys, "{one}");
    }
}
