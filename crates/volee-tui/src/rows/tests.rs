use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::ui::UiAgent;

use super::*;
use crate::drawer::Shape;
use crate::fixture::{NOW, big, snapshot};

fn on(selected: &str, snapshot: volee_proto::ui::Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(snapshot);
    screen(&mut app, 190, 50);
    press(&mut app, "v");
    app.selected = Some(selected.to_owned());
    app
}

fn screen(app: &mut App, width: u16, height: u16) -> String {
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

/// The rows as they are read: indent, name, fold.
fn read(app: &App) -> Vec<String> {
    all(app)
        .iter()
        .map(|item| {
            let name = if item.id == OWN { "OWN" } else { &item.id };
            let fold = match item.fold {
                Some(true) => format!(" +{}", item.hidden),
                _ => String::new(),
            };
            let context = if item.context { "?" } else { "" };
            format!("{}{name}{fold}{context}", "  ".repeat(item.depth))
        })
        .collect()
}

#[test]
fn every_agent_is_under_the_one_that_leads_it_the_most_urgent_first() {
    let app = on("api-orders", snapshot());
    assert_eq!(
        read(&app),
        [
            "lead-shop",
            "  checkout",
            "    api-orders",
            "    docs-api",
            "    web-checkout",
            "  auth-refactor",
            "OWN",
            "  nightly-deps",
            "  try-ratatui",
        ]
    );
}

#[test]
fn left_folds_then_goes_up_and_right_unfolds() {
    let mut app = on("docs-api", snapshot());
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("checkout"));
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("checkout"));
    assert!(read(&app).contains(&"  checkout +3".to_owned()));
    // One of the three waits: the folded row says it.
    let item = all(&app).into_iter().find(|i| i.id == "checkout").unwrap();
    assert_eq!((item.hidden, item.waiting), (3, 1));
    // In digits beside its name, and in words where there is room for them.
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(shown.contains("checkout +3 ◉1"), "{shown}");
        assert!(shown.contains("1 under it waits for you"), "{shown}");
    }
    key(&mut app, KeyCode::Left);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    assert_eq!(read(&app)[0], "lead-shop +5");
    // Nothing is above it.
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    key(&mut app, KeyCode::Right);
    // What was folded inside is still.
    assert!(read(&app).contains(&"  checkout +3".to_owned()));
}

#[test]
fn the_sessions_on_their_own_fold_under_their_heading() {
    let mut app = on("try-ratatui", snapshot());
    key(&mut app, KeyCode::Left);
    assert!(app.on_a_heading());
    // Nothing acts on a heading, and it stays through a snapshot.
    for c in ['m', 'd', 'o', 'p'] {
        let effect = app.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        assert!(
            !matches!(effect, Some(crate::app::Effect::Open(_))),
            "{c}: {effect:?}"
        );
        app.overlay = None;
    }
    app.take(snapshot());
    assert!(app.on_a_heading());
    key(&mut app, KeyCode::Left);
    assert_eq!(read(&app).last().unwrap(), "OWN +2");
    key(&mut app, KeyCode::Enter);
    assert_eq!(read(&app).len(), 9);
    key(&mut app, KeyCode::Up);
    assert_eq!(app.selected.as_deref(), Some("auth-refactor"));
    key(&mut app, KeyCode::Down);
    // The other views have no such heading.
    press(&mut app, "v");
    assert_eq!(app.selected.as_deref(), Some("nightly-deps"));
}

#[test]
fn the_selection_is_never_hidden_and_never_changes_with_a_fold() {
    let mut app = on("checkout", snapshot());
    key(&mut app, KeyCode::Left);
    // Chosen elsewhere, or because it waits: shown, and the fold is kept.
    app.selected = Some("web-checkout".to_owned());
    assert_eq!(read(&app).len(), 9);
    assert!(app.kept.folded.contains("checkout"));
    app.by_itself(|app| app.take(snapshot()));
    assert_eq!(app.selected.as_deref(), Some("web-checkout"));
    assert!(!app.guarded());
    app.selected = Some("lead-shop".to_owned());
    assert_eq!(read(&app).len(), 6);
}

#[test]
fn a_match_of_the_filter_is_shown_with_its_parents_even_folded() {
    let mut app = on("checkout", snapshot());
    key(&mut app, KeyCode::Left);
    press(&mut app, "/docs");
    assert_eq!(read(&app), ["lead-shop?", "  checkout?", "    docs-api"]);
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.selected.as_deref(), Some("docs-api"));
    // The arrows stay on the matches.
    for code in [KeyCode::Up, KeyCode::Left, KeyCode::Down] {
        key(&mut app, code);
        assert_eq!(app.selected.as_deref(), Some("docs-api"), "{code:?}");
    }
    assert!(app.kept.folded.contains("checkout"));
}

