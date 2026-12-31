//! A few frames of each animation, at instants the test chooses, and the
//! still screen when they are off.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Color;
use volee_core::state::AgentState;
use volee_proto::ui::{Sent, Snapshot};

use super::*;
use crate::app::Effect;
use crate::draw::draw;
use crate::fixture::{NOW, snapshot};

const SIZE: (u16, u16) = (190, 50);

fn app(animations: bool, snapshot: Snapshot) -> App {
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.inside = Some("rex");
    app.act.settings.animations = animations;
    app.take(snapshot);
    app
}

fn frame_of(app: &mut App, at: i64) -> Buffer {
    app.now = at;
    let mut buffer = Buffer::empty(Rect::new(0, 0, SIZE.0, SIZE.1));
    draw(app, &mut buffer);
    buffer
}

fn text(buffer: &Buffer) -> String {
    (0..SIZE.1)
        .map(|y| {
            let line: String = (0..SIZE.0).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where the first cell holding `symbol` in `color` is.
fn count(buffer: &Buffer, symbol: &str, color: Color) -> usize {
    buffer
        .content()
        .iter()
        .filter(|c| c.symbol() == symbol && c.fg == color)
        .count()
}

/// The color of the top left corner of the card whose title is `name`, in the
/// tree: the rail has a panel of that title too.
fn corner(buffer: &Buffer, name: &str) -> Color {
    let title: Vec<String> = format!(" {name} ").chars().map(String::from).collect();
    for y in 0..SIZE.1 {
        for x in 38..SIZE.0 - u16::try_from(title.len()).unwrap() {
            let here = title
                .iter()
                .enumerate()
                .all(|(i, c)| buffer[(x + u16::try_from(i).unwrap(), y)].symbol() == c);
            let corner = &buffer[(x - 2, y)];
            if here && "╭┏".contains(corner.symbol()) {
                return corner.fg;
            }
        }
    }
    panic!("no card titled {name}");
}

fn hex(color: Color) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        other => format!("{other:?}"),
    }
}

/// The fixture without anything that works or calls.
fn quiet() -> Snapshot {
    let mut quiet = snapshot();
    quiet.decisions.clear();
    for agent in &mut quiet.agents {
        agent.state = Some(AgentState::Idle);
        agent.finished = false;
        agent.drones.clear();
        agent.alive = true;
    }
    quiet
}

#[test]
fn off_the_screen_is_the_same_at_every_instant_and_asks_for_no_frame() {
    let mut app = app(false, snapshot());
    let first = frame_of(&mut app, NOW);
    assert_eq!(app.frame(), None);
    assert_eq!(frame_of(&mut app, NOW + 500), first);
    assert_eq!(app.frame(), None);
    insta::assert_snapshot!("off_190x50", text(&first));
}

#[test]
fn with_nothing_working_or_waiting_no_frame_is_asked_for() {
    let mut app = app(true, quiet());
    frame_of(&mut app, NOW);
    assert_eq!(app.frame(), None);
}

#[test]
fn a_daemon_out_of_reach_stops_everything() {
    let mut app = app(true, snapshot());
    frame_of(&mut app, NOW);
    assert!(app.frame().is_some());
    app.lost();
    frame_of(&mut app, NOW + 100);
    assert_eq!(app.frame(), None);
}

#[test]
fn a_working_agent_spins_and_dots_run_down_its_link() {
    let mut app = app(true, snapshot());
    for (name, at) in [
        ("working_0", NOW),
        ("working_1", NOW + 84),
        ("working_2", NOW + 250),
    ] {
        let buffer = frame_of(&mut app, at);
        insta::assert_snapshot!(name, text(&buffer));
    }
    // Twelve steps a second are enough.
    assert_eq!(app.motion.wanted.get(), STEADY_FPS);
}

#[test]
fn the_next_frame_falls_on_the_next_step() {
    let mut app = app(true, snapshot());
    frame_of(&mut app, NOW);
    assert_eq!(app.frame(), Some(84));
    let mut beats = Vec::new();
    let mut at = NOW;
    for _ in 0..24 {
        frame_of(&mut app, at);
        beats.push(app.beat());
        at += i64::try_from(app.frame().unwrap()).unwrap();
    }
    assert!(beats.windows(2).all(|w| w[1] == w[0] + 1), "{beats:?}");
    assert_eq!(at - NOW, 2_000);
}

#[test]
fn what_waits_for_you_pulses() {
    // The finished work of docs-api arrives as the test starts looking.
    let mut before = snapshot();
    before.agents[4].finished = false;
    let mut app = app(true, before);
    app.take(snapshot());
    let shades: Vec<String> = [0, 250, 500, 750]
        .into_iter()
        .map(|ms| {
            let buffer = frame_of(&mut app, NOW + ms);
            format!(
                "{ms:>3} ms  api-orders {}  docs-api {}",
                hex(corner(&buffer, "api-orders")),
                hex(corner(&buffer, "docs-api"))
            )
        })
        .collect();
    insta::assert_snapshot!("pulse_shades", shades.join("\n"));
}

/// The quiet fixture, the work of docs-api finished or not.
fn docs(finished: bool) -> Snapshot {
    let mut snapshot = quiet();
    snapshot.agents[4].finished = finished;
    snapshot
}

#[test]
fn arriving_work_pulses_a_few_seconds_then_keeps_a_still_mark() {
    let mut app = app(true, docs(false));
    app.take(docs(true));
    // Its comet goes up to the parent, then the pulse goes on alone.
    let arriving = frame_of(&mut app, NOW + 2_000 + 250);
    assert_ne!(corner(&arriving, "docs-api"), theme::GREEN.into());
    assert_eq!(app.motion.wanted.get(), STEADY_FPS);

    let after = frame_of(&mut app, NOW + ARRIVAL_MS);
    assert_eq!(corner(&after, "docs-api"), theme::GREEN.into());
    assert_eq!(app.frame(), None);
    // A later snapshot does not bring it back.
    app.take(docs(true));
    let later = frame_of(&mut app, NOW + ARRIVAL_MS + 60_000);
    assert_eq!(corner(&later, "docs-api"), corner(&after, "docs-api"));
    assert_eq!(app.frame(), None);
}

/// A daemon that restarts under an open interface lists the agents first, and
/// says what git knows of them seconds later.
#[test]
fn work_read_late_by_a_daemon_that_started_does_not_arrive() {
    let mut listed = docs(false);
    listed.agents[4].repo = None;
    let mut app = app(true, docs(true));
    app.take(listed);
    app.take(docs(true));
    let read = frame_of(&mut app, NOW);
    assert_eq!(app.motion.packets, []);
    assert_eq!(corner(&read, "docs-api"), theme::GREEN.into());
    assert_eq!(app.frame(), None);
}

#[test]
fn work_already_finished_is_marked_without_a_frame_until_opened() {
    let mut app = app(true, docs(true));
    app.selected = Some("docs-api".to_owned());
    let unread = frame_of(&mut app, NOW);
    // The selected card keeps its call colour.
    assert_eq!(corner(&unread, "docs-api"), theme::GREEN.into());
    assert_eq!(app.frame(), None);
    app.key(KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE));
    // The work closes on its line of To review, which closes on the tree.
    app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(app.drawn(crate::drawer::Drawer::ToReview));
    app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    let read = frame_of(&mut app, NOW + 100);
    assert_ne!(corner(&read, "docs-api"), theme::GREEN.into());
    assert_eq!(app.frame(), None);
}

