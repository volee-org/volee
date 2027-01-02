//! What the screen shows at the three sizes of the design, and what keys do.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use volee_core::state::AgentState;
use volee_proto::ui::{MissionCard, Snapshot};

use crate::act::Call;
use crate::app::{App, Effect, Overlay, Report};
use crate::draw::draw;
use crate::drawer::{Drawer, Shape};
use crate::fixture::{NOW, snapshot};

/// An interface that can open the setup, as `volee` starts it.
fn new(command: &str) -> App {
    let mut app = App::new(command);
    app.host = Some(std::sync::Arc::new(crate::setup::tests::Fake::default()));
    app
}

pub(crate) fn app() -> App {
    let mut app = new("volee-dev");
    app.now = NOW;
    app.inside = Some("rex");
    app.take(snapshot());
    app
}

pub(crate) fn screen(app: &mut App, width: u16, height: u16) -> String {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    draw(app, &mut buffer);
    (0..height)
        .map(|y| {
            let line: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn press(app: &mut App, keys: &[KeyCode]) -> Option<Effect> {
    keys.iter().fold(None, |_, key| {
        app.key(KeyEvent::new(*key, KeyModifiers::NONE))
    })
}

const SIZES: [(u16, u16); 3] = [(190, 50), (100, 30), (80, 24)];

#[test]
fn tree_at_the_three_sizes() {
    for (width, height) in SIZES {
        insta::assert_snapshot!(
            format!("tree_{width}x{height}"),
            screen(&mut app(), width, height)
        );
    }
}

#[test]
fn all_at_the_three_sizes() {
    for (width, height) in SIZES {
        let mut app = app();
        screen(&mut app, width, height);
        press(&mut app, &[KeyCode::Char('v')]);
        insta::assert_snapshot!(
            format!("all_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_windows() {
    let mut app = app();
    screen(&mut app, 100, 30);
    press(&mut app, &[KeyCode::Char('?')]);
    insta::assert_snapshot!("help_100x30", screen(&mut app, 100, 30));
    // `o` on an agent with nothing to decide or read opens its card.
    press(&mut app, &[KeyCode::Esc]);
    let asked = app.selected.replace("web-checkout".to_owned());
    press(&mut app, &[KeyCode::Char('o')]);
    insta::assert_snapshot!("card_100x30", screen(&mut app, 100, 30));
    app.selected = asked;
    app.overlay = Some(Overlay::Told(Report {
        title: "see api-orders".to_owned(),
        lines: vec!["✓ api-orders is on screen".to_owned()],
    }));
    insta::assert_snapshot!("see_80x24", screen(&mut app, 80, 24));
    app.overlay = None;
    screen(&mut app, 80, 24);
    press(&mut app, &[KeyCode::Tab]);
    insta::assert_snapshot!("rail_80x24", screen(&mut app, 80, 24));
}

/// `o` on an agent opens its card, which says what the agent is for and, when
/// no model wrote the line, where it comes from (ADR 0033).
#[test]
fn the_card_says_what_the_agent_is_for() {
    let open = |app: &mut App, who: &str, width, height| {
        screen(app, width, height);
        app.selected = Some(who.to_owned());
        app.overlay = None;
        press(app, &[KeyCode::Char('o')]);
        screen(app, width, height)
    };
    for (width, height) in SIZES {
        let mut app = app();
        let by_model = open(&mut app, "web-checkout", width, height);
        assert!(by_model.contains("about      Rebuilds the checkout page"));
        assert!(!by_model.contains("no model"));
        insta::assert_snapshot!(format!("about_model_{width}x{height}"), by_model);
        press(&mut app, &[KeyCode::Esc]);
        let excerpt = open(&mut app, "try-ratatui", width, height);
        assert!(excerpt.contains("first sentence of its task, no model"));
        insta::assert_snapshot!(format!("about_excerpt_{width}x{height}"), excerpt);
    }
    // Outside any multiplexer, and for an agent nobody described.
    let mut alone = app();
    alone.inside = None;
    let model = open(&mut alone, "web-checkout", 100, 30);
    insta::assert_snapshot!("about_model_no_multiplexer_100x30", model);
    press(&mut alone, &[KeyCode::Esc]);
    let none = open(&mut alone, "nightly-deps", 100, 30);
    assert!(!none.contains("about"), "{none}");
}

/// A machine where nobody launched a lead or a mission.
fn newcomer_snapshot() -> Snapshot {
    let mut snapshot = snapshot();
    snapshot
        .agents
        .retain(|a| ["web-checkout", "try-ratatui", "api-orders"].contains(&a.session_id.as_str()));
    for agent in &mut snapshot.agents {
        agent.place = volee_proto::ui::Place::Own;
        agent.parent = None;
        agent.mission = None;
    }
    snapshot
}

fn nothing() -> Snapshot {
    Snapshot {
        revision: 1,
        updated_at: Some(NOW),
        ..Snapshot::default()
    }
}

#[test]
fn the_empty_tree_teaches() {
    for (width, height) in SIZES {
        let mut app = new("volee");
        app.now = NOW;
        app.take(nothing());
        insta::assert_snapshot!(
            format!("empty_tree_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_other_views_show_themselves_with_no_agent() {
    for key in ['M', 'J', 'W'] {
        let mut app = new("volee");
        app.now = NOW;
        app.take(nothing());
        press(&mut app, &[KeyCode::Char(key)]);
        let text = screen(&mut app, 100, 30);
        assert!(
            !text.contains("how volee arranges them"),
            "view {key}:\n{text}"
        );
        insta::assert_snapshot!(format!("no_agent_view_{key}"), text);
    }
}

#[test]
fn a_new_user_opens_on_all_with_three_lines() {
    for (width, height) in SIZES {
        let mut app = new("volee");
        app.now = NOW;
        app.take(newcomer_snapshot());
        assert!(app.uncovered(Shape::List));
        insta::assert_snapshot!(
            format!("first_sessions_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_view_opens_once_and_then_stays() {
    // From the empty tree, the first session opens All.
    let mut app = new("volee");
    app.now = NOW;
    app.take(nothing());
    assert!(app.uncovered(Shape::Tree));
    app.take(newcomer_snapshot());
    assert!(app.uncovered(Shape::List));
    // A lead appears: the lines go, the view does not move by itself.
    app.take(snapshot());
    assert!(app.uncovered(Shape::List));
    assert!(!screen(&mut app, 100, 30).contains("started as usual"));

    // With a lead or a mission, it opens on the Tree.
    assert!(self::app().uncovered(Shape::Tree));
    let mut closed = newcomer_snapshot();
    closed.missions = vec![MissionCard {
        name: "old".to_owned(),
        closed_on: Some("2026-12-01".to_owned()),
        ..MissionCard::default()
    }];
    let mut app = new("volee");
    app.take(closed);
    assert!(app.uncovered(Shape::Tree));

    // A view the person chose first is kept.
    let mut app = new("volee");
    app.now = NOW;
    app.take(nothing());
    press(&mut app, &[KeyCode::Char('v'), KeyCode::Char('v')]);
    app.take(newcomer_snapshot());
    assert!(app.uncovered(Shape::Tree));
}

#[test]
fn the_demo_is_offered_on_the_empty_tree_only() {
    let mut app = new("volee");
    app.now = NOW;
    app.take(nothing());
    assert_eq!(
        press(
            &mut app,
            &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('d')]
        ),
        Some(Effect::Demo)
    );
    assert_eq!(
        press(
            &mut self::app(),
            &[KeyCode::Char(' '), KeyCode::Char('u'), KeyCode::Char('d')]
        ),
        None
    );
}

#[test]
fn offline() {
    let mut app = app();
    app.lost();
    app.now = NOW + 120_000;
    insta::assert_snapshot!("offline_100x30", screen(&mut app, 100, 30));
}
#[test]
fn it_opens_on_what_is_most_urgent_and_the_selection_never_moves_by_itself() {
    let mut app = app();
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
    let mut later = snapshot();
    later.decisions.clear();
    later.agents.reverse();
    app.take(later);
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
    let mut gone = snapshot();
    gone.agents.retain(|a| a.session_id != "api-orders");
    gone.decisions.clear();
    app.take(gone);
    assert_ne!(app.selected.as_deref(), Some("api-orders"));
    assert!(app.selected.is_some());
}

#[test]
fn arrows_follow_the_links_of_the_cards_and_tab_changes_zone() {
    let mut app = app();
    screen(&mut app, 190, 50);
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
    // The mission is on the right of the trunk: left goes back along its branch.
    press(&mut app, &[KeyCode::Left]);
    assert_eq!(app.selected.as_deref(), Some("checkout"));
    press(&mut app, &[KeyCode::Up]);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    press(&mut app, &[KeyCode::Right]);
    assert_eq!(app.selected.as_deref(), Some("checkout"));
    press(&mut app, &[KeyCode::Right]);
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
    press(&mut app, &[KeyCode::Tab, KeyCode::Char('g')]);
    let heading = crate::app::Section::Leads.id();
    assert_eq!(app.selected.as_deref(), Some(heading), "the rail");
    press(&mut app, &[KeyCode::Char('j')]);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"), "the rail");
}

#[test]
fn a_click_selects_and_enter_sees() {
    let mut app = app();
    screen(&mut app, 190, 50);
    let (rect, id) = app
        .hits
        .iter()
        .find(|(_, id)| id == "web-checkout")
        .cloned()
        .expect("a card");
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: rect.x + 1,
        row: rect.y + 1,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(app.selected.as_deref(), Some(id.as_str()));
    assert_eq!(press(&mut app, &[KeyCode::Enter]), Some(Effect::View(id)));
    // The view takes every key; ctrl+q leaves it.
    app.key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL));
    app.lost();
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
}

#[test]
fn a_card_shows_the_running_subagents_before_the_ended_ones() {
    let mut snapshot = snapshot();
    let api = snapshot
        .agents
        .iter_mut()
        .find(|a| a.session_id == "api-orders")
        .expect("in the fixture");
    let ended = api.drones[1].clone();
    api.drones = vec![ended; 8];
    let mut running = api.drones[0].clone();
    running.ended_at = None;
    running.how = None;
    running.name = Some("newest".to_owned());
    api.drones.push(running);
    let mut app = app();
    app.take(snapshot);
    let drawn = screen(&mut app, 190, 50);
    // Right of the rail: what ended has no line there, nor is it counted.
    let tree = |line: &str| line.chars().skip(34).collect::<String>();
    let launched: Vec<String> = drawn
        .lines()
        .map(tree)
        .filter(|l| l.contains('◇'))
        .collect();
    assert!(
        launched.len() == 1 && launched[0].contains("◇ newest"),
        "{drawn}"
    );
}

fn launching() -> crate::launch::Setup {
    crate::launch::Setup {
        claude: "claude".to_owned(),
        repos: ["api", "web"]
            .map(|name| crate::launch::Repo::at(std::path::Path::new("/code").join(name).as_path()))
            .to_vec(),
        ..crate::launch::Setup::default()
    }
}

#[test]
fn plus_opens_the_dialog_and_enter_asks_for_the_launch() {
    let mut app = app();
    app.launching = launching();
    // The repository the selected card is in, so that it is preselected.
    app.launching
        .repos
        .push(crate::launch::Repo::at(std::path::Path::new(
            "/work/shop-api",
        )));
    screen(&mut app, 100, 30);
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('w')],
    );
    insta::assert_snapshot!("new_worker_100x30", screen(&mut app, 100, 30));
    // Nothing typed: the dialog stays and says why.
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    assert!(screen(&mut app, 100, 30).contains("a name is up to 40"));
    for c in "q: show it".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    press(&mut app, &[KeyCode::Tab; 2]);
    for c in "cart".chars() {
        press(&mut app, &[KeyCode::Char(c)]);
    }
    let Some(Effect::Launch(request)) = press(&mut app, &[KeyCode::Enter]) else {
        panic!("Enter launches");
    };
    assert_eq!(request.name, "cart");
    assert_eq!(request.task, "q: show it", "q is typed, not obeyed");
    assert!(screen(&mut app, 100, 30).contains("Starting cart…"));
    press(&mut app, &[KeyCode::Esc]);
    assert!(app.overlay.is_none());
}

#[test]
fn a_mission_on_a_small_screen() {
    let mut app = app();
    app.launching = launching();
    app.inside = None;
    screen(&mut app, 80, 24);
    space(&mut app, "am");
    insta::assert_snapshot!("new_mission_80x24", screen(&mut app, 80, 24));
}

#[test]
fn the_launch_window_says_what_it_proposes_and_what_depth_costs() {
    for (width, height) in SIZES {
        let mut app = app();
        app.launching = launching();
        let api = crate::launch::Repo::at(std::path::Path::new("/work/shop-api"));
        app.launching.repos.push(api);
        screen(&mut app, width, height);
        space(&mut app, "aw");
        app.paste("Is the checkout slow? Look at the cart queries");
        let shown = screen(&mut app, width, height);
        for said in [
            "checkout-slow   from your words",
            "‹ one ›   or a coordinator",
            "best: looks at something",
        ] {
            assert!(shown.contains(said), "{said}: {shown}");
        }
        insta::assert_snapshot!(format!("launch_{width}x{height}"), shown);
        app.paste(", in depth");
        let shown = screen(&mut app, width, height);
        // The words alone never ask for the most; the person does, and reads its cost.
        assert!(shown.contains("‹ high ›"), "{shown}");
        assert!(
            shown.contains("hard: in depth; max is the person's to ask"),
            "{shown}"
        );
        assert!(!shown.contains("quota · ← high"), "{shown}");
        app.key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        for _ in 0..12 {
            if screen(&mut app, width, height).contains("▸ effort") {
                break;
            }
            app.key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        }
        app.key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("‹ max ›"), "{shown}");
        assert!(shown.contains("quota · ← high"), "{shown}");
        app.look.colorless = true;
        assert_eq!(screen(&mut app, width, height), shown);
    }
}

/// The advice of a launch (ADR 0079): the reason of the model with the key that
/// keeps the person's own, how many agents work above the named value, and a
/// file another action names. Nothing of it where the person said "never".
#[test]
fn the_launch_window_gives_its_advice_and_never_shows_nothing() {
    use volee_core::practice::{Entry, Position, Scope, Source};
    let with = |position| {
        let mut snapshot = snapshot();
        snapshot.practice.known = true;
        snapshot.practice.said.known = volee_core::practice::KNOWN;
        snapshot.practice.said.entries = vec![Entry {
            scope: Scope::All,
            practice: None,
            position,
            source: Source::Chosen,
            config: None,
        }];
        for agent in snapshot.agents.iter_mut().filter(|agent| agent.alive) {
            agent.state = Some(AgentState::Working);
        }
        let mut mission = MissionCard {
            name: "refunds".to_owned(),
            ..MissionCard::default()
        };
        mission.trees.push(volee_proto::work::TreeCard {
            repo: "/work/shop-api".into(),
            ..volee_proto::work::TreeCard::default()
        });
        mission.actions.push(volee_proto::work::Action {
            id: 2,
            goal: "Rewrite src/cart.rs and its tests".to_owned(),
            state: volee_proto::work::Step::Doing,
            ..volee_proto::work::Action::default()
        });
        snapshot.missions.push(mission);
        let mut app = new("volee-dev");
        app.now = NOW;
        app.inside = Some("rex");
        app.take(snapshot);
        app.launching = launching();
        let api = crate::launch::Repo::at(std::path::Path::new("/work/shop-api"));
        app.launching.repos.push(api);
        app
    };
    for (width, height) in [(200, 56), (80, 24)] {
        let mut app = with(Position::Propose);
        screen(&mut app, width, height);
        space(&mut app, "aw");
        app.paste("Add a total to src/cart.rs");
        let shown = screen(&mut app, width, height);
        for said in [
            "best: writes code · d keeps your own",
            "! src/cart.rs is also named in action 2 of refunds",
            "above 3",
        ] {
            assert!(shown.contains(said), "{said}: {shown}");
        }
        assert!(shown.contains("↵ launch"), "the keys stay: {shown}");
        insta::assert_snapshot!(format!("launch_advice_{width}x{height}"), shown);
        // One key on the model keeps the person's own, and gives it back.
        press(
            &mut app,
            &[KeyCode::BackTab, KeyCode::BackTab, KeyCode::BackTab],
        );
        press(&mut app, &[KeyCode::Char('d')]);
        let own = screen(&mut app, width, height);
        assert!(own.contains("▸ model        ‹ default ›"), "{own}");
        assert!(own.contains("‹ default ›   your own"), "{own}");
        assert!(!own.contains("best: writes code"), "{own}");
        press(&mut app, &[KeyCode::Char('d')]);
        assert!(screen(&mut app, width, height).contains("best: writes code"));

        // "never": the person's own default, no reason, no count; the notice
        // of a common file is forced, and stays.
        let mut app = with(Position::Never);
        screen(&mut app, width, height);
        space(&mut app, "aw");
        app.paste("Add a total to src/cart.rs");
        let shown = screen(&mut app, width, height);
        for absent in ["best: writes code", "above 3", "d keeps your own"] {
            assert!(!shown.contains(absent), "{absent}: {shown}");
        }
        assert!(shown.contains("model        ‹ default ›"), "{shown}");
        assert!(shown.contains("! src/cart.rs is also named"), "{shown}");
    }
}

#[test]
fn filter_hidden_and_quit() {
    let mut app = app();
    screen(&mut app, 190, 50);
    assert_eq!(
        app.hidden(),
        4,
        "an ended session and three old launches (a subagent and two commands)"
    );
    press(&mut app, &[KeyCode::Char('.')]);
    assert_eq!(app.hidden(), 0);
    press(
        &mut app,
        &[KeyCode::Char('.'), KeyCode::Char('v'), KeyCode::Char('/')],
    );
    press(
        &mut app,
        &[
            KeyCode::Char('w'),
            KeyCode::Char('e'),
            KeyCode::Char('b'),
            KeyCode::Enter,
        ],
    );
    assert!(app.uncovered(Shape::List));
    assert_eq!(app.selected.as_deref(), Some("web-checkout"));
    press(&mut app, &[KeyCode::Char('/'), KeyCode::Char('q')]);
    assert_eq!(app.filter, "webq".into(), "q is typed, not obeyed");
    press(&mut app, &[KeyCode::Esc]);
    assert_eq!(press(&mut app, &[KeyCode::Char('q')]), Some(Effect::Quit));
}

#[test]
fn names_from_agents_cannot_write_control_characters_or_break_a_small_screen() {
    let mut snapshot = snapshot();
    for agent in &mut snapshot.agents {
        agent.name = Some("x\u{1b}[31m 日本語のとても長い名前".to_owned());
    }
    let mut app = new("volee");
    app.now = NOW;
    app.take(snapshot);
    for (width, height) in [(20, 5), (30, 10), (60, 15), (100, 16), (150, 12), (300, 80)] {
        for key in ['v', 'M', 'J', 'W', '?', 'q', 'o', '+'] {
            press(&mut app, &[KeyCode::Char(key)]);
            assert!(!screen(&mut app, width, height).contains('\u{1b}'));
        }
        press(&mut app, &[KeyCode::Esc]);
    }
}

/// The fixture once `checkout` is a mission volee launched and every one of
/// its agents rests, one of them ended; and two missions closed before.
fn resting() -> Snapshot {
    let mut snapshot = snapshot();
    snapshot.decisions.clear();
    for agent in &mut snapshot.agents {
        let part = agent.mission.as_deref() == Some("checkout");
        agent.kept = part || agent.session_id == "lead-shop";
        agent.drones.clear();
        if part && !agent.finished {
            agent.state = Some(AgentState::Idle);
        }
        if agent.session_id == "web-checkout" {
            agent.alive = false;
            agent.state = Some(AgentState::Stopped);
        }
    }
    let open = MissionCard {
        name: "checkout".to_owned(),
        objective: Some("Sell more than one thing per cart".to_owned()),
        ..MissionCard::default()
    };
    let closed = |name: &str, day: &str, summary: &str| MissionCard {
        name: name.to_owned(),
        closed_on: Some(day.to_owned()),
        summary: Some(summary.to_owned()),
        ..MissionCard::default()
    };
    snapshot.missions = vec![
        open,
        closed("search", "2027-01-14", "Search finds a product by its code"),
        closed("login", "2027-01-02", "Passkeys"),
    ];
    snapshot
}

fn on_mission(session: &str) -> App {
    let mut app = app();
    app.take(resting());
    app.selected = Some(session.to_owned());
    screen(&mut app, 100, 30);
    app
}

#[test]
fn x_asks_before_it_closes_a_mission() {
    let mut app = on_mission("checkout");
    app.act.cursor = 0;
    let keys = [KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')];
    // The machine is looked at first: until it answers, nothing is sent.
    assert_eq!(
        press(&mut app, &keys),
        Some(Effect::PlanClose("checkout".to_owned()))
    );
    assert!(screen(&mut app, 100, 30).contains("Looking at what closing it would do"));
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    // The ↵ that came too early is not lost silently: a note says to wait.
    assert!(
        app.note
            .as_deref()
            .is_some_and(|n| n.contains("Still looking at what closing does")),
        "{:?}",
        app.note
    );
    let plan = {
        let find = |_: &volee_proto::ui::UiAgent| {
            Ok(crate::end::Target::Pane {
                multiplexer: "tmux",
                pid: 7,
            })
        };
        let inspect =
            |_: &volee_proto::act::WorktreeRow| volee_git::sensitive::Sensitive::default();
        let machine = crate::close::Machine {
            rows: &[],
            find: &find,
            inspect: &inspect,
        };
        crate::close::plan(&app.snapshot, "checkout", None, &machine, &[]).unwrap()
    };
    app.can_close("checkout", Ok(plan.clone()));
    insta::assert_snapshot!("close_100x30", screen(&mut app, 100, 30));
    assert_eq!(press(&mut app, &[KeyCode::Esc]), None);
    assert!(!screen(&mut app, 100, 30).contains("close mission checkout?"));
    press(&mut app, &keys);
    app.can_close("checkout", Ok(plan.clone()));
    // Once it could be read.
    app.now += crate::act::GUARD_MS;
    assert_eq!(
        press(&mut app, &[KeyCode::Enter]),
        Some(Effect::Close(
            Box::new(plan),
            "Sell more than one thing per cart".to_owned()
        ))
    );
    // It takes a while: the line says so, whatever is pressed, until it ends.
    let doing = "closing the mission, tidying what is done";
    assert!(screen(&mut app, 100, 30).contains(doing));
    press(&mut app, &[KeyCode::Down]);
    assert!(screen(&mut app, 100, 30).contains(doing));
    app.reply(crate::act::Reply::Acted {
        title: "close",
        acted: volee_proto::act::Acted {
            ok: true,
            message: "The mission checkout is closed.".to_owned(),
        },
    });
    press(&mut app, &[KeyCode::Esc]);
    assert!(!screen(&mut app, 100, 30).contains(doing));
}

#[test]
fn what_a_closed_mission_left_is_tidied_from_the_same_window() {
    let mut app = on_mission("web-checkout");
    let mut closed = resting();
    closed.missions = vec![MissionCard {
        name: "checkout".to_owned(),
        closed_on: Some("2026-12-23".to_owned()),
        ..Default::default()
    }];
    closed.agents.retain(|a| a.session_id != "checkout");
    let mut path = std::path::PathBuf::new();
    for agent in &mut closed.agents {
        if agent.mission.take_if(|m| m == "checkout").is_some() {
            agent.left_by = (agent.session_id == "web-checkout").then(|| "checkout".to_owned());
            agent.parent = None;
        }
        if agent.session_id == "web-checkout" {
            path.clone_from(&agent.cwd);
        }
    }
    app.take(closed);
    // The mission is in History, and what it left is taken up from there.
    app.overlay = None;
    press(&mut app, &[KeyCode::Char('H')]);
    assert!(screen(&mut app, 100, 30).contains("c take up what it left"));
    assert_eq!(
        press(&mut app, &[KeyCode::Char('c')]),
        Some(Effect::PlanClose("checkout".to_owned()))
    );
    let fate = |name: &str, goes, why: &str| volee_proto::act::BranchFate {
        name: name.to_owned(),
        tip: "1a2b3c4d".to_owned(),
        goes,
        why: why.to_owned(),
    };
    let rows = [volee_proto::act::WorktreeRow {
        path,
        branch: Some("feat/checkout".to_owned()),
        delivered: Some("merged into main".to_owned()),
        branches: vec![
            fate(
                "feat/checkout",
                false,
                "volee has no record that it created it",
            ),
            fate("worktree-web-checkout", true, "merged into main"),
        ],
        ..Default::default()
    }];
    let plan = {
        let find = |_: &volee_proto::ui::UiAgent| {
            Ok(crate::end::Target::Pane {
                multiplexer: "tmux",
                pid: 7,
            })
        };
        let inspect =
            |_: &volee_proto::act::WorktreeRow| volee_git::sensitive::Sensitive::default();
        let machine = crate::close::Machine {
            rows: &rows,
            find: &find,
            inspect: &inspect,
        };
        crate::close::plan(&app.snapshot, "checkout", None, &machine, &[]).unwrap()
    };
    assert!(plan.resumed);
    app.can_close("checkout", Ok(plan));
    // Once it could be read.
    app.now += crate::act::GUARD_MS;
    insta::assert_snapshot!("close_again_100x30", screen(&mut app, 100, 30));
    assert!(matches!(
        press(&mut app, &[KeyCode::Enter]),
        Some(Effect::Close(..))
    ));
}

#[test]
fn a_coordinator_that_seems_frozen_is_closed_past_only_on_the_windows_confirmation() {
    let mut app = on_mission("checkout");
    let mut frozen = resting();
    for agent in &mut frozen.agents {
        if agent.session_id == "checkout" {
            agent.state = Some(AgentState::Working);
            agent.stopped_last = true;
        }
    }
    app.take(frozen);
    let keys = [KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')];
    assert_eq!(
        press(&mut app, &keys),
        Some(Effect::PlanClose("checkout".to_owned()))
    );
    let plan = {
        let find = |_: &volee_proto::ui::UiAgent| Err("not here".to_owned());
        let inspect =
            |_: &volee_proto::act::WorktreeRow| volee_git::sensitive::Sensitive::default();
        let machine = crate::close::Machine {
            rows: &[],
            find: &find,
            inspect: &inspect,
        };
        crate::close::plan(&app.snapshot, "checkout", None, &machine, &[]).unwrap()
    };
    assert_eq!(plan.frozen.len(), 1);
    app.can_close("checkout", Ok(plan.clone()));
    // Once it could be read.
    app.now += crate::act::GUARD_MS;
    insta::assert_snapshot!("close_frozen_100x30", screen(&mut app, 100, 30));
    assert!(matches!(
        press(&mut app, &[KeyCode::Enter]),
        Some(Effect::Close(..))
    ));
}

#[test]
fn a_mission_with_work_going_on_is_not_closed() {
    let mut app = on_mission("docs-api");
    let mut working = resting();
    for agent in &mut working.agents {
        if agent.session_id == "api-orders" {
            agent.state = Some(AgentState::Working);
        }
    }
    app.take(working);
    assert_eq!(
        press(
            &mut app,
            &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')]
        ),
        None
    );
    assert!(matches!(app.overlay, Some(Overlay::Told(_))));
    assert_eq!(press(&mut app, &[KeyCode::Esc]), None);
    assert!(app.overlay.is_none());
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')],
    );
    insta::assert_snapshot!("close_refused_100x30", screen(&mut app, 100, 30));

    // One working, one waiting for a permission.
    let mut busy = snapshot();
    busy.missions = resting().missions;
    let mut app = self::app();
    app.take(busy);
    app.selected = Some("web-checkout".to_owned());
    assert_eq!(
        volee_proto::mission::holds_open(&app.snapshot, "checkout"),
        [
            "api-orders asks a permission: accept or refuse it in For you.",
            "web-checkout is working.",
        ]
    );
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')],
    );
    assert!(screen(&mut app, 100, 30).contains("Not closed, nothing changed:"));
}

#[test]
fn work_that_starts_while_the_line_is_typed_stops_the_close() {
    let mut app = on_mission("checkout");
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')],
    );
    let plan = {
        let find = |_: &volee_proto::ui::UiAgent| Err("not here".to_owned());
        let inspect =
            |_: &volee_proto::act::WorktreeRow| volee_git::sensitive::Sensitive::default();
        let machine = crate::close::Machine {
            rows: &[],
            find: &find,
            inspect: &inspect,
        };
        crate::close::plan(&app.snapshot, "checkout", None, &machine, &[]).unwrap()
    };
    app.can_close("checkout", Ok(plan));
    // Once it could be read.
    app.now += crate::act::GUARD_MS;
    let mut again = resting();
    for agent in &mut again.agents {
        if agent.session_id == "api-orders" {
            agent.state = Some(AgentState::Working);
        }
    }
    app.take(again);
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    assert!(screen(&mut app, 100, 30).contains("api-orders is working."));
}

#[test]
fn x_outside_a_mission_of_volee_says_why() {
    let mut app = on_mission("try-ratatui");
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')],
    );
    assert!(screen(&mut app, 100, 30).contains("␣ a c closes a mission"));
    // A mission only the external agent registry knows.
    app.selected = Some("auth-refactor".to_owned());
    let mut snapshot = resting();
    for agent in &mut snapshot.agents {
        if agent.session_id == "auth-refactor" {
            agent.mission = Some("auth".to_owned());
        }
    }
    app.take(snapshot);
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')],
    );
    assert!(screen(&mut app, 100, 30).contains("volee did not launch this mission"));
}

#[test]
fn an_open_mission_keeps_its_ended_agents_and_closed_ones_are_in_history() {
    let mut app = on_mission("checkout");
    assert_eq!(app.hidden(), 1, "only the ended session on its own");
    assert_eq!(app.hidden_parts(), (1, 0));
    let work = screen(&mut app, 190, 50);
    assert!(work.contains("web-checkout") && work.contains("ended"));
    // Nothing of a closed mission is on the screen of the work in progress.
    assert!(
        !work.contains("closed (") && !work.contains("Passkeys"),
        "{work}"
    );
    insta::assert_snapshot!("missions_folded_190x50", work);
    // `.` lists the ended sessions, never the closed missions.
    press(&mut app, &[KeyCode::Char('.')]);
    assert!(!screen(&mut app, 190, 50).contains("Passkeys"));
    press(&mut app, &[KeyCode::Char('H')]);
    let history = screen(&mut app, 190, 50);
    assert!(
        history.contains("2 closed missions") && history.contains("Passkeys"),
        "{history}"
    );
}

#[test]
fn a_waiting_session_that_sent_no_hook_gets_a_lead() {
    let mut snapshot = resting();
    let waiting = AgentState::NeedsInput {
        request: volee_core::state::InputRequest::Permission {
            tool: Some("Bash".to_owned()),
        },
    };
    let id = "web-checkout".to_owned();
    for agent in &mut snapshot.agents {
        if agent.session_id == id {
            agent.alive = true;
            agent.state = Some(waiting.clone());
            agent.hooks_lead = Some(
                "Its hooks do not reach volee: they post to port 52116, the daemon listens on 52200. Run volee agents setup: it joins at its next turn."
                    .to_owned(),
            );
        }
    }
    let mut app = app();
    app.take(snapshot);
    app.selected = Some(id);
    let shown = screen(&mut app, 160, 40);
    assert!(shown.contains("Waits for"), "{shown}");
    assert!(shown.contains("Its hooks do not reach volee"), "{shown}");
    assert!(shown.contains("volee agents setup"), "{shown}");
}

#[test]
fn tab_opens_the_rail_panel_under_100_columns_and_closes_it() {
    let mut app = app();
    app.take(resting());
    screen(&mut app, 80, 24);
    press(&mut app, &[KeyCode::Tab]);
    assert_eq!(app.overlay, Some(Overlay::Rail));
    press(&mut app, &[KeyCode::Tab]);
    assert_eq!(app.overlay, None);
    // At a width that shows the rail, `tab` still moves between zones.
    screen(&mut app, 120, 30);
    press(&mut app, &[KeyCode::Tab]);
    assert_eq!(app.overlay, None);
}

#[test]
fn closed_missions_stay_reachable_once_every_session_is_gone() {
    let mut snapshot = resting();
    snapshot.agents.clear();
    let mut app = app();
    app.take(snapshot);
    assert!(!screen(&mut app, 80, 24).contains("closed ("));
    press(&mut app, &[KeyCode::Char('H')]);
    let shown = screen(&mut app, 80, 24);
    assert!(shown.contains("closed missions"), "{shown}");
    insta::assert_snapshot!("missions_closed_rail_80x24", shown);
}

#[test]
fn a_merged_work_says_where_it_went_and_with_which_commit() {
    let mut agent = app().snapshot.agents.first().unwrap().clone();
    agent.base = Some("main".to_owned());
    agent.changes = Some(volee_proto::ui::Changes {
        merged: true,
        ..volee_proto::ui::Changes::default()
    });
    assert_eq!(crate::draw::changes(&agent), "no commit");
    agent.merged_commit = Some("e632641".to_owned());
    assert_eq!(crate::draw::changes(&agent), "merged → main e632641");

    // Made from an old release branch, and released into main.
    agent.base = Some("old-release".to_owned());
    agent.merged_into = Some("main".to_owned());
    assert_eq!(crate::draw::changes(&agent), "merged → main e632641");
    let mut released = app();
    released.selected = Some(agent.session_id.clone());
    released.snapshot.agents[0] = agent.clone();
    let why = released.can(crate::can::Do::Diff).unwrap_err();
    assert!(why.contains("is merged into main"), "{why}");

    // Said on the card, in the table (without the commit where it does not
    // fit) and under the screen.
    let mut app = app();
    let worker = app.agent("docs-api").unwrap().clone();
    let agent = volee_proto::ui::UiAgent {
        changes: agent.changes,
        merged_commit: agent.merged_commit.clone(),
        ..worker
    };
    let id = agent.session_id.clone();
    for found in &mut app.snapshot.agents {
        if found.session_id == id {
            *found = volee_proto::ui::UiAgent {
                state: Some(AgentState::Idle),
                finished: false,
                ..agent.clone()
            };
        }
    }
    app.selected = Some(id);
    app.snapshot.decisions.clear();
    let wide = screen(&mut app, 190, 50);
    // Its small card, and the one `o` opens.
    assert!(wide.contains("merged → main e632641"), "{wide}");
    press(&mut app, &[KeyCode::Char('o')]);
    let card = screen(&mut app, 100, 30);
    assert!(card.contains("merged → main e632641"), "{card}");
    press(&mut app, &[KeyCode::Esc]);
    press(&mut app, &[KeyCode::Char('v')]);
    // A narrow list keeps the word, in the state: where it went is on the card.
    let narrow = screen(&mut app, 80, 24);
    assert!(narrow.contains("✓ merged "), "{narrow}");
}

#[test]
fn the_hooks_lead_wraps_instead_of_being_cut() {
    let mut snapshot = resting();
    let id = "web-checkout".to_owned();
    for agent in &mut snapshot.agents {
        if agent.session_id == id {
            agent.alive = true;
            agent.state = Some(AgentState::NeedsInput {
                request: volee_core::state::InputRequest::Permission {
                    tool: Some("Bash".to_owned()),
                },
            });
            agent.hooks_lead = Some(
                "Its hooks do not reach volee: they post to port 52116, the daemon listens on 52200. Run volee agents setup: it joins at its next turn."
                    .to_owned(),
            );
        }
    }
    for (columns, rows) in [(80, 30), (100, 30)] {
        let mut app = app();
        app.take(snapshot.clone());
        app.selected = Some(id.clone());
        if columns == 80 {
            // No rail there, and nothing under it: its card has it.
            press(&mut app, &[KeyCode::Char('o')]);
        }
        let shown = screen(&mut app, columns, rows);
        insta::assert_snapshot!(format!("hooks_lead_{columns}x{rows}"), shown);
        // What the box under the rail cuts, Messages says whole.
        if shown.contains("… M shows") {
            press(&mut app, &[KeyCode::Char('M')]);
        }
        let shown = screen(&mut app, columns, rows);
        let words = shown.split(|c: char| c.is_whitespace() || "┃│║".contains(c));
        let flat = words
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        for part in ["it joins at its next turn", "volee agents setup"] {
            assert!(flat.contains(part), "{columns}: {part}\n{shown}");
        }
    }
}

/// A worker started with `+` and no parent: nothing is above it.
fn with_loose_worker() -> App {
    let mut snapshot = snapshot();
    let mut loose = snapshot
        .agents
        .iter()
        .find(|a| a.session_id == "web-checkout")
        .unwrap()
        .clone();
    loose.session_id = "loose-worker".to_owned();
    loose.name = Some("loose-worker".to_owned());
    loose.parent = None;
    loose.mission = None;
    snapshot.agents.push(loose);
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.take(snapshot);
    app
}

#[test]
fn a_worker_with_nobody_above_it_is_in_the_rail_and_its_tree_is_reachable() {
    let mut app = with_loose_worker();
    let wide = screen(&mut app, 190, 50);
    insta::assert_snapshot!("loose_worker_100x30", screen(&mut app, 100, 30));
    let rail: Vec<String> = app
        .section(crate::app::Section::Own)
        .iter()
        .map(|a| a.session_id.clone())
        .collect();
    assert!(rail.contains(&"loose-worker".to_owned()), "{rail:?}");
    assert!(wide.contains("loose-worker"), "{wide}");
    // Selected, it is in the Tree, beside the others.
    app.selected = Some("loose-worker".to_owned());
    let rows = crate::tree::rows(&app);
    assert!(
        rows.iter().any(|r| r.id.as_deref() == Some("loose-worker")),
        "{rows:?}"
    );
    // A worker under a mission still hangs from it and is not a rail line.
    assert!(!rail.contains(&"web-checkout".to_owned()), "{rail:?}");
    // Folding the section folds the worker with the sessions on their own.
    app.zone = crate::app::Zone::Rail;
    press(&mut app, &[KeyCode::Left]);
    assert!(app.folded.contains(&crate::app::Section::Own));
}

/// A finished worker nobody put in a mission, whose session ended.
fn with_ended_finished_worker() -> App {
    let mut snapshot = snapshot();
    let mut ended = snapshot
        .agents
        .iter()
        .find(|a| a.session_id == "docs-api")
        .unwrap()
        .clone();
    ended.session_id = "pay-worker".to_owned();
    ended.name = Some("pay-worker".to_owned());
    ended.parent = None;
    ended.mission = None;
    ended.alive = false;
    ended.kept = false;
    ended.state = Some(AgentState::Stopped);
    ended.finished = true;
    snapshot.agents.push(ended);
    let mut app = App::new("volee-dev");
    app.now = NOW;
    app.take(snapshot);
    app
}

#[test]
fn finished_work_stays_to_read_after_its_agent_ended_and_dot_lists_the_ended() {
    let mut app = with_ended_finished_worker();
    // Without `.`: still on the rail, in the column and in To review.
    assert!(app.urgent().iter().any(|a| a.session_id == "pay-worker"));
    let (_, finished) = app.column();
    assert!(finished.iter().any(|a| a.session_id == "pay-worker"));
    let wide = screen(&mut app, 190, 50);
    assert!(wide.contains("pay-worker"), "{wide}");
    press(&mut app, &[KeyCode::Char('R')]);
    let messages = screen(&mut app, 190, 50);
    assert!(messages.contains("2 to review"), "{messages}");
    assert!(messages.contains("pay-worker"), "{messages}");
    insta::assert_snapshot!("ended_finished_messages_100x30", screen(&mut app, 100, 30));

    // An ended agent with nothing to read is listed only with `.`.
    for agent in &mut app.snapshot.agents {
        if agent.session_id == "pay-worker" {
            agent.finished = false;
        }
    }
    assert!(!app.urgent().iter().any(|a| a.session_id == "pay-worker"));
    press(&mut app, &[KeyCode::Char('.')]);
    let shown = app.urgent();
    let pay = shown.iter().find(|a| a.session_id == "pay-worker").unwrap();
    assert_eq!(app.status(pay).words(), "ended");
}

/// The header, the rail, Messages and the count of `.` say the same of an
/// ended agent, before and after its work landed.
#[test]
fn an_ended_agent_whose_work_landed_leaves_every_count() {
    let mut app = with_ended_finished_worker();
    let header = |app: &mut App| screen(app, 190, 50).lines().next().unwrap().to_owned();
    assert!(header(&mut app).contains("2 to review"));
    assert_eq!(app.hidden_parts(), (1, 3));
    for agent in &mut app.snapshot.agents {
        if agent.session_id == "pay-worker" {
            agent.finished = false;
            agent.merged_commit = Some("7f1939b".to_owned());
            agent.changes = agent.changes.map(|mut changes| {
                changes.merged = true;
                changes.dirty = false;
                changes
            });
        }
    }
    assert!(header(&mut app).contains("1 to review"));
    assert!(!screen(&mut app, 190, 50).contains("pay-worker"));
    assert_eq!(app.hidden_parts(), (2, 3));
    press(&mut app, &[KeyCode::Char('R')]);
    let messages = screen(&mut app, 190, 50);
    assert!(messages.contains("1 to review"), "{messages}");
    press(&mut app, &[KeyCode::Char('.')]);
    assert!(app.urgent().iter().any(|a| a.session_id == "pay-worker"));
}

#[test]
fn help_scrolls_in_a_terminal_of_24_rows() {
    let mut app = app();
    screen(&mut app, 80, 24);
    press(&mut app, &[KeyCode::Char('?')]);
    let top = screen(&mut app, 80, 24);
    assert!(top.contains("EVERYWHERE"), "{top}");
    assert!(top.contains("more keys"), "{top}");
    assert!(!top.contains("What just came"), "{top}");
    press(&mut app, &[KeyCode::Down; 25]);
    let end = screen(&mut app, 80, 24);
    assert!(end.contains("e E"), "{end}");
    assert!(end.contains("What just came"), "{end}");
    // Any other key closes it.
    press(
        &mut app,
        &[KeyCode::Char(' '), KeyCode::Char('a'), KeyCode::Char('c')],
    );
    assert!(app.overlay.is_none());
}

#[test]
fn a_window_that_only_reports_gives_way_to_the_next_key_and_the_key_acts() {
    let mut app = app();
    app.overlay = Some(Overlay::Told(Report {
        title: "end".to_owned(),
        lines: vec!["✓ ended web-checkout.".to_owned()],
    }));
    press(&mut app, &[KeyCode::Char('J')]);
    assert!(app.overlay.is_none());
    assert!(app.drawn(Drawer::Journal));
    // `esc` closes it and does nothing else.
    app.overlay = Some(Overlay::Told(Report {
        title: "end".to_owned(),
        lines: vec!["done".to_owned()],
    }));
    press(&mut app, &[KeyCode::Esc]);
    assert!(app.overlay.is_none());
    assert!(app.drawn(Drawer::Journal));
}

#[test]
fn an_agent_that_ended_and_left_the_list_passes_the_selection_on_and_o_never_opens_it() {
    let mut app = app();
    let gone = "web-checkout".to_owned();
    app.selected = Some(gone.clone());
    for agent in &mut app.snapshot.agents {
        if agent.session_id == gone {
            agent.alive = false;
            agent.finished = false;
        }
    }
    let snapshot = app.snapshot.clone();
    app.take(snapshot);
    let now = app.selected.clone().unwrap();
    assert_ne!(now, gone);
    assert!(app.selected_agent().is_some_and(|a| app.shown(a)));
    // Selected by hand, a hidden agent opens nothing.
    app.selected = Some(gone);
    press(&mut app, &[KeyCode::Char('o')]);
    assert!(app.overlay.is_none());
}

#[test]
fn when_nothing_waits_the_selection_goes_to_the_neighbour_of_the_agent_that_left() {
    let mut app = app();
    app.take(resting());
    assert!(!app.urgent().iter().any(|a| app.status(a).waits_for_you()));
    // In the order of the rows on screen, not of what is most urgent.
    app.put_shape(Shape::List);
    app.zone = crate::app::Zone::View;
    app.selected = Some("nobody".to_owned());
    let order: Vec<String> = crate::rows::all(&app).into_iter().map(|i| i.id).collect();
    let urgent: Vec<String> = app.urgent().iter().map(|a| a.session_id.clone()).collect();
    let at = 2;
    let leaving = order[at].clone();
    let old = urgent.iter().position(|id| *id == leaving).unwrap() + 1;
    assert_ne!(urgent.get(old), order.get(at + 1));
    app.selected = Some(leaving.clone());
    let mut next = resting();
    for agent in &mut next.agents {
        if agent.session_id == leaving {
            agent.alive = false;
            agent.finished = false;
            agent.kept = false;
        }
    }
    app.take(next);
    // The line that took its place: the one after it.
    assert_eq!(app.selected.as_deref(), Some(order[at + 1].as_str()));
}

/// `L` links the session under the cursor: the window, then one `↵`.
#[test]
fn l_asks_where_a_session_goes_and_records_it_without_typing_in_it() {
    let mut app = app();
    screen(&mut app, 100, 30);
    // A session nobody ranked.
    let alone = app
        .snapshot
        .agents
        .iter()
        .find(|a| a.place == volee_proto::ui::Place::Own && a.role_source.is_none())
        .map(|a| a.session_id.clone())
        .expect("the fixture has a session on its own");
    app.selected = Some(alone.clone());
    press(&mut app, &[KeyCode::Char('L')]);
    for (width, height) in [(100, 30), (190, 50)] {
        insta::assert_snapshot!(
            format!("link_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
    press(&mut app, &[KeyCode::Char('1')]);
    let Some(Effect::Call(Call::Link(session, role, _))) = press(&mut app, &[KeyCode::Enter])
    else {
        panic!("↵ records the link");
    };
    assert_eq!(session, alone);
    assert!(matches!(
        role,
        volee_proto::roles::Role::Worker { lead: Some(_), .. }
    ));
    assert!(app.overlay.is_none());
    // esc closes the window and records nothing.
    press(&mut app, &[KeyCode::Char('L')]);
    assert_eq!(press(&mut app, &[KeyCode::Esc]), None);
    assert!(app.overlay.is_none());
}

#[test]
fn the_band_counts_the_sessions_without_a_role_and_the_panel_says_where_a_role_comes_from() {
    let mut app = app();
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("without a role · L links them"), "{shown}");
    assert!(!shown.contains("BACKGROUND"), "{shown}");
    // A linked session says by whom.
    for agent in &mut app.snapshot.agents {
        if agent.place == volee_proto::ui::Place::Own {
            agent.role_source = Some(volee_proto::roles::RoleSource::Linked);
        }
    }
    let shown = screen(&mut app, 100, 30);
    assert!(!shown.contains("without a role"), "{shown}");
}

fn space(app: &mut App, then: &str) {
    press(app, &[KeyCode::Char(' ')]);
    for c in then.chars() {
        press(app, &[KeyCode::Char(c)]);
    }
}

#[test]
fn space_opens_the_menu_with_its_help_and_a_group_goes_down_and_backspace_up() {
    for (width, height) in [(100, 30), (190, 50)] {
        let mut app = app();
        screen(&mut app, width, height);
        space(&mut app, "");
        insta::assert_snapshot!(
            format!("menu_{width}x{height}"),
            screen(&mut app, width, height)
        );
        press(&mut app, &[KeyCode::Char('a')]);
        insta::assert_snapshot!(
            format!("menu_agents_{width}x{height}"),
            screen(&mut app, width, height)
        );
        press(&mut app, &[KeyCode::Backspace]);
        assert!(matches!(
            app.overlay,
            Some(Overlay::Leader(ref path)) if path.is_empty()
        ));
        press(&mut app, &[KeyCode::Esc]);
        assert!(app.overlay.is_none());
    }
}

#[test]
fn the_keys_that_moved_under_space_do_nothing_alone_and_a_letter_never_has_two_meanings() {
    let mut app = app();
    screen(&mut app, 100, 30);
    for key in ['X', 'T'] {
        assert_eq!(press(&mut app, &[KeyCode::Char(key)]), None, "{key}");
        assert!(app.overlay.is_none(), "{key} opened {:?}", app.overlay);
    }
    // a is allow-always on a permission, and nothing else.
    space(&mut app, "aa");
    assert!(matches!(app.overlay, Some(Overlay::Link(_))));
}

#[test]
fn space_a_w_opens_the_dialog_and_space_u_t_the_themes() {
    let mut app = app();
    screen(&mut app, 100, 30);
    space(&mut app, "aw");
    assert!(matches!(app.overlay, Some(Overlay::New(_))));
    press(&mut app, &[KeyCode::Esc]);
    space(&mut app, "ut");
    assert!(matches!(app.overlay, Some(Overlay::Themes(_))));
}

fn waiting() -> volee_proto::notice::NoticeView {
    volee_proto::notice::NoticeView {
        state: volee_proto::notice::NoticeState::Waiting,
        text: "From volee (said once): volee now follows this session as a lead. Nothing changes \
               for the work in progress."
            .to_owned(),
        created_at: NOW,
        hook: None,
    }
}

#[test]
fn a_role_that_waits_is_said_on_the_row_the_card_and_the_link_window_and_can_be_told_now() {
    let mut app = app();
    screen(&mut app, 100, 30);
    let alone = app
        .snapshot
        .agents
        .iter()
        .find(|a| a.place == volee_proto::ui::Place::Own)
        .map(|a| a.session_id.clone())
        .unwrap();
    for agent in &mut app.snapshot.agents {
        if agent.session_id == alone {
            agent.role_notice = Some(waiting());
        }
    }
    app.selected = Some(alone.clone());
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains('✉'), "{shown}");
    // It waits for nothing from the person: no panel, its card says it.
    assert!(!shown.contains("role not told yet"), "{shown}");
    press(&mut app, &[KeyCode::Char('o')]);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("role not told yet"), "{shown}");
    press(&mut app, &[KeyCode::Esc]);
    press(&mut app, &[KeyCode::Char('L')]);
    insta::assert_snapshot!("link_waiting_notice_100x30", screen(&mut app, 100, 30));
    assert_eq!(
        press(&mut app, &[KeyCode::Char('t')]),
        Some(Effect::Call(Call::TellRole(alone.clone())))
    );
    // The menu says it too, and it only works while a role waits.
    space(&mut app, "at");
    assert!(app.overlay.is_none());
    for agent in &mut app.snapshot.agents {
        agent.role_notice = None;
    }
    assert_eq!(press(&mut app, &[KeyCode::Char('t')]), None);
}

#[test]
fn a_new_mission_is_linked_from_the_window_by_choosing_it_and_pressing_enter_on_its_name() {
    let mut app = app();
    screen(&mut app, 100, 30);
    let alone = app
        .snapshot
        .agents
        .iter()
        .find(|a| a.place == volee_proto::ui::Place::Own)
        .map(|a| a.session_id.clone())
        .unwrap();
    app.selected = Some(alone.clone());
    press(&mut app, &[KeyCode::Char('L')]);
    let Some(Overlay::Link(form)) = &app.overlay else {
        panic!("no link window");
    };
    let at = form.choices.iter().position(|c| c.asks_name).unwrap();
    let key = char::from_digit(u32::try_from(at + 1).unwrap(), 10).unwrap();
    press(&mut app, &[KeyCode::Char(key)]);
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("mission name"), "{shown}");
    let effect = press(&mut app, &[KeyCode::Enter]);
    assert!(
        matches!(
            effect,
            Some(Effect::Call(Call::Link(ref session, volee_proto::roles::Role::Coordinator { ref mission, .. }, _)))
                if *session == alone && !mission.is_empty()
        ),
        "{effect:?}\n{shown}"
    );
    assert!(app.overlay.is_none());
}

#[test]
fn space_a_t_tells_the_role_that_waits() {
    let mut app = app();
    screen(&mut app, 100, 30);
    let id = app.selected.clone().unwrap();
    for agent in &mut app.snapshot.agents {
        if agent.session_id == id {
            agent.role_notice = Some(waiting());
        }
    }
    space(&mut app, "a");
    let effect = press(&mut app, &[KeyCode::Char('t')]);
    assert_eq!(effect, Some(Effect::Call(Call::TellRole(id))));
}

#[test]
fn a_mission_opens_on_what_is_asked_and_a_lead_on_its_name() {
    for (keys, field) in [("aw", "what"), ("am", "what"), ("al", "name")] {
        let mut app = app();
        app.launching = launching();
        screen(&mut app, 100, 30);
        space(&mut app, keys);
        let shown = screen(&mut app, 100, 30);
        assert!(
            shown.lines().any(|l| l.contains(&format!("▸ {field}"))),
            "{keys}: {shown}"
        );
    }
}

#[test]
fn the_command_of_the_dialog_breaks_between_words_and_a_blank_name_is_not_an_error() {
    let mut first = app();
    first.launching = launching();
    screen(&mut first, 80, 24);
    space(&mut first, "aw");
    // Nothing typed: no sentence about the name.
    let shown = screen(&mut first, 80, 24);
    assert!(!shown.contains("a name is up to 40"), "{shown}");
    // A name that cannot be used is said.
    press(&mut first, &[KeyCode::Tab, KeyCode::Right, KeyCode::Tab]);
    for c in "-bad".chars() {
        press(&mut first, &[KeyCode::Char(c)]);
    }
    assert!(screen(&mut first, 80, 24).contains("a name is up to 40"));
    // A long name: the command breaks at spaces, never inside `--model`.
    let mut long = app();
    long.launching = launching();
    screen(&mut long, 80, 24);
    space(&mut long, "aw");
    press(&mut long, &[KeyCode::Tab, KeyCode::Right, KeyCode::Tab]);
    for c in "a-rather-long-worker-name-x".chars() {
        press(&mut long, &[KeyCode::Char(c)]);
    }
    // On one line, then whole behind a key no field takes.
    let one = screen(&mut long, 80, 24);
    assert!(
        one.contains("WILL RUN  claude --bg -w a-rather-long"),
        "{one}"
    );
    assert!(one.contains("ctrl+o the whole command"), "{one}");
    let control = KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL);
    assert_eq!(long.key(control), None);
    insta::assert_snapshot!("whole_command_80x24", screen(&mut long, 80, 24));
    press(&mut long, &[KeyCode::Esc]);
    let back = screen(&mut long, 80, 24);
    assert!(back.contains("a-rather-long-worker-name-x▏"), "{back}");
    long.key(control);
    let shown = screen(&mut long, 80, 24);
    assert!(
        shown.contains("--model opus") || shown.contains("--model\u{20}"),
        "{shown}"
    );
    assert!(
        !shown.lines().any(|l| l
            .trim_end()
            .trim_end_matches('┃')
            .trim_end()
            .ends_with("--m")),
        "{shown}"
    );
}

#[test]
fn the_column_keeps_a_space_between_what_an_agent_waits_for_and_since_when() {
    let mut app = app();
    for agent in &mut app.snapshot.agents {
        if agent.session_id == "docs-api" {
            agent.alive = true;
            agent.state = Some(AgentState::NeedsInput {
                request: volee_core::state::InputRequest::Dialog,
            });
        }
    }
    let shown = screen(&mut app, 190, 50);
    let row = shown
        .lines()
        .find(|line| line.contains("waits for you "))
        .expect("a row says it waits for you");
    assert!(
        !row.contains("waits for you1") && !row.contains("waits for you2"),
        "{row}"
    );
}

#[test]
fn the_question_to_update_the_connection_at_two_sizes() {
    for (width, height) in [(100, 30), (80, 24)] {
        let mut app = app();
        app.offer_update("/home/me/.claude/settings.json".into());
        assert!(matches!(app.overlay, Some(Overlay::Update(_))));
        insta::assert_snapshot!(
            format!("update_connection_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn only_enter_updates_the_connection_and_n_remembers_the_no() {
    let mut app = app();
    app.offer_update("/home/me/.claude/settings.json".into());
    // Other keys do nothing: the question stays.
    assert_eq!(press(&mut app, &[KeyCode::Char('y')]), None);
    assert_eq!(press(&mut app, &[KeyCode::Char(' ')]), None);
    assert!(matches!(app.overlay, Some(Overlay::Update(_))));
    assert_eq!(
        press(&mut app, &[KeyCode::Enter]),
        Some(Effect::UpdateConnection)
    );
    assert!(app.overlay.is_none());

    app.offer_update("/home/me/.claude/settings.json".into());
    assert_eq!(
        press(&mut app, &[KeyCode::Char('n')]),
        Some(Effect::KeepConnection)
    );
    assert!(app.overlay.is_none());

    // Esc is "later": nothing is remembered.
    app.offer_update("/home/me/.claude/settings.json".into());
    assert_eq!(press(&mut app, &[KeyCode::Esc]), None);
    assert!(app.overlay.is_none());
}

#[test]
fn the_question_to_update_never_covers_another_window() {
    let mut app = app();
    press(&mut app, &[KeyCode::Char('?')]);
    app.offer_update("/home/me/.claude/settings.json".into());
    assert_eq!(app.overlay, Some(Overlay::Help));
}

/// A question volee held for an hour and let go: the session still waits in
/// Claude Code, but no decision is held any more.
fn with_expired_question(app: &mut App, session: &str) {
    for agent in &mut app.snapshot.agents {
        if agent.session_id == session {
            agent.alive = true;
            agent.state = Some(AgentState::NeedsInput {
                request: volee_core::state::InputRequest::Question,
            });
        }
    }
    app.snapshot.decisions.retain(|d| d.session_id != session);
}

#[test]
fn an_expired_question_stays_in_for_you_and_says_where_to_answer() {
    for (width, height) in [(190, 50), (100, 30), (80, 24)] {
        let mut app = app();
        with_expired_question(&mut app, "docs-api");
        app.selected = Some("docs-api".to_owned());
        let (waiting, _) = app.column();
        assert!(waiting.iter().any(|a| a.session_id == "docs-api"));
        if width == 190 {
            let shown = screen(&mut app, width, height);
            assert!(shown.contains("Waits for question"), "{shown}");
        }
        press(&mut app, &[KeyCode::Char('o')]);
        let sheet = screen(&mut app, width, height);
        assert!(
            sheet.contains("no longer holds this question"),
            "{width}x{height}\n{sheet}"
        );
    }
}

fn stale_app() -> App {
    let mut app = app();
    app.stale = crate::stale::compare(
        "0.20.1 (3527ec2)",
        Some("0.21.0 (abcdef0)"),
        Some("0.21.0 (abcdef0)"),
    );
    assert!(app.stale.is_some());
    app
}

#[test]
fn an_old_window_says_so_at_the_three_sizes() {
    for (width, height) in SIZES {
        let mut app = stale_app();
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("STALE"), "{width}x{height}");
        assert!(
            shown.contains("0.20.1") && shown.contains("0.21.0"),
            "{width}x{height}"
        );
        insta::assert_snapshot!(format!("stale_window_{width}x{height}"), shown);
    }
}

#[test]
fn an_old_daemon_is_told_apart_from_an_old_window_at_the_three_sizes() {
    for (width, height) in SIZES {
        let mut app = app();
        app.stale = crate::stale::compare("0.24.0", Some("0.23.1"), Some("0.24.0"));
        let shown = screen(&mut app, width, height);
        let line = shown.lines().find(|line| line.contains("STALE")).unwrap();
        assert!(line.contains("daemon 0.23.1"), "{line}");
        assert!(line.contains("daemon stop && volee daemon start"), "{line}");
        assert!(!line.contains('…'), "{line}");
    }
}

#[test]
fn an_old_window_never_closes_or_restarts_itself() {
    let mut app = stale_app();
    // Time passes and screens are drawn: the window is still there.
    for _ in 0..3 {
        app.now += 3_600_000;
        screen(&mut app, 100, 30);
    }
    assert!(app.stale.is_some());
    // Only `q` quits, and it is the person's key; other keys do not.
    assert_eq!(press(&mut app, &[KeyCode::Char('v')]), None);
    assert_eq!(press(&mut app, &[KeyCode::Char('q')]), Some(Effect::Quit));
}

#[test]
fn the_warning_leaves_when_the_versions_agree_again() {
    let mut app = stale_app();
    app.stale = None;
    assert!(!screen(&mut app, 100, 30).contains("STALE"));
}

#[test]
fn a_lost_daemon_is_said_before_an_old_window() {
    let mut app = stale_app();
    app.lost();
    let shown = screen(&mut app, 100, 30);
    assert!(shown.contains("daemon unreachable since"), "{shown}");
    assert!(!shown.contains("STALE"));
}

/// The header counts finished work: it never says that nothing waits while
/// something is to be read. What was merged since says so, not "idle".
#[test]
fn finished_work_is_in_the_header_and_merged_work_says_so() {
    let header = |app: &mut App| screen(app, 190, 50).lines().next().unwrap().to_owned();
    let mut snapshot = snapshot();
    snapshot.decisions.clear();
    for agent in &mut snapshot.agents {
        if !matches!(agent.state, Some(AgentState::Working)) {
            agent.state = Some(AgentState::Idle);
        }
    }
    let mut app = app();
    app.take(snapshot.clone());
    let all = app.snapshot.agents.iter().filter(|a| a.finished).count();
    let said = header(&mut app);
    assert!(said.contains(&format!("✓ {all} to review")), "{said}");
    assert!(!said.contains("nothing waits"), "{said}");

    // Its reading done and its work merged: at rest, and it says why.
    let session = snapshot.agents.iter().find(|a| a.finished).unwrap();
    let session = session.session_id.clone();
    for agent in &mut snapshot.agents {
        agent.finished = false;
        if agent.session_id == session {
            agent.merged_commit = Some("7f1939b".to_owned());
            agent.changes = agent.changes.map(|mut changes| {
                (changes.merged, changes.dirty) = (true, false);
                changes
            });
        }
    }
    app.take(snapshot);
    app.selected = Some(session);
    assert!(header(&mut app).contains("✓ nothing waits for you"));
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("merged"), "{shown}");
        insta::assert_snapshot!(format!("merged_{width}x{height}"), shown);
    }
}

#[test]
fn a_lead_that_answers_for_the_person_is_said_as_long_as_it_does() {
    let mut app = app();
    let says = "the lead answers for you (, changes it)";
    assert!(!screen(&mut app, 80, 24).contains(says));
    let mut on = snapshot();
    on.lead_answers = true;
    app.take(on);
    for (width, height) in SIZES {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains(says), "{width}x{height}\n{shown}");
    }
    // Given by their own file, it is taken back the same way.
    let mut written = snapshot();
    written.lead_answers = true;
    written.settings = crate::settings::invented();
    let mut rows = written.settings.iter_mut();
    let row = rows.find(|row| row.key == "lead.answers").unwrap();
    row.source = volee_proto::settings::Source::ConfigLua;
    app.take(written);
    let shown = screen(&mut app, 80, 24);
    let theirs = "the lead answers for you (in config.lua: , changes it)";
    assert!(shown.contains(theirs) && !shown.contains(says), "{shown}");
    app.take(snapshot());
    assert!(!screen(&mut app, 80, 24).contains("answers for you"));
}