/// The workers of a mission are on its branch, which has its name.
#[test]
fn the_filter_selects_the_agent_of_that_very_name() {
    let mut machine = snapshot();
    for agent in &mut machine.agents {
        if agent.mission.as_deref() == Some("checkout") {
            agent.branch = Some("mission/checkout".to_owned());
        }
    }
    let mut app = on("docs-api", machine);
    press(&mut app, "/checkout");
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.selected.as_deref(), Some("checkout"));
}

#[test]
fn a_branch_where_someone_waits_comes_first() {
    let mut machine = big();
    let read_first = |machine: &volee_proto::ui::Snapshot| {
        let app = on("nobody", machine.clone());
        read(&app)
    };
    let before = read_first(&machine);
    let last = before
        .iter()
        .rposition(|r| r.starts_with("  ") && !r.starts_with("   "));
    let mission = before[..=last.unwrap()]
        .iter()
        .rev()
        .find(|r| r.starts_with("  mission"))
        .unwrap()
        .trim()
        .to_owned();
    let worker = machine
        .agents
        .iter()
        .position(|a| a.parent.as_deref() == Some(&mission))
        .unwrap();
    machine.agents[worker].state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let name = machine.agents[worker].session_id.clone();
    let after = read_first(&machine);
    assert_eq!(after[1].trim(), mission);
    assert_eq!(after[2].trim(), name);
}

#[test]
fn a_loop_in_the_records_does_not_hang_the_list_nor_hide_anybody() {
    let parent = |machine: &mut volee_proto::ui::Snapshot, id: &str, parent: &str| {
        let mut agents = machine.agents.iter_mut();
        let agent: &mut UiAgent = agents.find(|a| a.session_id == id).unwrap();
        agent.parent = Some(parent.to_owned());
    };
    // A lead under its own mission, and a session under itself.
    let mut machine = snapshot();
    parent(&mut machine, "lead-shop", "checkout");
    parent(&mut machine, "try-ratatui", "try-ratatui");
    let mut app = on("nightly-deps", machine);
    let mut listed: Vec<String> = all(&app).into_iter().map(|item| item.id).collect();
    assert_eq!(listed[0], "lead-shop", "its lead is on top");
    listed.sort();
    let mut every: Vec<String> = on("nobody", snapshot())
        .urgent()
        .iter()
        .map(|a| a.session_id.clone())
        .chain([OWN.to_owned()])
        .collect();
    every.sort();
    assert_eq!(listed, every);
    // Folded, it says how many it hides, itself not among them.
    app.selected = Some("lead-shop".to_owned());
    key(&mut app, KeyCode::Left);
    assert_eq!(read(&app)[0], "lead-shop +5");
    key(&mut app, KeyCode::Right);
    press(&mut app, "/api");
    assert!(read(&app).iter().any(|row| row.trim() == "api-orders"));
    screen(&mut app, 100, 30);
}

#[test]
fn an_agent_is_listed_however_deep_it_is() {
    let mut machine = snapshot();
    let model = machine.agents[2].clone();
    for n in 0..14 {
        let mut agent = model.clone();
        agent.session_id = format!("deep-{n}");
        agent.name = Some(format!("deep-{n}"));
        let above = if n == 0 {
            "lead-shop".to_owned()
        } else {
            format!("deep-{}", n - 1)
        };
        agent.parent = Some(above);
        machine.agents.push(agent);
    }
    let mut app = on("deep-13", machine);
    assert_eq!(
        read(&app).iter().filter(|r| r.contains("deep-")).count(),
        14
    );
    assert!(screen(&mut app, 80, 24).contains("deep-13"));
}

#[test]
fn a_session_on_its_own_that_waits_is_above_the_trees_where_nobody_does() {
    let mut machine = big();
    let wait = |machine: &mut volee_proto::ui::Snapshot, id: &str, since: i64| {
        let mut agents = machine.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == id).unwrap();
        agent.state = Some(AgentState::NeedsInput {
            request: InputRequest::Question,
        });
        agent.since = Some(NOW - since);
    };
    wait(&mut machine, "try-ratatui", 60_000);
    let mut app = on("lead-shop", machine.clone());
    assert_eq!(read(&app)[..2], ["OWN", "  try-ratatui"]);
    app.kept.folded.insert(OWN.to_owned());
    // A heading has its whole row: what it hides is said in words.
    for (width, height) in [(80, 24), (190, 50)] {
        let shown = screen(&mut app, width, height);
        assert!(
            shown.contains("ON THEIR OWN · 2 agents, 1 waits"),
            "{shown}"
        );
    }
    assert_eq!(read(&app).iter().filter(|row| *row == "OWN +2").count(), 1);
}

