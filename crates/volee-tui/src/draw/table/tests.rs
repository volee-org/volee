use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_core::state::{AgentState, InputRequest};
use volee_proto::questions::FeedbackCard;
use volee_proto::ui::{DroneEnd, How, Snapshot};

use super::*;
use crate::drawer::Shape;
use crate::fixture::{NOW, big, minutes, snapshot};

/// The four sizes of the trials.
const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

fn on(selected: &str, machine: Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(machine);
    app.shape = Shape::List;
    app.selected = Some(selected.to_owned());
    app
}

fn drawn(app: &mut App, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    app.hits.clear();
    app.presses.clear();
    all(app, &mut buffer, area);
    buffer
}

fn line(buffer: &Buffer, y: u16) -> String {
    let cells = (0..buffer.area.width).map(|x| buffer[(x, y)].symbol());
    cells.collect()
}

fn whole(buffer: &Buffer) -> String {
    let lines: Vec<String> = (0..buffer.area.height).map(|y| line(buffer, y)).collect();
    lines.join("\n")
}

/// The column where `title` starts, in the first row of the list.
fn title(buffer: &Buffer, title: &str) -> Option<u16> {
    let long = u16::try_from(title.len()).unwrap();
    (0..buffer.area.width.saturating_sub(long)).find(|x| {
        let cells = (0..long).map(|at| buffer[(x + at, 1)].symbol());
        cells.collect::<String>() == title
    })
}

/// The row of an agent, by the click that selects it.
fn row_of(app: &App, id: &str) -> u16 {
    let hit = app.hits.iter().find(|(_, hit)| hit == id);
    hit.unwrap_or_else(|| panic!("{id} is not drawn")).0.y
}

fn opinion(session: &str) -> FeedbackCard {
    FeedbackCard {
        id: 1,
        session_id: Some(session.to_owned()),
        asked_by: session.to_owned(),
        text: "Is this wording clear?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: Some("The wording of the page".to_owned()),
        since: minutes(3),
        lost: None,
        typed: None,
    }
}

/// Agents down to nine levels, with names of every length and of every width.
fn deep() -> Snapshot {
    let mut machine = snapshot();
    let model = machine.agents[3].clone();
    let names = [
        "the-second-half-of-the-orders-api-with-its-tests",
        "エージェントの一覧を読みやすくする作業",
        "réécriture-des-pages-de-commande-été",
        "🚀🚀🚀-launch-of-the-new-page-👩‍👩‍👧",
        "x",
        "one-more-worker-under-all-the-others",
    ];
    let mut above = "web-checkout".to_owned();
    for (at, name) in names.iter().enumerate() {
        let mut agent = model.clone();
        agent.session_id = format!("deep-{at}");
        agent.name = Some((*name).to_owned());
        agent.parent = Some(std::mem::replace(&mut above, agent.session_id.clone()));
        machine.agents.push(agent);
    }
    machine
}

#[test]
fn every_column_is_at_the_same_place_at_every_depth_and_width() {
    let mut app = on("deep-5", deep());
    app.opinions = vec![opinion("deep-1"), opinion("api-orders")];
    let agents: Vec<UiAgent> = app.urgent().into_iter().cloned().collect();
    for width in 40..=300 {
        let buffer = drawn(&mut app, width, 40);
        let state = title(&buffer, "STATE").unwrap();
        let since = title(&buffer, "SINCE").unwrap();
        assert!(title(&buffer, "NAME").unwrap() < state && state < since);
        let more: Vec<u16> = MORE
            .iter()
            .filter_map(|column| title(&buffer, column.title()))
            .collect();
        assert!(more.is_sorted(), "{width}");
        for agent in &agents {
            let y = row_of(&app, &agent.session_id);
            let sign = glyph(&app, app.status(agent));
            assert_eq!(
                buffer[(state, y)].symbol(),
                sign,
                "{width}\n{}",
                whole(&buffer)
            );
            // A column never runs into the next one.
            for x in [state, since].iter().chain(&more) {
                assert_eq!(
                    buffer[(x - 1, y)].symbol(),
                    " ",
                    "{width} {x}\n{}",
                    whole(&buffer)
                );
            }
            let age = super::since(&app, agent);
            let text: String = line(&buffer, y);
            assert!(text.contains(&age), "{width}: {text}");
        }
    }
}