#[test]
fn a_second_repository_is_typed_right_after_the_first() {
    for (width, height) in SIZES {
        let mut app = app();
        screen(&mut app, width, height);
        press(&mut app, &[KeyCode::Char(' ')]);
        press(&mut app, &[KeyCode::Char('a'), KeyCode::Char('m')]);
        let Some(Overlay::New(form)) = &mut app.overlay else {
            panic!("the dialog is open");
        };
        form.ask_path();
        press(
            &mut app,
            &format!("{}/code/one", crate::setup::tests::HOME)
                .chars()
                .map(KeyCode::Char)
                .collect::<Vec<_>>(),
        );
        assert!(screen(&mut app, width, height).contains("↵ add"));
        assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
        let shown = screen(&mut app, width, height);
        assert!(
            shown.contains("[x] one") && shown.contains("path of one more"),
            "{shown}"
        );
        insta::assert_snapshot!(format!("one_more_repository_{width}x{height}"), shown);
    }
}

/// It may hold a secret (ADR 0071, point 14): the panel, the sheet and the zoom name it.
#[test]
fn a_command_as_it_was_typed_is_only_where_the_person_judges_it() {
    let mut machine = snapshot();
    let web = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "web-checkout");
    let web = web.expect("in the fixture");
    let typed = "TOKEN=abc curl https://shop.test/orders";
    web.doing = Some(format!("Bash: {typed}"));
    web.did = vec![crate::fixture::did(0, "runs curl")];
    web.more_ended = 4;
    let command = |id: &str, name: &str| volee_proto::ui::Drone {
        id: id.to_owned(),
        kind: "bash".to_owned(),
        task: Some(typed.to_owned()),
        name: Some(name.to_owned()),
        source: volee_proto::ui::DroneSource::Command,
        started_at: crate::fixture::minutes(5),
        ..volee_proto::ui::Drone::default()
    };
    let mut gone = command("2", "npm test");
    gone.ended_at = Some(crate::fixture::minutes(3));
    gone.how = Some(volee_proto::ui::How::Unknown);
    gone.last = Some(format!("Background command \"{typed}\" completed"));
    web.drones = vec![command("1", "Ask the server for the orders"), gone];
    for (width, height) in SIZES {
        let mut app = app();
        app.take(machine.clone());
        app.selected = Some("web-checkout".to_owned());
        let panel = screen(&mut app, width, height);
        assert!(!panel.contains("TOKEN"), "{panel}");
        press(&mut app, &[KeyCode::Char('o')]);
        let sheet = screen(&mut app, width, height);
        assert!(!sheet.contains("TOKEN"), "{sheet}");
        if height > 40 {
            assert!(panel.contains("▷ Ask the server for the"), "{panel}");
            for words in [
                "bash Ask the server for the orders  ·  running 5 min",
                "bash npm test  ·  ended 3 min ago",
                "4 finished",
            ] {
                assert!(sheet.contains(words), "{words}: {sheet}");
            }
        }
        press(&mut app, &[KeyCode::Esc, KeyCode::Char('+')]);
        let zoom = screen(&mut app, width, height);
        assert!(!zoom.contains("TOKEN"), "{zoom}");
    }
}

