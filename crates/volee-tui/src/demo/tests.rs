//! The demo answers its keys, and asks nothing of anybody.

use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;

use super::app;
use crate::act::{GUARD_MS, Mode};
use crate::app::{App, Effect, Overlay};
use crate::draw::draw;
use crate::drawer::Shape;
use crate::fixture::NOW;
use crate::messages::{READ_MS, UNDO_MS};

fn screen(app: &mut App, width: u16, height: u16) -> String {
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

fn demo() -> App {
    let mut demo = app("volee", NOW);
    // Animations move with the clock: the snapshots are of a still screen.
    demo.act.settings.animations = false;
    screen(&mut demo, 100, 30);
    demo
}

/// A key pressed once what is under the cursor may be decided.
fn press(demo: &mut App, code: KeyCode) -> Option<Effect> {
    demo.now += GUARD_MS;
    let effect = demo.key(KeyEvent::new(code, KeyModifiers::NONE));
    screen(demo, 100, 30);
    effect
}

fn keys(demo: &mut App, typed: &str) {
    for c in typed.chars() {
        assert_eq!(
            press(demo, KeyCode::Char(c)),
            None,
            "nothing leaves the demo"
        );
    }
}

/// Sends what is chosen, and lets the time of the answer come.
fn answers(demo: &mut App) {
    assert_eq!(press(demo, KeyCode::Enter), None, "nothing leaves the demo");
    demo.now += UNDO_MS;
    let due = demo.answer_due();
    assert_eq!(demo.played(due), None, "nothing leaves the demo");
}

fn told(demo: &App) -> String {
    match &demo.overlay {
        Some(Overlay::Told(report)) => report.lines.join("\n"),
        other => panic!("no window says anything: {other:?}"),
    }
}

#[test]
fn the_demo_at_the_three_sizes() {
    for (width, height) in [(190, 50), (100, 30), (80, 24)] {
        let mut demo = demo();
        insta::assert_snapshot!(
            format!("demo_{width}x{height}"),
            screen(&mut demo, width, height)
        );
    }
}

#[test]
fn it_opens_on_the_tree_and_on_the_permission() {
    let demo = demo();
    assert!(demo.uncovered(Shape::Tree));
    assert_eq!(demo.selected.as_deref(), Some("refunds-api"));
}

/// The Worktrees say what the Tree says: `refunds` has two workers.
#[test]
fn the_worktrees_of_the_mission_are_under_it() {
    let mut demo = demo();
    keys(&mut demo, "W");
    let shown = screen(&mut demo, 190, 50);
    let at = |word: &str| {
        shown
            .find(word)
            .unwrap_or_else(|| panic!("{word}: {shown}"))
    };
    assert!(at("▾ docs-fix") < at("▾ refunds"));
    let groups = demo.tree_groups();
    let of = |name: &str| {
        let (_, rows, _) = groups
            .iter()
            .find(|(group, ..)| format!("{group:?}").contains(name))
            .unwrap_or_else(|| panic!("{name}: {groups:?}"));
        rows.iter()
            .map(|at| crate::act::trees::name_of(&demo.act.worktrees.rows[*at]))
            .collect::<Vec<_>>()
    };
    assert_eq!(of("refunds"), ["refunds-api", "refunds-web"]);
    assert_eq!(of("docs-fix"), ["docs-fix"]);
}

#[test]
fn a_permission_is_allowed_and_the_agent_works_on() {
    let mut demo = demo();
    keys(&mut demo, "o");
    screen(&mut demo, 100, 30);
    demo.now += READ_MS;
    keys(&mut demo, "1");
    answers(&mut demo);
    assert!(demo.decision("refunds-api").is_none());
    // Nothing is asked any more: no panel, and its card says what it does.
    assert!(!screen(&mut demo, 100, 30).contains("Bash: make migrate"));
    keys(&mut demo, "o");
    assert!(screen(&mut demo, 100, 30).contains("Bash: make migrate"));
    press(&mut demo, KeyCode::Esc);
    keys(&mut demo, "J");
    assert!(screen(&mut demo, 100, 30).contains("Allowed: Bash: make migrate"));
}

/// Its Journal says what a real one can, and "you" only of what the person did.
#[test]
fn the_journal_has_only_kinds_the_daemon_writes() {
    const YOURS: [&str; 5] = ["allow", "deny", "answer", "merge", "fix"];
    let journal = &demo().demo.expect("a demo").journal;
    assert_ne!(journal.len(), 0);
    for line in journal {
        assert!(YOURS.contains(&line.kind.as_str()), "{line:?}");
    }
}

#[test]
fn a_question_is_answered() {
    let mut demo = demo();
    demo.selected = Some("search-spike".to_owned());
    keys(&mut demo, "o");
    demo.now += READ_MS;
    keys(&mut demo, "1");
    answers(&mut demo);
    assert!(
        demo.decision("search-spike").is_none(),
        "{:?}",
        demo.act.mode
    );
}

#[test]
fn finished_work_is_read_reviewed_and_merged() {
    let mut demo = demo();
    demo.selected = Some("docs-fix".to_owned());
    keys(&mut demo, "o");
    assert!(screen(&mut demo, 190, 50).contains("The link checker ran and passed"));
    keys(&mut demo, "r");
    assert!(screen(&mut demo, 190, 50).contains("points at the page"));
    keys(&mut demo, "my");
    assert!(told(&demo).contains("Merged docs-fix into main."));
    let docs = demo.agent("docs-fix").expect("still there");
    assert!(!docs.finished);
    assert!(matches!(demo.act.mode, Mode::Work(_)));
}

#[test]
fn a_new_worker_appears_and_nothing_is_started() {
    let mut demo = demo();
    keys(&mut demo, " aw");
    keys(&mut demo, "empty-state");
    press(&mut demo, KeyCode::Tab);
    keys(&mut demo, "show something");
    assert_eq!(press(&mut demo, KeyCode::Enter), None);
    assert!(told(&demo).contains("Nothing was started"));
    assert!(demo.agent("empty-state").is_some());
}

#[test]
fn the_views_and_their_actions_stay_inside() {
    let mut demo = demo();
    keys(&mut demo, "W");
    assert!(screen(&mut demo, 100, 30).contains("1 can go"));
    keys(&mut demo, "C");
    assert!(screen(&mut demo, 100, 30).contains("old-links"));
    keys(&mut demo, "y");
    assert!(!screen(&mut demo, 100, 30).contains("can go"));
    keys(&mut demo, "J");
    press(&mut demo, KeyCode::Esc);
    press(&mut demo, KeyCode::Enter);
    assert!(demo.live.is_none(), "no pane is opened");
    assert!(told(&demo).contains("agent's own screen"));
    assert!(told(&demo).contains("i writes to it, ctrl+q stops writing"));
    press(&mut demo, KeyCode::Esc);
    keys(&mut demo, "p");
    assert!(told(&demo).contains("agent's own screen"));
}

#[test]
fn an_agent_is_ended_once_confirmed() {
    let mut demo = demo();
    keys(&mut demo, " ak");
    assert!(demo.agent("refunds-api").is_some_and(|a| a.alive));
    keys(&mut demo, "y");
    assert!(told(&demo).contains("worktree and branch stay"));
    assert!(demo.agent("refunds-api").is_some_and(|a| !a.alive));
    assert!(demo.decision("refunds-api").is_none());
}

#[test]
fn q_leaves() {
    let mut demo = demo();
    assert_eq!(press(&mut demo, KeyCode::Char('q')), Some(Effect::Quit));
}

#[test]
fn what_prepares_an_invented_project_is_shown() {
    let mut demo = demo();
    keys(&mut demo, "Wp");
    let shown = screen(&mut demo, 190, 50);
    assert!(shown.contains("bun install --frozen-lockfile"), "{shown}");
    keys(&mut demo, "y");
    let shown = screen(&mut demo, 190, 50);
    assert!(shown.contains("demo: nothing runs"), "{shown}");
}

#[test]
fn every_message_of_the_film_opens() {
    let shift = i64::from(super::film::film(NOW).shifts[0]);
    let clock = |at: i64| {
        let minutes = (at / 1_000 + shift).rem_euclid(86_400) / 60;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    };
    let mut demo = demo();
    let said = super::scene::between(NOW).messages.into_iter();
    let said = said.chain(super::film::messages(NOW));
    let ids: Vec<String> = said.map(|m| m.id).collect();
    let film = super::film::film(NOW).film.moments;
    let mut opened = 0;
    keys(&mut demo, "b");
    for moment in film {
        if let volee_proto::film::What::Message { id, .. } = moment.what {
            assert!(ids.contains(&id));
            demo.played(Some(Effect::Call(crate::act::Call::Message(id.clone()))));
            let Mode::Message { when, .. } = &demo.act.mode else {
                panic!("{id} does not open");
            };
            if id == "n3" {
                assert!(when.ends_with(&clock(moment.at)), "{when}");
            }
            demo.act.mode = Mode::None;
            opened += 1;
        }
    }
    assert!(opened > 3);
}

#[test]
fn what_an_agent_proposes_is_started_from_the_end_of_an_action() {
    let mut demo = demo();
    demo.selected = Some("slow-cart".to_owned());
    keys(&mut demo, "o");
    let shown = screen(&mut demo, 190, 50);
    assert!(shown.contains("41 requests for 40 lines"), "{shown}");
    assert!(shown.contains("new agent · haiku low"), "{shown}");
    keys(&mut demo, "1");
    assert_eq!(press(&mut demo, KeyCode::Enter), None);
    let cart = demo.agent("slow-cart").expect("still there");
    assert_eq!(cart.action, Some(2));
    // Its mission is its actions.
    keys(&mut demo, "+");
    let shown = screen(&mut demo, 190, 50);
    assert!(
        shown.contains("● 2  Ask for the products in one request"),
        "{shown}"
    );
    keys(&mut demo, "a");
    keys(&mut demo, "add a test");
    press(&mut demo, KeyCode::Enter);
    let shown = screen(&mut demo, 190, 50);
    assert!(shown.contains("○ 5  add a test"), "{shown}");
}

#[test]
fn a_version_is_released_once_confirmed() {
    let mut demo = demo();
    demo.selected = Some("web-1.4.1".to_owned());
    keys(&mut demo, "+");
    let shown = screen(&mut demo, 190, 50);
    assert!(shown.contains("web 1.4.1 · ready · 2 fixes"), "{shown}");
    keys(&mut demo, "V");
    press(&mut demo, KeyCode::Down);
    press(&mut demo, KeyCode::Enter);
    keys(&mut demo, "y");
    let version = demo.agent("web-1.4.1").expect("still there");
    assert_eq!(version.action, Some(3));
}

#[test]
fn a_long_result_is_told_on_two_lines_in_the_zoom() {
    let mut demo = demo();
    demo.selected = Some("slow-cart".to_owned());
    keys(&mut demo, "+");
    for (width, height) in [(80, 24), (100, 30), (190, 50)] {
        let shown = screen(&mut demo, width, height);
        assert!(shown.contains("The cart asks for each product"), "{shown}");
        assert!(shown.contains("lines."), "{shown}");
        assert!(!shown.contains("\\u{"), "{shown}");
    }
}

#[test]
fn a_mission_prepares_a_version_of_its_repository() {
    let mut demo = demo();
    demo.selected = Some("slow-cart".to_owned());
    keys(&mut demo, "+V2.0.0");
    press(&mut demo, KeyCode::Enter);
    let shown = screen(&mut demo, 190, 50);
    assert!(shown.contains("web 2.0.0"), "{shown}");
}

#[test]
fn a_mission_that_was_read_and_whose_agent_ended_is_to_close() {
    let mut demo = demo();
    demo.selected = Some("slow-cart".to_owned());
    keys(&mut demo, "o");
    press(&mut demo, KeyCode::Esc);
    keys(&mut demo, " aky");
    press(&mut demo, KeyCode::Esc);
    demo.now += 10_000;
    assert_eq!(demo.over(), ["slow-cart"]);
    demo.selected = Some("slow-cart".to_owned());
    keys(&mut demo, " az");
    let shown = screen(&mut demo, 100, 30);
    assert!(shown.contains("3 proposed, never chosen"), "{shown}");
    assert!(shown.contains("y yes"), "{shown}");
    demo.now += 10_000;
    keys(&mut demo, "y");
    assert_eq!(demo.over(), Vec::<String>::new());
}

#[test]
fn the_settings_of_an_invented_agent_change_on_screen() {
    let mut demo = demo();
    let session = demo.selected.clone().unwrap();
    let before = demo.agent(&session).unwrap().model.clone();
    keys(&mut demo, ",");
    press(&mut demo, KeyCode::Tab);
    let shown = screen(&mut demo, 120, 40);
    assert!(shown.contains("THE PRACTICES"), "{shown}");
    press(&mut demo, KeyCode::Esc);
    keys(&mut demo, "S");
    let shown = screen(&mut demo, 120, 40);
    assert!(shown.contains("permissions"), "{shown}");
    press(&mut demo, KeyCode::Right);
    press(&mut demo, KeyCode::Enter);
    // A permission of it waits: so does the change, until it is let go.
    assert_eq!(demo.agent(&session).unwrap().model, before);
    let shown = screen(&mut demo, 120, 40);
    assert!(shown.contains("it waits for an answer"), "{shown}");
    keys(&mut demo, "x");
    assert_eq!(demo.agent(&session).unwrap().change, None);
    let mut rests = demo.snapshot.clone();
    rests.decisions.retain(|card| card.session_id != session);
    let agent = rests.agents.iter_mut().find(|a| a.session_id == session);
    let agent = agent.unwrap();
    agent.state = Some(volee_core::state::AgentState::Idle);
    agent.drones.clear();
    demo.take(rests);
    press(&mut demo, KeyCode::Right);
    press(&mut demo, KeyCode::Enter);
    let agent = demo.agent(&session).unwrap();
    assert_ne!(agent.model, before);
    let shown = screen(&mut demo, 120, 40);
    assert!(shown.contains("It is back"), "{shown}");
}

#[test]
fn a_word_typed_after_i_neither_acts_nor_leaves_the_demo() {
    let mut demo = demo();
    demo.selected = Some("docs-fix".to_owned());
    assert_eq!(press(&mut demo, KeyCode::Char('i')), None);
    let shown = told(&demo);
    for c in "quit, no y d m".chars() {
        demo.now += 100;
        let effect = demo.key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        assert_eq!(effect, None, "{c}");
        assert_eq!(told(&demo), shown, "{c}");
    }
    assert_eq!(demo.act.mode, Mode::None);
}

#[test]
fn the_lead_of_the_demo_is_given_another_name_and_keeps_the_first() {
    use volee_proto::ui::Place;
    let mut machine = demo().snapshot.clone();
    let lead = machine.agents.iter().find(|a| a.place == Place::Lead);
    let lead = lead.expect("the demo has a lead");
    let (session, first) = (lead.session_id.clone(), lead.name.clone().unwrap());
    let ask = |name: &str| volee_proto::work::LeadRenameParams {
        session_id: session.clone(),
        name: name.to_owned(),
        by: None,
    };
    let said = super::work::rename_lead(&mut machine, &ask("tower"));
    assert!(said.ok, "{}", said.message);
    assert_eq!(said.message, format!("renamed from {first} to tower"));
    let lead = |machine: &volee_proto::ui::Snapshot| {
        let mut agents = machine.agents.iter();
        agents.find(|a| a.session_id == session).cloned().unwrap()
    };
    assert_eq!(lead(&machine).called(), Some("tower"));
    assert_eq!(lead(&machine).name.as_deref(), Some(first.as_str()));
    assert!(lead(&machine).is_called(&first));
    // What cannot be a name is refused, and nothing moves.
    assert!(!super::work::rename_lead(&mut machine, &ask("two words")).ok);
    assert_eq!(lead(&machine).called(), Some("tower"));
    // Its first name, typed again, takes the other one away: it still means it.
    assert!(super::work::rename_lead(&mut machine, &ask(&first)).ok);
    assert_eq!(lead(&machine).shown, None);
    assert_eq!(lead(&machine).before, ["tower"]);
    // Somebody that is no lead is not named this way.
    let other = machine.agents.iter().find(|a| a.place != Place::Lead);
    let other = volee_proto::work::LeadRenameParams {
        session_id: other.unwrap().session_id.clone(),
        name: "tower-2".to_owned(),
        by: None,
    };
    assert!(!super::work::rename_lead(&mut machine, &other).ok);
}
