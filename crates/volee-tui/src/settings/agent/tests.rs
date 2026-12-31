//! The window as a person uses it: what the arrows choose, what `↵` asks of
//! the daemon, and what is said of a change that waits, failed or is over.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use volee_core::state::AgentState;
use volee_proto::tune::{Change, Ends, ModeMoved};
use volee_proto::ui::Snapshot;

use super::*;
use crate::app::Status;
use crate::fixture::snapshot;
use crate::screen_tests::{app, screen};

fn key(app: &mut App, code: KeyCode) -> Option<Effect> {
    app.key(KeyEvent::new(code, KeyModifiers::NONE))
}

fn setting(field: Field, value: &str, source: Source) -> Setting {
    Setting {
        field,
        value: Some(value.to_owned()),
        source,
        fixed: None,
    }
}

fn tuning(session: &str) -> Tuning {
    Tuning {
        session_id: session.to_owned(),
        name: session.to_owned(),
        settings: vec![
            setting(Field::Model, "Opus 5.5", Source::Turn),
            setting(Field::Effort, "high", Source::Turn),
            setting(Field::PermissionMode, "auto", Source::Launch),
            setting(Field::LeadAnswers, "yes", Source::General),
        ],
        way: Way::Copy,
        context_tokens: Some(269_612),
        temporary: volee_proto::tune::Temporary::Empty,
        ..Tuning::default()
    }
}

/// The window on the selected agent, `read` from the daemon.
fn open(change: impl FnOnce(&mut Tuning)) -> (App, String) {
    let mut app = app();
    let session = app.selected.clone().unwrap();
    assert_eq!(
        app.open_agent_settings(),
        Some(Effect::Call(Call::Tuning(session.clone())))
    );
    let mut read = tuning(&session);
    change(&mut read);
    app.tuning_read(&session, Ok(read));
    (app, session)
}

fn asked(effect: Option<Effect>) -> AskParams {
    match effect {
        Some(Effect::Call(Call::Tune(params))) => *params,
        other => panic!("nothing was asked: {other:?}"),
    }
}

/// A snapshot in which `session` has this change.
fn with(session: &str, progress: Progress) -> Snapshot {
    let mut next = snapshot();
    let mut agents = next.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == session).unwrap();
    agent.change = Some(Change {
        wanted: Wanted {
            model: Some("sonnet".to_owned()),
            ..Wanted::default()
        },
        by: None,
        asked_at: 1,
        since: 2,
        progress,
        doubt: None,
        gone: false,
    });
    next
}

/// A snapshot in which `session` is at rest.
fn rests(session: &str) -> Snapshot {
    let mut next = snapshot();
    next.decisions.retain(|card| card.session_id != session);
    let mut agents = next.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == session).unwrap();
    agent.state = Some(AgentState::Idle);
    agent.drones.clear();
    next
}

/// What the daemon would do, as the daemon decides it.
#[test]
fn it_says_what_the_change_waits_for_before_the_yes() {
    let (mut app, session) = open(|_| {});
    key(&mut app, KeyCode::Right);
    let first = |app: &mut App| screen(app, 190, 50);
    assert!(first(&mut app).contains("It gets its answer"));
    let mut next = rests(&session);
    app.take(next.clone());
    assert!(first(&mut app).contains("› It stops, and"));
    let mut agents = next.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == session).unwrap();
    agent.state = Some(AgentState::Working);
    app.take(next);
    assert!(first(&mut app).contains("It ends its turn"));
}

#[test]
fn nothing_is_asked_before_enter_and_only_what_changed_is() {
    let (mut app, session) = open(|read| {
        read.ends_with_it = vec![Ends {
            id: "bg1".to_owned(),
            what: "command: npm run dev".to_owned(),
            uncertain: false,
        }];
    });
    assert_eq!(key(&mut app, KeyCode::Enter), None, "nothing is chosen");
    assert_eq!(key(&mut app, KeyCode::Right), None);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Left);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("about 270 000 tokens"), "{text}");
    assert!(text.contains("copy of its conversation"), "{text}");
    assert!(text.contains("typed in its prompt and not sent"), "{text}");
    assert!(text.contains("npm run dev"), "{text}");
    let params = asked(key(&mut app, KeyCode::Enter));
    assert_eq!(params.session_id, session);
    assert_eq!(params.seen, ["bg1"], "the yes is about what was shown");
    let only = Wanted {
        model: Some("sonnet".to_owned()),
        ..Wanted::default()
    };
    assert_eq!(params.wanted, only, "back on its effort, it is not named");
}

