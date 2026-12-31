//! The tabs as a person uses them: which ones there are, what shows one, what
//! the row says at each width, and what a filter and a lead that ends do.

use ratatui::crossterm::event::MouseEventKind;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent};
use volee_core::state::{AgentState, InputRequest};
use volee_proto::ui::Snapshot;

use super::*;
use crate::app::Section;
use crate::fixture::{NOW, agent};
use crate::screen_tests::{app, screen};
use crate::zoom::Level;

fn key(app: &mut App, code: KeyCode) {
    app.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn keys(app: &mut App, typed: &str) {
    for c in typed.chars() {
        key(app, KeyCode::Char(c));
    }
}

/// Two leads, launched `lead` first: by name `billing` would be first. Workers
/// under each, one of `billing` asks; two sessions on their own.
fn machine() -> Snapshot {
    use AgentState::{Idle, Working};
    let asks = AgentState::NeedsInput {
        request: InputRequest::Permission {
            tool: Some("Bash".to_owned()),
        },
    };
    let launched = |mut agent: UiAgent, at: i64| {
        agent.launch = Some(format!("launch-{}", agent.session_id));
        agent.launched_at = Some(at);
        agent
    };
    let lead = |name: &str, at: i64| {
        launched(agent(name, Place::Lead, None, "shop", "main", Idle, 30), at)
    };
    let under = |name: &str, lead: &str, state: AgentState| {
        agent(name, Place::Worker, Some(lead), "shop", name, state, 4)
    };
    let own = |name: &str, state: AgentState| agent(name, Place::Own, None, "lab", name, state, 2);
    let mut machine = Snapshot {
        agents: vec![
            lead("billing", 200),
            lead("lead", 100),
            under("refunds-api", "lead", Working),
            under("refunds-web", "lead", Working),
            under("invoice-pdf", "billing", asks),
            under("invoice-mail", "billing", Idle),
            own("notes", Idle),
            own("search-spike", Working),
        ],
        updated_at: Some(NOW),
        ..Snapshot::default()
    };
    volee_proto::plumage::dress(&mut machine);
    machine
}

/// The interface on the tree, on `selected`.
fn on(machine: Snapshot, selected: &str) -> App {
    let mut app = app();
    app.take(machine);
    app.shape = Shape::Tree;
    app.selected = Some(selected.to_owned());
    app.settle_zoom();
    app
}

fn names(app: &App) -> Vec<String> {
    all(app).iter().map(|tab| tab.name()).collect()
}

fn shown_name(app: &App) -> Option<String> {
    shown(app).map(Tab::name)
}

fn on_the_tree(app: &App) -> Vec<String> {
    let mut ids = app.on_the_canvas();
    ids.sort();
    ids
}

#[test]
fn a_tab_per_lead_as_they_were_launched_then_those_on_their_own() {
    let app = on(machine(), "lead");
    assert_eq!(names(&app), ["lead", "billing", "on their own"]);
    // The rail has its leads in the same order.
    let rail: Vec<String> = app
        .section(Section::Leads)
        .iter()
        .map(|a| App::name(a))
        .collect();
    assert_eq!(rail, ["lead", "billing"]);
    // Only what the tab of the selection has is in the tree.
    assert_eq!(shown_name(&app).as_deref(), Some("lead"));
    assert_eq!(on_the_tree(&app), ["lead", "refunds-api", "refunds-web"]);
}

#[test]
fn one_lead_has_no_tab_and_the_keys_say_why() {
    let mut machine = machine();
    machine
        .agents
        .retain(|a| a.session_id != "billing" && a.parent.as_deref() != Some("billing"));
    let mut app = on(machine, "lead");
    assert_eq!(names(&app), [""; 0]);
    assert!(!app.has_tabs());
    let whole = on_the_tree(&app);
    assert!(whole.contains(&"notes".to_owned()), "{whole:?}");
    let seen = screen(&mut app, 100, 30);
    assert!(!seen.contains("on their own ·"), "{seen}");
    assert!(!seen.contains("] lead"), "{seen}");
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(app.selected.as_deref(), Some("lead"));
    let said = screen(&mut app, 100, 30);
    assert!(said.contains("from two leads on"), "{said}");
}

#[test]
fn the_keys_go_from_a_tab_to_the_next_and_turn_around() {
    let mut app = on(machine(), "refunds-api");
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    // Who was selected there last: the interface opened on the one that waits.
    assert_eq!(app.selected.as_deref(), Some("invoice-pdf"));
    assert_eq!(
        on_the_tree(&app),
        ["billing", "invoice-mail", "invoice-pdf"]
    );
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(shown_name(&app).as_deref(), Some("on their own"));
    assert_eq!(on_the_tree(&app), ["notes", "search-spike"]);
    assert_eq!(
        app.selected.as_deref(),
        Some("notes"),
        "the first one, the first time"
    );
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(shown_name(&app).as_deref(), Some("lead"));
    // Coming back finds who was selected there.
    assert_eq!(app.selected.as_deref(), Some("refunds-api"));
    key(&mut app, KeyCode::Char('['));
    assert_eq!(shown_name(&app).as_deref(), Some("on their own"));
    // A digit goes straight to its tab, and says how many there are.
    keys(&mut app, "2");
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    keys(&mut app, "7");
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    let said = screen(&mut app, 100, 30);
    assert!(said.contains("There are 3 tabs"), "{said}");
}

/// A click on the first `words` the screen has.
fn click(app: &mut App, words: &str) {
    let seen = screen(app, 100, 30);
    let found = seen.lines().enumerate().find_map(|(row, line)| {
        let at = line.find(words)?;
        Some((line[..at].chars().count(), row))
    });
    let (column, row) = found.unwrap_or_else(|| panic!("no {words} in\n{seen}"));
    app.mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: u16::try_from(column).unwrap(),
        row: u16::try_from(row).unwrap(),
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn whatever_selects_an_agent_shows_its_tab() {
    let mut app = on(machine(), "lead");
    // A click on a lead of the rail.
    click(&mut app, "◆ billing");
    assert_eq!(app.selected.as_deref(), Some("billing"));
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    assert_eq!(
        on_the_tree(&app),
        ["billing", "invoice-mail", "invoice-pdf"]
    );
    // A click on a tab.
    click(&mut app, "on their own");
    assert_eq!(shown_name(&app).as_deref(), Some("on their own"));
    click(&mut app, "1  lead");
    assert_eq!(shown_name(&app).as_deref(), Some("lead"));
    // `n` goes to who waits, under another lead: closing its request shows the
    // tab it is under.
    key(&mut app, KeyCode::Char('n'));
    assert_eq!(app.selected.as_deref(), Some("invoice-pdf"));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.selected.as_deref(), Some("invoice-pdf"));
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
}

#[test]
fn a_tab_never_changes_the_view() {
    let mut app = on(machine(), "notes");
    assert_eq!(app.shape, Shape::Tree);
    let seen = screen(&mut app, 100, 30);
    // Their cards, and nothing that teaches a newcomer: the person has leads.
    assert!(
        seen.contains("notes") && seen.contains("search-spike"),
        "{seen}"
    );
    assert!(!seen.contains("started as usual"), "{seen}");
    assert!(!seen.contains("refunds-api"), "{seen}");
    key(&mut app, KeyCode::Char('1'));
    assert_eq!(app.shape, Shape::Tree);
    // In the list, everybody: it has no tabs.
    key(&mut app, KeyCode::Char('v'));
    let list = screen(&mut app, 100, 30);
    assert!(
        list.contains("refunds-api") && list.contains("invoice-pdf"),
        "{list}"
    );
    assert!(list.contains("search-spike"), "{list}");
    let why = |app: &App| app.can(crate::can::Do::Tab).unwrap_err();
    assert!(why(&app).contains("v goes there"), "{}", why(&app));
    key(&mut app, KeyCode::Char('v'));
    // Under a window, the way back is esc.
    key(&mut app, KeyCode::Char('M'));
    assert!(why(&app).contains("esc goes back"), "{}", why(&app));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.can(crate::can::Do::Tab), Ok(()));
    // The overview stays the overview, with its row of tabs.
    key(&mut app, KeyCode::Char('-'));
    assert_eq!(app.level(), Level::Overview);
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(app.level(), Level::Overview);
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    assert!(screen(&mut app, 100, 30).contains("2  billing"));
    // A zoom is on one agent and has no row: the next tab leaves it.
    key(&mut app, KeyCode::Char('+'));
    key(&mut app, KeyCode::Char('+'));
    assert_eq!(app.level(), Level::Zoom);
    assert!(!screen(&mut app, 100, 30).contains("2  billing"));
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(app.level(), Level::Cards);
    assert_eq!(shown_name(&app).as_deref(), Some("on their own"));
}