#[test]
fn the_filter_changes_no_fold() {
    let mut app = on("checkout", snapshot());
    key(&mut app, KeyCode::Left);
    press(&mut app, "/checkout");
    key(&mut app, KeyCode::Enter);
    app.selected = Some("checkout".to_owned());
    for code in [KeyCode::Right, KeyCode::Left] {
        key(&mut app, code);
        assert!(app.kept.folded.contains("checkout"), "{code:?}");
    }
    app.toggle_heading();
    assert!(!app.kept.folded.contains(OWN));
}

#[test]
fn a_name_is_the_last_thing_a_narrow_screen_drops() {
    // The cards are for 60 columns and more; the overview has a line for each.
    for width in [120, 100, 80, 60, 50, 40] {
        for view in ["v", "v-", "list"] {
            if view == "v" && width < 60 {
                continue;
            }
            let mut app = on("lead-shop", big());
            if view != "list" {
                press(&mut app, view);
            }
            app.selected = Some("lead-shop".to_owned());
            let shown = screen(&mut app, width, 40);
            // The list cuts a name in its middle, and keeps its state whole.
            let mission = if view == "list" {
                "missio"
            } else {
                "mission-b"
            };
            for name in ["lead-shop", mission, "invoic", "typo-t"] {
                assert!(shown.contains(name), "{width} {view} {name}\n{shown}");
            }
            // Nothing is written over the border.
            for line in shown.lines().filter(|line| line.contains("invoic")) {
                assert!(line.ends_with('┃'), "{width} {view}: {line}");
            }
        }
    }
}

