//! The cards as the person sees them: every mission and agent of a busy machine,
//! at each size, by the arrows and by the mouse.

use std::collections::BTreeSet;

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::style::Color;
use volee_core::AgentState::{self, Idle, Working};
use volee_core::state::InputRequest;
use volee_proto::letters::Letter;
use volee_proto::questions::FeedbackCard;
use volee_proto::ui::{DecisionCard, DecisionKind, DroneEnd, Snapshot, WaitsForPerson};

use super::coat::{coat, faint, pale};
use super::*;
use crate::fixture::{NOW, agent, changes, minutes};

const SIZES: [(u16, u16); 4] = [(280, 84), (200, 56), (120, 40), (80, 24)];

/// A lead with `missions`, one to three agents in each, and two sessions on their
/// own. All of them work.
fn busy(missions: usize) -> Snapshot {
    let mut machine = Snapshot::default();
    let main = |id: &str, place, above| agent(id, place, above, "shop", "main", Working, 2);
    machine.agents.push(main("lead", Place::Lead, None));
    for n in 0..missions {
        let id = format!("chief-{n:02}");
        let mut chief = main(&id, Place::Mission, Some("lead"));
        chief.mission = Some(format!("goal-{n:02}"));
        machine.agents.push(chief);
        for at in 0..=n % 3 {
            let name = format!("hand-{n:02}-{at}");
            let mut hand = agent(&name, Place::Worker, Some(&id), "shop", &name, Working, 1);
            hand.mission = Some(format!("goal-{n:02}"));
            hand.changes = Some(changes(3, 40, 2, 1));
            hand.doing_for = Some("Write the tests of the cart".to_owned());
            machine.agents.push(hand);
        }
    }
    for name in ["alone-a", "alone-b"] {
        machine.agents.push(main(name, Place::Own, None));
    }
    volee_proto::plumage::dress(&mut machine);
    machine
}

/// The same machine where the missions past `awake` rest for an hour.
fn drowsy(missions: usize, awake: usize) -> Snapshot {
    let mut machine = busy(missions);
    for agent in &mut machine.agents {
        let number = agent.mission.as_deref().and_then(|m| m[5..].parse().ok());
        if number.is_some_and(|n: usize| n >= awake) {
            agent.state = Some(Idle);
            agent.since = Some(minutes(60));
        }
    }
    machine
}

fn on(selected: &str, machine: Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(machine);
    app.selected = Some(selected.to_owned());
    app
}

fn draws(app: &mut App, (width, height): (u16, u16)) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    crate::draw::draw(app, &mut buffer);
    buffer
}

fn text(buffer: &Buffer) -> String {
    let rows = (0..buffer.area.height).map(|y| row(buffer, buffer.area, y));
    rows.collect::<Vec<_>>().join("\n")
}

fn row(buffer: &Buffer, area: Rect, y: u16) -> String {
    let cells = (area.x..area.right()).map(|x| buffer[(x, y)].symbol());
    cells.collect()
}

fn key(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

/// Where the card of an agent is, in the Tree and not in the rail.
fn card(app: &App, id: &str) -> Option<Rect> {
    let tree = app.zoom.area;
    let mut hits = app.hits.iter();
    let here = hits.find(|(at, hit)| hit == id && tree.intersection(*at) == *at);
    here.map(|(at, _)| *at)
}

fn ids(app: &App) -> Vec<String> {
    let agents = app.snapshot.agents.iter();
    agents.map(|a| a.session_id.clone()).collect()
}

#[test]
fn the_selected_agent_is_on_screen_and_who_is_not_is_counted() {
    for missions in [1, 5, 12] {
        for size in SIZES {
            let mut app = on("lead", busy(missions));
            for id in ids(&app) {
                app.selected = Some(id.clone());
                let buffer = draws(&mut app, size);
                let at = card(&app, &id).unwrap_or_else(|| panic!("{size:?} {id}"));
                let top = row(&buffer, at, at.y);
                assert!(top.contains(&id[..8.min(id.len())]), "{size:?} {top}");
                let tree = app.zoom.area;
                let edges = [tree.y, tree.bottom() - 1].map(|y| row(&buffer, tree, y));
                let counted = edges.iter().any(|edge| edge.contains(['▴', '▾']));
                let all = ids(&app).iter().all(|id| card(&app, id).is_some());
                assert!(counted || all, "{size:?} {id}: {edges:?}");
            }
        }
    }
}

#[test]
fn nobody_moves_when_states_change() {
    let places = |app: &App| -> Vec<(String, Rect)> {
        let ids = ids(app).into_iter();
        ids.filter_map(|id| card(app, &id).map(|at| (id, Rect { height: 1, ..at })))
            .collect()
    };
    let asks = AgentState::NeedsInput {
        request: InputRequest::Question,
    };
    for missions in [1, 5, 12] {
        for size in SIZES {
            let mut app = on("lead", busy(missions));
            draws(&mut app, size);
            let before = places(&app);
            for state in [Idle, asks.clone(), AgentState::Failed, Working] {
                let mut machine = busy(missions);
                for agent in &mut machine.agents {
                    agent.state = Some(state.clone());
                    agent.doing_for = None;
                    agent.drones.push(Drone {
                        id: "1".to_owned(),
                        kind: "bash".to_owned(),
                        started_at: minutes(1),
                        ..Drone::default()
                    });
                }
                app.take(machine);
                draws(&mut app, size);
                let after = places(&app);
                // A card may be shorter, so another one may show under it.
                for (id, at) in &before {
                    let now = after.iter().find(|(other, _)| other == id);
                    assert_eq!(now.map(|(_, at)| at), Some(at), "{size:?} {id} {state:?}");
                }
            }
        }
    }
}

/// The places are given without looking at what runs, in the shortest ones where a
/// row is kept free under it as in those just under them.
#[test]
fn a_command_that_starts_ends_or_fails_moves_nobody() {
    let places = |app: &App| {
        let (wide, high) = app.room();
        let trunk = app.trunk(wide, high);
        let slots = trunk.plan.slots.iter();
        let slots = slots.map(|s| (s.id.to_owned(), (s.x, s.y, s.width, s.height)));
        (trunk.plan.high, slots.collect::<Vec<_>>())
    };
    let command = |n: i64, ended: bool, end: DroneEnd| Drone {
        id: n.to_string(),
        kind: "bash".to_owned(),
        task: Some(format!("Test part {n}")),
        started_at: minutes(5) + n,
        ended_at: ended.then(|| minutes(1)),
        end,
        ..Drone::default()
    };
    let mut seen = BTreeSet::new();
    for rows in 24..84 {
        let mut app = on("lead", busy(3));
        draws(&mut app, (200, rows));
        let (high, before) = places(&app);
        seen.insert(high);
        for (count, ended, end) in [
            (1, false, DroneEnd::Done),
            (2, false, DroneEnd::Done),
            (4, false, DroneEnd::Done),
            (4, true, DroneEnd::Failed),
            (4, true, DroneEnd::Done),
        ] {
            let mut machine = busy(3);
            for agent in &mut machine.agents {
                agent.drones = (0..count).map(|n| command(n, ended, end)).collect();
            }
            app.take(machine);
            draws(&mut app, (200, rows));
            assert_eq!(
                places(&app).1,
                before,
                "{rows} rows, {count} {ended} {end:?}"
            );
            let (wide, tall) = app.room();
            for slot in &app.trunk(wide, tall).plan.slots {
                let taken = Face::of(&app, slot).unwrap().taken();
                assert!(
                    taken <= slot.height,
                    "{rows} rows: {} takes {taken}",
                    slot.id
                );
            }
        }
    }
    assert!([6, 7].iter().all(|high| seen.contains(high)), "{seen:?}");
}

#[test]
fn the_arrows_reach_every_card_and_the_lead_again() {
    for missions in [1, 5, 12] {
        for size in SIZES {
            let mut app = on("lead", busy(missions));
            draws(&mut app, size);
            let mut seen = vec!["lead".to_owned()];
            let mut at = 0;
            while let Some(id) = seen.get(at).cloned() {
                for way in [KeyCode::Up, KeyCode::Down, KeyCode::Left, KeyCode::Right] {
                    app.selected = Some(id.clone());
                    key(&mut app, way);
                    let next = app.selected.clone().unwrap();
                    if !seen.contains(&next) {
                        seen.push(next);
                    }
                }
                at += 1;
            }
            let (seen, all): (BTreeSet<_>, BTreeSet<_>) =
                (seen.into_iter().collect(), ids(&app).into_iter().collect());
            assert_eq!(seen, all, "{size:?} {missions}");
        }
    }
}

#[test]
fn a_click_finds_the_card_that_is_drawn_there() {
    for size in SIZES {
        let mut app = on("lead", busy(5));
        draws(&mut app, size);
        for id in ids(&app) {
            let Some(at) = card(&app, &id) else { continue };
            app.mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: at.x + at.width / 2,
                row: at.y,
                modifiers: KeyModifiers::NONE,
            });
            assert_eq!(app.selected.as_deref(), Some(id.as_str()), "{size:?}");
            // The view may have moved, never so that this card left it.
            draws(&mut app, size);
            assert!(card(&app, &id).is_some(), "{size:?} {id}");
        }
    }
}

