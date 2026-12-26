use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::facts::is_node;
use crate::app::{App, Section, Status, View};
use crate::fixture::{NOW, missions};
use crate::screen_tests::screen;

const SIZES: [(u16, u16); 3] = [(190, 50), (100, 30), (80, 24)];

/// The fixture on screen, `on` selected.
fn app(on: &str) -> App {
    let mut app = crate::screen_tests::app();
    app.now = NOW;
    app.take(missions());
    app.now += crate::act::GUARD_MS;
    app.view = View::Tree;
    app.selected = Some(on.to_owned());
    app
}

fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
}

/// Every view at every size, as a snapshot, the same without colors.
fn look(app: &mut App, what: &str) {
    for (width, height) in SIZES {
        app.look.colorless = false;
        let shown = screen(app, width, height);
        insta::assert_snapshot!(format!("{what}_{width}x{height}"), shown);
        app.look.colorless = true;
        assert_eq!(screen(app, width, height), shown, "{what} without colors");
    }
    app.look.colorless = false;
}

#[test]
fn a_mission_with_one_agent_is_one_line_everywhere() {
    let mut app = app("checkout-slow");
    look(&mut app, "tree");
    app.view = View::All;
    look(&mut app, "all");
    app.view = View::Messages;
    look(&mut app, "messages");
    let rail = app.section(Section::Missions);
    let titles: Vec<String> = rail.iter().map(|a| app.title(a)).collect();
    assert_eq!(
        titles,
        [
            "checkout-slow",
            "volee 0.25.1",
            "login-times",
            "search-cart"
        ]
    );
    assert_eq!(
        app.section(Section::Own),
        Vec::<&volee_proto::ui::UiAgent>::new()
    );
}

#[test]
fn a_mission_is_one_card() {
    let mut machine = missions();
    machine.missions.pop();
    machine.agents.truncate(4);
    let mut app = app("login-times");
    app.take(machine);
    app.kept.detail = Some(crate::kept::Detail::Cards);
    look(&mut app, "cards");
    // Nobody above them: side by side, and not among the sessions on their own.
    let mut alone = missions();
    alone.agents.remove(0);
    app.take(alone);
    look(&mut app, "missions");
}

#[test]
fn several_agents_hang_from_a_line_that_is_no_agent() {
    let app = app("index");
    let nodes: Vec<_> = app.snapshot.agents.iter().filter(|a| is_node(a)).collect();
    let [node] = nodes.as_slice() else {
        panic!("{nodes:?}")
    };
    assert_eq!(app.title(node), "search-cart");
    assert_eq!(node.parent.as_deref(), Some("lead"));
    assert_eq!(app.status(node), Status::Working);
    assert_eq!(app.summary(node), "1 working · 1 idle");
    // It wrote, or not yet.
    let role = |id: &str| crate::draw::role(app.agent(id).expect("listed"));
    assert_eq!((role("index"), role("box")), ("worker", "agent"));
    // Nothing is counted for it.
    assert_eq!(app.counts(), (0, 1));
    let mut app = app;
    app.selected = Some(node_id(&app));
    for key in ["w", "d", "f", "m", "L"] {
        app.note = None;
        press(&mut app, key);
        let why = app.note.clone().unwrap_or_default();
        assert!(why.contains("select one of them"), "{key}: {why}");
    }
}

fn node_id(app: &App) -> String {
    let node = app.snapshot.agents.iter().find(|a| is_node(a));
    node.expect("a line above them").session_id.clone()
}

#[test]
fn a_branch_is_shown_once_something_is_on_it() {
    let app = app("checkout-slow");
    let branch = |id: &str| app.branch_of(app.agent(id).expect("listed"));
    assert_eq!(branch("checkout-slow"), Some("mission/checkout-slow"));
    assert_eq!(branch("login-times"), None);
}

#[test]
fn a_result_is_to_read_until_it_is_read_and_again_for_the_next_one() {
    let mut app = app("login-times");
    let status = |app: &App| app.status(app.agent("login-times").expect("listed"));
    assert_eq!(status(&app), Status::Result);
    app.result_is_read("login-times");
    assert_eq!(status(&app), Status::Idle);
    let mut later = missions();
    later.missions[1].actions[1] = {
        let mut action = later.missions[1].actions[0].clone();
        action.id = 2;
        action.done_at = Some(NOW);
        action
    };
    app.take(later);
    assert_eq!(status(&app), Status::Result);
}