#[test]
fn a_filter_that_shows_nobody_under_the_tab_says_where_they_are() {
    let mut app = on(machine(), "lead");
    key(&mut app, KeyCode::Char('/'));
    keys(&mut app, "invoice");
    key(&mut app, KeyCode::Enter);
    // The tab stays: a filter moves nobody to another lead.
    assert_eq!(shown_name(&app).as_deref(), Some("lead"));
    let seen = screen(&mut app, 100, 30);
    assert!(
        seen.contains("The filter shows nobody under lead: 2 under billing."),
        "{seen}"
    );
    // Nor does the next snapshot.
    app.take(machine());
    assert_eq!(shown_name(&app).as_deref(), Some("lead"));
    // Its tab has them.
    key(&mut app, KeyCode::Char('2'));
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    assert_eq!(app.selected.as_deref(), Some("invoice-pdf"));
    let seen = screen(&mut app, 100, 30);
    assert!(
        seen.contains("invoice-pdf") && !seen.contains("shows nobody"),
        "{seen}"
    );
}

#[test]
fn when_the_lead_of_the_tab_shown_ends_the_next_one_is_shown() {
    let mut app = on(machine(), "lead");
    let mut after = machine();
    after
        .agents
        .retain(|a| a.session_id != "lead" && a.parent.as_deref() != Some("lead"));
    // A third lead, so that tabs remain.
    let mut ops = agent(
        "ops",
        Place::Lead,
        None,
        "shop",
        "main",
        AgentState::Idle,
        3,
    );
    ops.launched_at = Some(300);
    let mut before = machine();
    before.agents.push(ops.clone());
    after.agents.push(ops);
    app.take(before);
    assert_eq!(names(&app), ["lead", "billing", "ops", "on their own"]);
    assert_eq!(shown_name(&app).as_deref(), Some("lead"));
    app.take(after);
    assert_eq!(names(&app), ["billing", "ops", "on their own"]);
    // The one that took its place, and the selection with it.
    assert_eq!(shown_name(&app).as_deref(), Some("billing"));
    assert_eq!(app.selected.as_deref(), Some("invoice-pdf"));
}