#[test]
fn a_mode_changed_in_the_session_is_said_before_the_yes() {
    let (mut app, _) = open(|read| {
        read.mode_moved = Some(ModeMoved {
            chosen: "auto".to_owned(),
            now: "plan".to_owned(),
        });
    });
    key(&mut app, KeyCode::Right);
    let text = screen(&mut app, 190, 50);
    assert!(text.contains("is plan today"), "{text}");
    let params = asked(key(&mut app, KeyCode::Enter));
    assert_eq!(params.wanted.permission_mode, None, "none is given");
}

#[test]
fn a_mode_that_asks_the_person_is_said_before_the_yes() {
    let (mut app, _) = open(|read| {
        read.ends_with_it.push(Ends {
            id: "bg1".to_owned(),
            what: "command: npm run dev".to_owned(),
            uncertain: false,
        });
    });
    // With another model too: the most the window has to say.
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Down);
    // From `auto`: plan, manual, acceptEdits.
    for _ in 0..3 {
        key(&mut app, KeyCode::Right);
        let shown = screen(&mut app, 80, 24);
        assert!(shown.contains(&format!("{MODE_ASKS}.")), "{shown}");
        assert!(shown.contains("npm run dev"), "{shown}");
    }
    key(&mut app, KeyCode::Right);
    let shown = screen(&mut app, 80, 24);
    assert!(!shown.contains("it may ask you"), "{shown}");
}

#[test]
fn who_answers_changes_without_touching_the_conversation() {
    let (mut app, _) = open(|_| {});
    for _ in 0..3 {
        key(&mut app, KeyCode::Down);
    }
    key(&mut app, KeyCode::Left);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("Holds at once"), "{text}");
    let params = asked(key(&mut app, KeyCode::Enter));
    assert_eq!(params.wanted.lead_answers, Some(Answers::No));
    assert!(!params.wanted.restarts());
}

#[test]
fn a_setting_that_stays_says_why() {
    let why = "it runs in a terminal, which volee does not close under you";
    let (mut app, _) = open(|read| {
        for setting in &mut read.settings[..3] {
            setting.fixed = Some(why.to_owned());
        }
    });
    key(&mut app, KeyCode::Right);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    key(&mut app, KeyCode::Right);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("not from here"), "{text}");
    assert!(text.contains("the model stays"), "{text}");
}

#[test]
fn a_refusal_is_said_in_the_window_and_what_was_chosen_stays() {
    let (mut app, session) = open(|_| {});
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Enter);
    let no = Acted {
        ok: false,
        message: "it started something since".to_owned(),
    };
    let again = app.tuned(&session, &no);
    assert_eq!(again, Some(Effect::Call(Call::Tuning(session))));
    for (width, height) in [(120, 40), (80, 24)] {
        let text = screen(&mut app, width, height);
        assert!(text.contains("it started something since"), "{text}");
    }
    assert_eq!(
        asked(key(&mut app, KeyCode::Enter)).wanted.model.as_deref(),
        Some("sonnet")
    );
}

#[test]
fn a_yes_is_asked_once_until_volee_answers() {
    let (mut app, session) = open(|_| {});
    key(&mut app, KeyCode::Right);
    assert_eq!(
        asked(key(&mut app, KeyCode::Enter)).wanted.model.as_deref(),
        Some("sonnet")
    );
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("asking volee..."), "{text}");
    for code in [KeyCode::Enter, KeyCode::Right, KeyCode::Enter] {
        assert_eq!(key(&mut app, code), None);
    }
    let no = Acted {
        ok: false,
        message: "it works".to_owned(),
    };
    app.tuned(&session, &no);
    let text = screen(&mut app, 80, 24);
    assert!(!text.contains("asking volee..."), "{text}");
    // What was chosen did not move meanwhile, and can be asked again.
    assert_eq!(
        asked(key(&mut app, KeyCode::Enter)).wanted.model.as_deref(),
        Some("sonnet")
    );
}