#[test]
fn the_columns_leave_from_the_last_one() {
    let mut app = on("lead-shop", big());
    let mut shown = 0;
    for width in 40..=300 {
        let buffer = drawn(&mut app, width, 40);
        let there = |column: &Column| title(&buffer, column.title()).is_some();
        let kinds: Vec<&Column> = MORE.iter().filter(|c| **c != Column::Curve).collect();
        let first = kinds.iter().take_while(|c| there(c)).count();
        assert!(!kinds[first..].iter().any(|c| there(c)), "{width}");
        // A wider screen never says less.
        assert!(first >= shown, "{width}\n{}", whole(&buffer));
        shown = first;
    }
    assert_eq!(shown, MORE.len() - 1);
}

/// What the person has to know is never cut: the name gives its middle first.
#[test]
fn no_state_and_no_count_is_ever_cut() {
    let mut machine = deep();
    for agent in &mut machine.agents {
        if agent.session_id == "deep-5" {
            agent.finished = false;
            let request = InputRequest::Permission { tool: None };
            agent.state = Some(AgentState::NeedsInput { request });
        }
    }
    let mut app = on("lead-shop", machine);
    app.opinions = vec![opinion("deep-4")];
    app.kept.folded.insert("deep-3".to_owned());
    for width in 40..=300 {
        let buffer = drawn(&mut app, width, 40);
        let text = line(&buffer, row_of(&app, "deep-3"));
        let close: String = text.split_whitespace().collect();
        assert!(close.contains("+2◉1◐1"), "{width}: {text}");
        let text = line(&buffer, row_of(&app, "api-orders"));
        assert!(text.contains("◉ permission "), "{width}: {text}");
        let name = text.split('◉').next().unwrap();
        let letters = name.chars().filter(|c| c.is_alphanumeric()).count();
        assert!(letters >= 3, "{width}: {text}");
    }
}

/// Its question is for the agent above it first: the row says for whom, and nothing
/// in it is red, which is for who waits for the person.
#[test]
fn a_question_for_the_agent_above_says_who_has_it() {
    let mut machine = snapshot();
    let long = "the-checkout-of-the-shop-and-its-payments";
    for agent in &mut machine.agents {
        match agent.session_id.as_str() {
            "web-checkout" => {
                agent.state = Some(AgentState::Idle);
                agent.asks_above = Some(volee_proto::ui::AsksAbove {
                    since: minutes(20),
                    why: "Keep the old totals?".to_owned(),
                    offer: false,
                });
            }
            "checkout" => agent.name = Some(long.to_owned()),
            _ => {}
        }
    }
    let mut app = on("lead-shop", machine);
    let who = app.above_it(app.agent("web-checkout").unwrap());
    let said = format!("◉ asked {}", middle(&who, ASKED));
    for width in 40..=300 {
        let buffer = drawn(&mut app, width, 40);
        let y = row_of(&app, "web-checkout");
        let text = line(&buffer, y);
        let whole = text.contains(&format!("{said} "));
        assert!(whole || text.contains("◉ asked "), "{width}: {text}");
        assert!(whole || width < 100, "{width}: {text}");
        assert_eq!(
            text.contains("Keep the old totals?"),
            title(&buffer, "WHAT IT DOES").is_some(),
            "{width}: {text}"
        );
        let state = title(&buffer, "STATE").unwrap();
        let hue = buffer[(state, y)].style().fg;
        assert_eq!(hue, fg(theme::YELLOW).fg, "{width}");
    }
}