#[test]
fn an_agent_stopped_on_an_error_pulses_until_it_goes_on() {
    let failed = |state| {
        let mut snapshot = quiet();
        snapshot.agents[4].state = Some(state);
        snapshot
    };
    let mut app = app(true, failed(AgentState::Failed));
    let shades: Vec<String> = [0, 500, 3_600_000, 3_600_500]
        .into_iter()
        .map(|ms| {
            let buffer = frame_of(&mut app, NOW + ms);
            assert!(app.frame().is_some(), "at {ms}");
            assert!(text(&buffer).contains("1 waits for you"), "at {ms}");
            hex(corner(&buffer, "docs-api"))
        })
        .collect();
    assert_eq!(shades, ["#cc7f9a", "#f38ba8", "#cc7f9a", "#f38ba8"]);

    // Its next turn clears it.
    app.take(failed(AgentState::Idle));
    frame_of(&mut app, NOW + 3_601_000);
    assert_eq!(app.frame(), None);
}

#[test]
fn only_the_frame_of_a_card_keeps_more_of_its_color_when_it_pulses() {
    let mut machine = quiet();
    machine.agents[4].state = Some(AgentState::Failed);
    let mut app = app(true, machine);
    let (red, faint) = (Color::from(theme::RED), Color::from(theme::FAINT));
    for (tenth, step) in [(0, 0.0), (2, 0.4), (3, 0.6), (5, 1.0)] {
        app.now = NOW + tenth * 100;
        let before = theme::mix(faint, red, 0.35 + 0.65 * step);
        assert_eq!(app.pulse(red, 1_000), before, "at {tenth}");
    }
    let low = Color::Rgb(0x8e, 0x6c, 0x84);
    let red_in = |buffer: &Buffer, area: Rect| {
        let mut cells = area.positions();
        cells.any(|at| buffer[at].fg == low && buffer[at].symbol() != " ")
    };
    // The header has a period of its own.
    let top = NOW - NOW % 1_400;
    let header = Rect::new(0, 0, SIZE.0, 1);
    assert!(red_in(&frame_of(&mut app, top), header), "the header");
    let tree = frame_of(&mut app, NOW);
    assert_eq!(hex(corner(&tree, "docs-api")), "#cc7f9a");
    assert!(red_in(&tree, Rect::new(0, 1, 36, SIZE.1 - 1)), "the rail");
    app.key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
    let list = frame_of(&mut app, NOW);
    let table = Rect::new(40, 1, SIZE.0 - 40, SIZE.1 - 1);
    assert!(red_in(&list, table), "the list");
}

