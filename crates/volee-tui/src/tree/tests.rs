use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_core::AgentState::{Idle, Working};
use volee_proto::ui::{DroneEnd, DroneSource, Snapshot};

use super::*;
use crate::app::Effect;
use crate::fixture::{NOW, agent, big, minutes, missions, snapshot};

fn on(selected: &str, machine: Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(machine);
    app.selected = Some(selected.to_owned());
    app
}

/// A lead with one worker of its own, and a mission of two at rest for `ago`
/// minutes.
fn quiet(ago: i64) -> Snapshot {
    let lead = Some("lead");
    let mut chief = agent("docs", Place::Mission, lead, "shop", "main", Idle, ago);
    chief.mission = Some("guide".to_owned());
    let mut hand = agent("words", Place::Worker, Some("docs"), "shop", "w", Idle, ago);
    hand.mission = Some("guide".to_owned());
    Snapshot {
        agents: vec![
            agent("lead", Place::Lead, None, "shop", "main", Idle, 1),
            chief,
            hand,
            agent("fix", Place::Worker, lead, "shop", "fix", Idle, 1),
        ],
        ..Snapshot::default()
    }
}

fn command(id: &str, started: i64, ended: Option<i64>, end: DroneEnd) -> Drone {
    Drone {
        id: id.to_owned(),
        kind: "bash".to_owned(),
        source: DroneSource::Command,
        started_at: minutes(started),
        ended_at: ended.map(minutes),
        end,
        ..Drone::default()
    }
}

fn team<'s, 'a>(shown: &'s Shown<'a>, key: &str) -> &'s Team<'a> {
    let mut teams = shown.who.teams.iter();
    teams.find(|team| team.key == key).expect("no such team")
}

#[test]
fn everybody_has_one_place_whoever_is_selected() {
    for machine in [snapshot(), big(), missions(), quiet(1)] {
        let mut before = None;
        for session in &machine.agents {
            let id = &session.session_id;
            let app = on(id, machine.clone());
            if group(&app).is_some() || !app.selected_agent().is_some_and(|a| app.stands(a)) {
                continue;
            }
            let rows = rows(&app);
            let once: HashSet<_> = rows.iter().map(|row| row.id.clone()).collect();
            assert_eq!(once.len(), rows.len(), "{id}: somebody is there twice");
            let agents = app.snapshot.agents.iter();
            let there = agents.filter(|a| app.stands(a) && planted(&app, a));
            assert_eq!(there.count(), rows.len(), "{id}: somebody is lost");
            assert_eq!(*before.get_or_insert(rows.clone()), rows, "{id} moves them");
        }
    }
}

#[test]
fn a_mission_keeps_its_key_when_another_session_coordinates_it() {
    let mut machine = quiet(1);
    let app = on("lead", machine.clone());
    assert_eq!(team(&shown(&app), "guide").coordinator, Some("docs"));
    machine.agents[1].session_id = "docs-2".to_owned();
    machine.agents[2].parent = Some("docs-2".to_owned());
    let app = on("lead", machine);
    let shown = shown(&app);
    assert_eq!(team(&shown, "guide").coordinator, Some("docs-2"));
    assert_eq!(team(&shown, "guide").lead, Some("lead"));
    // The workers of the lead itself have no coordinator.
    assert_eq!(team(&shown, "lead").coordinator, None);
    assert_eq!(team(&shown, "lead").workers, ["fix"]);
}

#[test]
fn a_loop_in_the_records_loses_nobody() {
    let mut machine = quiet(1);
    machine.agents[1].parent = Some("words".to_owned());
    assert_eq!(rows(&on("lead", machine)).len(), 4);
}

#[test]
fn a_mission_rests_after_ten_minutes_when_nobody_in_it_wants_anything() {
    let since = |change: fn(&mut UiAgent), ago| {
        let mut machine = quiet(ago);
        change(&mut machine.agents[2]);
        team(&shown(&on("lead", machine)), "guide").rest
    };
    assert_eq!(since(|_| {}, 9), None);
    assert_eq!(since(|_| {}, 10), Some(minutes(10)));
    // The last one to stop counts, and one that nobody knows the time of.
    assert_eq!(
        since(|a| a.since = Some(minutes(12)), 30),
        Some(minutes(12))
    );
    assert_eq!(since(|a| a.since = None, 30), None);
    // It works, left something to read, or runs something.
    assert_eq!(since(|a| a.state = Some(Working), 30), None);
    assert_eq!(since(|a| a.finished = true, 30), None);
    let runs = |a: &mut UiAgent| a.drones = vec![command("1", 40, None, DroneEnd::Done)];
    assert_eq!(since(runs, 30), None);
}

#[test]
fn a_failure_is_shown_until_something_starts_again_or_the_turn_ends() {
    let shows = |state, since, drones: Vec<Drone>| -> Vec<String> {
        let mut machine = quiet(1);
        machine.agents[3].state = Some(state);
        machine.agents[3].since = Some(minutes(since));
        machine.agents[3].drones = drones;
        let app = on("lead", machine);
        let kept = programs(&app, app.agent("fix").unwrap());
        kept.iter().map(|drone| drone.id.clone()).collect()
    };
    let all = vec![
        command("done", 9, Some(4), DroneEnd::Done),
        command("runs", 7, None, DroneEnd::Done),
        command("failed", 8, Some(5), DroneEnd::Failed),
    ];
    // What ended well is never there, and the failure comes first.
    assert_eq!(shows(Working, 10, all.clone()), ["failed", "runs"]);
    // The turn ended after it, or before it.
    assert_eq!(shows(Idle, 4, all.clone()), ["runs"]);
    assert_eq!(shows(Idle, 6, all.clone()), ["failed", "runs"]);
    let mut more = all;
    more.push(command("again", 3, None, DroneEnd::Done));
    assert_eq!(shows(Working, 10, more), ["again", "runs"]);
}