#[test]
fn a_long_name_loses_its_middle_and_no_character_is_cut() {
    assert_eq!(middle("api-orders", 10), "api-orders");
    assert_eq!(middle("the-orders-api-tests", 11), "the-or…ests");
    let family = "👩‍👩‍👧";
    let names = [
        "réécriture-des-pages-de-commande-été".to_owned(),
        "re\u{301}e\u{301}criture-des-pages-de-commande-e\u{301}te\u{301}".to_owned(),
        "エージェントの一覧を読みやすくする作業".to_owned(),
        format!("{family}{family}-launch-{family}{family}{family}"),
    ];
    for name in &names {
        let parts: Vec<&str> = name.graphemes(true).collect();
        for width in 0..=name.width() + 2 {
            let cut = middle(name, width);
            assert!(cut.width() <= width, "{width}: {cut}");
            if name.width() <= width {
                assert_eq!(&cut, name);
            } else if width >= 5 {
                let (start, end) = cut.split_once('…').unwrap();
                assert!(name.starts_with(start) && name.ends_with(end), "{cut}");
                // Each side is made of whole characters of the name.
                let (head, tail) = (start.graphemes(true), end.graphemes(true));
                assert!(head.zip(&parts).all(|(a, b)| a == *b), "{cut}");
                let last = parts.iter().rev();
                assert!(tail.rev().zip(last).all(|(a, b)| a == *b), "{cut}");
            }
        }
    }
}

#[test]
fn the_opinion_is_beside_the_state_never_in_its_place() {
    let mut app = on("lead-shop", snapshot());
    app.opinions = vec![opinion("web-checkout"), opinion("api-orders")];
    for (width, height) in SIZES {
        let buffer = drawn(&mut app, width, height);
        let text = line(&buffer, row_of(&app, "web-checkout"));
        assert!(text.contains("● working ◐ "), "{text}");
        assert!(text.contains("◐ The wording of the"), "{text}");
        // What blocks it is said first, and its opinion is still there.
        let text = line(&buffer, row_of(&app, "api-orders"));
        assert!(text.contains("◉ permission ◐ "), "{text}");
        assert!(!text.contains("The wording"), "{text}");
    }
}

fn click(app: &mut App, column: u16, row: u16) {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let down = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    app.pressed(down);
    app.mouse(down);
}

/// It is there for one under it, and is an agent as the others: what can be done with
/// it is done from the list too.
#[test]
fn a_click_chooses_a_parent_the_filter_keeps() {
    for id in ["lead-shop", "checkout"] {
        let mut app = on("docs-api", snapshot());
        app.filter = "docs-api".into();
        let mut buffer = Buffer::empty(Rect::new(0, 0, 200, 56));
        crate::draw::draw(&mut app, &mut buffer);
        let agent = app.agent(id).unwrap();
        assert!(app.stands(agent) && !app.shown(agent));
        let on_it = app.hits.iter().find(|(_, hit)| hit == id).unwrap().0;
        click(&mut app, on_it.right() - 2, on_it.y);
        assert_eq!(app.selected.as_deref(), Some(id));
        // The next picture keeps it.
        crate::draw::draw(&mut app, &mut buffer);
        assert_eq!(app.selected.as_deref(), Some(id));
        assert!(app.can(Do::Link).is_ok());
    }
}

