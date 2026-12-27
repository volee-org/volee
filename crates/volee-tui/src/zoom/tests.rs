use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::ui::Snapshot;

use super::*;
use crate::fixture::{NOW, big, snapshot, team};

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
fn a_zoom_lists_all_that_runs_and_scrolls_to_the_end() {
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
                let task = format!("part {}", 2 * n);
                assert!(seen.contains(&task), "{size:?}: {task} {worker}");
            }
        }
        assert!(!seen.contains("part 1"), "what ended is not there");
        assert!(!seen.contains(" done"), "nor counted: it is no result");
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

/// The three sizes a mission is read at.
const SIZES: [(u16, u16); 3] = [(200, 56), (100, 30), (80, 24)];

/// From any level into the selected agent.
fn zoom(app: &mut App) {
    press(app, "+");
    if app.level() != Level::Zoom {
        press(app, "+");
    }
    assert_eq!(app.level(), Level::Zoom);
}

/// The zoom on the mission `cart`, with `workers` agents under it.
fn on_a_mission(workers: usize, actions: bool, size: (u16, u16)) -> App {
    let mut app = on("cart", team(workers, actions), size);
    zoom(&mut app);
    app
}

/// The size where the Tree has the whole width: nothing is beside its cards.
const ALONE: (u16, u16) = (98, 60);