fn wheel(app: &mut App, down: bool) {
    let tree = app.zoom.area;
    app.mouse(MouseEvent {
        kind: if down {
            MouseEventKind::ScrollDown
        } else {
            MouseEventKind::ScrollUp
        },
        column: tree.x + tree.width / 2,
        row: tree.y + tree.height / 2,
        modifiers: KeyModifiers::NONE,
    });
}

/// It scrolls and nothing else (ADR 0071, point 11).
#[test]
fn the_wheel_does_nothing_while_all_is_on_the_screen() {
    for size in [(280, 84), (200, 56)] {
        for zone in [Zone::View, Zone::Rail] {
            let mut app = on("lead", busy(1));
            app.zone = zone;
            let before = draws(&mut app, size);
            assert!(ids(&app).iter().all(|id| card(&app, id).is_some()));
            for down in [true, true, false] {
                wheel(&mut app, down);
                assert_eq!(draws(&mut app, size), before, "{size:?}");
            }
            assert_eq!(app.selected.as_deref(), Some("lead"));
        }
    }
}

#[test]
fn the_wheel_scrolls_and_the_view_stays_there_until_a_key() {
    let size = (120, 40);
    let mut app = on("lead", busy(12));
    draws(&mut app, size);
    assert!(card(&app, "lead").is_some());
    // Beyond the end it goes no further, and comes back at once.
    for _ in 0..200 {
        wheel(&mut app, true);
    }
    let end = draws(&mut app, size);
    assert_eq!(app.selected.as_deref(), Some("lead"));
    assert!(card(&app, "lead").is_none());
    wheel(&mut app, false);
    assert_ne!(draws(&mut app, size), end);
    wheel(&mut app, true);
    assert_eq!(draws(&mut app, size), end);
    // What the agents do does not bring it back.
    let mut later = busy(12);
    later.agents[1].state = Some(Idle);
    app.take(later);
    draws(&mut app, size);
    assert!(card(&app, "lead").is_none());
    // A click takes the card that is under the mouse, and the view stays.
    let shown = |app: &App| -> Vec<String> {
        let all = ids(app).into_iter();
        all.filter(|id| card(app, id).is_some()).collect()
    };
    let there = shown(&app);
    let one = there.iter().find(|id| id.starts_with("hand")).unwrap();
    let at = card(&app, one).unwrap();
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at.x + at.width / 2,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    });
    draws(&mut app, size);
    assert_eq!(app.selected.as_ref(), Some(one));
    assert!(card(&app, one).is_some());
}

fn click(app: &mut App, at: Rect) {
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at.x + at.width / 2,
        row: at.y,
        modifiers: KeyModifiers::NONE,
    });
}

/// In the rail it asks to see that agent, the one already selected too. On a card
/// that is wholly on the screen, nothing has to move.
#[test]
fn a_click_after_the_wheel_shows_the_agent_and_moves_the_view_only_for_that() {
    let size = (120, 40);
    let mut app = on("lead", busy(12));
    draws(&mut app, size);
    for _ in 0..200 {
        wheel(&mut app, true);
    }
    draws(&mut app, size);
    assert!(card(&app, "lead").is_none());
    let tree = app.zoom.area;
    let mut hits = app.hits.iter();
    let rail = hits.find(|(at, id)| id == "lead" && !tree.intersects(*at));
    let rail = rail.map(|(at, _)| *at).unwrap();
    click(&mut app, rail);
    draws(&mut app, size);
    assert_eq!(app.selected.as_deref(), Some("lead"));
    assert!(card(&app, "lead").is_some());

    for _ in 0..4 {
        wheel(&mut app, true);
    }
    draws(&mut app, size);
    let top = app.zoom.top;
    assert!(top > 0);
    let (width, height) = app.room();
    let slots = app.trunk(width, height).plan.slots;
    let whole = slots
        .iter()
        .find(|slot| slot.id != "lead" && slot.y >= top && slot.bottom() <= top + height);
    let one = whole.unwrap().id.to_owned();
    let at = card(&app, &one).unwrap();
    click(&mut app, at);
    draws(&mut app, size);
    assert_eq!(app.selected.as_ref(), Some(&one));
    assert_eq!((app.zoom.top, card(&app, &one)), (top, Some(at)));
}

/// What opens over the tree and closes gives back the same screen; an arrow is
/// for the selected agent, and shows it.
#[test]
fn a_window_leaves_the_tree_where_the_wheel_put_it_and_an_arrow_does_not() {
    let size = (120, 40);
    let mut app = on("lead", busy(12));
    draws(&mut app, size);
    for _ in 0..200 {
        wheel(&mut app, true);
    }
    let there = draws(&mut app, size);
    assert!(card(&app, "lead").is_none());
    for opens in ['M', 'J', 'W', '?', ' '] {
        key(&mut app, KeyCode::Char(opens));
        assert!(!app.nothing_over(), "{opens}");
        draws(&mut app, size);
        key(&mut app, KeyCode::Esc);
        assert!(app.nothing_over(), "{opens}");
        assert_eq!(draws(&mut app, size), there, "{opens}");
        assert_eq!(app.selected.as_deref(), Some("lead"), "{opens}");
    }
    key(&mut app, KeyCode::Down);
    draws(&mut app, size);
    let selected = app.selected.clone().unwrap();
    assert!(card(&app, &selected).is_some(), "{selected}");
}

/// A letter on its way to an agent, or a report to its lead, is not for the person.
#[test]
fn a_letter_keeps_no_mission_open_and_a_question_does() {
    let size = (120, 40);
    let mut machine = drowsy(12, 2);
    let rests = |machine: &Snapshot| {
        let mut app = on("lead", machine.clone());
        draws(&mut app, size);
        let (width, height) = app.room();
        let slots = app.trunk(width, height).plan.slots;
        let reduced = slots.iter().filter(|slot| slot.reduced());
        reduced.map(|slot| slot.id.to_owned()).collect::<Vec<_>>()
    };
    let before = rests(&machine);
    assert_ne!(before, Vec::<String>::new());
    for agent in &mut machine.agents {
        agent.letter = Some(Letter {
            session_id: agent.session_id.clone(),
            text: "Read the plan again.".to_owned(),
            ..Letter::default()
        });
    }
    assert_eq!(rests(&machine), before);
    // An opinion one of its agents would like is for the person to read.
    let hand = format!("hand-{}-0", &before[0][6..]);
    machine.opinions = vec![opinion(1, &hand, TOTAL)];
    assert!(!rests(&machine).contains(&before[0]));
    machine.opinions.clear();
    assert_eq!(rests(&machine), before);
    // What volee asks the person about one of its agents does too, though the agent
    // itself waits for nothing.
    let mut card = asks(&hand, "Change its model?");
    card.id = format!("{}1", volee_proto::tune::CARD_PREFIX);
    machine.decisions = vec![card];
    assert!(!rests(&machine).contains(&before[0]));
}

#[test]
fn a_mission_at_rest_is_one_card_until_one_of_its_agents_is_selected() {
    let size = (120, 40);
    let mut app = on("lead", drowsy(12, 2));
    let shown = |app: &mut App| {
        draws(app, size);
        let (width, height) = app.room();
        let cards = app.trunk(width, height);
        let reduced = cards.plan.slots.iter().filter(|slot| slot.reduced());
        reduced.map(|slot| slot.id.to_owned()).collect::<Vec<_>>()
    };
    let reduced = shown(&mut app);
    let chief = reduced.first().expect("one is at rest").clone();
    let hand = format!("hand-{}-0", &chief[6..]);
    // The arrows pass on its card without opening it.
    app.selected = Some(chief.clone());
    assert!(shown(&mut app).contains(&chief));
    let buffer = draws(&mut app, size);
    let at = card(&app, &chief).unwrap();
    let said: String = (at.y..at.bottom()).map(|y| row(&buffer, at, y)).collect();
    assert!(said.contains(" at rest"), "{said}");
    assert!(!app.on_the_canvas().contains(&hand));
    // One of its agents, chosen in the rail: all of them are there.
    app.selected = Some(hand.clone());
    assert!(!shown(&mut app).contains(&chief));
    assert!(card(&app, &hand).is_some());
    // From it to its coordinator, nothing jumps.
    app.selected = Some(chief.clone());
    assert!(!shown(&mut app).contains(&chief));
    app.selected = Some("lead".to_owned());
    assert!(shown(&mut app).contains(&chief));
}