#[test]
fn all_with_three_missions_and_twelve_agents_at_the_three_sizes() {
    for (width, height) in [(190, 50), (100, 30), (80, 24)] {
        let mut app = on("lead-shop", big());
        assert!(app.uncovered(Shape::List));
        insta::assert_snapshot!(
            format!("all_big_{width}x{height}"),
            screen(&mut app, width, height)
        );
        app.selected = Some("mission-billing".to_owned());
        key(&mut app, KeyCode::Left);
        app.selected = Some("mission-search".to_owned());
        key(&mut app, KeyCode::Left);
        insta::assert_snapshot!(
            format!("all_big_folded_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
}

#[test]
fn the_tree_and_the_list_in_a_very_small_terminal() {
    for (width, height) in [(60, 24), (40, 20)] {
        for (view, name) in [("v", "tree"), ("", "list")] {
            let mut app = on("lead-shop", big());
            press(&mut app, view);
            insta::assert_snapshot!(
                format!("small_{name}_{width}x{height}"),
                screen(&mut app, width, height)
            );
        }
    }
}

/// The list moves while the button is down: the click is for what was there.
#[test]
fn a_click_is_for_what_was_under_the_button_when_it_went_down() {
    use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    let mut app = on("api-orders", snapshot());
    screen(&mut app, 190, 50);
    let (row, wanted) = app
        .hits
        .iter()
        .find(|(_, id)| id == "docs-api")
        .cloned()
        .unwrap();
    let down = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: row.x + 3,
        row: row.y,
        modifiers: KeyModifiers::NONE,
    };
    app.pressed(down);
    // Every row is somewhere else.
    for (rect, _) in &mut app.hits {
        rect.y += 1;
    }
    app.mouse(down);
    assert_eq!(app.selected.as_deref(), Some(wanted.as_str()));
    // It ended meanwhile: nothing else is chosen.
    app.selected = Some("api-orders".to_owned());
    app.pressed(down);
    app.hits.retain(|(_, id)| *id != wanted);
    app.hits.push((row, "web-checkout".to_owned()));
    app.mouse(down);
    assert_eq!(app.selected.as_deref(), Some("api-orders"));
}

#[test]
fn what_a_launch_waits_for_is_read_whole_in_the_state_column() {
    use volee_proto::prepare::{Phase, Preparation};
    for (phase, long, short) in [
        (Phase::Asks, "needs your yes", "your yes?"),
        (Phase::Failed, "did not start", "no start"),
        (Phase::Running, "preparing 32 min 5 s", "prep 32 m"),
    ] {
        let mut all = snapshot();
        for agent in &mut all.agents {
            agent.preparation = (agent.session_id == "web-checkout").then(|| Preparation {
                phase,
                since: NOW - 1_925_000,
                ..Preparation::default()
            });
        }
        let mut app = on("api-orders", all);
        for (width, height) in [(80, 24), (100, 30), (120, 30), (190, 50)] {
            let shown = screen(&mut app, width, height);
            let row = shown
                .lines()
                .rfind(|l| l.contains(&format!("{long} ")) || l.contains(&format!("{short}  ")));
            assert!(row.is_some(), "{phase:?} at {width}: {shown}");
            if width == 190 {
                assert!(shown.contains(long), "{shown}");
            }
        }
    }
}

#[test]
fn no_line_of_the_help_is_cut() {
    let mut app = on("api-orders", snapshot());
    press(&mut app, "?");
    let shown = screen(&mut app, 190, 60);
    assert!(shown.contains("free its builds, all; its setup"), "{shown}");
    let help = shown.split("EVERYWHERE").nth(1).unwrap();
    let help = help.split("esc closes").next().unwrap();
    let inside = |line: &str| {
        line.split('┃')
            .nth(2)
            .is_some_and(|text| text.contains('…'))
    };
    assert!(!help.lines().any(inside), "{shown}");
}

/// Two workers launched before 0.25.0: one under its lead, one with nobody.
fn before() -> volee_proto::ui::Snapshot {
    let mut snapshot = snapshot();
    let agents = snapshot.agents.iter();
    let one = agents.clone().find(|a| a.session_id == "docs-api").unwrap();
    let mut both = [one.clone(), one.clone()];
    for (agent, (id, parent)) in both
        .iter_mut()
        .zip([("old-under", Some("lead-shop")), ("old-alone", None)])
    {
        agent.session_id = id.to_owned();
        agent.name = Some(id.to_owned());
        agent.parent = parent.map(str::to_owned);
        agent.mission = None;
        agent.before_missions = true;
    }
    snapshot.agents.extend(both);
    snapshot
}

#[test]
fn a_worker_of_before_the_missions_has_a_heading_of_its_own() {
    let mut app = on("lead-shop", before());
    let list = read(&app);
    let at = |name: &str| list.iter().position(|row| row.contains(name)).unwrap();
    assert_eq!(
        list[at("old-under") - 1..=at("old-under")],
        ["  \u{1}before:lead-shop", "    old-under"]
    );
    assert_eq!(
        list[at("old-alone") - 1..=at("old-alone")],
        ["\u{1}before:", "  old-alone"]
    );
    assert!(at("old-alone") < at("OWN"));
    // The rail lists both, and nothing of them on their own.
    let rail = |app: &App, section| {
        let agents = app.section(section);
        let ids = agents.iter().map(|a| a.session_id.clone());
        ids.collect::<Vec<_>>()
    };
    assert_eq!(rail(&app, Section::Before), ["old-alone", "old-under"]);
    assert_eq!(rail(&app, Section::Own), ["nightly-deps", "try-ratatui"]);
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        app.selected = Some("old-under".to_owned());
        insta::assert_snapshot!(
            format!("before_{width}x{height}"),
            screen(&mut app, width, height)
        );
    }
    // Its heading folds as the other one does.
    key(&mut app, KeyCode::Left);
    assert!(app.on_a_heading());
    key(&mut app, KeyCode::Enter);
    let folded = "  \u{1}before:lead-shop +1".to_owned();
    assert!(read(&app).contains(&folded), "{:?}", read(&app));
    key(&mut app, KeyCode::Char('v'));
    assert_eq!(app.selected.as_deref(), Some("old-alone"));
    let roots = crate::tree::roots(&app);
    assert!(roots.iter().any(|a| a.session_id == "old-alone"));
}

#[test]
fn the_heading_is_not_there_when_nobody_is_under_it() {
    let mut app = on("lead-shop", snapshot());
    assert!(!read(&app).iter().any(|row| row.contains("before:")));
    assert!(!screen(&mut app, 190, 50).contains("NO MISSION"));
}

#[test]
fn a_worker_of_before_the_missions_that_waits_goes_up_as_the_others() {
    let place = |name: &str, waits: bool| {
        let mut snapshot = before();
        // Nobody else waits.
        snapshot.decisions.clear();
        for agent in &mut snapshot.agents {
            agent.finished = false;
            agent.state = Some(AgentState::Idle);
        }
        let mut agents = snapshot.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == name).unwrap();
        if waits {
            let request = InputRequest::Question;
            agent.state = Some(AgentState::NeedsInput { request });
        }
        let list = read(&on("lead-shop", snapshot));
        list.iter().position(|row| row.contains(name)).unwrap()
    };
    // Under its heading, right at the top, or right under its lead.
    assert_eq!(place("old-alone", true), 1);
    assert_eq!(place("old-under", true), 2);
    assert!(place("old-alone", false) > 2 && place("old-under", false) > 2);
}