#[test]
fn settings_that_could_not_be_read_are_read_again_by_r() {
    let (mut app, session) = open(|_| {});
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Enter);
    let yes = Acted {
        ok: true,
        message: "it works: the change waits".to_owned(),
    };
    app.tuned(&session, &yes);
    app.tuning_read(&session, Err("no answer".to_owned()));
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("could not be read: no answer"), "{text}");
    assert!(text.contains("it works: the change waits"), "{text}");
    assert!(text.contains("r read again"), "{text}");
    assert_eq!(
        key(&mut app, KeyCode::Char('r')),
        Some(Effect::Call(Call::Tuning(session.clone())))
    );
    assert_eq!(key(&mut app, KeyCode::Char('r')), None, "on its way");
    app.tuning_read(&session, Ok(tuning(&session)));
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("today"), "{text}");
}

#[test]
fn a_change_that_waits_is_cancelled_by_x_and_nothing_else_is_chosen() {
    let (mut app, session) = open(|_| {});
    let why = "a subagent of it works".to_owned();
    let read = app.take(with(&session, Progress::Waiting { why }));
    assert_eq!(read, Some(Effect::Call(Call::Tuning(session.clone()))));
    key(&mut app, KeyCode::Right);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("a subagent of it works"), "{text}");
    assert!(text.contains("x cancel"), "{text}");
    assert_eq!(
        key(&mut app, KeyCode::Char('x')),
        Some(Effect::Call(Call::TuneCancel(session)))
    );
}

#[test]
fn a_new_yes_is_about_the_same_change_and_what_runs_now() {
    let (mut app, session) = open(|_| {});
    let why = "it started something".to_owned();
    app.take(with(&session, Progress::AskAgain { why }));
    let mut read = tuning(&session);
    read.ends_with_it = vec![Ends {
        id: "new".to_owned(),
        what: "command: cargo watch".to_owned(),
        uncertain: true,
    }];
    app.tuning_read(&session, Ok(read));
    let params = asked(key(&mut app, KeyCode::Enter));
    assert_eq!(params.seen, ["new"]);
    assert_eq!(params.wanted.model.as_deref(), Some("sonnet"));
}

#[test]
fn stopped_for_the_change_nothing_can_be_cancelled() {
    let (mut app, session) = open(|_| {});
    app.take(with(&session, Progress::Stopped));
    assert_eq!(key(&mut app, KeyCode::Char('x')), None);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("Stopped for the change"), "{text}");
}

#[test]
fn a_change_that_failed_says_whether_the_agent_runs() {
    let (mut app, session) = open(|_| {});
    let failed = |restored| Progress::Failed {
        why: "Claude Code does not know the model sonnet".to_owned(),
        restored,
    };
    app.take(with(&session, failed(true)));
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("It runs as before"), "{text}");
    app.take(with(&session, failed(false)));
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("volee resume"), "{text}");
}

#[test]
fn the_window_follows_its_agent_into_a_copy() {
    let mut app = app();
    let session = app.selected.clone().unwrap();
    let mut first = snapshot();
    let agent = |s: &mut Snapshot| s.agents.iter().position(|a| a.session_id == session);
    let at = agent(&mut first).unwrap();
    first.agents[at].launch = Some("l1".to_owned());
    app.take(first.clone());
    app.open_agent_settings();
    app.tuning_read(&session, Ok(tuning(&session)));
    // The copy runs, and the session it left is still listed, stopped.
    let mut copy = first.agents[at].clone();
    copy.session_id = "copy".to_owned();
    first.agents[at].alive = false;
    first.agents.push(copy);
    assert_eq!(
        app.take(first),
        Some(Effect::Call(Call::Tuning("copy".to_owned())))
    );
    // Until it is read, nothing of the session it left is shown nor agreed on.
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("Reading what it runs with"), "{text}");
    key(&mut app, KeyCode::Right);
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    app.tuning_read(&session, Ok(tuning(&session)));
    assert_eq!(
        key(&mut app, KeyCode::Enter),
        None,
        "late, of the other one"
    );
    app.tuning_read("copy", Ok(tuning("copy")));
    key(&mut app, KeyCode::Right);
    assert_eq!(asked(key(&mut app, KeyCode::Enter)).session_id, "copy");
}