#[test]
fn a_click_on_the_sign_folds_and_a_click_elsewhere_selects() {
    let mut app = on("lead-shop", snapshot());
    let mut buffer = Buffer::empty(Rect::new(0, 0, 200, 56));
    crate::draw::draw(&mut app, &mut buffer);
    let sign = |app: &App, id: &str| {
        let wanted = |press: &Press| matches!(press, Press::Fold(on) if on == id);
        app.presses
            .iter()
            .find(|(_, press)| wanted(press))
            .unwrap()
            .0
    };
    let on_it = sign(&app, "checkout");
    assert_eq!(buffer[(on_it.x, on_it.y)].symbol(), "▾");
    click(&mut app, on_it.x + 6, on_it.y);
    assert_eq!(app.selected.as_deref(), Some("checkout"));
    assert!(app.kept.folded.is_empty());
    app.selected = Some("docs-api".to_owned());
    click(&mut app, on_it.x, on_it.y);
    assert!(app.kept.folded.contains("checkout"));
    assert_eq!(
        app.selected.as_deref(),
        Some("checkout"),
        "never out of sight"
    );
    crate::draw::draw(&mut app, &mut buffer);
    let on_it = sign(&app, "checkout");
    assert_eq!(buffer[(on_it.x, on_it.y)].symbol(), "▸");
    click(&mut app, on_it.x, on_it.y);
    assert!(app.kept.folded.is_empty());
}

#[test]
fn the_frame_says_the_order_and_a_click_there_changes_it() {
    let mut app = on("lead-shop", big());
    for words in ["most urgent first", "latest first", "by name"] {
        for (width, height) in SIZES {
            let buffer = drawn(&mut app, width, height);
            let low = line(&buffer, height - 1);
            assert!(low.contains(&format!(" s {words} ")), "{low}");
            let key = |press: &Press| matches!(press, Press::Key(KeyCode::Char('s')));
            assert!(app.presses.iter().any(|(_, press)| key(press)));
        }
        app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    }
}

#[test]
fn what_is_out_of_sight_is_said_on_the_frame_and_the_selection_is_not() {
    let mut machine = big();
    for agent in &mut machine.agents {
        if agent.session_id == "try-ratatui" {
            agent.state = Some(AgentState::NeedsInput {
                request: InputRequest::Question,
            });
        }
    }
    for width in [40, 80, 200] {
        let mut app = on("offline-cart", machine.clone());
        let ids: Vec<String> = rows::all(&app).into_iter().map(|i| i.id).collect();
        for id in ids {
            app.selected = Some(id.clone());
            let buffer = drawn(&mut app, width, 10);
            let shown = whole(&buffer);
            row_of(&app, &id);
            // What an agent runs is no agent, and is seen without it.
            let runs = |y: u16| line(&buffer, y).contains(" runs ");
            let own = app.hits.iter().filter(|(at, _)| !runs(at.y));
            let mut ids: Vec<&String> = own.map(|(_, id)| id).collect();
            ids.retain(|id| app.agent(id).is_some());
            ids.sort();
            ids.dedup();
            let count = |edge: &str, mark: char| -> usize {
                let after = edge.split(mark).nth(1).unwrap_or_default();
                let digits = after.trim_start().split(|c: char| !c.is_ascii_digit());
                digits.into_iter().next().unwrap().parse().unwrap_or(0)
            };
            let (top, low) = (line(&buffer, 0), line(&buffer, 9));
            let hidden = count(&top, '▴') + count(&low, '▾');
            assert_eq!(
                hidden + ids.len(),
                app.urgent().len(),
                "{width} {id}\n{shown}"
            );
            let waits = ids.iter().any(|id| *id == "try-ratatui");
            assert_eq!(format!("{top}{low}").contains("1 waits"), !waits, "{shown}");
        }
    }
}