#[test]
fn a_new_card_waits_for_its_link_then_draws_its_border() {
    let mut without = snapshot();
    without.agents.retain(|a| a.session_id != "web-checkout");
    let mut app = app(true, without);
    frame_of(&mut app, NOW);
    app.now = NOW + 1_000;
    app.take(snapshot());
    for (name, ms) in [
        ("unfold_link", 450),
        ("unfold_border", 1_250),
        ("unfold_done", 1_700),
    ] {
        let buffer = frame_of(&mut app, NOW + 1_000 + ms);
        insta::assert_snapshot!(name, text(&buffer));
        let fast = ms < EDGE_MS + REVEAL_MS;
        assert_eq!(app.motion.wanted.get() == FAST_FPS, fast, "{name}");
    }
}

#[test]
fn an_answer_and_a_message_travel_along_the_links() {
    let mut app = app(true, snapshot());
    // The permission is answered and the agent goes on.
    let mut next = snapshot();
    next.decisions.clear();
    next.agents[2].state = Some(AgentState::Working);
    // web-checkout writes to its neighbour.
    next.agents[3].sent = vec![Sent {
        to: "docs-api".to_owned(),
        at: NOW + 900,
    }];
    app.now = NOW + 1_000;
    app.take(next);
    let said: Vec<_> = app
        .motion
        .packets
        .iter()
        .map(|p| (p.from.as_str(), p.to.as_str(), p.said))
        .collect();
    assert_eq!(
        said,
        [
            ("checkout", "api-orders", Said::Answered),
            ("web-checkout", "docs-api", Said::Message),
        ]
    );
    for (name, ms) in [
        ("packet_early", 100),
        ("packet_half", 600),
        ("packet_late", 1_100),
    ] {
        let buffer = frame_of(&mut app, NOW + 1_000 + ms);
        assert_eq!(count(&buffer, "●", Said::Message.color()), 1, "{name}");
        insta::assert_snapshot!(name, text(&buffer));
        assert_eq!(app.motion.wanted.get(), FAST_FPS);
    }
    frame_of(&mut app, NOW + 1_000 + PACKET_MS);
    assert_eq!(app.motion.wanted.get(), STEADY_FPS);
}

#[test]
fn what_was_already_there_neither_unfolds_nor_travels() {
    let mut first = snapshot();
    first.agents[3].sent = vec![Sent {
        to: "docs-api".to_owned(),
        at: NOW - 100,
    }];
    let mut app = app(true, first.clone());
    app.take(first);
    assert_eq!(app.motion.packets, []);
    assert_eq!(app.motion.born.len(), 0);
}

#[test]
fn the_activity_of_a_working_agent_adds_a_column_a_second() {
    let mut app = app(true, snapshot());
    for second in 1..=3 {
        app.now = NOW + second * 1_000;
        if second == 3 {
            let mut next = snapshot();
            next.agents[3].doing = Some("Bash: npm test".to_owned());
            app.take(next);
        }
        app.sample();
        app.sample();
    }
    assert_eq!(app.activity("web-checkout").trim_start(), "▃▃█");
    assert_eq!(app.activity("docs-api"), "");
}

#[test]
fn the_live_view_stops_the_clock_of_the_hidden_tree() {
    let mut app = app(true, snapshot());
    app.selected = Some("api-orders".to_owned());
    frame_of(&mut app, NOW);
    assert!(app.frame().is_some());

    let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert!(matches!(app.key(enter), Some(Effect::View(_))));
    // While the agents behind go on, and write to each other.
    let mut next = snapshot();
    next.agents[3].sent = vec![Sent {
        to: "docs-api".to_owned(),
        at: NOW + 100,
    }];
    app.now = NOW + 100;
    app.take(next);
    for at in [NOW + 100, NOW + 600, NOW + 1_100] {
        frame_of(&mut app, at);
        assert_eq!(app.frame(), None, "at {at}");
    }

    let back = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert_eq!(app.key(back), None);
    frame_of(&mut app, NOW + 5_000);
    assert!(app.frame().is_some());
    assert_eq!(app.motion.wanted.get(), STEADY_FPS);
}