/// The cards say how full a conversation is against the window that matters, its
/// tokens alone when that window is not known, the state of its cache in one quiet
/// word, and of an agent the quota stopped that it waits (ADR 0079, 5.1, 5.8, 5.9).
#[test]
fn the_weight_of_a_conversation_at_the_three_sizes() {
    use volee_proto::weight::{
        Cache, Compacted, ContextWindow, QuotaState, QuotaWait, Resumed, WindowKind, WindowSource,
    };
    let weighed = || {
        let mut machine = snapshot();
        let window = |source| ContextWindow {
            tokens: 400_000,
            kind: WindowKind::AutoCompact,
            source,
        };
        for agent in &mut machine.agents {
            let minutes = crate::fixture::minutes;
            match agent.session_id.as_str() {
                // Known window, warm cache.
                "lead-shop" => {
                    agent.context_tokens = Some(152_000);
                    agent.context_window = Some(window(WindowSource::Default));
                    agent.cache = Some(Cache::of(minutes(20), 3_600, NOW));
                }
                // No hook stated its window: tokens, and no share.
                "auth-refactor" => {
                    agent.context_percent = None;
                    agent.context_tokens = Some(96_000);
                    agent.cache = Some(Cache::unknown(Some(minutes(7))));
                }
                // A window from the settings, a cache gone cold, a resume and a compaction.
                "nightly-deps" => {
                    agent.context_percent = Some(71);
                    agent.context_tokens = Some(284_000);
                    agent.context_window = Some(window(WindowSource::Settings));
                    agent.cache = Some(Cache::of(minutes(70), 300, NOW));
                    agent.resumed = Some(Resumed {
                        at: minutes(72),
                        context_tokens: Some(182_340),
                        cache_likely_expired: Some(true),
                        cache_write_microusd: Some(1_139_600),
                        rested_secs: Some(5_400),
                    });
                    agent.compacted = Some(Compacted {
                        times: 2,
                        last_at: minutes(95),
                        auto: Some(true),
                    });
                    agent.instructions = Some(3);
                }
                // A usage limit stopped its turn.
                "try-ratatui" => {
                    agent.quota = Some(QuotaWait {
                        since: minutes(20),
                        state: QuotaState::Waiting,
                    });
                    agent.waiting_for = agent.quota.map(|quota| quota.words().to_owned());
                    agent.since = Some(minutes(20));
                }
                "docs-api" => {
                    agent.context_percent = None;
                    agent.context_tokens = Some(61_000);
                    agent.cache = Some(Cache::of(minutes(2), 300, NOW));
                }
                "web-checkout" => agent.cache = Some(Cache::of(minutes(3), 3_600, NOW)),
                _ => {}
            }
        }
        machine
    };
    for (width, height) in SIZES {
        let mut app = new("volee-dev");
        app.now = NOW;
        app.inside = Some("rex");
        app.take(weighed());
        let tree = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("weight_tree_{width}x{height}"), tree);
        // The detail of an agent says the window, where it was read, and the cache.
        app.selected = Some("nightly-deps".to_owned());
        app.overlay = None;
        press(&mut app, &[KeyCode::Char('o')]);
        let card = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("weight_card_{width}x{height}"), card);
        press(&mut app, &[KeyCode::Esc]);
        app.selected = Some("try-ratatui".to_owned());
        let quota = screen(&mut app, width, height);
        insta::assert_snapshot!(format!("weight_quota_{width}x{height}"), quota);
    }
    let mut app = new("volee-dev");
    app.now = NOW;
    app.take(weighed());
    let tree = screen(&mut app, 190, 50);
    assert!(
        tree.contains("96k"),
        "tokens alone when the window is unknown"
    );
    assert!(!tree.contains("96k%"));
    assert!(tree.contains("38% warm") && tree.contains("71% cold"));
    assert!(tree.contains("◔ quota"), "the word, never the sign alone");
    // A warm cache turns cold with the clock, without a word of the daemon.
    app.now = NOW + crate::fixture::minutes(-60).abs();
    assert!(screen(&mut app, 190, 50).contains("38% cold"));
}