/// The name is said once: beside it, only what it leaves to say.
#[test]
fn the_words_beside_what_an_agent_runs_never_repeat_its_name() {
    let asked = "read every page of the guide and say which ones speak of the list";
    let mut machine = snapshot();
    let mut agents = machine.agents.iter_mut();
    let api = agents.find(|a| a.session_id == "api-orders").unwrap();
    let model = api.drones[0].clone();
    let one = |source: DroneSource, kind: &str, name: Option<&str>| Drone {
        source,
        kind: kind.to_owned(),
        name: name.map(str::to_owned),
        task: None,
        last: None,
        ..model.clone()
    };
    api.drones = vec![
        one(DroneSource::Subagent, "Explore", None),
        one(DroneSource::Subagent, "Plan", Some("the way in")),
        one(DroneSource::Command, "bash", Some("cargo test")),
        one(DroneSource::Subagent, "Explore", Some(asked)),
    ];
    let mut app = on("lead-shop", machine);
    let buffer = drawn(&mut app, 200, 56);
    let does = title(&buffer, "WHAT IT DOES").unwrap();
    let y = row_of(&app, "api-orders");
    let beside: Vec<String> = (y + 1..=y + 4)
        .map(|y| line(&buffer, y).chars().skip(usize::from(does)).collect())
        .map(|words: String| words.trim_end_matches(['┃', ' ']).to_owned())
        .collect();
    assert_eq!(beside[..3], ["", "Plan", ""]);
    // Its column cut it: here it is read further.
    assert!(
        beside[3].starts_with("read every page of the guide and say"),
        "{beside:?}"
    );
}

/// The words of its card, without the age of a rest that is not that of the mission.
#[test]
fn a_mission_whose_coordinator_rests_says_how_many_work() {
    let mut app = on("lead-shop", big());
    for (width, height) in SIZES {
        let buffer = drawn(&mut app, width, height);
        let state = title(&buffer, "STATE").unwrap();
        // The third one is out of sight on the smallest screen.
        for mission in ["mission-mobile", "mission-search"] {
            let y = row_of(&app, mission);
            let text = line(&buffer, y);
            assert!(text.contains("● 2 at work "), "{text}");
            assert!(!text.contains("idle") && !text.contains("9 min"), "{text}");
            assert_eq!(buffer[(state, y)].style().fg, fg(theme::BLUE).fg);
        }
    }
}

#[test]
fn what_an_agent_runs_is_read_in_the_same_columns_and_chooses_it() {
    let mut app = on("lead-shop", snapshot());
    for (width, height) in SIZES {
        let buffer = drawn(&mut app, width, height);
        let (state, since) = (
            title(&buffer, "STATE").unwrap(),
            title(&buffer, "SINCE").unwrap(),
        );
        let rows: Vec<u16> = app
            .hits
            .iter()
            .filter(|(_, id)| id == "api-orders")
            .map(|(rect, _)| rect.y)
            .collect();
        assert_eq!(rows.len(), 5, "{}", whole(&buffer));
        for y in &rows[1..] {
            let words: String = (state..since).map(|x| buffer[(x, *y)].symbol()).collect();
            assert!(words.trim_end().ends_with(" runs"), "{words}");
        }
        let monitor = line(&buffer, rows[2]);
        assert!(monitor.contains("watch the build"), "{monitor}");
        assert!(monitor.contains("compiling volee-daemon"), "{monitor}");
    }
}

/// The name the daemon gives, never the command as it was typed, and how it ended as
/// it is said everywhere: what nobody knows is not called done, nor failed.
#[test]
fn what_failed_says_its_exit_code_and_no_command_is_shown_as_typed() {
    let mut machine = snapshot();
    let mut agents = machine.agents.iter_mut();
    let api = agents.find(|a| a.session_id == "api-orders");
    let runs = &mut api.unwrap().drones;
    let model = runs[0].clone();
    *runs = [
        (How::Failed, Some(101), "cargo test"),
        (How::Stopped, None, "stopped-one"),
        (How::Unknown, None, "unknown-one"),
    ]
    .into_iter()
    .map(|(how, code, name)| Drone {
        id: name.to_owned(),
        source: DroneSource::Command,
        name: Some(name.to_owned()),
        task: Some(format!("TOKEN=secret {name} /private/place")),
        ended_at: Some(NOW),
        // What an older window reads.
        end: DroneEnd::Failed,
        how: Some(how),
        code,
        stays: how == How::Failed,
        ..model.clone()
    })
    .collect();
    let mut app = on("lead-shop", machine);
    for (width, height) in SIZES {
        let buffer = drawn(&mut app, width, height);
        let text = whole(&buffer);
        assert!(
            !text.contains("secret") && !text.contains("private"),
            "{text}"
        );
        let row = text.lines().find(|row| row.contains("cargo test"));
        assert!(row.unwrap().contains("✗ failed, exit 101 "), "{text}");
        // Only a failure is worth a look once it is over.
        assert!(
            !text.contains("stopped-one") && !text.contains("unknown-one"),
            "{text}"
        );
    }
    let buffer = drawn(&mut app, 40, 24);
    let text = whole(&buffer);
    assert!(text.contains("✗ failed "), "{text}");
}