fn cell(name: &str, fact: Fact) -> Cell {
    Cell {
        name: name.to_owned(),
        fact,
        shown: false,
        own: name == OWN_NAME,
    }
}

fn seven() -> Vec<Cell> {
    let mut cells = vec![
        cell("lead", Fact::Works(3)),
        cell("billing", Fact::Waits(1, "invoice-pdf".to_owned())),
        cell("mobile", Fact::Rests),
        cell("search", Fact::Rests),
        cell("data", Fact::Finished(2)),
        cell("ops", Fact::Rests),
        cell(OWN_NAME, Fact::Works(1)),
    ];
    cells[0].shown = true;
    cells
}

/// The row as it is written, for `room` columns.
fn row(cells: &[Cell], room: u16) -> String {
    let (laid, left) = lay(cells, room, "⠧");
    let mut line = String::new();
    let pad = |line: &mut String, to: usize| {
        while line.width() < to {
            line.push(' ');
        }
    };
    for tab in &laid {
        pad(&mut line, usize::from(tab.x));
        line.extend([&tab.number, &tab.name, &tab.fact].map(String::as_str));
    }
    if left > 0 {
        let more = more(left);
        pad(&mut line, usize::from(room) - more.width());
        line.push_str(&more);
    }
    assert!(line.width() <= usize::from(room), "{room}: {line}");
    line
}

#[test]
fn the_row_says_less_as_the_room_shrinks() {
    let cells = seven();
    let rows: Vec<String> = [200, 180, 150, 110, 96, 80, 72, 60, 48, 36]
        .into_iter()
        .map(|room| format!("{room:>3} {}", row(&cells, room)))
        .collect();
    insta::assert_snapshot!(rows.join("\n"));
}

#[test]
fn the_tab_shown_and_one_that_asks_are_never_cut_nor_left_out() {
    let mut cells = seven();
    // The last lead is shown, the second asks: the others leave from the far end.
    cells[0].shown = false;
    cells[5].shown = true;
    for room in [30, 36, 48, 60] {
        let line = row(&cells, room);
        assert!(line.contains("6  ops"), "{room}: {line}");
        assert!(line.contains("2  billing"), "{room}: {line}");
    }
    // A tab left out that turns red comes back.
    let narrow = row(&cells, 48);
    assert!(!narrow.contains("mobi"), "{narrow}");
    cells[2].fact = Fact::Waits(2, "ios-build".to_owned());
    let narrow = row(&cells, 48);
    assert!(narrow.contains("3  mobile  ◉2"), "{narrow}");
}

#[test]
fn the_tree_with_its_tabs_at_two_sizes() {
    let mut app = on(machine(), "refunds-api");
    insta::assert_snapshot!("tabs_200x60", screen(&mut app, 200, 60));
    insta::assert_snapshot!("tabs_100x30", screen(&mut app, 100, 30));
    key(&mut app, KeyCode::Char('3'));
    insta::assert_snapshot!("tabs_on_their_own_100x30", screen(&mut app, 100, 30));
}

#[test]
fn a_tab_says_the_name_the_person_gave_its_lead_and_stays_where_it_was() {
    let mut machine = machine();
    let lead = machine.agents.iter_mut().find(|a| a.session_id == "lead");
    lead.unwrap().shown = Some("shop".to_owned());
    let app = on(machine, "lead");
    assert_eq!(names(&app), ["shop", "billing", "on their own"]);
    // With no time of launch, the name of the launch keeps the order.
    let mut machine = self::machine();
    for agent in &mut machine.agents {
        agent.launched_at = None;
    }
    let before = names(&on(machine.clone(), "lead"));
    assert_eq!(before, ["billing", "lead", "on their own"]);
    let billing = machine
        .agents
        .iter_mut()
        .find(|a| a.session_id == "billing");
    billing.unwrap().shown = Some("zebra".to_owned());
    assert_eq!(
        names(&on(machine, "lead")),
        ["zebra", "lead", "on their own"]
    );
}