#[test]
fn a_folded_heading_goes_with_the_lead_it_is_under() {
    let mut app = on("lead-shop", before());
    let gone = (0..300).map(|n| format!("{BEFORE}gone-{n}"));
    app.kept.folded.extend(gone);
    let kept = [
        OWN.to_owned(),
        BEFORE.to_owned(),
        format!("{BEFORE}lead-shop"),
    ];
    app.kept.folded.extend(kept.clone());
    app.prune_folds();
    let left: Vec<&String> = app.kept.folded.iter().collect();
    let mut kept: Vec<&String> = kept.iter().collect();
    kept.sort();
    assert_eq!(left, kept);
}

/// Names an agent of `machine` and says for how long its state is the same.
fn set(machine: &mut volee_proto::ui::Snapshot, id: &str, name: &str, minutes: i64) {
    let mut agents = machine.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == id).unwrap();
    agent.name = Some(name.to_owned());
    agent.since = Some(NOW - minutes * 60_000);
}

fn opinion(session: &str) -> volee_proto::questions::FeedbackCard {
    volee_proto::questions::FeedbackCard {
        id: 1,
        session_id: Some(session.to_owned()),
        asked_by: session.to_owned(),
        text: "Is this wording clear?".to_owned(),
        look: None,
        answers: Vec::new(),
        about: None,
        since: NOW - 60_000,
        lost: None,
        typed: None,
    }
}

/// What every row is right under, by the depths alone; `None` on top.
fn parents(items: &[Item]) -> BTreeMap<String, Option<String>> {
    let mut above: Vec<&Item> = Vec::new();
    let mut found = BTreeMap::new();
    for item in items {
        above.truncate(item.depth);
        assert_eq!(above.len(), item.depth, "{} hangs on nobody", item.id);
        found.insert(item.id.clone(), above.last().map(|i| i.id.clone()));
        above.push(item);
    }
    found
}

#[test]
fn no_order_takes_an_agent_away_from_its_family() {
    let mut deep = before();
    // A worker of a worker, and one whose name comes before all the others.
    let model = deep.agents[2].clone();
    for (id, parent) in [("a-helper", "web-checkout"), ("z-helper", "a-helper")] {
        let mut agent = model.clone();
        (agent.session_id, agent.name) = (id.to_owned(), Some(id.to_owned()));
        agent.parent = Some(parent.to_owned());
        deep.agents.push(agent);
    }
    for machine in [snapshot(), big(), deep] {
        let mut app = on("nobody", machine);
        let family = parents(&all(&app));
        let mut orders = Vec::new();
        for sort in Sort::ALL {
            app.kept.sort = sort;
            assert_eq!(parents(&all(&app)), family, "{sort:?}");
            orders.push(read(&app));
        }
        assert!(orders[0] != orders[1] && orders[1] != orders[2]);
        press(&mut app, "s");
        assert_eq!(app.kept.sort, Sort::Urgency, "it comes back around");
    }
}

#[test]
fn an_agent_is_as_recent_as_the_last_one_that_changed_under_it() {
    let mut app = on("nobody", snapshot());
    app.kept.sort = Sort::Latest;
    let latest = [
        "lead-shop",
        "  checkout",
        "    web-checkout",
        "    api-orders",
        "    docs-api",
        "  auth-refactor",
        "OWN",
        "  try-ratatui",
        "  nightly-deps",
    ];
    assert_eq!(read(&app), latest);
    // What it does is an event, not a change of its state.
    let mut machine = snapshot();
    for agent in &mut machine.agents {
        agent.doing = Some("Edit: another file".to_owned());
    }
    app.take(machine.clone());
    assert_eq!(read(&app), latest);
    set(&mut machine, "docs-api", "docs-api", 1);
    app.take(machine);
    assert_eq!(read(&app)[2], "    docs-api");
}

#[test]
fn by_name_the_case_does_not_count_and_nobody_goes_up() {
    let mut machine = snapshot();
    set(&mut machine, "web-checkout", "Alpha", 3);
    set(&mut machine, "docs-api", "beta", 3);
    let mut app = on("nobody", machine);
    app.kept.sort = Sort::Name;
    assert_eq!(
        read(&app),
        [
            "lead-shop",
            "  auth-refactor",
            "  checkout",
            "    web-checkout",
            "    api-orders",
            "    docs-api",
            "OWN",
            "  nightly-deps",
            "  try-ratatui",
        ]
    );
}

