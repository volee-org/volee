use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_proto::ui::{MissionCard, Snapshot};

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
fn volee_never_changes_the_level_by_itself() {
    for size in [WIDE, (100, 30), (80, 24)] {
        for (keys, level) in [("", Level::Cards), ("-", Level::Overview)] {
            let mut app = on("index", snapshot(), size);
            app.selected = Some("lead-shop".to_owned());
            press(&mut app, keys);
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
                screen(&mut app, size);
                assert_eq!(app.level(), level, "{size:?} {keys:?}");
            }
        }
    }
    let mut app = on("lead-shop", big(), WIDE);
    press(&mut app, "--");
    assert!(app.note.as_deref().unwrap().contains("whole tree"));
}

#[test]
fn zero_is_a_digit_like_the_others() {
    let mut app = on("lead-shop", big(), WIDE);
    press(&mut app, "-0");
    assert_eq!(app.level(), Level::Overview);
    assert!(app.note.as_deref().unwrap().contains("No numbered list"));
}

#[test]
fn a_level_key_waits_when_the_level_just_changed_by_itself() {
    let mut app = on("typo-tolerance", big(), WIDE);
    press(&mut app, "++");
    assert_eq!(app.zoomed(), ["typo-tolerance"]);
    let mut machine = big();
    machine.agents.retain(|a| a.session_id != "typo-tolerance");
    app.now += 5_000;
    app.by_itself(|app| app.take(machine));
    screen(&mut app, WIDE);
    assert_eq!(app.zoomed()[0], "mission-search");
    // Meant for the agent that left: the zoom on its mission stays.
    press(&mut app, "-");
    assert_eq!(app.level(), Level::Zoom);
    app.now += crate::act::GUARD_MS;
    press(&mut app, "-");
    assert_eq!(app.level(), Level::Cards);
    // The person's own change makes nothing wait, nor does an arrival.
    app.by_itself(|app| app.take(big()));
    press(&mut app, "-");
    assert_eq!(app.level(), Level::Overview);
}

#[test]
fn two_keys_at_once_go_two_levels() {
    // Nothing is drawn between the two: its team, then the agent alone.
    let mut app = on("index", big(), WIDE);
    press(&mut app, "+");
    assert_eq!(app.zoomed()[0], "mission-search");
    let mut app = on("index", big(), WIDE);
    press(&mut app, "++");
    assert_eq!(app.level(), Level::Zoom);
    assert_eq!(app.zoomed(), ["index"]);
}

#[test]
fn a_mission_then_a_worker_of_it_and_back() {
    let mut app = on("mission-search", big(), WIDE);
    press(&mut app, "+");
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
    press(&mut app, "v+");
    assert!(app.note.as_deref().unwrap().contains("v goes there"));
    assert_eq!(app.zoom.on, [""; 0]);
}

#[test]
fn the_selected_agent_says_its_gestures_at_every_level_and_size() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("mission-search", big(), size);
        press(&mut app, "-");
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
fn what_is_selected_or_asked_never_changes_the_size_of_the_tree() {
    for size in [(280, 84), (200, 56), (120, 40), (80, 24)] {
        let mut app = on("web-checkout", snapshot(), size);
        let (level, area) = (app.level(), app.zoom.area);
        app.by_itself(|app| {
            let agents = app.snapshot.agents.iter_mut();
            for agent in agents.filter(|a| a.session_id == "web-checkout") {
                agent.finished = true;
                agent.state = None;
            }
        });
        screen(&mut app, size);
        assert_eq!((app.level(), app.zoom.area), (level, area), "{size:?}");
        assert_eq!(app.selected.as_deref(), Some("web-checkout"));
        let sessions = app.snapshot.agents.iter().map(|a| a.session_id.clone());
        for session in sessions.collect::<Vec<_>>() {
            app.selected = Some(session.clone());
            screen(&mut app, size);
            assert_eq!(app.zoom.area, area, "{size:?} {session}");
        }
    }
}