#[test]
fn what_was_answered_goes_once_the_change_moved() {
    let (mut app, session) = open(|_| {});
    let yes = Acted {
        ok: true,
        message: "it works: the change waits".to_owned(),
    };
    app.tuned(&session, &yes);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("it works: the change waits"), "{text}");
    app.take(with(&session, Progress::Stopped));
    let text = screen(&mut app, 120, 40);
    assert!(!text.contains("it works: the change waits"), "{text}");
}

#[test]
fn tokens_read_as_a_round_number() {
    assert_eq!(thousands(912), "912");
    assert_eq!(thousands(4_051), "4 051");
    assert_eq!(thousands(269_612), "270 000");
}

#[test]
fn how_it_looks() {
    let (mut app, session) = open(|_| {});
    key(&mut app, KeyCode::Right);
    // A permission of it waits.
    insta::assert_snapshot!("agent_busy_80x24", screen(&mut app, 80, 24));
    app.take(rests(&session));
    insta::assert_snapshot!("agent_80x24", screen(&mut app, 80, 24));
    insta::assert_snapshot!("agent_120x40", screen(&mut app, 120, 40));
    insta::assert_snapshot!("agent_190x50", screen(&mut app, 190, 50));
}

#[test]
fn a_model_no_turn_said_is_the_one_its_card_says() {
    let (mut app, session) = open(|tuning| {
        tuning.settings[0] = Setting {
            field: Field::Model,
            value: None,
            source: Source::Unknown,
            fixed: None,
        };
    });
    for (model, said) in [(Some("Haiku 4.5"), "Haiku 4.5"), (None, "unknown")] {
        let mut agents = app.snapshot.agents.iter_mut();
        let agent = agents.find(|a| a.session_id == session).unwrap();
        agent.model = model.map(str::to_owned);
        let text = screen(&mut app, 120, 40);
        assert!(text.contains(said), "{text}");
        assert_eq!(text.contains("unknown"), model.is_none(), "{text}");
    }
}

#[test]
fn its_mission_is_called_as_the_person_renamed_it() {
    let (mut app, _) = open(|_| {});
    let mut next = snapshot();
    next.missions = vec![volee_proto::ui::MissionCard {
        name: "checkout".to_owned(),
        shown: Some("payments".to_owned()),
        ..Default::default()
    }];
    app.take(next);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("mission payments "), "{text}");
}

#[test]
fn the_name_its_session_has_in_claude_code_is_said() {
    let (mut app, session) = open(|_| {});
    let text = screen(&mut app, 80, 24);
    assert!(!text.contains("in Claude Code"), "{text}");
    let mut next = snapshot();
    let mut agents = next.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == session).unwrap();
    agent.session_name = Some("rhone river question".to_owned());
    app.take(next);
    let said = "called rhone river question in Claude Code";
    let text = screen(&mut app, 80, 24);
    assert!(text.contains(said), "{text}");
    app.overlay = Some(Overlay::Card);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains(said), "{text}");
}

#[test]
fn a_lost_agent_is_let_go_by_x() {
    let (mut app, session) = open(|_| {});
    app.take(with(&session, Progress::Stopped));
    assert_eq!(key(&mut app, KeyCode::Char('x')), None, "it comes back");
    let mut lost = with(&session, Progress::Stopped);
    let mut agents = lost.agents.iter_mut();
    let agent = agents.find(|a| a.session_id == session).unwrap();
    agent.change.as_mut().unwrap().doubt = Some("no answer".to_owned());
    // As the daemon shows it all along the change.
    agent.state = Some(AgentState::Launching);
    lost.decisions.retain(|card| card.session_id != session);
    app.take(lost);
    let agent = app.agent(&session).unwrap();
    assert_eq!(app.own_status(agent), Status::Waiting, "it does not start");
    let text = screen(&mut app, 80, 24);
    assert!(text.contains("x it is gone"), "{text}");
    assert_eq!(
        key(&mut app, KeyCode::Char('x')),
        Some(Effect::Call(Call::TuneCancel(session)))
    );
}