/// The text of the cards, each frame and each line break as one space.
fn flat(shown: &str) -> String {
    let bare = shown.replace(['│', '┃', '\n'], " ");
    bare.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_mission_says_in_sentences_where_it_is_at_every_size() {
    for size in SIZES {
        let name = format!("{}x{}", size.0, size.1);
        for workers in [1, 3, 8] {
            let mut app = on_a_mission(workers, false, size);
            let shown = screen(&mut app, size);
            assert!(shown.contains("Not published yet."), "{shown}");
            insta::assert_snapshot!(format!("mission_of_{workers}_{name}"), shown);
        }
        let mut app = on_a_mission(3, true, size);
        insta::assert_snapshot!(
            format!("mission_with_actions_{name}"),
            screen(&mut app, size)
        );
    }
}

#[test]
fn a_card_says_what_an_agent_does_or_said_waits_for_and_delivered() {
    let size = ALONE;
    let mut app = on_a_mission(5, false, size);
    let mut said = |id: &str| {
        // One card at a time: side by side, their lines would be mixed.
        app.zoom.on = vec!["cart".to_owned(), id.to_owned()];
        app.selected = Some(id.to_owned());
        flat(&screen(&mut app, size))
    };
    let api = said("cart-api");
    assert!(
        api.contains(
            "Last said: The cart reads its products in one query, which takes 12 ms instead of \
             480 on the largest cart we have. The page of the orders still reads them one by one."
        ),
        "{api}"
    );
    assert!(
        api.contains("11 commits delivered to the mission, 2 not delivered yet."),
        "{api}"
    );
    assert!(!api.contains("cd $J") && !api.contains("Bash"), "{api}");
    let web = said("cart-web");
    assert!(web.contains("Now: writes to cart-api."), "{web}");
    assert!(
        !web.contains("322"),
        "its branch is that of the mission: {web}"
    );
    let tests = said("cart-tests");
    assert!(
        tests.contains("Waits for you: Which currency do the refunds use?"),
        "{tests}"
    );
    // Nothing to say but what it is for.
    let docs = said("cart-docs");
    assert!(docs.contains("Writes the guide of the cart"), "{docs}");
    assert!(
        !docs.contains("Last said") && !docs.contains("Now:"),
        "{docs}"
    );
}

/// A daemon of 0.26.0 still says that it was launched before the missions.
#[test]
fn an_agent_linked_to_a_mission_is_in_it_everywhere() {
    for size in SIZES {
        let mut app = on("cart-linked", team(5, false), size);
        let linked = app.agent("cart-linked").unwrap();
        assert!(linked.before_missions && !linked.outside_missions());
        assert_ne!(app.section_of(linked), Some(crate::app::Section::Before));
        assert_eq!(crate::draw::role_in(&app, linked), "worker");
        for view in ['1', '2', '3'] {
            // Messages asks the daemon for what it shows.
            let _ = app.key(KeyEvent::new(KeyCode::Char(view), KeyModifiers::NONE));
            let shown = screen(&mut app, size);
            assert!(!shown.contains("NO MISSION"), "{size:?} {view}\n{shown}");
            assert!(!shown.contains("before 0.25.0"), "{size:?} {view}\n{shown}");
        }
        let app = on_a_mission(5, false, size);
        assert!(app.zoomed().contains(&"cart-linked".to_owned()), "{size:?}");
    }
}

#[test]
fn who_waits_is_said_first_and_what_all_do_only_when_cards_are_out_of_sight() {
    let mut app = on_a_mission(3, false, ALONE);
    let shown = flat(&screen(&mut app, ALONE));
    let waits = "cart-tests waits for you: Which currency do the refunds use?";
    assert!(shown.contains(waits), "{shown}");
    assert!(
        !shown.contains("cart-api works"),
        "its card says it: {shown}"
    );
    let mut app = on_a_mission(8, false, (80, 24));
    let shown = flat(&screen(&mut app, (80, 24)));
    assert!(
        shown.contains(waits) && shown.contains("7 others: "),
        "{shown}"
    );
}

#[test]
fn a_mission_where_all_rests_says_who_says_what_comes_next() {
    use volee_core::AgentState::Idle;
    let mut machine = team(2, false);
    for agent in &mut machine.agents {
        agent.state = Some(Idle);
        agent.last_said = None;
    }
    let mut app = on("cart", machine, ALONE);
    zoom(&mut app);
    let shown = flat(&screen(&mut app, ALONE));
    let next = "Everything rests: its coordinator says what comes next.";
    assert!(shown.contains(next), "{shown}");
}

#[test]
fn ready_to_merge_is_never_a_guess() {
    use volee_core::AgentState::Idle;
    use volee_proto::work::Step;
    let said = |change: &dyn Fn(&mut Snapshot)| {
        let mut machine = team(2, true);
        for agent in &mut machine.agents {
            agent.state = Some(Idle);
            if let Some(changes) = &mut agent.changes {
                (changes.dirty, changes.merged) = (false, false);
            }
        }
        // The one with a branch of its own delivered everything.
        machine.agents[2].changes = Some(volee_proto::ui::Changes::default());
        machine.agents[3].changes.as_mut().unwrap().ahead = 322;
        for action in &mut machine.missions[0].actions {
            action.state = Step::Done;
        }
        change(&mut machine);
        let app = on("cart", machine, (200, 56));
        app.published(app.card("cart").unwrap()).unwrap()
    };
    assert_eq!(said(&|_| {}), "Ready to merge.");
    let not: [&dyn Fn(&mut Snapshot); 5] = [
        &|m| m.missions[0].actions[0].state = Step::Next,
        &|m| m.missions[0].actions.clear(),
        &|m| m.agents[2].changes.as_mut().unwrap().ahead = 1,
        &|m| m.agents[3].changes.as_mut().unwrap().dirty = true,
        &|m| m.agents[2].state = Some(volee_core::AgentState::Working),
    ];
    for change in not {
        assert_eq!(said(change), "Not published yet.");
    }
    let merged = said(&|m| {
        let web = &mut m.agents[3];
        web.changes.as_mut().unwrap().merged = true;
        web.merged_commit = Some("e632641".to_owned());
    });
    assert_eq!(merged, "Merged into main.");
}

#[test]
fn with_no_action_left_its_coordinator_says_what_comes_next() {
    use volee_proto::work::Step;
    let words = "Last said: The two halves work together.";
    let mut app = on_a_mission(3, true, ALONE);
    let shown = screen(&mut app, ALONE);
    assert!(!shown.contains(words), "an action comes next: {shown}");
    let mut machine = team(3, true);
    for action in &mut machine.missions[0].actions {
        action.state = Step::Done;
    }
    let mut app = on("cart", machine, ALONE);
    zoom(&mut app);
    let shown = screen(&mut app, ALONE);
    assert!(shown.contains(words), "{shown}");
}
