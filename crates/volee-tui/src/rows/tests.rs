use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use volee_core::state::{AgentState, InputRequest};
use volee_proto::ui::UiAgent;

use super::*;
use crate::app::View;
use crate::fixture::{NOW, big, snapshot};

fn on(selected: &str, snapshot: volee_proto::ui::Snapshot) -> App {
    let mut app = App::new("volee");
    app.now = NOW;
    app.take(snapshot);
    screen(&mut app, 190, 50);
    press(&mut app, "2");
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
    // Without room for words, in digits.
    assert!(screen(&mut app, 100, 30).contains("checkout +3"));
    let shown = screen(&mut app, 190, 50);
    assert!(shown.contains("checkout · 3 agents, 1 waits"), "{shown}");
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
    assert!(app.on_the_heading());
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
    assert!(app.on_the_heading());
    key(&mut app, KeyCode::Left);
    assert_eq!(read(&app).last().unwrap(), "OWN +2");
    key(&mut app, KeyCode::Enter);
    assert_eq!(read(&app).len(), 9);
    key(&mut app, KeyCode::Up);
    assert_eq!(app.selected.as_deref(), Some("auth-refactor"));
    key(&mut app, KeyCode::Down);
    // The other views have no such heading.
    press(&mut app, "1");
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
fn a_loop_in_the_records_does_not_hang_the_list() {
    let mut machine = snapshot();
    for (id, parent) in [("lead-shop", "checkout"), ("checkout", "lead-shop")] {
        let agent: &mut UiAgent = machine
            .agents
            .iter_mut()
            .find(|a| a.session_id == id)
            .unwrap();
        agent.parent = Some(parent.to_owned());
    }
    let mut app = on("api-orders", machine);
    press(&mut app, "/api");
    screen(&mut app, 100, 30);
}

#[test]
fn all_with_three_missions_and_twelve_agents_at_the_three_sizes() {
    for (width, height) in [(190, 50), (100, 30), (80, 24)] {
        let mut app = on("lead-shop", big());
        assert_eq!(app.view, View::All);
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