#[test]
fn the_one_that_waits_for_the_longest_is_first() {
    for (one, two, first) in [(4, 30, "web-checkout"), (30, 4, "docs-api")] {
        let mut machine = snapshot();
        machine.decisions.clear();
        set(&mut machine, "docs-api", "docs-api", one);
        set(&mut machine, "web-checkout", "web-checkout", two);
        for agent in &mut machine.agents {
            let request = InputRequest::Question;
            match agent.session_id.as_str() {
                "docs-api" | "web-checkout" => {
                    agent.finished = false;
                    agent.state = Some(AgentState::NeedsInput { request });
                }
                _ => agent.state = Some(AgentState::Idle),
            }
        }
        assert_eq!(read(&on("nobody", machine))[2].trim(), first);
    }
}

/// ADR 0072: after what is blocked, before what is to read.
#[test]
fn an_opinion_is_between_what_is_blocked_and_what_is_to_read() {
    let mut app = on("nobody", snapshot());
    app.opinions = vec![opinion("web-checkout")];
    let rows = read(&app);
    assert_eq!(
        rows[2..5],
        ["    api-orders", "    web-checkout", "    docs-api"]
    );
    // Its lead and its mission go up with it, as with who waits.
    let mut machine = snapshot();
    machine.opinions = vec![opinion("auth-refactor")];
    machine.decisions.clear();
    machine.agents.retain(|a| a.session_id != "api-orders");
    app.take(machine);
    assert_eq!(read(&app)[1], "  auth-refactor");
}

/// A question that the agent above has first is not one for the person: it comes after
/// what is blocked and an opinion, before what is to read.
#[test]
fn a_question_for_the_agent_above_does_not_wait_for_the_person() {
    let mut machine = snapshot();
    for agent in &mut machine.agents {
        if agent.session_id == "web-checkout" {
            agent.state = Some(AgentState::Idle);
            agent.asks_above = Some(volee_proto::ui::AsksAbove::default());
        }
    }
    let mut app = on("nobody", machine);
    let agent = app.agent("web-checkout").unwrap();
    assert_eq!(app.status(agent), crate::app::Status::AsksAbove);
    assert_eq!(app.wanted(agent), 2);
    assert_eq!(
        read(&app)[2..5],
        ["    api-orders", "    web-checkout", "    docs-api"]
    );
    app.opinions = vec![opinion("docs-api")];
    assert_eq!(
        read(&app)[2..5],
        ["    api-orders", "    docs-api", "    web-checkout"]
    );
    // Its fold counts the permission of the other one only.
    app.kept.folded.insert("checkout".to_owned());
    let rows = all(&app);
    let mission = rows.iter().find(|row| row.id == "checkout").unwrap();
    assert_eq!(
        (mission.hidden, mission.waiting, mission.opinions),
        (3, 1, 1)
    );
}

/// The list and the panel on the left say the same of who wants the person first.
#[test]
fn brothers_are_in_the_order_the_person_is_wanted() {
    for asks in ["web-checkout", "docs-api", "try-ratatui", "nightly-deps"] {
        let mut app = on("nobody", before());
        app.opinions = vec![opinion(asks)];
        let rows = all(&app);
        let above = parents(&rows);
        let mut brothers: BTreeMap<&Option<String>, Vec<u8>> = BTreeMap::new();
        for row in &rows {
            let parent = &above[&row.id];
            // What closed missions left is by mission first.
            if let Some(agent) = app.agent(&row.id)
                && parent.as_deref() != Some(CLOSED)
            {
                brothers.entry(parent).or_default().push(app.wanted(agent));
            }
        }
        for (parent, wanted) in brothers {
            assert!(wanted.is_sorted(), "{asks}, under {parent:?}: {wanted:?}");
        }
    }
}

/// The same who is above as in the tree and in the panel on the left.
#[test]
fn a_filter_keeps_those_who_stand_and_nobody_else() {
    for words in ["web", "api", "ratatui", "nobody-has-this-name"] {
        let mut app = on("nobody", snapshot());
        app.filter = words.into();
        let agents = app.snapshot.agents.iter();
        let mut stand: Vec<&str> = agents
            .filter(|a| app.stands(a))
            .map(|a| a.session_id.as_str())
            .collect();
        let rows = all(&app);
        let mut there: Vec<&str> = rows
            .iter()
            .map(|row| row.id.as_str())
            .filter(|id| app.agent(id).is_some())
            .collect();
        stand.sort_unstable();
        there.sort_unstable();
        assert_eq!(there, stand, "{words}");
        assert_eq!(rows.is_empty(), words == "nobody-has-this-name");
    }
}