/// The dialog of a worker in `api`, with `task` typed and the daemon's answer to it.
fn of_a_subject(task: &str, judged: &volee_proto::subject::Judged) -> App {
    let mut app = app();
    app.launching = launching();
    let api = crate::launch::Repo::at(std::path::Path::new("/work/shop-api"));
    app.launching.repos.push(api);
    screen(&mut app, 120, 40);
    space(&mut app, "aw");
    app.paste(task);
    let asked = asked_of_it(&mut app);
    assert_eq!(app.subject_judged(asked, judged.clone()), None);
    app
}

/// The question that leaves once the person paused.
fn asked_of_it(app: &mut App) -> volee_proto::subject::JudgeParams {
    assert_eq!(app.next_subject(), None, "not while they type");
    assert!(app.subject_waits());
    app.now += 250;
    let Some(Effect::Call(Call::Judge(asked))) = app.next_subject() else {
        panic!("the daemon is asked")
    };
    assert_eq!(app.next_subject(), None, "once");
    asked
}

fn control(app: &mut App, c: char) -> Option<Effect> {
    app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL))
}

const TEXTS: &str = "Translate the landing page into Spanish, with the product names";

fn landing() -> volee_proto::subject::Candidate {
    crate::messages::beside_tests::candidate(
        "landing",
        "Redesign the landing page of the product",
        "landing, product",
    )
}