#[test]
fn a_mission_keeps_its_side_when_others_come_and_go() {
    let size = (200, 56);
    let mut app = on("lead", busy(6));
    draws(&mut app, size);
    let side_of = |app: &App, id: &str| {
        let (width, height) = app.room();
        app.trunk(width, height).plan.slot(id).unwrap().side
    };
    let chiefs: Vec<String> = (0..6).map(|n| format!("chief-{n:02}")).collect();
    let before: Vec<_> = chiefs.iter().map(|id| side_of(&app, id)).collect();
    let mut fewer = busy(6);
    fewer
        .agents
        .retain(|a| a.mission.as_deref() != Some("goal-00"));
    for machine in [fewer, busy(12), busy(6)] {
        app.take(machine);
        draws(&mut app, size);
        for (id, was) in chiefs.iter().zip(&before).skip(1) {
            assert_eq!(side_of(&app, id), *was, "{id}");
        }
    }
}

/// A question of `session` that volee holds.
fn opinion(id: i64, session: &str, text: &str) -> FeedbackCard {
    FeedbackCard {
        id,
        session_id: Some(session.to_owned()),
        asked_by: session.to_owned(),
        text: text.to_owned(),
        look: None,
        answers: Vec::new(),
        about: None,
        since: minutes(1),
        lost: None,
        typed: None,
    }
}

/// How the card of `hand-00-0` shows it: the mark, its line, and whether the frame
/// is yellow; then what the frame says of its state.
fn seen_on_the_card(app: &mut App) -> (bool, bool, bool, bool) {
    let buffer = draws(app, (200, 56));
    let at = card(app, "hand-00-0").unwrap();
    let rows: Vec<String> = (at.y..at.bottom()).map(|y| row(&buffer, at, y)).collect();
    let line = |row: &String| row.contains("◐ Is the total");
    (
        rows[0].contains('◐'),
        rows[1..].iter().any(line),
        buffer[(at.x, at.y)].fg == Color::from(theme::YELLOW),
        rows[0].contains("working"),
    )
}

const TOTAL: &str = "Is the total easier to find at the top?";

/// It is read in what the daemon says, and it is beside the state (ADR 0072).
#[test]
fn an_opinion_given_is_no_longer_on_the_card() {
    let mut machine = busy(3);
    let mut app = on("lead", machine.clone());
    assert_eq!(seen_on_the_card(&mut app), (false, false, false, true));
    machine.opinions = vec![opinion(1, "hand-00-0", TOTAL)];
    app.take(machine.clone());
    assert_eq!(seen_on_the_card(&mut app), (true, true, true, true));
    // The answer is a letter that may still be on its way: the mark is gone.
    machine.opinions.clear();
    let hand = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    hand.unwrap().letter = Some(Letter {
        session_id: "hand-00-0".to_owned(),
        text: "Yes, keep it there.".to_owned(),
        ..Letter::default()
    });
    app.take(machine);
    assert_eq!(seen_on_the_card(&mut app), (false, false, false, true));
}

#[test]
fn an_opinion_withdrawn_is_no_longer_on_the_card() {
    let mut machine = busy(3);
    machine.opinions = vec![
        opinion(1, "hand-00-0", "Which of the two names is clearer?"),
        opinion(2, "hand-00-0", TOTAL),
    ];
    let mut app = on("lead", machine.clone());
    // The oldest one is said; without it, the other one is.
    assert_eq!(seen_on_the_card(&mut app), (true, false, true, true));
    machine.opinions.remove(0);
    app.take(machine.clone());
    assert_eq!(seen_on_the_card(&mut app), (true, true, true, true));
    machine.opinions.clear();
    app.take(machine);
    assert_eq!(seen_on_the_card(&mut app), (false, false, false, true));
}

/// Out of sight, who waits is counted first, then who would like an opinion.
#[test]
fn an_opinion_out_of_sight_is_counted_after_who_waits() {
    let gone = |waits, opinions| Gone {
        agents: 4,
        waits,
        opinions,
    };
    let says = |waits, opinions, room| {
        let gone = gone(waits, opinions);
        let color = gone.style().fg;
        (gone.words("▾", room).unwrap(), color)
    };
    let red = Some(Color::from(theme::RED));
    let yellow = Some(Color::from(theme::YELLOW));
    let (both, color) = says(1, 2, u16::MAX);
    assert!(
        both.starts_with(" ▾ 4 more · ") && both.ends_with(" · ◐ 2 "),
        "{both}"
    );
    assert_eq!(color, red);
    assert_eq!(
        says(0, 1, u16::MAX),
        (" ▾ 4 more · ◐ 1 ".to_owned(), yellow)
    );
    assert_eq!(says(0, 1, 11).0, " ▾ 4 · ◐ 1 ");
    assert_eq!(says(0, 1, 6).0, " ▾ 4 ");
}

/// Closer and farther than the cards too.
#[test]
fn an_opinion_is_said_in_the_zoom_and_on_the_overview() {
    let mut machine = busy(3);
    machine.opinions = vec![opinion(1, "hand-00-0", TOTAL)];
    for closer in [true, false] {
        for asked in [true, false] {
            let mut machine = machine.clone();
            if !asked {
                machine.opinions.clear();
            }
            let mut app = on("hand-00-0", machine);
            draws(&mut app, (200, 56));
            key(&mut app, KeyCode::Char(if closer { '+' } else { '-' }));
            let buffer = draws(&mut app, (200, 56));
            let tree = app.zoom.area;
            let shown: Vec<String> = (tree.y..tree.bottom())
                .map(|y| row(&buffer, tree, y))
                .collect();
            let said = shown
                .iter()
                .any(|row| row.contains('◐') && (closer || row.contains("hand-00-0")));
            assert_eq!(said, asked, "{closer} {shown:#?}");
        }
    }
}

fn asks(session: &str, question: &str) -> DecisionCard {
    DecisionCard {
        id: "d1".to_owned(),
        kind: DecisionKind::Question,
        session_id: session.to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: question.to_owned(),
        tool_input: serde_json::Value::Null,
        suggestions: Vec::new(),
        questions: serde_json::Value::Null,
        created_at: minutes(1),
        expires_at: 0,
        asked_by: None,
    }
}

#[test]
fn a_question_without_its_words_leaves_the_line_to_what_the_agent_does() {
    let mut machine = busy(1);
    let id = "hand-00-0";
    let hand = machine.agents.iter_mut().find(|a| a.session_id == id);
    let hand = hand.unwrap();
    hand.state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    hand.waiting_for = Some("an answer to a question".to_owned());
    let said = |machine: Snapshot| {
        let mut app = on("lead", machine);
        let buffer = draws(&mut app, (200, 56));
        let at = card(&app, id).unwrap();
        (at.y..at.bottom())
            .map(|y| row(&buffer, at, y))
            .collect::<String>()
    };
    let without = said(machine.clone());
    assert!(without.contains("◉ question"), "{without}");
    assert!(without.contains("Write the tests of the cart"), "{without}");
    assert!(!without.contains("an answer to"), "{without}");
    // Held by volee, its words are there, first.
    machine.decisions = vec![asks(id, "Which currency do the refunds use?")];
    let with = said(machine);
    assert!(with.contains("Which currency do the refunds"), "{with}");
    assert!(!with.contains("Write the tests of the cart"), "{with}");
}

/// The agent above it has the question first (ADR 0065). The sign is that of one
/// that waits for the person, in another color: the word says that it does not.
#[test]
fn a_question_for_the_agent_above_is_on_the_card_with_who_has_it() {
    let size = (120, 40);
    let mut machine = drowsy(12, 2);
    let rests = |machine: &Snapshot| {
        let mut app = on("lead", machine.clone());
        draws(&mut app, size);
        let (width, height) = app.room();
        let slots = app.trunk(width, height).plan.slots;
        let reduced = slots.iter().filter(|slot| slot.reduced());
        reduced.map(|slot| slot.id.to_owned()).collect::<Vec<_>>()
    };
    let chief = rests(&machine).swap_remove(0);
    let id = format!("hand-{}-0", &chief[6..]);
    let hand = machine.agents.iter_mut().find(|a| a.session_id == id);
    hand.unwrap().asks_above = Some(volee_proto::ui::AsksAbove {
        since: minutes(20),
        why: "Do I keep the old totals?".to_owned(),
        offer: false,
    });
    // Somebody has to answer: its mission is no longer shown as one at rest.
    assert!(!rests(&machine).contains(&chief));
    let mut app = on("lead", machine);
    draws(&mut app, size);
    let agent = app.agent(&id).unwrap();
    assert_eq!(app.status(agent), Status::AsksAbove);
    let who = app.above_it(agent);
    let wide = card_of(&app, &id, 60, 5).join("\n");
    assert!(wide.contains(&format!("◉ asked {who} · ")), "{wide}");
    assert!(wide.contains("Do I keep the old totals?"), "{wide}");
    for width in 24..60 {
        let frame = frame_of(&app, &id, width, 3);
        assert!(frame.contains("◉ asked"), "{width}: {frame}");
    }
    // Red is for who waits for the person, yellow for an opinion.
    assert_eq!(app.call_on_frame(agent, Status::AsksAbove), None);
}