#[test]
fn nothing_moves_by_itself_and_the_selection_stays_through_each_order() {
    // All alike: only a fixed order tells them apart.
    let mut machine = big();
    for agent in &mut machine.agents {
        agent.name = Some("same".to_owned());
        agent.since = Some(NOW);
        agent.state = Some(AgentState::Idle);
        agent.finished = false;
    }
    let mut app = on("receipts", machine.clone());
    for _ in Sort::ALL {
        press(&mut app, "s");
        assert_eq!(app.selected.as_deref(), Some("receipts"));
        let rows = read(&app);
        screen(&mut app, 120, 40);
        assert_eq!(read(&app), rows);
        machine.agents.reverse();
        app.now += 60_000;
        app.by_itself(|app| app.take(machine.clone()));
        assert_eq!(read(&app), rows, "{:?}", app.kept.sort);
        assert_eq!(app.selected.as_deref(), Some("receipts"));
    }
}

#[test]
fn a_fold_a_filter_and_an_order_go_together() {
    let mut app = on("mission-billing", big());
    key(&mut app, KeyCode::Left);
    for sort in Sort::ALL {
        app.kept.sort = sort;
        let rows = read(&app);
        assert!(
            rows.contains(&"  mission-billing +3".to_owned()),
            "{rows:?}"
        );
        app.filter = "shop-web".into();
        app.selected = Some("results-page".to_owned());
        let rows = read(&app);
        assert_eq!(rows[0], "lead-shop?");
        // The fold gives way to the filter: the parents are there, the others not.
        for row in ["  mission-billing?", "    receipts", "    results-page"] {
            assert!(rows.contains(&row.to_owned()), "{sort:?} {rows:?}");
        }
        assert_eq!(rows.len(), 5, "{sort:?} {rows:?}");
        press(&mut app, "s");
        assert_eq!(app.selected.as_deref(), Some("results-page"), "{sort:?}");
        app.filter.clear();
        app.selected = Some("mission-billing".to_owned());
        assert!(read(&app).contains(&"  mission-billing +3".to_owned()));
    }
}

#[test]
fn left_under_a_filter_goes_to_a_parent_never_to_a_cousin() {
    let mut machine = snapshot();
    set(&mut machine, "auth-refactor", "zz-auth", 90);
    set(&mut machine, "docs-api", "zz-docs", 3);
    // The filter moves no row: who waits is the first one without it too.
    machine.decisions.clear();
    for agent in &mut machine.agents {
        match agent.session_id.as_str() {
            "auth-refactor" => {
                let request = InputRequest::Question;
                agent.state = Some(AgentState::NeedsInput { request });
            }
            "api-orders" => agent.state = Some(AgentState::Working),
            _ => {}
        }
    }
    let mut app = on("docs-api", machine.clone());
    app.filter = "zz-".into();
    let rows = [
        "lead-shop?",
        "  auth-refactor",
        "  checkout?",
        "    docs-api",
    ];
    assert_eq!(read(&app), rows);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("docs-api"));
    // Its lead is one of those it finds: over the mission, which is not.
    set(&mut machine, "lead-shop", "zz-lead", 41);
    app.take(machine);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    key(&mut app, KeyCode::Right);
    assert_eq!(app.selected.as_deref(), Some("auth-refactor"));
}

#[test]
fn right_unfolds_then_goes_to_the_first_one_under_it() {
    let mut app = on("lead-shop", snapshot());
    key(&mut app, KeyCode::Left);
    key(&mut app, KeyCode::Right);
    assert_eq!(app.selected.as_deref(), Some("lead-shop"));
    for under in ["checkout", "api-orders", "api-orders"] {
        key(&mut app, KeyCode::Right);
        assert_eq!(app.selected.as_deref(), Some(under));
    }
    app.selected = Some(OWN.to_owned());
    key(&mut app, KeyCode::Right);
    assert_eq!(app.selected.as_deref(), Some("nightly-deps"));
}

/// What the lines of the list say, with those that say who is under whom.
fn drawn(app: &App) -> Vec<String> {
    let line = |line: Line| match line.shows {
        Shows::Row(item) => format!("{}{}", line.guide, item.id),
        Shows::Run { drone, .. } => {
            format!("{}({})", line.guide, crate::launched::name(drone))
        }
    };
    lines(app).into_iter().map(line).collect()
}