fn unsure(candidates: Vec<volee_proto::subject::Candidate>) -> volee_proto::subject::Judged {
    volee_proto::subject::Judged {
        same: None,
        unsure: candidates,
    }
}

fn same() -> volee_proto::subject::Judged {
    volee_proto::subject::Judged {
        same: Some(landing()),
        unsure: Vec::new(),
    }
}

/// What the launch says of its subject.
fn subject_of(effect: Option<Effect>) -> Option<volee_proto::subject::Said> {
    match effect {
        Some(Effect::Launch(request)) => request.subject,
        other => panic!("a launch: {other:?}"),
    }
}

#[test]
fn the_dialog_joins_the_same_subject_and_one_key_opens_another_mission() {
    use volee_proto::subject::Said;
    let mut app = of_a_subject(TEXTS, &same());
    let shown = screen(&mut app, 120, 40);
    assert!(
        shown.contains("it joins landing, as one more action"),
        "{shown}"
    );
    assert!(shown.contains("↵ join landing"), "{shown}");
    assert!(!shown.contains("WILL RUN"), "{shown}");
    let mut other = app.clone();
    assert_eq!(subject_of(press(&mut app, &[KeyCode::Enter])), None);
    // Nothing typed is lost by that key, and it goes back.
    assert_eq!(control(&mut other, 'n'), None);
    let shown = screen(&mut other, 120, 40);
    assert!(
        shown.contains("WILL RUN") && shown.contains("↵ launch"),
        "{shown}"
    );
    control(&mut other, 'n');
    assert!(!screen(&mut other, 120, 40).contains("WILL RUN"));
    control(&mut other, 'n');
    assert_eq!(
        subject_of(press(&mut other, &[KeyCode::Enter])),
        Some(Said::Other(vec!["l-landing".to_owned()]))
    );
}