#[test]
fn an_agent_lost_in_a_change_of_its_settings_says_so_on_its_card() {
    use volee_proto::tune::{Change, Progress, Wanted};
    let mut machine = busy(1);
    let id = "hand-00-0";
    let hand = machine.agents.iter_mut().find(|a| a.session_id == id);
    let hand = hand.unwrap();
    hand.state = Some(AgentState::Stopped);
    hand.change = Some(Change {
        wanted: Wanted::default(),
        by: None,
        asked_at: NOW,
        since: NOW,
        progress: Progress::Stopped,
        doubt: Some("nobody lists it".to_owned()),
        gone: false,
    });
    let app = on("lead", machine);
    let said = card_of(&app, id, 37, 8).join("\n");
    assert!(said.contains("Stopped for a change of its"), "{said}");
}

#[test]
fn a_card_says_the_most_useful_at_every_height() {
    let mut machine = busy(1);
    let hand = machine.agents.iter_mut().find(|a| a.place == Place::Worker);
    let hand = hand.unwrap();
    let id = hand.session_id.clone();
    hand.state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    for n in 0..5 {
        hand.drones.push(Drone {
            id: n.to_string(),
            kind: "bash".to_owned(),
            task: Some(format!("cargo test part {n}")),
            started_at: minutes(5 - n),
            ..Drone::default()
        });
    }
    machine.decisions = vec![asks(&id, "Which currency do the refunds use?")];
    let mut app = on("lead", machine);
    app.opinions = vec![opinion(1, &id, "Which of the two names is clearer?")];
    draws(&mut app, (200, 56));
    let (width, height) = app.room();
    let cards = app.trunk(width, height);
    let mut slot = cards.plan.slot(&id).unwrap().clone();
    (slot.x, slot.y) = (0, 0);
    let area = Rect::new(0, 0, u16::try_from(slot.width).unwrap() + 2, 16);
    for rows in 3..=13 {
        slot.height = rows;
        let face = Face::of(&app, &slot).unwrap();
        assert!(face.height() >= 3 && face.taken() <= rows, "{rows}");
        let mut buffer = Buffer::empty(area);
        face.draw(&app, &window(area, 0), &mut buffer, &slot, None);
        let lines: Vec<String> = (0..16).map(|y| row(&buffer, area, y)).collect();
        assert!(
            lines[0].contains(&id) && lines[0].contains('◉'),
            "{lines:?}"
        );
        assert!(lines[1].contains("Which currency"), "{lines:?}");
        assert!(lines[0].contains('◐'), "{lines:?}");
        if rows > 3 {
            let opinion = |line: &String| line.contains("◐ Which of the two");
            assert!(lines[1..].iter().any(opinion), "{rows}: {lines:?}");
        }
        // What is not listed is counted.
        let listed = lines.iter().filter(|l| l.contains("cargo test")).count();
        assert!(listed <= 3, "{lines:?}");
        let count = format!("▷{}", 5 - listed);
        assert!(lines[0].contains(&count), "{rows}: {lines:?}");
        let last = usize::try_from(face.height()).unwrap() - 1;
        for line in &lines[1..last] {
            let inside = line.trim_matches([' ', '│', '┃']);
            assert!(!inside.is_empty(), "{rows}: an empty line in {lines:?}");
        }
    }
}

/// The rows of a card of `width` by `height`, drawn alone.
fn card_of(app: &App, id: &str, width: i32, height: i32) -> Vec<String> {
    let (wide, high) = app.room();
    let mut slot = app.trunk(wide, high).plan.slot(id).unwrap().clone();
    (slot.x, slot.y, slot.width, slot.height) = (0, 0, width, height);
    let area = Rect::new(0, 0, u16::try_from(width).unwrap() + 2, 16);
    let mut buffer = Buffer::empty(area);
    let face = Face::of(app, &slot).unwrap();
    face.draw(app, &window(area, 0), &mut buffer, &slot, None);
    (0..16).map(|y| row(&buffer, area, y)).collect()
}

/// Its first row.
fn frame_of(app: &App, id: &str, width: i32, height: i32) -> String {
    card_of(app, id, width, height).swap_remove(0)
}

/// The percentage of the context is worth less than the count it is beside: it is
/// there when both fit, and never cuts it.
#[test]
fn the_percentage_never_cuts_the_count_of_the_agents() {
    let mut machine = busy(3);
    let states = [
        AgentState::NeedsInput {
            request: InputRequest::Question,
        },
        Idle,
        Working,
    ];
    for (at, state) in states.into_iter().enumerate() {
        let id = format!("hand-02-{at}");
        let hand = machine.agents.iter_mut().find(|a| a.session_id == id);
        hand.unwrap().state = Some(state);
    }
    let mut app = on("lead", machine);
    draws(&mut app, (200, 56));
    let counts = "1 waits · 1 working · 1 idle";
    for (width, both) in [(32, false), (35, false), (36, true), (52, true)] {
        let lines = card_of(&app, "chief-02", width, 3);
        assert!(lines[1].contains(counts), "{width}: {lines:?}");
        assert_eq!(lines[1].contains("38%"), both, "{width}: {lines:?}");
    }
}

/// A count that does not fit loses its least urgent parts, each of them whole.
#[test]
fn a_count_too_long_for_its_card_keeps_whole_parts_the_most_urgent_first() {
    let mut machine = busy(3);
    for at in 3..5 {
        let hand = machine.agents.iter().find(|a| a.session_id == "hand-02-0");
        let mut hand = hand.unwrap().clone();
        hand.session_id = format!("hand-02-{at}");
        hand.name = Some(hand.session_id.clone());
        machine.agents.push(hand);
    }
    let question = AgentState::NeedsInput {
        request: InputRequest::Question,
    };
    // In the tree the one that waits is the last.
    let states = [Idle, Idle, Working, Idle, question];
    for (at, state) in states.into_iter().enumerate() {
        let id = format!("hand-02-{at}");
        let hand = machine.agents.iter_mut().find(|a| a.session_id == id);
        let hand = hand.unwrap();
        hand.state = Some(state);
        hand.finished = at == 1;
    }
    let mut app = on("lead", machine);
    draws(&mut app, (200, 56));
    for (width, counts) in [
        (60, "1 waits · 1 finished · 1 working · 2 idle"),
        (44, "1 waits · 1 finished · 1 working · …"),
        (32, "1 waits · 1 finished · …"),
        (28, "1 waits · 1 finished · …"),
        (26, "1 waits · …"),
    ] {
        let lines = card_of(&app, "chief-02", width, 3);
        assert!(lines[1].contains(counts), "{width}: {lines:?}");
        assert_eq!(lines[1].matches('…').count(), counts.matches('…').count());
    }
}

/// A lead, a coordinator and a worker that wait, each running many things.
fn waiting(wait: &AgentState) -> Snapshot {
    let mut machine = busy(3);
    for agent in &mut machine.agents {
        agent.state = Some(wait.clone());
        for n in 0..5 {
            agent.drones.push(Drone {
                id: n.to_string(),
                kind: "bash".to_owned(),
                task: Some(format!("cargo test part {n}")),
                started_at: minutes(5),
                ..Drone::default()
            });
        }
    }
    machine
}

