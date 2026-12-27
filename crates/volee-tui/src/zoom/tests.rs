use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::ui::Snapshot;

use super::*;
use crate::fixture::{NOW, big, snapshot};

fn on(selected: &str, machine: Snapshot, (width, height): (u16, u16)) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(machine);
    app.selected = Some(selected.to_owned());
    screen(&mut app, (width, height));
    app
}

fn screen(app: &mut App, (width, height): (u16, u16)) -> String {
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

fn key(app: &mut App, code: KeyCode) {
    assert_eq!(app.key(KeyEvent::new(code, KeyModifiers::NONE)), None);
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        key(app, KeyCode::Char(c));
    }
}

const WIDE: (u16, u16) = (190, 50);

#[test]
fn what_does_not_fit_is_an_overview_until_the_person_chooses() {
    let mut app = on("index", big(), WIDE);
    assert_eq!(app.level(), Level::Overview);
    press(&mut app, "+");
    assert_eq!(app.level(), Level::Cards);
    // The choice holds, whatever arrives or fits.
    app.by_itself(|app| app.take(big()));
    screen(&mut app, WIDE);
    assert_eq!(app.level(), Level::Cards);
    press(&mut app, "0");
    assert_eq!(app.level(), Level::Overview);
    press(&mut app, "-");
    assert!(app.note.as_deref().unwrap().contains("whole tree"));
    assert_eq!(app.selected.as_deref(), Some("index"));

    let mut app = on("api-orders", snapshot(), WIDE);
    assert_eq!(app.level(), Level::Cards);
    press(&mut app, "-");
    assert_eq!(app.level(), Level::Overview);
    app.take(snapshot());
    assert_eq!(app.level(), Level::Overview);
}

#[test]
fn cards_chosen_on_a_small_screen_stay_while_agents_come_and_go() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("index", big(), size);
        assert_eq!(app.level(), Level::Overview, "{size:?}");
        press(&mut app, "+");
        let chosen = app.level();
        assert_ne!(chosen, Level::Overview, "{size:?}");
        let mut more = big();
        for n in 0..6 {
            let mut agent = more.agents[2].clone();
            agent.session_id = format!("new-{n}");
            agent.name = Some(format!("new-{n}"));
            more.agents.push(agent);
        }
        for machine in [more, snapshot(), big()] {
            app.now += 5_000;
            app.by_itself(|app| app.take(machine));
            assert!(!screen(&mut app, size).contains("overview ━"), "{size:?}");
            assert_eq!(app.level(), chosen, "{size:?}");
        }
    }
}

#[test]
fn two_keys_at_once_go_two_levels() {
    // Nothing is drawn between the two.
    let mut app = on("index", big(), WIDE);
    press(&mut app, "++");
    assert_eq!(app.level(), Level::Zoom);
    assert_eq!(app.zoomed(), ["index"]);
}

#[test]
fn a_mission_then_a_worker_of_it_and_back() {
    let mut app = on("mission-search", big(), WIDE);
    press(&mut app, "++");
    assert_eq!(app.zoomed().len(), 4);
    assert_eq!(app.zoomed()[0], "mission-search");
    app.selected = Some("typo-tolerance".to_owned());
    press(&mut app, "+");
    assert_eq!(app.zoomed(), ["typo-tolerance"]);
    press(&mut app, "+");
    assert!(app.note.as_deref().unwrap().contains("all of it"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.zoomed().len(), 4);
    press(&mut app, "-");
    assert_eq!(app.level(), Level::Cards);
    assert_eq!(app.selected.as_deref(), Some("typo-tolerance"));
}

#[test]
fn a_zoom_on_a_lead_shows_all_its_missions_with_who_works_there() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("lead-shop", big(), size);
        press(&mut app, "+");
        app.now += crate::act::GUARD_MS;
        press(&mut app, "+");
        assert_eq!(app.level(), Level::Zoom, "{size:?}");
        let listed = app.zoomed();
        assert_eq!(listed[0], "lead-shop");
        let missions = tree::children(&app, app.agent("lead-shop").unwrap()).len();
        assert_eq!(listed.len(), missions + 1, "{size:?}");
        let mut seen = String::new();
        for id in &listed {
            app.selected = Some(id.clone());
            let shown = screen(&mut app, size);
            assert!(shown.contains(id.as_str()), "{size:?} {id}\n{shown}");
            assert!(!shown.contains('◂'), "{size:?} {id}\n{shown}");
            seen.push_str(&shown);
        }
        // Who works in a mission is named on its card.
        assert!(seen.contains("typo-tolerance"), "{size:?}\n{seen}");
        // Then into one of them, and back.
        app.selected = Some("mission-search".to_owned());
        press(&mut app, "+");
        assert_eq!(app.zoomed().len(), 4, "{size:?}");
        key(&mut app, KeyCode::Esc);
        assert_eq!(app.zoomed(), listed, "{size:?}");
    }
}