/// Before the yes: where its temporary files stay, which a copy does not get.
#[test]
fn the_window_says_what_becomes_of_its_temporary_files() {
    use volee_proto::tune::Temporary;
    let shown = |temporary: Temporary| {
        let (mut app, _) = open(|read| read.temporary = temporary);
        // Another model: the agent is stopped and started again.
        key(&mut app, KeyCode::Right);
        // Wrapped by the window: read as one line.
        let text = screen(&mut app, 120, 40);
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let holds = shown(Temporary::Holds {
        count: 3,
        folder: "/jobs/0a1b2c3d/tmp".into(),
    });
    assert!(holds.contains("(3 in /jobs/0a1b2c3d/tmp)"), "{holds}");
    let unknown = shown(Temporary::Unknown);
    assert!(unknown.contains("if it wrote some"), "{unknown}");
    assert!(!shown(Temporary::Empty).contains("temporary files"));
}

/// `S` on the tree: the window of the selected agent, with its name as its title,
/// for a lead as for a worker, and where it cannot open it says why.
#[test]
fn the_key_opens_the_window_of_the_selected_agent_and_says_why_not() {
    for (width, height) in [(200, 60), (100, 30), (80, 24)] {
        for session in ["api-orders", "lead-shop"] {
            let mut app = app();
            app.selected = Some(session.to_owned());
            let read = Effect::Call(Call::Tuning(session.to_owned()));
            assert_eq!(key(&mut app, KeyCode::Char('S')), Some(read));
            app.tuning_read(session, Ok(tuning(session)));
            let shown = screen(&mut app, width, height);
            let title = format!("╔═ {session} · settings ═");
            assert!(shown.contains(&title), "{width}x{height}\n{shown}");
            // A window of its own: no tab of volee, and no key that leads there.
            assert!(!shown.contains("settings of volee"), "{shown}");
            assert!(!shown.contains("good practice"), "{shown}");
            assert!(shown.contains("esc close"), "{shown}");
            assert!(!shown.contains("tab "), "{shown}");
            assert_eq!(key(&mut app, KeyCode::Tab), None);
            assert!(matches!(app.overlay, Some(Overlay::AgentSettings(_))));
            // The key that opened it closes it.
            assert_eq!(key(&mut app, KeyCode::Char('S')), None);
            assert!(app.overlay.is_none());
        }
    }
    // A line that is no agent: nothing opens, and the reason is said.
    let mut app = app();
    app.selected = Some(crate::app::CLOSED.to_owned());
    screen(&mut app, 200, 60);
    assert_eq!(key(&mut app, KeyCode::Char('S')), None);
    assert!(!matches!(app.overlay, Some(Overlay::AgentSettings(_))));
    let said = match &app.overlay {
        Some(Overlay::Told(report)) => report.lines.join(" "),
        _ => app.note.clone().unwrap_or_default(),
    };
    assert_eq!(said, "These missions are closed: select an agent.");
}

/// The hint is where the person looks: the card of the selected agent and its
/// panel, at 100x30 too, and after what it asks on one that waits.
#[test]
fn the_selected_agent_says_the_key_of_its_settings() {
    for (width, height) in [(200, 60), (100, 30)] {
        let mut app = app();
        app.selected = Some("lead-shop".to_owned());
        let shown = screen(&mut app, width, height);
        let card = shown.lines().find(|line| line.contains("+ zoom"));
        let card = card.unwrap_or_else(|| panic!("{width}x{height}\n{shown}"));
        assert!(card.contains("+ zoom · S settings"), "{card}");
        let panel = shown.lines().find(|line| line.starts_with("╰ "));
        let panel = panel.unwrap_or_else(|| panic!("{width}x{height}\n{shown}"));
        assert!(panel.contains("↵ open  S settings"), "{panel}");
    }
}

/// The window on the coordinator of the mission `checkout`, which is open.
fn on_a_coordinator() -> App {
    let mut app = app();
    let mut next = snapshot();
    next.missions = vec![volee_proto::ui::MissionCard {
        name: "checkout".to_owned(),
        ..Default::default()
    }];
    app.take(next);
    app.selected = Some("checkout".to_owned());
    assert_eq!(
        app.open_agent_settings(),
        Some(Effect::Call(Call::Tuning("checkout".to_owned())))
    );
    app.tuning_read("checkout", Ok(tuning("checkout")));
    app
}

fn at(app: &App) -> (bool, usize) {
    match &app.overlay {
        Some(Overlay::AgentSettings(window)) if window.on_name => (true, 0),
        Some(Overlay::AgentSettings(window)) => (false, window.at),
        other => panic!("the window is closed: {other:?}"),
    }
}

#[test]
fn a_coordinator_has_a_line_for_the_name_of_its_mission() {
    let mut app = on_a_coordinator();
    // It opens on the model, as it does for everybody.
    assert_eq!(at(&app), (false, 0));
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("↵ another name"), "{text}");
    // The line is above the settings, and the arrows go around through it.
    key(&mut app, KeyCode::Up);
    assert_eq!(at(&app), (true, 0));
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("▸ name"), "{text}");
    assert!(text.contains("↑↓ line   ↵ another name"), "{text}");
    assert!(text.contains("what you and the commands call"), "{text}");
    key(&mut app, KeyCode::Up);
    assert_eq!(at(&app), (false, Field::ALL.len() - 1));
    key(&mut app, KeyCode::Down);
    assert_eq!(at(&app), (true, 0));
    // Nothing to choose there: it says the key.
    assert_eq!(key(&mut app, KeyCode::Right), None);
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("↵ gives it another name."), "{text}");
    assert_eq!(at(&app), (true, 0));
    key(&mut app, KeyCode::Down);
    assert_eq!(at(&app), (false, 0));
}