/// The most important rule of the screen: who waits for the person says so in
/// words. Its name is cut before that, and the counts go.
#[test]
fn who_waits_says_it_in_words_at_every_size() {
    let needs = |request| AgentState::NeedsInput { request };
    let read = |declared| {
        Some(WaitsForPerson {
            why: "The name of the release".to_owned(),
            declared,
            ..WaitsForPerson::default()
        })
    };
    // The end of a long wait may be left out, never the word itself.
    let waits = [
        (
            needs(InputRequest::Permission { tool: None }),
            None,
            ["◉ permission"; 2],
        ),
        (needs(InputRequest::Question), None, ["◉ question"; 2]),
        (needs(InputRequest::Dialog), None, ["◉ waits"; 2]),
        (Idle, read(true), ["◉ waits"; 2]),
        (Idle, read(false), ["◉ seems to wait", "◉ may wait"]),
    ];
    for (wait, person, words) in waits {
        for leads in [1, 2, 3, 5] {
            let mut machine = waiting(&wait);
            for agent in &mut machine.agents {
                agent.waits_for_person.clone_from(&person);
            }
            for n in 1..leads {
                let mut lead = machine.agents[0].clone();
                lead.session_id = format!("lead-{n}");
                machine.agents.push(lead);
            }
            let mut app = on("lead", machine);
            // The widths the trunk gives, to each kind of agent.
            // The rail and the panel come after 80 columns: the narrowest tree is not
            // that of the narrowest terminal.
            let rooms = (80..=130).map(|columns| {
                draws(&mut app, (columns, 40));
                app.room().0
            });
            let narrowest = rooms.min().unwrap();
            let mut widths = BTreeSet::new();
            for width in narrowest..=240 {
                for slot in &app.trunk(width, 36).plan.slots {
                    widths.insert((app.agent(slot.id).unwrap().place, slot.width));
                }
            }
            for id in ["lead", "chief-00", "hand-00-0", "alone-a"] {
                let place = app.agent(id).unwrap().place;
                for &(_, width) in widths.iter().filter(|(of, _)| *of == place) {
                    for height in 3..=13 {
                        let top = frame_of(&app, id, width, height);
                        let said = words.iter().any(|word| top.contains(word));
                        assert!(said, "{width}x{height}: {top}");
                        // And a name that is still read: six columns, its mark included.
                        let name = if id.starts_with("hand") {
                            &id[..5]
                        } else {
                            &id[..3]
                        };
                        assert!(top.contains(name), "{width}x{height}: {top}");
                    }
                }
            }
        }
    }
}

/// Under 80 columns the cards are narrower: the sign is always there, and the word
/// as soon as six columns of the name fit beside it.
#[test]
fn a_very_narrow_card_keeps_the_sign_of_who_waits() {
    let wait = AgentState::NeedsInput {
        request: InputRequest::Permission { tool: None },
    };
    let mut app = on("lead", waiting(&wait));
    draws(&mut app, (200, 56));
    for width in 10..=40 {
        for height in 3..=13 {
            let top = frame_of(&app, "hand-00-0", width, height);
            assert!(top.contains('◉'), "{width}x{height}: {top}");
            // The corners and a cell of frame beside them, six of the name, a space
            // on both sides of the name and of the word, a cell of frame between.
            let both = width >= 4 + 6 + 3 + 12 + 2;
            assert_eq!(
                top.contains("◉ permission"),
                both,
                "{width}x{height}: {top}"
            );
        }
    }
}

/// The color of the frame of a card, that of its name, and that of its link.
fn colors(app: &mut App, id: &str) -> (Color, Color, Vec<Color>) {
    let size = (200, 56);
    let buffer = draws(app, size);
    let at = card(app, id).unwrap();
    let corner = buffer[(at.x, at.y)].fg;
    let name = (at.x + 1..at.right()).find(|x| buffer[(*x, at.y)].symbol() == &id[..1]);
    let name = buffer[(name.unwrap(), at.y)].fg;
    let beside = [at.x - 1, at.right()].map(|x| buffer[(x, at.y + 1)].clone());
    let links = beside.iter().filter(|cell| cell.symbol() == "┈");
    (corner, name, links.map(|cell| cell.fg).collect())
}

/// What happens to an agent.
type Change = fn(&mut UiAgent);

#[test]
fn an_agent_has_its_color_until_a_state_speaks_on_its_frame() {
    let id = "hand-00-0";
    let mut app = on("lead", busy(1));
    let own = app.agent(id).unwrap().clone();
    let (frame, name, links) = colors(&mut app, id);
    assert_eq!((frame, name), (pale(&own), coat(&own)));
    assert!(links.contains(&coat(&own)), "{links:?}");
    // It waits, stopped on an error, or finished: the name stays its own.
    let change = |how: fn(&mut UiAgent)| {
        let mut machine = busy(1);
        how(machine
            .agents
            .iter_mut()
            .find(|a| a.session_id == id)
            .unwrap());
        machine
    };
    let states: [(Change, Color); 3] = [
        (|a| a.state = Some(AgentState::Failed), theme::RED.into()),
        (
            |a| {
                a.state = Some(AgentState::NeedsInput {
                    request: InputRequest::Question,
                });
            },
            theme::RED.into(),
        ),
        (
            |a| (a.state, a.finished) = (Some(Idle), true),
            theme::GREEN.into(),
        ),
    ];
    for (how, color) in states {
        let mut app = on("lead", change(how));
        let (frame, name, _) = colors(&mut app, id);
        assert_eq!((frame, name), (color, coat(&own)));
    }
    // The daemon gave it none: gray, and no color chosen here.
    let mut app = on("lead", change(|a| a.plumage = None));
    let (frame, name, _) = colors(&mut app, id);
    assert_eq!((frame, name), (theme::FAINT.into(), theme::DIM.into()));
}

#[test]
fn the_lower_edge_counts_the_ended_sessions_and_not_what_they_launched() {
    let mut machine = busy(1);
    for agent in &mut machine.agents {
        agent.drones = vec![
            Drone {
                id: "1".to_owned(),
                kind: "bash".to_owned(),
                started_at: minutes(90),
                ended_at: Some(minutes(80)),
                ..Drone::default()
            };
            3
        ];
    }
    let said = |app: &mut App| {
        let buffer = draws(app, (200, 56));
        let tree = app.zoom.area;
        row(&buffer, tree, tree.bottom() - 1)
    };
    let mut app = on("lead", machine.clone());
    assert!(!said(&mut app).contains(". show"));
    let own = machine.agents.last_mut().unwrap();
    (own.alive, own.state) = (false, Some(AgentState::Stopped));
    let mut app = on("lead", machine);
    let words = "1 ended session hidden · . show";
    assert!(said(&mut app).contains(words), "{}", said(&mut app));
}

#[test]
fn a_name_on_the_overview_has_the_color_of_its_agent_unless_it_waits() {
    let mut machine = busy(1);
    let asks = AgentState::NeedsInput {
        request: InputRequest::Question,
    };
    let worker = |a: &&mut UiAgent| a.session_id == "alone-a";
    machine.agents.iter_mut().find(worker).unwrap().state = Some(asks);
    for selected in ["lead", "hand-00-0", "alone-a"] {
        let mut app = on(selected, machine.clone());
        key(&mut app, KeyCode::Char('-'));
        let buffer = draws(&mut app, (200, 56));
        for id in ["hand-00-0", "alone-a"] {
            let at = card(&app, id).unwrap();
            let name = (at.x + 1..at.right()).find(|x| buffer[(*x, at.y)].symbol() == &id[..1]);
            let expected = if id == "alone-a" {
                theme::RED.into()
            } else {
                coat(app.agent(id).unwrap())
            };
            assert_eq!(
                buffer[(name.unwrap(), at.y)].fg,
                expected,
                "{selected} {id}"
            );
        }
    }
}

/// A screen in color, under its title.
fn print(title: &str, buffer: &Buffer) {
    println!("{title}");
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            let cell = &buffer[(x, y)];
            for (layer, color) in [(38, cell.fg), (48, cell.bg)] {
                if let Color::Rgb(red, green, blue) = color {
                    print!("\x1b[{layer};2;{red};{green};{blue}m");
                }
            }
            print!("{}", cell.symbol());
        }
        println!("\x1b[0m");
    }
}