#[test]
fn a_zoom_lists_all_that_runs_and_scrolls_to_the_end() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("mission-search", big(), size);
        press(&mut app, "+");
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
        // What ended is only among what is over, when there is room.
        let over = |line: &&str| line.contains("part 1") && !line.contains('✓');
        assert_eq!(seen.lines().find(over), None, "{size:?}");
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
    press(&mut app, "+");
    app.selected = Some("typo-tolerance".to_owned());
    press(&mut app, "+");
    // The zoomed agent leaves by itself: the mission is still there.
    let mut machine = big();
    machine.agents.retain(|a| a.session_id != "typo-tolerance");
    app.by_itself(|app| app.take(machine));
    assert_eq!(app.zoomed()[0], "mission-search");
    assert_eq!(app.selected.as_deref(), Some("mission-search"));
    // Chosen in another view: the Tree shows it.
    press(&mut app, "v");
    app.selected = Some("invoices".to_owned());
    press(&mut app, "v");
    assert_eq!(app.zoom.on, [""; 0]);
}

#[test]
fn the_overview_never_goes_sideways() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = on("lead-shop", big(), size);
        press(&mut app, "-");
        let shown = screen(&mut app, size);
        assert_eq!(app.level(), Level::Overview, "{size:?}\n{shown}");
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
        press(&mut app, "-");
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
fn left_in_the_overview_goes_to_a_parent_that_is_listed() {
    let mut app = on("invoices", big(), WIDE);
    press(&mut app, "-");
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("mission-billing"));
    press(&mut app, "/invoices");
    key(&mut app, KeyCode::Enter);
    press(&mut app, "-");
    assert_eq!(app.selected.as_deref(), Some("invoices"));
    // A filter keeps what is above each match.
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("mission-billing"));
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
            // With one, it has its own branch: nobody reads that of the mission.
            let said = shown.contains("Not published yet.");
            assert_eq!(said, workers > 1, "{shown}");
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
        assert_ne!(app.section_of(linked), Some(Section::Before));
        assert_eq!(crate::draw::role_in(&app, linked), "worker");
        for view in ['0', 'v', 'M'] {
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

/// Its question is with the agent above it: it does not rest, and all does not.
#[test]
fn who_asked_the_agent_above_is_not_said_to_rest() {
    use volee_core::AgentState::Idle;
    let asks = |count: usize| {
        let mut machine = team(count, false);
        for agent in &mut machine.agents {
            agent.state = Some(Idle);
            agent.last_said = None;
            agent.waits_for_person = None;
        }
        let api = machine.agents.iter_mut();
        let api = api.into_iter().find(|a| a.session_id == "cart-api");
        api.unwrap().asks_above = Some(volee_proto::ui::AsksAbove {
            since: NOW - 60_000,
            why: "Do I keep the old totals?".to_owned(),
            offer: false,
        });
        machine
    };
    for (count, size) in [(2, ALONE), (8, (80, 24))] {
        let mut app = on("cart", asks(count), size);
        zoom(&mut app);
        let who = app.above_it(app.agent("cart-api").unwrap());
        let shown = flat(&screen(&mut app, size));
        let asked = format!("cart-api asked {who}: Do I keep the old totals?");
        assert!(shown.contains(&asked), "{size:?} {shown}");
        assert!(!shown.contains("Everything rests"), "{size:?} {shown}");
        assert!(!shown.contains("cart-api rests"), "{size:?} {shown}");
    }
}

/// The mission of `team` where all is done, committed and delivered: cart-api has
/// a branch of its own, cart-web works right on that of the mission.
fn all_done() -> Snapshot {
    let mut machine = team(2, true);
    for agent in &mut machine.agents {
        agent.state = Some(volee_core::AgentState::Idle);
        agent.drones.clear();
    }
    machine.agents[2].changes = Some(volee_proto::ui::Changes::default());
    // As the daemon says of one that rests with nothing left to commit.
    machine.agents[3].on_mission = Some(volee_proto::ui::OnMission::Delivered);
    for action in &mut machine.missions[0].actions {
        action.state = volee_proto::work::Step::Done;
    }
    machine
}

fn merge(agent: &mut volee_proto::ui::UiAgent) {
    agent.changes.as_mut().unwrap().merged = true;
    agent.merged_commit = Some("e632641".to_owned());
}

/// The same with the same branch in a second repository, where cart-more works
/// right on it.
fn two_repositories() -> Snapshot {
    let mut machine = all_done();
    let mut tree = machine.missions[0].trees[0].clone();
    tree.repo = "/work/shop-web".into();
    tree.folder = "/work/shop-web/.claude/worktrees/cart".into();
    machine.agents[3].cwd = machine.missions[0].trees[0].folder.clone();
    let mut more = machine.agents[3].clone();
    more.session_id = "cart-more".to_owned();
    more.name = Some("cart-more".to_owned());
    more.launch = Some("launch-cart-more".to_owned());
    more.repo = Some("shop-web".to_owned());
    more.cwd = tree.folder.clone();
    machine.missions[0].trees.push(tree);
    machine.agents.push(more);
    machine
}

fn state_of(machine: Snapshot) -> Option<String> {
    let app = on("cart", machine, (200, 56));
    app.published(app.card("cart").unwrap())
}

#[test]
fn ready_to_merge_is_never_a_guess() {
    use volee_core::AgentState::Working;
    use volee_proto::work::Step;
    let said = |change: &dyn Fn(&mut Snapshot)| {
        let mut machine = all_done();
        change(&mut machine);
        state_of(machine).unwrap()
    };
    assert_eq!(said(&|_| {}), "Ready to merge.");
    let not: [&dyn Fn(&mut Snapshot); 10] = [
        &|m| m.missions[0].actions[0].state = Step::Next,
        &|m| m.missions[0].actions.clear(),
        &|m| m.agents[2].changes.as_mut().unwrap().ahead = 1,
        &|m| m.agents[3].changes.as_mut().unwrap().dirty = true,
        &|m| m.agents[2].state = Some(Working),
        // Whoever coordinates it works, waits, or stopped on an error.
        &|m| m.agents[1].state = Some(Working),
        &|m| {
            m.agents[1].waits_for_person = Some(volee_proto::ui::WaitsForPerson {
                since: NOW,
                why: "Shall I publish it?".to_owned(),
                declared: true,
            });
        },
        &|m| m.agents[1].state = Some(volee_core::AgentState::Failed),
        // It rests, and a subagent of its own does not.
        &|m| m.agents[2].drones = team(1, false).agents.remove(2).drones,
        // git said nothing of what this one has.
        &|m| m.agents[2].changes = None,
    ];
    for (n, change) in not.into_iter().enumerate() {
        assert_eq!(said(change), "Not published yet.", "{n}");
    }
    assert_eq!(said(&|m| merge(&mut m.agents[3])), "Merged into main.");

    // Its coordinator alone is on its branch, with a file not committed or not.
    let coordinated = |dirty: bool, merged: bool| {
        said(&|m| {
            let mut changes = m.agents.remove(3).changes;
            changes.as_mut().unwrap().dirty = dirty;
            let above = &mut m.agents[1];
            above.branch = Some("mission/cart".to_owned());
            above.changes = changes;
            if merged {
                merge(above);
            }
        })
    };
    assert_eq!(coordinated(false, false), "Ready to merge.");
    assert_eq!(coordinated(true, false), "Not published yet.");
    assert_eq!(coordinated(false, true), "Merged into main.");
    let left = "Merged, but some of its work is not.";
    assert_eq!(coordinated(true, true), left);
}

#[test]
fn merged_is_said_of_a_mission_only_when_every_repository_is() {
    let said = |api: bool, web: bool| {
        let mut machine = two_repositories();
        for (at, is) in [(3, api), (4, web)] {
            if is {
                merge(&mut machine.agents[at]);
            }
        }
        machine
    };
    let state = |api, web| state_of(said(api, web)).unwrap();
    assert_eq!(state(false, false), "Ready to merge.");
    assert_eq!(state(true, false), "Merged in shop-api, not in shop-web.");
    assert_eq!(state(false, true), "Merged in shop-web, not in shop-api.");
    assert_eq!(state(true, true), "Merged into main.");
    // Nobody reads the branch of the other one any more.
    let mut machine = said(true, false);
    machine.agents.pop();
    assert_eq!(state_of(machine).unwrap(), "Merged in shop-api.");
    let mut machine = said(false, false);
    machine.agents.pop();
    let one = state_of(machine).unwrap();
    assert_eq!(one, "Not published yet in shop-api.");

    // In the sheet, each branch has its own state, beside its own repository.
    let mut app = on("cart", said(true, false), (200, 56));
    zoom(&mut app);
    let shown = screen(&mut app, (200, 56));
    let line = |repo: &str| {
        let mut lines = shown.lines();
        let its = |l: &&str| l.contains("mission/cart  ") && l.contains(repo);
        lines.find(its).unwrap_or_else(|| panic!("{repo}: {shown}"))
    };
    assert!(
        line("shop-api → main").contains("Merged into main."),
        "{shown}"
    );
    assert!(
        line("shop-web → main").contains("Not published yet."),
        "{shown}"
    );
    // One is merged, with a file not committed since.
    let mut machine = said(true, true);
    machine.agents[3].changes.as_mut().unwrap().dirty = true;
    let app = on("cart", machine, (200, 56));
    let card = app.card("cart").unwrap();
    let states: Vec<_> = card
        .trees
        .iter()
        .map(|t| app.published_in(card, t))
        .collect();
    let part = "Merged, but some of its work is not.";
    assert_eq!(states[0].as_deref(), Some(part));
    assert_eq!(states[1].as_deref(), Some("Merged into main."));
}

#[test]
fn nothing_is_said_of_a_branch_nobody_listed_works_on() {
    let mut machine = all_done();
    // It was released: only the one with a branch of its own is left.
    machine.agents.remove(3);
    assert_eq!(state_of(machine.clone()), None);
    let mut app = on("cart", machine, (200, 56));
    zoom(&mut app);
    let shown = screen(&mut app, (200, 56));
    assert!(shown.contains("mission/cart"), "{shown}");
    for word in ["published", "Merged", "Ready to merge"] {
        assert!(!shown.contains(word), "{word}: {shown}");
    }
}

#[test]
fn one_that_works_right_on_the_mission_branch_has_no_number_of_its_own() {
    use volee_proto::ui::OnMission;
    let app = on("cart", all_done(), (200, 56));
    let web = app.agent("cart-web").unwrap();
    assert_eq!(web.on_mission, Some(OnMission::Delivered));
    assert_eq!((web.delivered, web.changes.unwrap().ahead), (None, 322));
    assert_eq!(crate::draw::sentences::commits(&app, web), None);
    // One with its own branch that delivered all it has says how much.
    let mut machine = all_done();
    machine.agents[2].on_mission = Some(OnMission::Delivered);
    let app = on("cart", machine, (200, 56));
    let said = crate::draw::sentences::commits(&app, app.agent("cart-api").unwrap());
    let all = "11 commits delivered to the mission, none left to deliver.";
    assert_eq!(said.as_deref(), Some(all));
}

#[test]
fn an_agent_not_seen_since_a_change_of_its_settings_says_why_it_waits() {
    use volee_proto::tune::{Change, Progress, Wanted};
    let mut machine = team(1, false);
    let id = machine.agents[2].session_id.clone();
    let agent = &mut machine.agents[2];
    (agent.waits_for_person, agent.waiting_for) = (None, None);
    agent.state = Some(volee_core::AgentState::Stopped);
    agent.change = Some(Change {
        wanted: Wanted::default(),
        by: None,
        asked_at: NOW,
        since: NOW,
        progress: Progress::Stopped,
        doubt: Some("nobody lists it".to_owned()),
        gone: false,
    });
    let app = on("cart", machine, (200, 56));
    let said = crate::draw::sentences::waits(&app, app.agent(&id).unwrap());
    let why = "Waits for you: Stopped for a change of its settings, and not seen since.";
    assert_eq!(said.as_deref(), Some(why));
}

#[test]
fn those_that_wait_for_the_person_are_counted_without_the_others() {
    use volee_core::AgentState::Failed;
    let mut machine = team(8, false);
    let wait = machine.agents[4].waits_for_person.clone();
    // Agents 2 to 6 wait for the person, 7 and 8 stopped, 9 asked its lead.
    for (at, agent) in machine.agents.iter_mut().enumerate().skip(2) {
        agent.waits_for_person = wait.clone().filter(|_| at < 7);
        agent.state = Some(if at == 7 || at == 8 {
            Failed
        } else {
            volee_core::AgentState::Idle
        });
    }
    let mut asked = snapshot().decisions.remove(0);
    asked.id = "q1".to_owned();
    asked.kind = volee_proto::ui::DecisionKind::Question;
    asked.session_id.clone_from(&machine.agents[9].session_id);
    machine.decisions = vec![asked];
    machine.lead_first.insert("q1".to_owned(), NOW + 60_000);
    let app = on("cart", machine, (200, 56));
    let on = app.agent("cart").unwrap();
    let said = crate::draw::sentences::crew(&app, on, false).unwrap();
    let rest = "2 more wait for you. 2 more stopped. 1 more waits for its lead.";
    assert!(said.ends_with(rest), "{said}");
}

#[test]
fn the_command_is_shown_where_it_is_judged_and_what_it_is_for_in_the_zoom() {
    use volee_core::state::InputRequest;
    let mut machine = team(1, false);
    let api = &mut machine.agents[2];
    api.doing = Some("Bash: cd $J; make guide".to_owned());
    api.doing_for = Some("Build the guide".to_owned());
    let app = on("cart-api", machine.clone(), (200, 56));
    let api = app.agent("cart-api").unwrap();
    let does = crate::draw::sentences::does(&app, api);
    assert_eq!(does.as_deref(), Some("Now: Build the guide."));

    let tool = Some("Bash".to_owned());
    let request = InputRequest::Permission { tool };
    machine.agents[2].state = Some(volee_core::AgentState::NeedsInput { request });
    let mut app = on("cart-api", machine, (200, 56));
    let shown = screen(&mut app, (200, 56));
    assert!(shown.contains("Waits for"), "{shown}");
    assert!(shown.contains("Bash: cd $J; make guide"), "{shown}");
    assert!(!shown.contains("Build the guide"), "{shown}");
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

/// The machine of the fixture without its ended session: only what its agents
/// launched, and is over, is hidden.
fn only_launches_hidden(size: (u16, u16)) -> App {
    let mut app = on("api-orders", snapshot(), size);
    let mut machine = snapshot();
    machine
        .agents
        .retain(|a| app.agent(&a.session_id).is_some_and(|a| app.shown(a)));
    app.take(machine);
    screen(&mut app, size);
    let (ended, launches) = app.hidden_parts();
    assert!(ended == 0 && launches > 0, "{ended} {launches}");
    app
}

/// What `.` says, once it is pressed after `before`.
fn dot(app: &mut App, before: &str, size: (u16, u16)) -> Option<String> {
    press(app, before);
    screen(app, size);
    app.note = None;
    let was = app.show_hidden;
    press(app, ".");
    assert_ne!(app.show_hidden, was, "it is switched in any case");
    app.note.clone()
}

const NOTHING: &str = "No ended session is hidden. The cards show only what still runs.";

#[test]
fn the_dot_says_why_the_cards_do_not_change() {
    for size in [WIDE, (100, 30), (80, 24)] {
        let mut app = only_launches_hidden(size);
        assert_eq!(dot(&mut app, "", size).as_deref(), Some(NOTHING));
        assert_eq!(app.overlay, None, "it holds on the line, at {size:?}");
    }
}

#[test]
fn the_dot_is_silent_when_it_is_switched_off() {
    let mut app = only_launches_hidden(WIDE);
    assert_eq!(dot(&mut app, ".", WIDE), None);
    assert!(!app.show_hidden);
}

#[test]
fn the_dot_is_silent_when_an_ended_session_appears() {
    let mut app = on("api-orders", snapshot(), WIDE);
    assert!(app.hidden_parts().0 > 0);
    assert_eq!(dot(&mut app, "", WIDE), None);
}

#[test]
fn the_dot_is_silent_away_from_the_cards() {
    for keys in ["v", "-", "+"] {
        let mut app = only_launches_hidden(WIDE);
        assert_eq!(dot(&mut app, keys, WIDE), None, "{keys:?}");
    }
    let mut app = only_launches_hidden(WIDE);
    press(&mut app, "M");
    assert_eq!(app.unhides_nothing(), None, "Messages is over it");
    let mut app = only_launches_hidden((80, 24));
    key(&mut app, KeyCode::Tab);
    assert!(app.overlay.is_some());
    assert_eq!(app.unhides_nothing(), None, "the rail is over it");
}

#[test]
fn the_dot_is_silent_when_it_unfolds_the_closed_missions() {
    let with_one = |size| {
        let mut app = only_launches_hidden(size);
        let mut machine = app.snapshot.clone();
        machine.missions.push(MissionCard {
            name: "old-one".to_owned(),
            closed_on: Some("2026-12-23".to_owned()),
            ..MissionCard::default()
        });
        app.take(machine);
        screen(&mut app, size);
        assert_eq!(app.closed_missions().len(), 1);
        app
    };
    assert_eq!(dot(&mut with_one(WIDE), "", WIDE), None);
    // They were unfolded already, their section is folded, or no rail is there.
    let mut app = with_one(WIDE);
    app.closed_open = true;
    assert_eq!(dot(&mut app, "", WIDE).as_deref(), Some(NOTHING));
    let mut app = with_one(WIDE);
    app.folded.insert(Section::Missions);
    assert_eq!(dot(&mut app, "", WIDE).as_deref(), Some(NOTHING));
    let small = (80, 24);
    assert_eq!(
        dot(&mut with_one(small), "", small).as_deref(),
        Some(NOTHING)
    );
}

#[test]
fn a_mission_with_no_action_says_so_and_a_asks_for_its_first() {
    use crate::act::Mode;
    const SAYS: &str = "No action yet · a asks for one";
    for size in [(280, 84), (200, 56), (120, 40), (80, 24)] {
        let mut app = on_a_mission(3, false, size);
        assert!(screen(&mut app, size).contains(SAYS), "{size:?}");
        press(&mut app, "s");
        assert!(matches!(app.act.mode, Mode::None), "nothing to start");
        press(&mut app, "a");
        assert!(matches!(&app.act.mode, Mode::Ask(ask) if ask.mission == "cart"));
        assert!(screen(&mut app, size).contains("one more action for"));
        key(&mut app, KeyCode::Esc);
        assert!(screen(&mut app, size).contains(SAYS), "{size:?}");
        let mut app = on_a_mission(3, true, size);
        assert!(!screen(&mut app, size).contains(SAYS), "{size:?}");
    }
    // Only on the mission: not on an agent of it, nor on the whole tree.
    let mut app = on_a_mission(3, false, WIDE);
    app.selected = Some("cart-api".to_owned());
    press(&mut app, "a");
    assert!(matches!(app.act.mode, Mode::None));
    let mut app = on("cart", team(3, false), WIDE);
    assert!(!screen(&mut app, WIDE).contains(SAYS));
    press(&mut app, "a");
    assert!(matches!(app.act.mode, Mode::None));
}

/// `a` allowed a permission before 0.30: with one held, it writes nothing here.
#[test]
fn a_request_of_its_agent_goes_before_its_first_action() {
    let mut machine = team(1, false);
    let mut card = snapshot().decisions.remove(0);
    card.kind = volee_proto::ui::DecisionKind::Permission;
    card.session_id = "cart".to_owned();
    machine.decisions = vec![card];
    let mut app = on("cart", machine, WIDE);
    zoom(&mut app);
    app.now += crate::act::GUARD_MS;
    assert!(!screen(&mut app, WIDE).contains("No action yet"));
    press(&mut app, "a");
    assert!(matches!(app.act.mode, crate::act::Mode::None));
    let said = app.note.clone().unwrap_or_default();
    assert!(said.contains("M opens the request"), "{said}");
}

#[test]
fn a_zoom_says_what_ended_and_the_last_calls_when_there_is_room() {
    use volee_proto::ui::{Drone, How};
    let mut machine = team(1, false);
    let api = &mut machine.agents[2];
    api.doing = Some("Bash: TOKEN=abc curl x".to_owned());
    api.did = vec![
        crate::fixture::did(9, "reads query.rs"),
        crate::fixture::did(1, "runs curl"),
    ];
    api.did[0].failed = true;
    let ends = [How::Done, How::Failed, How::Stopped, How::Unknown];
    api.drones = Vec::from_iter(ends.into_iter().zip(1..).map(|(how, n)| Drone {
        id: n.to_string(),
        name: Some(format!("part {n}")),
        task: Some("TOKEN=abc curl x".to_owned()),
        started_at: NOW - 20 * 60_000,
        ended_at: Some(NOW - n * 60_000),
        how: Some(how),
        code: (how == How::Failed).then_some(3),
        ..Drone::default()
    }));
    api.more_ended = 7;
    let mut app = on("cart-api", machine.clone(), WIDE);
    press(&mut app, "+");
    let shown = screen(&mut app, WIDE);
    let found = |words: &str| {
        let line = shown.lines().find(|line| line.contains(words));
        line.unwrap_or_else(|| panic!("{words}: {shown}"))
            .to_owned()
    };
    assert!(found("part 1").contains("✓"), "{shown}");
    assert!(found("part 1").contains("19 min · 1 min ago"), "{shown}");
    assert!(
        found("part 2").contains("failed, exit 3 · 2 min ago"),
        "{shown}"
    );
    assert!(found("part 3").contains("stopped · 3 min ago"), "{shown}");
    assert!(found("part 4").contains("ended · 4 min ago"), "{shown}");
    assert_eq!(shown.matches("✓ subagent").count(), 1, "{shown}");
    found("7 more finished");
    assert!(
        found("reads query.rs").contains("failed · 9 min ago"),
        "{shown}"
    );
    found("Now: runs curl.");
    assert!(!shown.contains("TOKEN"), "{shown}");

    // They never make it scroll: without the room, they are not there.
    for height in 14..50 {
        let mut app = on("cart-api", machine.clone(), (190, height));
        press(&mut app, "+");
        let shown = screen(&mut app, (190, height));
        let plan = layout::zoomed(&app, app.room().0);
        let more = shown.contains("FINISHED") || shown.contains("LAST ACTIONS");
        assert!(!more || plan.height <= app.room().1, "{height}: {shown}");
        assert!(!shown.contains("LAST ACTIONS") || shown.contains("FINISHED"));
    }
}

/// Two missions of four agents each under one lead: some work and run things, one asks,
/// some rest.
fn two_missions() -> Snapshot {
    use volee_core::AgentState::{Idle, Working};
    use volee_proto::ui::{Drone, DroneSource, How, Place, WaitsForPerson};
    let agent = |id: &str, place, above: Option<&str>, state, ago| {
        let mut one = crate::fixture::agent(id, place, above, "shop", id, state, ago);
        one.mission = above
            .filter(|a| *a != "lead")
            .or(Some(id))
            .map(str::to_owned);
        one
    };
    let run = |id: &str, name: &str, source, ago: i64| Drone {
        id: id.to_owned(),
        kind: "bash".to_owned(),
        name: Some(name.to_owned()),
        task: Some("TOKEN=abc curl x".to_owned()),
        source,
        started_at: NOW - ago * 60_000,
        ..Drone::default()
    };
    let mut lead = agent("lead", Place::Lead, None, Idle, 3);
    lead.mission = None;
    let mut agents = vec![lead];
    let missions = [
        ("cart", ["cart-api", "cart-web", "cart-tests", "cart-docs"]),
        ("search", ["index", "results", "typos", "speed"]),
    ];
    for (mission, crew) in missions {
        let mut chief = agent(mission, Place::Mission, Some("lead"), Idle, 6);
        chief.objective = Some(format!("Make the {mission} of the shop fast."));
        chief.last_said = Some("Two parts are left.".to_owned());
        agents.push(chief);
        for name in crew {
            agents.push(agent(name, Place::Worker, Some(mission), Working, 4));
        }
    }
    let mut change = |id: &str, with: &dyn Fn(&mut volee_proto::ui::UiAgent)| {
        with(agents.iter_mut().find(|a| a.session_id == id).unwrap());
    };
    let does = |a: &mut volee_proto::ui::UiAgent, what: &str| {
        a.doing = Some("Bash: TOKEN=abc curl x".to_owned());
        a.did = vec![crate::fixture::did(1, what)];
    };
    change("cart-api", &|a| {
        does(a, "changes query.rs");
        a.drones = vec![
            run("1", "Run the tests of the cart", DroneSource::Command, 3),
            run("2", "watch the build", DroneSource::Monitor, 9),
        ];
    });
    change("cart-web", &|a| does(a, "reads CartPage.tsx"));
    change("cart-tests", &|a| {
        a.state = Some(Idle);
        a.waits_for_person = Some(WaitsForPerson {
            why: "Which currency do the tests use?".to_owned(),
            declared: true,
            ..WaitsForPerson::default()
        });
    });
    change("cart-docs", &|a| {
        a.state = Some(Idle);
        a.last_said = Some("The page of the cart is written.".to_owned());
    });
    change("index", &|a| {
        does(a, "Build the index");
        a.last_said = Some("The index is half its size.".to_owned());
        a.drones = vec![run("1", "Build the index", DroneSource::Command, 2)];
    });
    change("results", &|a| {
        does(a, "changes results.tsx");
        let mut failed = run("1", "npm run lint", DroneSource::Command, 5);
        (failed.ended_at, failed.how) = (Some(NOW - 60_000), Some(How::Failed));
        (failed.code, failed.stays) = (Some(2), true);
        a.drones = vec![failed];
    });
    change("typos", &|a| {
        a.state = Some(Idle);
        a.last_said = Some("Every typo of the list is found.".to_owned());
    });
    change("speed", &|a| {
        does(a, "measures ten searches");
        a.drones = vec![run("1", "how others do it", DroneSource::Subagent, 1)];
    });
    let mut machine = Snapshot {
        agents,
        updated_at: Some(NOW),
        ..Snapshot::default()
    };
    volee_proto::plumage::dress(&mut machine);
    machine
}

#[test]
fn a_zoom_on_a_lead_says_what_each_agent_does_and_runs_while_there_is_room() {
    let names = [
        "cart-api",
        "cart-web",
        "cart-tests",
        "cart-docs",
        "index",
        "results",
        "typos",
        "speed",
    ];
    let (mut does, mut runs, mut sizes) = (0, 0, 0);
    for width in [80, 120, 200] {
        for height in 16..60 {
            let mut app = on("lead", two_missions(), (width, height));
            press(&mut app, "+");
            let shown = screen(&mut app, (width, height));
            assert!(!shown.contains("TOKEN"), "{shown}");
            let plan = layout::zoomed(&app, app.room().0);
            let said = shown.contains("changes query.rs");
            let run = shown.contains("▷ Run the tests");
            // What they run goes first, then what they do, and nothing scrolls for it.
            assert!(said || !run, "{width}x{height}: {shown}");
            assert!(
                !said || plan.height <= app.room().1,
                "{width}x{height}: {shown}"
            );
            if plan.height <= app.room().1 {
                let missing = names.iter().find(|name| !shown.contains(**name));
                assert_eq!(missing, None, "{width}x{height}: {shown}");
                // Who waits for the person comes first.
                let at = |words: &str| shown.find(words);
                assert!(at("cart-tests") < at("cart-web"), "{shown}");
                // The words of whoever coordinates are above its agents.
                assert!(at("Two parts are left") < at("cart-tests  "), "{shown}");
            }
            (does, runs) = (does + usize::from(said), runs + usize::from(run));
            sizes += 1;
        }
    }
    assert!(
        runs > 0 && does > runs && does < sizes,
        "{does} {runs} {sizes}"
    );
    for size in [(120, 40), (200, 56)] {
        let mut app = on("lead", two_missions(), size);
        press(&mut app, "+");
        let name = format!("lead_of_two_{}x{}", size.0, size.1);
        insta::assert_snapshot!(name, screen(&mut app, size));
    }
}

#[test]
fn what_whoever_coordinates_says_and_runs_is_above_its_agents() {
    let mut machine = two_missions();
    let chief = |a: &&mut volee_proto::ui::UiAgent| a.session_id == "search";
    let chief = machine.agents.iter_mut().find(chief).unwrap();
    chief.drones = vec![volee_proto::ui::Drone {
        id: "1".to_owned(),
        kind: "bash".to_owned(),
        name: Some("Merge the two halves".to_owned()),
        started_at: NOW - 60_000,
        ..Default::default()
    }];
    let mut app = on("lead", machine, (200, 56));
    press(&mut app, "+");
    let shown = screen(&mut app, (200, 56));
    let line = |words: &str| shown.lines().position(|line| line.contains(words));
    let (runs, first) = (line("Merge the two halves"), line("● index"));
    assert!(runs.is_some() && runs < first, "{shown}");
}

#[test]
fn a_name_that_is_all_a_card_knows_is_said_once() {
    let mut machine = two_missions();
    for agent in &mut machine.agents {
        agent.objective = (agent.session_id == "cart").then(|| "cart".to_owned());
        let name = agent.session_id.clone();
        crate::fixture::described(agent, &name, volee_proto::ui::DescribedBy::Excerpt);
        agent.branch = Some("main".to_owned());
        agent.last_said = None;
        agent.drones.clear();
    }
    for keys in ["", "+"] {
        let mut app = on("cart", machine.clone(), (200, 56));
        press(&mut app, keys);
        screen(&mut app, (200, 56));
        let left = usize::from(app.zoom.area.x);
        let shown = screen(&mut app, (200, 56));
        let shown: String = shown
            .lines()
            .map(|line| line.chars().skip(left).chain(['\n']).collect::<String>())
            .collect();
        for name in ["cart", "cart-docs"] {
            let words = shown.split(|c: char| !c.is_alphanumeric() && c != '-');
            assert_eq!(
                words.filter(|word| *word == name).count(),
                1,
                "{name}: {shown}"
            );
        }
    }
}