#[test]
fn enter_on_the_name_opens_the_field_of_another_name() {
    let mut app = on_a_coordinator();
    key(&mut app, KeyCode::Up);
    // Nothing is asked of the daemon yet: the field is the one of `space a n`.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(app.overlay.is_none());
    match &app.act.mode {
        crate::act::Mode::Ask(ask) => assert_eq!(ask.mission, "checkout"),
        other => panic!("no field: {other:?}"),
    }
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("another name for checkout"), "{text}");
}

#[test]
fn who_coordinates_no_open_mission_has_no_line_for_a_name() {
    // A worker of the mission: `space a n` names it, its settings do not.
    let (mut app, _) = open(|_| {});
    let text = screen(&mut app, 120, 40);
    assert!(!text.contains("another name"), "{text}");
    key(&mut app, KeyCode::Up);
    assert_eq!(at(&app), (false, Field::ALL.len() - 1));
    // The coordinator of a mission that was closed meanwhile.
    let mut app = on_a_coordinator();
    key(&mut app, KeyCode::Up);
    app.take(snapshot());
    assert!(!screen(&mut app, 120, 40).contains("another name"));
    key(&mut app, KeyCode::Down);
    assert_eq!(at(&app), (false, 1));
}

#[test]
fn how_the_name_of_a_mission_looks() {
    let mut app = on_a_coordinator();
    key(&mut app, KeyCode::Up);
    insta::assert_snapshot!("agent_name_80x24", screen(&mut app, 80, 24));
    insta::assert_snapshot!("agent_name_190x50", screen(&mut app, 190, 50));
}

#[test]
fn a_lead_has_a_line_for_its_own_name() {
    let mut app = app();
    app.selected = Some("lead-shop".to_owned());
    assert_eq!(
        app.open_agent_settings(),
        Some(Effect::Call(Call::Tuning("lead-shop".to_owned())))
    );
    app.tuning_read("lead-shop", Ok(tuning("lead-shop")));
    assert_eq!(at(&app), (false, 0));
    key(&mut app, KeyCode::Up);
    assert_eq!(at(&app), (true, 0));
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("▸ name"), "{text}");
    assert!(text.contains("↵ another name"), "{text}");
    assert!(
        text.contains("what you and the commands call it. The old one still finds it."),
        "{text}"
    );
    insta::assert_snapshot!("agent_lead_name_80x24", screen(&mut app, 80, 24));
    // The field is the one of `space a n` on a lead.
    assert_eq!(key(&mut app, KeyCode::Enter), None);
    assert!(app.overlay.is_none());
    match &app.act.mode {
        crate::act::Mode::Ask(ask) => assert_eq!(ask.mission, "lead-shop"),
        other => panic!("no field: {other:?}"),
    }
    let text = screen(&mut app, 120, 40);
    assert!(text.contains("another name for lead-shop"), "{text}");
    assert!(text.contains("The old name still finds it."), "{text}");
}