/// An afternoon in an invented shop: every state at once, and at work or at rest,
/// agents whose coats are close to the green or the yellow of a state.
#[allow(clippy::too_many_lines)] // One scene, written out.
fn afternoon() -> Snapshot {
    use volee_proto::plumage::{Hue, Plumage};
    let question = AgentState::NeedsInput {
        request: InputRequest::Question,
    };
    let rows = [
        (
            "shop-lead",
            None,
            Hue::Blue,
            Idle,
            6,
            "",
            "Run the spring release of the shop",
        ),
        (
            "checkout",
            Some("shop-lead"),
            Hue::Mauve,
            Working,
            18,
            "Reads what came back from payment-form",
            "Pay in one page instead of three",
        ),
        (
            "payment-form",
            Some("checkout"),
            Hue::Pink,
            question,
            4,
            "",
            "Build the form that takes the card",
        ),
        (
            "refund-emails",
            Some("checkout"),
            Hue::Green,
            Working,
            9,
            "Edit: emails/refund.html",
            "Write the message a refund sends",
        ),
        (
            "tax-rules",
            Some("checkout"),
            Hue::Sky,
            Idle,
            12,
            "",
            "Compute the tax of each country",
        ),
        (
            "fast-search",
            Some("shop-lead"),
            Hue::Teal,
            Working,
            25,
            "Compares two runs of the benchmark",
            "Find a product in under 100 ms",
        ),
        (
            "search-index",
            Some("fast-search"),
            Hue::Yellow,
            Working,
            7,
            "Bash: cargo bench --bench index",
            "Keep the index small enough for memory",
        ),
        (
            "typo-matching",
            Some("fast-search"),
            Hue::Teal,
            Idle,
            31,
            "",
            "Find a product whose name is misspelled",
        ),
        (
            "phone-cart",
            Some("shop-lead"),
            Hue::Lavender,
            Working,
            14,
            "Waits for the two designs",
            "Make the cart easy to use with one thumb",
        ),
        (
            "cart-layout",
            Some("phone-cart"),
            Hue::Peach,
            Working,
            11,
            "Edit: src/cart/Layout.tsx",
            "Draw the cart for small screens",
        ),
        (
            "cart-gestures",
            Some("phone-cart"),
            Hue::Yellow,
            Idle,
            16,
            "",
            "Swipe an item to remove it",
        ),
    ];
    let mut machine = Snapshot::default();
    for (at, (id, above, coat, state, since, doing, goal)) in (1u32..).zip(rows) {
        let place = match above {
            None => Place::Lead,
            Some("shop-lead") => Place::Mission,
            Some(_) => Place::Worker,
        };
        let branch = if place == Place::Lead { "main" } else { id };
        let mut agent = agent(id, place, above, "shop", branch, state, since);
        agent.mission = match place {
            Place::Mission => Some(id.to_owned()),
            Place::Worker => above.map(str::to_owned),
            _ => None,
        };
        agent.plumage = Some(Plumage {
            coat,
            scarf: None,
            cap: false,
        });
        agent.objective = Some(goal.to_owned());
        agent.doing_for = Some(doing.to_owned()).filter(|doing| !doing.is_empty());
        agent.context_percent = Some(12 + u8::try_from(at * 5).unwrap());
        if place == Place::Worker {
            agent.changes = Some(changes(at, at * 23, at * 4, at / 3));
        }
        agent.last_said = match id {
            "typo-matching" => Some("Two letters swapped are found. Ready for more".to_owned()),
            "cart-gestures" => Some("The swipe works, and it can be undone".to_owned()),
            "tax-rules" => Some("Done for 27 countries, with a test each".to_owned()),
            _ => None,
        };
        agent.finished = id == "tax-rules";
        let runs: &[(&str, &str)] = match id {
            "search-index" => &[
                ("bash", "Measure the index"),
                ("monitor", "Watch the memory"),
            ],
            "cart-layout" => &[("bash", "Preview on a small screen")],
            _ => &[],
        };
        for (n, (kind, task)) in runs.iter().enumerate() {
            agent.drones.push(Drone {
                id: format!("{id}-{n}"),
                kind: (*kind).to_owned(),
                task: Some((*task).to_owned()),
                source: if *kind == "monitor" {
                    DroneSource::Monitor
                } else {
                    DroneSource::Command
                },
                started_at: minutes(3),
                ..Drone::default()
            });
        }
        machine.agents.push(agent);
    }
    machine.decisions = vec![asks(
        "payment-form",
        "Do we keep the card number when a payment fails?",
    )];
    machine
}

/// `cargo nextest run -p volee-tui draw::cards::tests::one_scene --run-ignored only
/// --no-capture` prints one scene twice: as volee draws it, then as it would be if a
/// frame close to the green or the yellow of a state kept its color. The second one
/// is only painted here: volee has no such setting.
#[test]
#[ignore = "a picture, to be looked at"]
fn one_scene_with_the_gray_frames_and_without() {
    let mut app = on("shop-lead", afternoon());
    "catppuccin-mocha".clone_into(&mut app.look.theme);
    app.look.background = theme::Background::Theme;
    let words = "Is the total easier to find at the top?";
    app.opinions = vec![opinion(1, "cart-layout", words)];
    let mut buffer = draws(&mut app, (200, 56));
    print("with-the-rule", &buffer);
    let gray = Color::from(theme::FAINT);
    let mut painted = 0;
    for id in ids(&app) {
        let at = card(&app, &id).unwrap();
        let agent = app.agent(&id).unwrap();
        // Gray by the rule, and not because a state or the selection speaks there.
        if buffer[(at.x, at.y)].fg != gray || pale(agent) != gray {
            continue;
        }
        painted += 1;
        for y in at.y..at.bottom() {
            for x in at.x..at.right() {
                let edge =
                    [at.x, at.right() - 1].contains(&x) || [at.y, at.bottom() - 1].contains(&y);
                let cell = &mut buffer[(x, y)];
                if edge && cell.fg == gray {
                    cell.set_fg(faint(coat(agent)));
                }
            }
        }
    }
    assert!(painted >= 4, "only {painted} frames show the rule");
    print("without-the-rule", &buffer);
}

/// `cargo nextest run -p volee-tui draw::cards::tests::beside_a_red --run-ignored only
/// --no-capture` prints the cards in color: a peach agent that rests beside one that
/// waits, in the themes where peach is too close to red, and in one where it is not.
#[test]
#[ignore = "a picture, to be looked at"]
fn beside_a_red_one_a_peach_agent_is_gray_where_they_are_too_close() {
    let mut machine = busy(3);
    machine.agents.retain(|a| a.place != Place::Own);
    let [first, second] = ["hand-02-0", "hand-02-1"];
    for agent in &mut machine.agents {
        if agent.session_id == first {
            agent.state = Some(Idle);
            agent.plumage.as_mut().unwrap().coat = volee_proto::plumage::Hue::Peach;
        } else if agent.session_id == second {
            agent.state = Some(AgentState::NeedsInput {
                request: InputRequest::Question,
            });
        }
    }
    machine.decisions = vec![asks(second, "Which currency do the refunds use?")];
    for id in ["catppuccin-mocha", "catppuccin-frappe", "gruvbox-dark"] {
        let mut app = on("lead", machine.clone());
        id.clone_into(&mut app.look.theme);
        app.look.background = theme::Background::Theme;
        let buffer = draws(&mut app, (150, 40));
        print(id, &buffer);
    }
}

/// `cargo nextest run --release -p volee-tui draw::cards::tests::the_cost --run-ignored
/// only --no-capture` says what a frame costs.
#[test]
#[ignore = "a measure, to be read in a release build"]
fn the_cost_of_a_frame() {
    let mut machine = busy(12);
    machine.agents.truncate(31);
    for size in SIZES {
        let mut app = on("lead", machine.clone());
        app.act.settings.animations = true;
        let mut buffer = Buffer::empty(Rect::new(0, 0, size.0, size.1));
        let from = std::time::Instant::now();
        for frame in 0..1_000 {
            app.now = NOW + frame * 84;
            crate::draw::draw(&mut app, &mut buffer);
        }
        println!("{size:?}: {:?} a frame", from.elapsed() / 1_000);
    }
}

/// The name is what a person understands, everywhere but where a command is judged.
#[test]
fn what_an_agent_runs_has_its_clear_name_and_a_failure_its_code() {
    use volee_proto::ui::How;
    let drone = |id: &str, name: &str| Drone {
        id: id.to_owned(),
        kind: "bash".to_owned(),
        task: Some("TOKEN=abc curl x".to_owned()),
        name: Some(name.to_owned()),
        source: DroneSource::Command,
        started_at: minutes(7),
        ..Drone::default()
    };
    let mut machine = busy(1);
    let hand = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    let hand = hand.unwrap();
    hand.doing = Some("Bash: TOKEN=abc curl x".to_owned());
    (hand.doing_for, hand.did) = (None, vec![crate::fixture::did(1, "changes query.rs")]);
    let mut failed = drone("1", "make guide");
    (failed.ended_at, failed.how) = (Some(minutes(3)), Some(How::Failed));
    (failed.code, failed.stays) = (Some(2), true);
    let mut gone = drone("2", "npm run lint");
    (gone.ended_at, gone.how) = (Some(minutes(3)), Some(How::Unknown));
    hand.drones = vec![failed, gone, drone("3", "Ask the server")];
    for size in SIZES {
        for selected in ["lead", "hand-00-0"] {
            let mut app = on(selected, machine.clone());
            let shown = text(&draws(&mut app, size));
            assert!(!shown.contains("TOKEN"), "{size:?}: {shown}");
            assert!(shown.contains("changes query.rs"), "{size:?}: {shown}");
            assert!(!shown.contains("npm run lint"), "{size:?}: {shown}");
        }
    }
    let mut app = on("lead", machine);
    let shown = text(&draws(&mut app, (280, 84)));
    for words in ["make guide", "failed, exit 2", "Ask the server", "7 min"] {
        assert!(shown.contains(words), "{words}: {shown}");
    }
}