#[test]
fn a_doubt_is_answered_by_the_person_and_nothing_is_chosen_for_them() {
    use volee_proto::subject::Said;
    let app = of_a_subject(TEXTS, &unsure(vec![landing()]));
    let answered = |keys: &[KeyCode]| {
        let mut app = app.clone();
        // The first Enter goes to the answers, the second one launches nothing.
        assert_eq!(press(&mut app, &[KeyCode::Enter, KeyCode::Enter]), None);
        press(&mut app, keys)
    };
    let (one, two) = (KeyCode::Char('1'), KeyCode::Char('2'));
    let (joins, opens) = (
        Some(Said::Same("l-landing".to_owned())),
        Some(Said::Other(vec!["l-landing".to_owned()])),
    );
    assert_eq!(subject_of(answered(&[one, KeyCode::Enter])), joins);
    assert_eq!(
        subject_of(answered(&[KeyCode::Down, KeyCode::Enter])),
        joins
    );
    assert_eq!(subject_of(answered(&[two, KeyCode::Enter])), opens);
    assert_eq!(answered(&[KeyCode::Char('3'), KeyCode::Enter]), None);
    // A digit is a letter of the task while it is typed.
    let mut typing = app.clone();
    press(&mut typing, &[one]);
    assert!(!screen(&mut typing, 120, 40).contains("NOT SURE"));
    // Another subject than several is said of each of them, the fourth too.
    let names = ["landing", "prices", "menu", "footer"];
    let several = names.map(|name| crate::messages::beside_tests::candidate(name, "", "page"));
    let mut app = of_a_subject(TEXTS, &unsure(several.to_vec()));
    press(&mut app, &[KeyCode::Enter, KeyCode::Char('4')]);
    let all = names.map(|name| format!("l-{name}")).to_vec();
    assert_eq!(
        subject_of(press(&mut app, &[KeyCode::Enter])),
        Some(Said::Other(all))
    );
}