#[test]
fn the_level_keys_say_where_they_act() {
    let mut app = on("lead-shop", snapshot(), WIDE);
    press(&mut app, "2+");
    assert!(app.note.as_deref().unwrap().contains("1 goes there"));
    assert_eq!(app.zoom.on, [""; 0]);
}

#[test]
fn the_selected_agent_says_its_gestures_at_every_level_and_size() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("mission-search", big(), size);
        let shown = screen(&mut app, size);
        assert!(shown.contains("+ cards · o "), "{size:?}\n{shown}");
        press(&mut app, "+");
        let shown = screen(&mut app, size);
        assert!(shown.contains("+ zoom · o "), "{size:?}\n{shown}");
        press(&mut app, "+");
        // Zoomed on already: `+` does nothing more, and is not there.
        let shown = screen(&mut app, size);
        assert!(!shown.contains("+ zoom"), "{size:?}\n{shown}");
        app.selected = Some("typo-tolerance".to_owned());
        let shown = screen(&mut app, size);
        assert!(shown.contains("+ zoom · o "), "{size:?}\n{shown}");
    }
}

#[test]
fn a_panel_that_opens_does_not_change_the_level() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("web-checkout", snapshot(), size);
        assert!(!crate::draw::panel::serves(&app));
        let level = app.level();
        let whole = app.zoom.lines();
        app.by_itself(|app| {
            let agents = app.snapshot.agents.iter_mut();
            for agent in agents.filter(|a| a.session_id == "web-checkout") {
                agent.finished = true;
                agent.state = None;
            }
        });
        screen(&mut app, size);
        assert!(crate::draw::panel::serves(&app), "{size:?}");
        assert!(app.zoom.panel > 0, "{size:?}");
        assert_eq!((app.level(), app.zoom.lines()), (level, whole), "{size:?}");
        assert_eq!(app.selected.as_deref(), Some("web-checkout"));
    }
}

#[test]
fn a_zoom_lists_all_that_runs_counts_what_ended_and_scrolls_to_the_end() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("mission-search", big(), size);
        press(&mut app, "++");
        let mut seen = String::new();
        for code in [KeyCode::Down, KeyCode::Right, KeyCode::Right] {
            for _ in 0..40 {
                seen.push_str(&screen(&mut app, size));
                key(&mut app, code);
            }
        }
        for (worker, runs) in [("index", 1), ("results-page", 2), ("typo-tolerance", 3)] {
            for n in 0..runs {
                let task = format!("part {} of", 2 * n);
                assert!(seen.contains(&task), "{size:?}: {task} {worker}");
            }
            assert!(
                seen.contains(&format!("✓ {runs} done")),
                "{size:?}: {worker}"
            );
        }
        assert!(!seen.contains("part 1 of"), "what ended is only counted");
        // And back up to the first line.
        for _ in 0..200 {
            screen(&mut app, size);
            key(&mut app, KeyCode::Up);
        }
        assert_eq!(app.zoom.top, 0, "{size:?}");
        assert_eq!(app.selected.as_deref(), Some("mission-search"));
    }
}

#[test]
fn a_zoom_ends_with_its_agent_or_when_the_person_goes_elsewhere() {
    let mut app = on("mission-search", big(), WIDE);
    press(&mut app, "++");
    app.selected = Some("typo-tolerance".to_owned());
    press(&mut app, "+");
    // The zoomed agent leaves by itself: the mission is still there.
    let mut machine = big();
    machine.agents.retain(|a| a.session_id != "typo-tolerance");
    app.by_itself(|app| app.take(machine));
    assert_eq!(app.zoomed()[0], "mission-search");
    assert_eq!(app.selected.as_deref(), Some("mission-search"));
    // Chosen in another view: the Tree shows it.
    press(&mut app, "2");
    app.selected = Some("invoices".to_owned());
    press(&mut app, "1");
    assert_eq!(app.zoom.on, [""; 0]);
}

#[test]
fn a_level_that_changes_by_itself_keeps_the_agent_and_the_key() {
    let mut app = on("api-orders", snapshot(), WIDE);
    assert_eq!(app.level(), Level::Cards);
    let mut machine = big();
    machine.agents.extend(
        snapshot()
            .agents
            .into_iter()
            .filter(|a| a.session_id != "lead-shop"),
    );
    app.by_itself(|app| app.take(machine));
    screen(&mut app, WIDE);
    assert_eq!(app.level(), Level::Overview);
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
    assert!(!app.guarded());
}

#[test]
fn the_overview_never_goes_sideways() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("lead-shop", big(), size);
        let shown = screen(&mut app, size);
        assert!(shown.contains("overview"), "{size:?}\n{shown}");
        assert!(!shown.contains('◂'), "{size:?}");
        for id in tree::rows(&app).iter().filter_map(|row| row.id.clone()) {
            app.selected = Some(id.clone());
            assert!(screen(&mut app, size).contains(&id), "{size:?} {id}");
        }
    }
}