#[test]
fn what_it_does_is_not_said_twice_when_it_is_what_it_runs() {
    let mut machine = busy(1);
    let hand = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    let hand = hand.unwrap();
    hand.doing = Some("Bash".to_owned());
    hand.doing_for = Some("Test the cart".to_owned());
    hand.last_said = Some("The cart has its tests.".to_owned());
    hand.drones = vec![Drone {
        id: "1".to_owned(),
        name: hand.doing_for.clone(),
        source: DroneSource::Command,
        started_at: minutes(2),
        front: true,
        ..Drone::default()
    }];
    let mut app = on("lead", machine.clone());
    let shown = text(&draws(&mut app, (200, 56)));
    assert_eq!(shown.matches("Test the cart").count(), 1, "{shown}");
    assert!(shown.contains("Last said"), "{shown}");
    // Something else that runs leaves what it does where it is.
    let hand = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    hand.unwrap().drones[0].name = Some("Build the guide".to_owned());
    let mut app = on("lead", machine.clone());
    let shown = text(&draws(&mut app, (200, 56)));
    assert_eq!(shown.matches("Test the cart").count(), 1, "{shown}");
    assert!(!shown.contains("Last said"), "{shown}");
    // Nor does a name too long for the line under the card: it is read whole above.
    let long = "Test the cart with every currency";
    let hand = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    let hand = hand.unwrap();
    hand.doing_for = Some(long.to_owned());
    hand.drones[0].name = hand.doing_for.clone();
    let mut app = on("lead", machine);
    let shown = text(&draws(&mut app, (200, 56)));
    assert!(!shown.contains("Last said"), "{shown}");
}

#[test]
fn a_mission_whose_agents_work_is_not_said_to_be_idle() {
    // The third mission has three agents.
    let mut machine = busy(3);
    let chief = |a: &&mut UiAgent| a.session_id == "chief-02";
    machine.agents.iter_mut().find(chief).unwrap().state = Some(Idle);
    let shown = |machine: &Snapshot, selected: &str, keys: &str| {
        let mut app = on(selected, machine.clone());
        draws(&mut app, (200, 56));
        for c in keys.chars() {
            key(&mut app, KeyCode::Char(c));
        }
        let buffer = draws(&mut app, (200, 56));
        let tree = app.zoom.area;
        let rows = (tree.y..tree.bottom()).map(|y| row(&buffer, tree, y));
        rows.collect::<Vec<_>>().join("\n")
    };
    for (selected, keys) in [("lead", ""), ("lead", "+"), ("chief-02", "+")] {
        let tree = shown(&machine, selected, keys);
        assert_eq!(tree.matches("3 at work").count(), 1, "{keys}: {tree}");
        assert!(!tree.contains("idle"), "{keys}: {tree}");
    }
    assert!(!shown(&machine, "lead", "-").contains('○'));
    // The rail, the detail under it and the sheet say the same.
    let mut app = on("chief-02", machine.clone());
    let buffer = draws(&mut app, (200, 56));
    let left = Rect::new(0, 0, app.zoom.area.x, 56);
    let rows: Vec<_> = (0..56).map(|y| row(&buffer, left, y)).collect();
    let rail = rows.iter().find(|row| row.contains("▣ chief-02")).unwrap();
    assert!(rail.contains('●') && !rail.contains('○'), "{rail}");
    assert!(
        rows.iter().any(|row| row.contains("● 3 at work")),
        "{rows:#?}"
    );
    key(&mut app, KeyCode::Char('o'));
    let buffer = draws(&mut app, (200, 56));
    let whole = Rect::new(0, 0, 200, 56);
    let mut sheet = (0..56).map(|y| row(&buffer, whole, y));
    let state = sheet.find(|row| row.contains("state  ")).unwrap();
    assert!(state.contains("● 3 at work"), "{state}");
    // Its agents at rest too, it is.
    for agent in &mut machine.agents {
        if agent.session_id.starts_with("hand-02") {
            agent.state = Some(Idle);
        }
    }
    let tree = shown(&machine, "lead", "");
    assert!(!tree.contains("3 at work"), "{tree}");
    assert!(tree.contains("○ idle"), "{tree}");
}

/// Two leads, the first with the first mission and the second with the others.
fn led_by_two(missions: usize) -> Snapshot {
    let mut machine = busy(missions);
    let mut second = machine.agents[0].clone();
    (second.session_id, second.name) = ("other".to_owned(), Some("other".to_owned()));
    machine.agents.insert(1, second);
    for agent in &mut machine.agents {
        if agent.place == Place::Mission && agent.session_id != "chief-00" {
            agent.parent = Some("other".to_owned());
        }
    }
    machine
}

/// Two leads at the top have a tab each. One lead under the other shares its
/// trunk: there the lineage of the selected agent says whose mission is whose.
fn one_lead_under_the_other(missions: usize) -> Snapshot {
    let mut machine = led_by_two(missions);
    let other = machine.agents.iter_mut().find(|a| a.session_id == "other");
    other.unwrap().parent = Some("lead".to_owned());
    machine
}

#[test]
fn two_leads_at_the_top_never_share_the_trunk() {
    for (selected, away) in [("lead", "other"), ("other", "lead"), ("hand-01-0", "lead")] {
        let mut app = on(selected, led_by_two(3));
        draws(&mut app, (200, 56));
        assert!(card(&app, selected).is_some(), "{selected}");
        assert_eq!(card(&app, away), None, "{away}, {selected} is selected");
    }
}

#[test]
fn under_two_leads_the_lineage_of_the_selected_one_is_lit_and_nobody_moves() {
    use super::coat::bright;
    let size = (200, 56);
    let drawn = |selected: &str| {
        let mut app = on(selected, one_lead_under_the_other(3));
        let buffer = draws(&mut app, size);
        let places: Vec<_> = ids(&app).iter().map(|id| card(&app, id)).collect();
        (app, buffer, places)
    };
    let (_, _, places) = drawn("lead");
    let cases: [(&str, &[&str], &[&str]); 3] = [
        (
            "lead",
            &["chief-00", "hand-00-0"],
            &["chief-01", "hand-01-0", "other"],
        ),
        (
            "other",
            &["chief-01", "hand-02-1"],
            &["chief-00", "hand-00-0", "lead"],
        ),
        (
            "hand-01-0",
            &["chief-01", "other"],
            &["hand-01-1", "chief-02", "lead"],
        ),
    ];
    for (selected, lit, not) in cases {
        let (app, buffer, now) = drawn(selected);
        assert_eq!(now, places, "{selected}");
        let frame = |id: &str| {
            let at = card(&app, id).unwrap();
            buffer[(at.x, at.y + 1)].fg
        };
        let agent = |id: &str| app.agent(id).unwrap();
        for id in lit {
            assert_eq!(frame(id), bright(agent(id)), "{id}, {selected} is selected");
            assert_ne!(bright(agent(id)), pale(agent(id)), "{id}");
        }
        for id in not {
            assert_eq!(frame(id), pale(agent(id)), "{id}, {selected} is selected");
        }
        // So is the way to them on the trunk, and not all of it.
        let trunk = |lit: bool| {
            let color: Color = if lit { theme::LAVENDER } else { theme::FAINT }.into();
            let mut cells = buffer.content.iter();
            cells.any(|cell| "┣┫┗┛".contains(cell.symbol()) && cell.fg == color)
        };
        assert!(trunk(true) && trunk(false), "{selected}");
    }
}

#[test]
fn a_state_speaks_before_the_lineage_on_a_frame() {
    let mut machine = led_by_two(2);
    let waits = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    waits.unwrap().state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let mut app = on("lead", machine);
    let (frame, _, _) = colors(&mut app, "hand-00-0");
    assert_eq!(frame, theme::RED.into());
}