#[test]
fn a_late_answer_or_none_leaves_the_dialog_as_it_was() {
    use volee_proto::subject::Judged;
    let mut app = of_a_subject(TEXTS, &Judged::default());
    let before = screen(&mut app, 120, 40);
    assert!(before.contains("WILL RUN"), "{before}");
    app.paste(" too");
    let late = asked_of_it(&mut app);
    app.paste(", and the menu");
    assert_eq!(app.subject_judged(late, same()), None);
    assert!(!screen(&mut app, 120, 40).contains("SAME SUBJECT"));
    // Enter waits for the answer to what is typed now, and a key takes that back.
    let now = asked_of_it(&mut app);
    assert_eq!(press(&mut app, &[KeyCode::Enter]), None);
    assert!(screen(&mut app, 120, 40).contains("Looking whether"));
    let mut back = app.clone();
    press(&mut back, &[KeyCode::Tab]);
    assert_eq!(back.subject_judged(now.clone(), Judged::default()), None);
    let launched = app.subject_judged(now, Judged::default());
    assert_eq!(subject_of(launched), None);
}

#[test]
fn the_dialog_asks_nothing_of_a_launch_that_opens_no_mission() {
    let mut app = app();
    app.launching = launching();
    screen(&mut app, 120, 40);
    space(&mut app, "al");
    app.paste("boss");
    app.now += 1_000;
    assert_eq!(app.next_subject(), None);
    assert!(!app.subject_waits());
}

#[test]
fn the_dialog_of_each_subject() {
    let mut long = landing();
    long.name = "landing-page-of-the-product-redesigned-for-the-spring".to_owned();
    long.objective = "Redesign every part of the landing page ".repeat(6);
    long.fact = format!(
        "its objective: words in common ({})",
        "landing, ".repeat(20)
    );
    let more = ["prices", "menu", "footer"]
        .map(|name| crate::messages::beside_tests::candidate(name, "", "page"));
    let several = [vec![landing()], more.to_vec()].concat();
    for (width, height) in crate::messages::beside_tests::SIZES {
        for (name, judged) in [
            ("same", same()),
            ("unsure", unsure(vec![landing()])),
            ("long", unsure(vec![long.clone()])),
            ("several", unsure(several.clone())),
        ] {
            let mut app = of_a_subject(TEXTS, &judged);
            if name != "same" {
                press(&mut app, &[KeyCode::Enter, KeyCode::Char('1')]);
            }
            let shown = screen(&mut app, width, height);
            insta::assert_snapshot!(format!("subject_{name}_{width}x{height}"), shown);
        }
    }
}