#[test]
fn the_curve_leaves_with_the_animations() {
    let mut app = on("lead-shop", big());
    app.act.settings.animations = true;
    app.connection = crate::app::Connection::Online;
    let live = drawn(&mut app, 280, 40);
    assert!(title(&live, "ACTIVITY").is_some());
    app.act.settings.animations = false;
    let still = drawn(&mut app, 280, 40);
    assert_eq!(title(&still, "ACTIVITY"), None);
    assert!(title(&still, "MODEL").is_some());
}

#[test]
fn nothing_leaves_the_frame_and_no_line_in_it_is_empty() {
    for machine in [snapshot(), big(), deep()] {
        let mut app = on("lead-shop", machine);
        for width in 40..=300 {
            for height in [24, 40] {
                let buffer = drawn(&mut app, width, height);
                let shown = whole(&buffer);
                let lines = rows::lines(&app).len();
                let full = usize::from(height - 3).min(lines);
                for y in 1..height - 1 {
                    let side = buffer[(width - 1, y)].symbol();
                    assert_eq!(side, buffer[(0, y)].symbol(), "{width}\n{shown}");
                    let inside = (1..width - 1).map(|x| buffer[(x, y)].symbol());
                    let empty = inside.collect::<String>().trim().is_empty();
                    assert_eq!(empty, usize::from(y) > full + 1, "{width} {y}\n{shown}");
                }
            }
        }
    }
}

#[test]
fn the_list_at_the_four_sizes() {
    for (width, height) in SIZES {
        let mut app = on("api-orders", deep());
        app.opinions = vec![opinion("web-checkout")];
        let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
        crate::draw::draw(&mut app, &mut buffer);
        let lines: Vec<String> = (0..height)
            .map(|y| line(&buffer, y).trim_end().to_owned())
            .collect();
        insta::assert_snapshot!(format!("list_{width}x{height}"), lines.join("\n"));
    }
}

fn wheel(app: &mut App, down: bool) {
    use ratatui::crossterm::event::{MouseEvent, MouseEventKind};
    app.mouse(MouseEvent {
        kind: if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        },
        column: app.width / 2,
        row: 8,
        modifiers: KeyModifiers::NONE,
    });
}

fn draws(app: &mut App, (width, height): (u16, u16)) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
    whole(&buffer)
}

/// Whether the list has the row of `id`: the rail may show it too.
fn listed(app: &App, id: &str) -> bool {
    let lines = rows::lines(app);
    let on = |line: &Line| matches!(&line.shows, Shows::Row(item) if item.id == id);
    let at = lines.iter().position(on).unwrap();
    (app.roll.top..app.roll.top + app.roll.room).contains(&at)
}

/// It scrolls and nothing else (ADR 0071, point 11).
#[test]
fn the_wheel_does_nothing_while_the_whole_list_is_on_the_screen() {
    for size in [(280, 84), (200, 56)] {
        for zone in [Zone::View, Zone::Rail] {
            let mut app = on("lead-shop", big());
            app.zone = zone;
            let before = draws(&mut app, size);
            for down in [true, true, false] {
                wheel(&mut app, down);
                assert_eq!(draws(&mut app, size), before, "{size:?}");
            }
            assert_eq!(app.selected.as_deref(), Some("lead-shop"));
        }
    }
}