#[test]
fn a_loop_in_the_records_does_not_hang_the_zoom() {
    let mut machine = snapshot();
    let above = |id: &str| {
        if id == "checkout" {
            "api-orders"
        } else {
            "checkout"
        }
    };
    for agent in &mut machine.agents {
        if ["checkout", "api-orders"].contains(&agent.session_id.as_str()) {
            agent.parent = Some(above(&agent.session_id).to_owned());
        }
    }
    let mut app = on("api-orders", machine, WIDE);
    press(&mut app, "++");
    screen(&mut app, WIDE);
}

#[test]
fn the_levels_at_the_three_sizes() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let name = format!("{}x{}", size.0, size.1);
        let mut app = on("lead-shop", big(), size);
        insta::assert_snapshot!(format!("overview_{name}"), screen(&mut app, size));
        press(&mut app, "++");
        insta::assert_snapshot!(format!("zoom_lead_{name}"), screen(&mut app, size));
        press(&mut app, "--");
        assert!(!screen(&mut app, size).contains("· zoom"), "{name}");
        app.selected = Some("mission-search".to_owned());
        press(&mut app, "++");
        insta::assert_snapshot!(format!("zoom_mission_{name}"), screen(&mut app, size));
        app.selected = Some("typo-tolerance".to_owned());
        press(&mut app, "+");
        insta::assert_snapshot!(format!("zoom_worker_{name}"), screen(&mut app, size));
    }
}

#[test]
fn a_level_key_waits_when_the_level_just_changed_by_itself() {
    let mut app = on("lead-shop", snapshot(), WIDE);
    assert_eq!(app.level(), Level::Cards);
    app.now += 5_000;
    app.by_itself(|app| app.take(big()));
    assert_eq!(app.level(), Level::Overview);
    // Meant for the cards that were there: nothing is chosen, nor saved.
    press(&mut app, "+");
    assert_eq!((app.level(), app.kept.detail), (Level::Overview, None));
    app.now += crate::act::GUARD_MS;
    press(&mut app, "+");
    assert_eq!(app.level(), Level::Cards);
    // The person's own change makes nothing wait, nor does an arrival.
    press(&mut app, "-+");
    app.by_itself(|app| app.take(big()));
    press(&mut app, "-");
    assert_eq!(app.level(), Level::Overview);
}

#[test]
fn left_in_the_overview_goes_to_a_parent_that_is_listed() {
    let mut app = on("invoices", big(), WIDE);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("mission-billing"));
    press(&mut app, "/invoices");
    key(&mut app, KeyCode::Enter);
    press(&mut app, "-");
    assert_eq!(app.selected.as_deref(), Some("invoices"));
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("invoices"));
}

#[test]
fn the_edge_says_which_key_goes_back_from_a_zoom() {
    let mut app = on("mission-search", big(), WIDE);
    press(&mut app, "/search");
    key(&mut app, KeyCode::Enter);
    app.selected = Some("mission-search".to_owned());
    press(&mut app, "-+");
    press(&mut app, "+");
    let shown = screen(&mut app, WIDE);
    assert!(
        shown.contains("- back") && !shown.contains("esc back"),
        "{shown}"
    );
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.level(), Level::Zoom);
    assert!(screen(&mut app, WIDE).contains("esc back"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.level(), Level::Cards);
}

#[test]
fn a_level_key_works_at_once_when_volee_opens() {
    // The daemon gives the agents, then their roles: cards, then lines.
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.by_itself(|app| app.take(snapshot()));
    app.view = View::Tree;
    screen(&mut app, WIDE);
    assert_eq!(app.level(), Level::Cards);
    app.now += 350;
    app.by_itself(|app| app.take(big()));
    screen(&mut app, WIDE);
    assert_eq!(app.level(), Level::Overview);
    app.now += 100;
    press(&mut app, "+");
    assert_eq!(app.level(), Level::Cards);
    assert!(app.kept.detail.is_some());
}

#[test]
fn the_overview_says_why_until_the_person_chooses() {
    for (size, why) in [
        (WIDE, "too wide as cards here: + shows the cards"),
        ((100, 30), "too tall with details here: + shows them"),
        ((80, 24), "too tall with details here: + shows them"),
    ] {
        let mut app = on("index", big(), size);
        let count = crate::rows::tree(&app).len();
        let line = format!("{count} agents, {why}");
        assert!(screen(&mut app, size).contains(&line), "{size:?}");
        // The key it names does what it says, and the line goes.
        press(&mut app, "+");
        assert_ne!(app.level(), Level::Overview, "{size:?}");
        assert!(!screen(&mut app, size).contains(why), "{size:?}");
        // The overview the person chose needs no reason.
        press(&mut app, "-");
        assert_eq!(app.level(), Level::Overview, "{size:?}");
        assert!(!screen(&mut app, size).contains(why), "{size:?}");
        // Given back to volee, which chooses again by itself.
        press(&mut app, "0");
        assert!(screen(&mut app, size).contains(&line), "{size:?}");
    }
    let mut fits = on("api-orders", snapshot(), WIDE);
    assert!(!screen(&mut fits, WIDE).contains("too wide"));
}