#[test]
fn what_an_agent_runs_is_under_it_until_it_is_folded() {
    let mut app = on("api-orders", snapshot());
    let shown = drawn(&app);
    assert_eq!(
        shown[..9],
        [
            "lead-shop",
            "├─checkout",
            "│ ├─api-orders",
            "│ │ ├─(cart totals)",
            "│ │ ├─(watch the build)",
            "│ │ ├─(cargo test --workspace)",
            "│ │ ╰─(gate.sh)",
            "│ ├─docs-api",
            "│ ╰─web-checkout",
        ]
    );
    // The arrows and the counts are for the agents only.
    assert_eq!(all(&app).len(), 9);
    key(&mut app, KeyCode::Left);
    let item = all(&app).into_iter().find(|i| i.id == "api-orders");
    let item = item.unwrap();
    assert_eq!((item.fold, item.hidden, item.runs), (Some(true), 0, 4));
    assert!(!drawn(&app).iter().any(|row| row.contains("gate.sh")));
    // A filter shows who it finds, and nothing of what they run.
    app.filter = "api-orders".into();
    assert_eq!(drawn(&app), ["lead-shop", "╰─checkout", "  ╰─api-orders"]);
}

#[test]
fn what_an_agent_runs_comes_after_those_under_it() {
    let mut machine = snapshot();
    let mut helper = machine.agents[3].clone();
    (helper.session_id, helper.name) = ("helper".to_owned(), Some("helper".to_owned()));
    helper.parent = Some("api-orders".to_owned());
    machine.agents.push(helper);
    let shown = drawn(&on("nobody", machine));
    let at = shown.iter().position(|row| row == "│ │ ├─helper").unwrap();
    assert_eq!(shown[at - 1], "│ ├─api-orders");
    assert_eq!(shown[at + 1], "│ │ ├─(cart totals)");
}

/// `s` has a meaning of its own in each window: it never sorts what is behind.
#[test]
fn a_window_keeps_its_own_s_over_the_list() {
    use crate::act::{Call, GUARD_MS, Mode};
    use crate::app::Effect;
    use volee_proto::prepare::{Phase, Preparation};
    let s = |app: &mut App| app.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));

    // The actions of a mission, opened from the list.
    let mut machine = crate::fixture::missions();
    let action = &mut machine.missions[0].actions[2];
    action.started_by = Some(volee_proto::work::Asker::person());
    action.agent = Some("launch-checkout-slow".to_owned());
    action.missed = Some("its session ended".to_owned());
    let mut app = on("checkout-slow", machine);
    assert_eq!(s(&mut app), None);
    assert_eq!(app.kept.sort, Sort::Latest, "on the list, it sorts");
    app.zoom.on = vec!["checkout-slow".to_owned()];
    assert_eq!(s(&mut app), None);
    assert_eq!(app.kept.sort, Sort::Name, "the zoom is on the tree only");
    press(&mut app, "v");
    app.selected = Some("checkout-slow".to_owned());
    app.now += GUARD_MS;
    assert!(app.sheet().is_some());
    press(&mut app, "j");
    let started = s(&mut app);
    assert!(
        matches!(started, Some(Effect::Call(Call::Act(_)))),
        "{started:?}"
    );
    assert_eq!(app.kept.sort, Sort::Name);

    // Its work, which covers the list.
    let mut app = on("docs-api", snapshot());
    app.act.mode = Mode::Work("docs-api".to_owned());
    assert_eq!(s(&mut app), None);
    assert_eq!(app.kept.sort, Sort::Urgency);

    // The Worktrees, and one of them read in full.
    let mut app = on("docs-api", snapshot());
    app.put_drawer(crate::drawer::Drawer::Worktrees);
    let _ = s(&mut app);
    assert_eq!(app.kept.sort, Sort::Urgency);
    app.act.mode = Mode::Entry(crate::act::lists::Entry::Tree("/w/shop-left".into()));
    let _ = s(&mut app);
    assert_eq!(app.kept.sort, Sort::Urgency);

    // The preparation of a worktree that did not go well.
    let mut machine = snapshot();
    for agent in &mut machine.agents {
        agent.preparation = (agent.session_id == "web-checkout").then(|| Preparation {
            phase: Phase::Failed,
            launch: "l1".to_owned(),
            ..Preparation::default()
        });
    }
    let mut app = on("web-checkout", machine);
    app.now += GUARD_MS;
    key(&mut app, KeyCode::Enter);
    assert!(matches!(app.act.mode, Mode::Prepare(_)));
    app.now += GUARD_MS;
    assert!(matches!(s(&mut app), Some(Effect::Prepare(_))));
    assert_eq!(app.kept.sort, Sort::Urgency);
}