/// A coordinator that ended its turn with something to read, while one of its agents
/// works: the mission is not said finished, its frame is not green, and what is to
/// read is still said where there is room.
#[test]
fn a_mission_whose_coordinator_finished_while_an_agent_works_is_at_work() {
    let mut machine = led_by_two(2);
    let chief = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "chief-00");
    let chief = chief.unwrap();
    (chief.finished, chief.state) = (true, Some(Idle));
    // A short name: both are said only where the frame has room for them.
    chief.name = Some("c0".to_owned());
    let hand = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "hand-00-0");
    hand.unwrap().state = Some(Working);
    let mut app = on("lead", machine.clone());
    let chief = app.agent("chief-00").unwrap().clone();
    assert_eq!(app.status(&chief), Status::Finished);
    assert!(
        app.at_work(&chief)
            .is_some_and(|said| said.ends_with("at work"))
    );
    let (frame, _, _) = colors(&mut app, "chief-00");
    assert_ne!(frame, theme::GREEN.into());
    let shown = text(&draws(&mut app, (200, 56)));
    assert!(shown.contains("finished · 1 at work"), "{shown}");
    // Once they all rest, it is finished, in green.
    for agent in &mut machine.agents {
        if agent.parent.as_deref() == Some("chief-00") {
            agent.state = Some(Idle);
        }
    }
    let mut app = on("lead", machine);
    let chief = app.agent("chief-00").unwrap().clone();
    assert_eq!(app.at_work(&chief), None);
    let (frame, _, _) = colors(&mut app, "chief-00");
    assert_eq!(frame, theme::GREEN.into());
}

/// The top left corner of the card of `id`, and the row of its frame.
fn corner(app: &mut App, id: &str, size: (u16, u16)) -> (String, String) {
    let buffer = draws(app, size);
    let at = card(app, id).unwrap_or_else(|| panic!("no card for {id}"));
    let corner = buffer[(at.x, at.y)].symbol().to_owned();
    (corner, row(&buffer, at, at.y))
}

#[test]
fn what_an_agent_is_is_said_by_its_frame_its_sign_and_a_word() {
    let mut app = on("hand-00-0", busy(2));
    for size in [(280, 84), (200, 56)] {
        let (lead, top) = corner(&mut app, "lead", size);
        assert_eq!(lead, "╔", "{size:?}");
        assert!(top.contains("◆ LEAD lead"), "{top}");
        let (mission, top) = corner(&mut app, "chief-01", size);
        assert_eq!(mission, "┌", "{size:?}");
        assert!(top.contains("▣ MISSION chief-01"), "{top}");
        // A worker has a light frame and no word; selected, the thick one of today.
        let (worker, top) = corner(&mut app, "hand-01-0", size);
        assert_eq!(worker, "╭", "{size:?}");
        assert!(!top.contains("MISSION") && !top.contains('▣'), "{top}");
        assert_eq!(corner(&mut app, "hand-00-0", size).0, "┏", "{size:?}");
        // A session on its own does not look like a worker: dashes, linked to nothing.
        let (_, top) = corner(&mut app, "alone-a", size);
        assert!(top.starts_with("╭╌") && top.ends_with("╌╮"), "{top}");
    }
}

#[test]
fn a_selected_lead_keeps_its_double_frame_in_the_color_of_the_selection() {
    let mut app = on("lead", busy(2));
    let buffer = draws(&mut app, (200, 56));
    let at = card(&app, "lead").unwrap();
    assert_eq!(buffer[(at.x, at.y)].symbol(), "╔");
    assert_eq!(buffer[(at.x, at.y)].fg, theme::LAVENDER.into());
    // A selected mission has the thick frame: the two cannot be mistaken.
    app.selected = Some("chief-00".to_owned());
    let buffer = draws(&mut app, (200, 56));
    let at = card(&app, "chief-00").unwrap();
    assert_eq!(buffer[(at.x, at.y)].symbol(), "┏");
    let lead = card(&app, "lead").unwrap();
    assert_eq!(buffer[(lead.x, lead.y)].symbol(), "╔");
    assert_ne!(buffer[(lead.x, lead.y)].fg, theme::LAVENDER.into());
}

#[test]
fn the_word_of_a_mission_gives_way_before_its_name_is_cut() {
    let mut machine = busy(2);
    for agent in &mut machine.agents {
        if agent.session_id == "chief-01" {
            agent.name = Some("a-mission-with-a-long-name".to_owned());
        }
    }
    let mut app = on("lead", machine);
    for size in SIZES {
        let (_, top) = corner(&mut app, "chief-01", size);
        assert!(top.contains('▣'), "{size:?}: {top}");
        if top.contains("MISSION") {
            assert!(
                top.contains("a-mission-with-a-long-name"),
                "{size:?}: {top}"
            );
        }
    }
    // At 80 columns the sign alone is there, and the whole name with it.
    let (_, top) = corner(&mut app, "chief-00", (80, 24));
    assert!(
        top.contains("▣ chief-00") && !top.contains("MISSION"),
        "{top}"
    );
}

/// The same machine with a mission nobody leads.
fn with_one_nobody_leads() -> Snapshot {
    let mut machine = busy(2);
    for agent in &mut machine.agents {
        if agent.session_id == "chief-01" {
            agent.parent = None;
        }
    }
    machine
}

#[test]
fn what_nothing_links_is_under_a_quiet_heading_at_every_size() {
    let mut app = on("lead", with_one_nobody_leads());
    for size in SIZES {
        let buffer = draws(&mut app, size);
        let shown = text(&buffer);
        let line = |words: &str| {
            let found = shown.lines().position(|line| line.contains(words));
            found.unwrap_or_else(|| panic!("{size:?}: no {words}\n{shown}"))
        };
        let unled = card(&app, "chief-01").unwrap();
        assert_eq!(
            line("Without a lead ─"),
            usize::from(unled.y) - 1,
            "{size:?}"
        );
        let own = card(&app, "alone-a").unwrap();
        assert_eq!(line("On their own ─"), usize::from(own.y) - 1, "{size:?}");
        // The mission of the lead is above the one nobody leads, on its side or not.
        let led = card(&app, "chief-00").unwrap();
        assert!(led.x != unled.x || led.y < unled.y, "{size:?}");
        // The overview says the same.
        key(&mut app, KeyCode::Char('-'));
        let overview = text(&draws(&mut app, size));
        assert!(
            overview.contains("Without a lead ─"),
            "{size:?}: {overview}"
        );
        assert!(overview.contains("On their own ─"), "{size:?}: {overview}");
        key(&mut app, KeyCode::Char('+'));
    }
}

#[test]
fn without_a_lead_nothing_is_said_to_be_without_one() {
    let mut machine = busy(2);
    machine.agents.retain(|agent| agent.session_id != "lead");
    for agent in &mut machine.agents {
        if agent.parent.as_deref() == Some("lead") {
            agent.parent = None;
        }
    }
    let mut app = on("chief-00", machine);
    let shown = text(&draws(&mut app, (200, 56)));
    assert!(!shown.contains("Without a lead"), "{shown}");
    assert!(shown.contains("On their own ─"), "{shown}");
}

#[test]
fn the_detail_says_who_started_what_nobody_leads_and_how_it_gets_a_lead() {
    let mut app = on("chief-01", with_one_nobody_leads());
    let shown = text(&draws(&mut app, (200, 56)));
    assert!(shown.contains("started  outside volee"), "{shown}");
    assert!(shown.contains("lead     none · L gives it one"), "{shown}");
    app.selected = Some("alone-a".to_owned());
    let shown = text(&draws(&mut app, (200, 56)));
    assert!(shown.contains("lead     none · L gives it one"), "{shown}");
    // Under a lead, nothing of it.
    app.selected = Some("chief-00".to_owned());
    let shown = text(&draws(&mut app, (200, 56)));
    assert!(!shown.contains("L gives it one"), "{shown}");
}

#[test]
fn the_head_of_its_bird_is_on_a_card_only_with_true_colors() {
    let head = |app: &mut App| text(&draws(app, (200, 56))).contains("•▸");
    let mut app = on("lead", busy(2));
    app.aviary.taste.pixels = crate::aviary::Pixels::Half;
    assert!(head(&mut app));
    // Its colors are those the daemon chose for the agent, and nothing else.
    let buffer = draws(&mut app, (200, 56));
    let at = card(&app, "hand-00-0").unwrap();
    let worn = app.feathers(app.agent("hand-00-0").unwrap());
    assert_eq!(buffer[(at.x + 3, at.y + 1)].bg, Color::from_u32(worn.coat));
    // The same whatever it does: it says nothing of a state.
    let before = buffer[(at.x + 2, at.y + 1)].clone();
    let mut rests = app.snapshot.clone();
    for agent in &mut rests.agents {
        agent.state = Some(Idle);
    }
    app.take(rests);
    let buffer = draws(&mut app, (200, 56));
    let at = card(&app, "hand-00-0").unwrap();
    assert_eq!(buffer[(at.x + 2, at.y + 1)], before);
    app.look.colorless = true;
    assert!(!head(&mut app));
    app.look.colorless = false;
    app.aviary.taste.pixels = crate::aviary::Pixels::Text;
    assert!(!head(&mut app));
}