#[test]
fn the_wheel_scrolls_the_list_and_a_key_shows_the_selected_agent_again() {
    let size = (120, 20);
    let mut app = on("lead-shop", big());
    draws(&mut app, size);
    assert!(listed(&app, "lead-shop"));
    // Beyond the end it goes no further, and comes back at once.
    for _ in 0..200 {
        wheel(&mut app, true);
    }
    let end = draws(&mut app, size);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    assert!(!listed(&app, "lead-shop") && listed(&app, "try-ratatui"));
    wheel(&mut app, false);
    assert_ne!(draws(&mut app, size), end);
    wheel(&mut app, true);
    assert_eq!(draws(&mut app, size), end);
    // What the agents do does not bring it back.
    let mut later = big();
    later.agents[2].since = Some(NOW);
    app.by_itself(|app| app.take(later));
    draws(&mut app, size);
    assert!(!listed(&app, "lead-shop"));
    // What opens over the list and closes gives back the same screen.
    let there = draws(&mut app, size);
    for opens in ['M', 'J', 'W', '?', ' '] {
        app.key(KeyEvent::new(KeyCode::Char(opens), KeyModifiers::NONE));
        assert!(!app.nothing_over(), "{opens}");
        draws(&mut app, size);
        app.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.nothing_over(), "{opens}");
        assert_eq!(draws(&mut app, size), there, "{opens}");
        assert_eq!(app.selected.as_deref(), Some("lead-shop"), "{opens}");
    }
    app.key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    draws(&mut app, size);
    let selected = app.selected.clone().unwrap();
    assert_ne!(selected, "lead-shop");
    assert!(listed(&app, &selected), "{selected}");
}

/// The rows do not run away from the mouse.
#[test]
fn a_click_on_a_row_moves_nothing() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let size = (120, 20);
    let mut app = on("lead-shop", big());
    draws(&mut app, size);
    wheel(&mut app, true);
    wheel(&mut app, true);
    draws(&mut app, size);
    let top = app.roll.top;
    assert!(top > 0);
    let (at, id) = app.hits.last().cloned().unwrap();
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at.x + at.width / 2,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    });
    draws(&mut app, size);
    assert_eq!(app.selected.as_ref(), Some(&id));
    assert_eq!(app.roll.top, top);
}

/// ADR 0067: the row says it as the card does.
#[test]
fn what_volee_waits_for_about_the_settings_of_an_agent_is_said_on_its_row() {
    use volee_proto::tune::{CARD_PREFIX, Change, Progress, Wanted};
    let mut machine = snapshot();
    let mut card = machine.decisions[0].clone();
    card.id = format!("{CARD_PREFIX}1");
    card.session_id = "docs-api".to_owned();
    card.summary = "Change its model to opus?".to_owned();
    machine.decisions.push(card);
    for agent in &mut machine.agents {
        if agent.session_id == "web-checkout" {
            agent.state = Some(AgentState::Stopped);
            agent.change = Some(Change {
                wanted: Wanted::default(),
                by: None,
                asked_at: NOW,
                since: NOW,
                progress: Progress::Stopped,
                doubt: Some("nobody lists it".to_owned()),
                gone: false,
            });
        }
    }
    let mut app = on("lead-shop", machine);
    let buffer = drawn(&mut app, 200, 56);
    let row = line(&buffer, row_of(&app, "docs-api"));
    assert!(row.contains("Change its model to opus?"), "{row}");
    let row = line(&buffer, row_of(&app, "web-checkout"));
    assert!(row.contains("◉ waits for you"), "{row}");
    assert!(
        row.contains("Stopped for a change of its settings"),
        "{row}"
    );
}