#[test]
fn sessions_on_their_own_fill_both_halves_of_the_view() {
    let mut machine = quiet(1);
    machine.agents.truncate(1);
    machine.agents[0].place = Place::Own;
    for name in ["a", "b", "c"] {
        let mut own = machine.agents[0].clone();
        own.session_id = name.to_owned();
        own.name = Some(name.to_owned());
        machine.agents.push(own);
    }
    let app = on("a", machine);
    let halves = shown(&app);
    assert!(halves.spread.is_some());
    assert_eq!(halves.who.teams[0].workers, ["a", "c"]);
    assert_eq!(halves.who.teams[1].workers, ["b", "lead"]);
    assert!(shown(&on("lead", quiet(1))).spread.is_none());
}

#[test]
fn the_canvas_has_the_order_of_the_tree_at_every_size() {
    let mut app = on("lead-shop", big());
    let order: Vec<_> = rows(&app).into_iter().filter_map(|row| row.id).collect();
    for (width, height) in [(280, 84), (200, 56), (120, 40), (80, 24)] {
        let mut buffer = ratatui::buffer::Buffer::empty(Rect::new(0, 0, width, height));
        crate::draw::draw(&mut app, &mut buffer);
        let again: Vec<_> = rows(&app).into_iter().filter_map(|row| row.id).collect();
        assert_eq!(again, order, "{width}x{height}");
        // Those of a mission shown as one card are only in the first one.
        let there = app.on_the_canvas();
        let kept: Vec<_> = again.into_iter().filter(|id| there.contains(id)).collect();
        assert_eq!(there, kept, "{width}x{height}");
    }
}

/// Every conversation `]` opens from `first`, until it comes back there.
fn beside(app: &mut App, first: &str, key: char) -> Vec<String> {
    let mut seen = vec![first.to_owned()];
    loop {
        // What just opened takes no key for a moment.
        app.now += 1_000;
        let code = KeyCode::Char(key);
        let Some(Effect::View(next)) = app.key(KeyEvent::new(code, KeyModifiers::NONE)) else {
            panic!("another agent opens after {seen:?}");
        };
        if next == first {
            return seen;
        }
        seen.push(next);
        assert!(seen.len() < 50, "it comes back around");
    }
}

#[test]
fn the_next_conversation_is_the_next_card_whatever_the_list_shows() {
    let first = "index";
    let mut order: Vec<String> = Vec::new();
    // From the tree, then from the list in each of its orders; without and with a
    // filter.
    for view in ["", "v", "vs", "vss"] {
        for filter in ["", "/index"] {
            let mut app = on(first, big());
            let mut buffer = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 190, 50));
            crate::draw::draw(&mut app, &mut buffer);
            if order.is_empty() {
                let has_one = |id: &String| app.agent(id).is_some_and(|a| a.alive);
                order = rows(&app).into_iter().filter_map(|row| row.id).collect();
                order.retain(has_one);
                let at = order.iter().position(|id| id == first).unwrap();
                order.rotate_left(at);
                let listed = crate::rows::all(&app).into_iter().map(|item| item.id);
                let mut listed: Vec<String> = listed.filter(|id| order.contains(id)).collect();
                let at = listed.iter().position(|id| id == first).unwrap();
                listed.rotate_left(at);
                assert_ne!(listed, order, "the two orders would prove nothing");
            }
            for c in view.chars().chain(filter.chars()) {
                app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
            }
            let sorted = view.matches('s').count();
            assert_eq!(app.kept.sort, crate::kept::Sort::ALL[sorted]);
            if !filter.is_empty() {
                app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            }
            app.selected = Some(first.to_owned());
            crate::draw::draw(&mut app, &mut buffer);
            app.now += 1_000;
            let open = app.key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
            assert_eq!(open, Some(Effect::View(first.to_owned())));
            assert_eq!(beside(&mut app, first, ']'), order, "{view:?} {filter:?}");
            let mut back = beside(&mut app, first, '[');
            back[1..].reverse();
            assert_eq!(back, order, "{view:?} {filter:?}");
        }
    }
}

#[test]
fn a_failure_the_daemon_says_is_behind_the_agent_is_not_shown() {
    use volee_proto::ui::How;
    let shows = |how, stays| {
        let mut machine = quiet(1);
        machine.agents[3].state = Some(Working);
        let mut drone = command("1", 8, Some(5), DroneEnd::Failed);
        (drone.how, drone.stays) = (how, stays);
        // It started after the end: an older daemon says nothing of it.
        machine.agents[3].drones = vec![drone, command("2", 3, None, DroneEnd::Done)];
        let app = on("lead", machine);
        programs(&app, app.agent("fix").unwrap()).len()
    };
    assert_eq!(shows(Some(How::Failed), true), 2);
    assert_eq!(shows(Some(How::Failed), false), 1);
    assert_eq!(shows(None, false), 1);
    // Stopped is no failure.
    assert_eq!(shows(Some(How::Stopped), false), 1);
}