/// ADR 0068: the name the person gave to a mission, wherever a row says it.
#[test]
fn a_mission_has_the_name_the_person_gave_it() {
    let mut machine = snapshot();
    machine.missions = vec![volee_proto::ui::MissionCard {
        name: "checkout".to_owned(),
        shown: Some("One cart".to_owned()),
        ..volee_proto::ui::MissionCard::default()
    }];
    for agent in &mut machine.agents {
        if agent.session_id == "try-ratatui" {
            agent.left_by = Some("checkout".to_owned());
        }
    }
    let mut app = on("try-ratatui", machine);
    let buffer = drawn(&mut app, 200, 56);
    let row = line(&buffer, row_of(&app, "checkout"));
    assert!(row.contains("▣ One cart"), "{row}");
    let shown = whole(&buffer);
    assert!(shown.contains("left by the mission One cart"), "{shown}");
    assert!(!shown.contains("mission checkout"), "{shown}");
}

/// Whether `id` is on screen in the shape that is drawn, the rail aside.
fn in_sight(app: &App, id: &str) -> bool {
    if app.shape == Shape::List {
        return listed(app, id);
    }
    let tree = app.zoom.area;
    let mut hits = app.hits.iter();
    hits.any(|(at, on)| on == id && tree.intersects(*at))
}

/// `v` does it as any key; the click on the name of the other shape does too.
#[test]
fn the_other_shape_opens_on_the_selected_agent_after_the_wheel() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let size = (120, 20);
    for (from, to) in [(Shape::Tree, Shape::List), (Shape::List, Shape::Tree)] {
        let mut app = on("lead-shop", big());
        // Each was left at its end by the wheel.
        for shape in [to, from] {
            app.shape = shape;
            draws(&mut app, size);
            for _ in 0..200 {
                wheel(&mut app, true);
            }
            draws(&mut app, size);
            assert!(!in_sight(&app, "lead-shop"), "{shape:?}");
        }
        let mut presses = app.presses.iter();
        let name = presses.find(|(_, press)| matches!(press, Press::Shape(shape) if *shape == to));
        let at = name.unwrap().0;
        app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: at.x,
            row: at.y,
            modifiers: KeyModifiers::NONE,
        });
        draws(&mut app, size);
        assert_eq!(app.shape, to);
        assert_eq!(app.selected.as_deref(), Some("lead-shop"));
        assert!(in_sight(&app, "lead-shop"), "{to:?}");
    }
}

/// It comes and goes beside the state and in what a fold hides: every column stays.
#[test]
fn no_column_moves_for_an_opinion() {
    let mut app = on("lead-shop", big());
    app.kept.folded.insert("mission-billing".to_owned());
    app.kept.sort = Sort::Name;
    let mut quiet = Vec::new();
    for width in 40..=300 {
        quiet.push(line(&drawn(&mut app, width, 40), 1));
    }
    let agents = app.snapshot.agents.iter();
    app.opinions = agents.map(|a| opinion(&a.session_id)).collect();
    for (width, before) in (40..=300).zip(quiet) {
        let buffer = drawn(&mut app, width, 40);
        assert_eq!(line(&buffer, 1), before, "{width}");
        let row = line(&buffer, row_of(&app, "mission-billing"));
        assert!(row.contains("◐3"), "{width}: {row}");
    }
}

#[test]
fn a_heading_says_the_opinion_its_fold_hides_and_who_waits_first() {
    let mut machine = snapshot();
    machine.decisions.clear();
    let mut app = on("lead-shop", machine);
    app.kept.folded.insert(rows::OWN.to_owned());
    app.opinions = vec![opinion("nightly-deps")];
    let buffer = drawn(&mut app, 120, 40);
    let row = line(&buffer, row_of(&app, rows::OWN));
    assert!(row.contains(", ◐ 1 opinion"), "{row}");
}

#[test]
fn the_list_says_that_the_filter_shows_nobody() {
    let mut app = on("lead-shop", snapshot());
    app.filter = "nobody-has-this-name".into();
    for (width, height) in SIZES {
        let text = whole(&drawn(&mut app, width, height));
        assert!(text.contains("The filter shows nobody."), "{text}");
        assert!(text.contains("esc shows everybody"), "{text}");
    }
}
