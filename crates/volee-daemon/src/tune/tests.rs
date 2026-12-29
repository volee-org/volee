use volee_proto::ui::{DecisionCard, Drone, Ended, MissionCard};

use volee_core::state::AgentState;

use super::*;
use crate::digest::Said;

/// A lead, a coordinator under it, and a worker under that one, at rest.
fn scene() -> Snapshot {
    let agent = |id: &str, place, parent: Option<&str>| UiAgent {
        session_id: id.to_owned(),
        name: Some(id.to_owned()),
        place,
        parent: parent.map(str::to_owned),
        state: Some(AgentState::Idle),
        background: true,
        alive: true,
        ..UiAgent::default()
    };
    Snapshot {
        agents: vec![
            agent("lead", Place::Lead, None),
            agent("coord", Place::Mission, Some("lead")),
            agent("worker", Place::Worker, Some("coord")),
            agent("alone", Place::Own, None),
        ],
        ..Snapshot::default()
    }
}

fn worker(snapshot: &mut Snapshot) -> &mut UiAgent {
    snapshot
        .agents
        .iter_mut()
        .find(|a| a.session_id == "worker")
        .unwrap()
}

fn model() -> Wanted {
    Wanted {
        model: Some("sonnet".to_owned()),
        ..Wanted::default()
    }
}

fn agreed(seen: &[String]) -> Agreed<'_> {
    Agreed {
        session: "worker",
        seen,
        asks_again: false,
        missing_ms: 0,
        claimed: false,
    }
}

fn runs(id: &str, source: DroneSource) -> Drone {
    Drone {
        id: id.to_owned(),
        kind: "bash".to_owned(),
        task: Some("npm run dev".to_owned()),
        source,
        started_at: 1,
        ..Drone::default()
    }
}

#[test]
fn only_the_person_and_the_lead_above_change_an_agent() {
    let snapshot = scene();
    let may = |who: &str, of: &str| {
        may_change(&snapshot, &Caller::Agent(who.to_owned()), of, &model()).is_ok()
    };
    assert!(may_change(&snapshot, &Caller::Person, "worker", &model()).is_ok());
    assert!(may("lead", "worker") && may("lead", "coord"));
    assert!(!may("lead", "lead") && !may("worker", "worker"));
    assert!(!may("coord", "worker"), "a coordinator is not a lead");
    assert!(!may("lead", "alone"), "not under it");
    assert!(!may("nobody", "worker"));
}

#[test]
fn a_lead_widens_no_right() {
    let snapshot = scene();
    let lead = Caller::Agent("lead".to_owned());
    for wanted in [
        Wanted {
            permission_mode: Some("auto".to_owned()),
            ..model()
        },
        Wanted {
            lead_answers: Some(volee_proto::tune::Answers::Yes),
            ..Wanted::default()
        },
    ] {
        assert!(may_change(&snapshot, &lead, "worker", &wanted).is_err());
        assert!(may_change(&snapshot, &Caller::Person, "worker", &wanted).is_ok());
    }
}

#[test]
fn only_what_claude_code_takes_is_asked() {
    let model = |name: &str| Wanted {
        model: Some(name.to_owned()),
        ..Wanted::default()
    };
    assert!(valid(&model("opus"), &[]).is_ok());
    assert!(valid(&model("opus[1m]"), &[]).is_ok());
    assert!(valid(&model("claude-opus-9"), &[]).is_err());
    assert!(valid(&model("claude-opus-9"), &["claude-opus-9".to_owned()]).is_ok());
    assert!(valid(&Wanted::default(), &[]).is_err());
    let mode = Wanted {
        permission_mode: Some("bypassPermissions".to_owned()),
        ..Wanted::default()
    };
    assert!(valid(&mode, &[]).is_err());
}

#[test]
fn what_cannot_be_changed_says_why() {
    let mut snapshot = scene();
    let record = LaunchRecord::default();
    let why =
        |snapshot: &Snapshot, record, field| fixed(snapshot, &snapshot.agents[2], record, field);
    assert_eq!(why(&snapshot, Some(&record), Field::Model), None);
    assert!(
        why(&snapshot, None, Field::Model)
            .unwrap()
            .contains("did not launch")
    );
    assert_eq!(why(&snapshot, None, Field::LeadAnswers), None);
    // Its name and its folder are those of a launch: that is no proof.
    worker(&mut snapshot).may_be = Some(volee_proto::ui::MayBe {
        launch: "l1".to_owned(),
        place: Place::Worker,
        mission: Some("cart".to_owned()),
        went_from: None,
        others: Vec::new(),
    });
    let unproven = why(&snapshot, None, Field::Model).unwrap();
    assert!(
        unproven.contains("the worker of cart") && unproven.contains("with L"),
        "{unproven}"
    );
    worker(&mut snapshot).may_be = None;
    worker(&mut snapshot).background = false;
    let terminal = why(&snapshot, Some(&record), Field::Effort).unwrap();
    assert!(terminal.contains("terminal"), "{terminal}");
    // It has no session yet: what is said of it now would be lost with its card.
    worker(&mut snapshot).preparation = Some(volee_proto::prepare::Preparation::default());
    for field in [Field::Model, Field::LeadAnswers] {
        let unstarted = why(&snapshot, Some(&record), field).unwrap();
        assert!(unstarted.starts_with("it is being prepared"), "{unstarted}");
    }
    let lead = fixed(&snapshot, &snapshot.agents[0], None, Field::LeadAnswers);
    assert!(lead.unwrap().contains("it is a lead"));
}

#[test]
fn only_a_launch_written_without_a_worktree_keeps_its_session() {
    let written = |in_worktree| LaunchRecord {
        in_worktree,
        ..LaunchRecord::default()
    };
    let empty = Temporary::Empty;
    assert_eq!(way(&written(Some(false)), &empty), Way::Same);
    assert_eq!(way(&written(Some(true)), &empty), Way::Copy);
    assert_eq!(way(&written(None), &empty), Way::Copy, "in doubt, a copy");
}

/// Taking a session out of Claude Code's list removes its temporary files with it.
#[test]
fn a_session_that_may_hold_temporary_files_goes_on_in_a_copy() {
    let launched_without_a_worktree = LaunchRecord {
        in_worktree: Some(false),
        ..LaunchRecord::default()
    };
    let holds = Temporary::Holds {
        count: 1,
        folder: "/jobs/0a1b2c3d/tmp".into(),
    };
    for temporary in [holds, Temporary::Unknown] {
        let way = way(&launched_without_a_worktree, &temporary);
        assert_eq!(way, Way::Copy, "{temporary:?}");
        // And the one who asks is told before their yes, without a name of a file.
        let said = temporary.said(way).unwrap();
        assert!(said.contains("stay") && said.contains("copy"), "{said}");
    }
    assert_eq!(Temporary::Empty.said(Way::Same), None);
}

#[test]
fn a_change_waits_until_nothing_is_pending() {
    let mut snapshot = scene();
    assert_eq!(next(&snapshot, agreed(&[])), Next::Go);

    worker(&mut snapshot).state = Some(AgentState::Failed);
    let after_a_failure = next(&snapshot, agreed(&[]));
    assert_eq!(after_a_failure, Next::Go, "its turn is over");

    worker(&mut snapshot).state = Some(AgentState::Working);
    assert!(matches!(next(&snapshot, agreed(&[])), Next::Wait(_)));

    // A question in its terminal has no card here.
    let request = volee_core::state::InputRequest::Permission { tool: None };
    worker(&mut snapshot).state = Some(AgentState::NeedsInput { request });
    let why = Busy::Answer.why().to_owned();
    assert_eq!(next(&snapshot, agreed(&[])), Next::Wait(why));

    worker(&mut snapshot).state = Some(AgentState::Idle);
    worker(&mut snapshot).drones = vec![runs("sub", DroneSource::Subagent)];
    assert!(matches!(next(&snapshot, agreed(&[])), Next::Wait(_)));

    worker(&mut snapshot).drones.clear();
    snapshot.decisions.push(DecisionCard {
        id: "d".to_owned(),
        kind: volee_proto::ui::DecisionKind::Permission,
        session_id: "worker".to_owned(),
        tool_name: "Bash".to_owned(),
        summary: String::new(),
        tool_input: serde_json::Value::Null,
        suggestions: Vec::new(),
        questions: serde_json::Value::Null,
        created_at: 1,
        expires_at: 2,
        asked_by: None,
    });
    assert!(matches!(next(&snapshot, agreed(&[])), Next::Wait(_)));

    snapshot.decisions.clear();
    let claimed = Agreed {
        claimed: true,
        ..agreed(&[])
    };
    assert!(matches!(next(&snapshot, claimed), Next::Wait(_)));
}

#[test]
fn a_program_that_was_shown_holds_nothing_and_a_new_one_asks_again() {
    let mut snapshot = scene();
    worker(&mut snapshot).drones = vec![runs("7", DroneSource::Command)];
    assert_eq!(next(&snapshot, agreed(&["7".to_owned()])), Next::Go);
    let Next::AskAgain(why) = next(&snapshot, agreed(&[])) else {
        panic!("a program nobody was shown");
    };
    assert!(why.contains("npm run dev"), "{why}");
}

#[test]
fn what_nothing_proves_its_own_is_said_apart() {
    let mut agent = scene().agents.remove(2);
    let marked = Drone {
        uncertain: true,
        ..runs("8", DroneSource::Program)
    };
    agent.drones = vec![marked, runs("7", DroneSource::Command)];
    let all = ends_with(&agent);
    let said: Vec<String> = Ends::sorted(&all).map(Ends::said).collect();
    assert_eq!(
        said,
        [
            "Ends with it: bash: npm run dev",
            "Not sure that it is its own, may end with it: bash: npm run dev"
        ]
    );
}

#[test]
fn a_lead_restarts_no_agent_whose_mode_the_person_changed() {
    let moved = ModeMoved {
        chosen: "auto".to_owned(),
        now: "plan".to_owned(),
    };
    let why = person_says(true, Some(&moved)).unwrap();
    assert!(why.contains("plan") && why.contains("auto"), "{why}");
    assert_eq!(person_says(true, None), None);
    assert_eq!(person_says(false, Some(&moved)), None, "they saw it");
}

#[test]
fn a_session_shown_in_a_terminal_is_known_by_the_command() {
    let session = "e35d1e2e-0000-4000-8000-000000000000";
    let open = |command: &str| is_open([command].into_iter(), session);
    assert!(open("claude attach e35d1e2e"));
    assert!(open(
        "/opt/bin/claude attach e35d1e2e-0000-4000-8000-000000000000"
    ));
    assert!(!open("claude attach 28ea197e") && !open("claude attach"));
    assert!(!open("claude --bg --resume e35d1e2e"));
}

#[test]
fn a_change_is_dropped_with_its_agent_or_its_mission() {
    let dropped = |snapshot: &Snapshot| matches!(next(snapshot, agreed(&[])), Next::Drop(_));

    let mut ended = scene();
    worker(&mut ended).ended = Some(Ended::ByThePerson);
    assert!(dropped(&ended));

    let mut stopped = scene();
    worker(&mut stopped).alive = false;
    assert!(dropped(&stopped));

    let mut closed = scene();
    worker(&mut closed).mission = Some("m".to_owned());
    closed.missions.push(MissionCard {
        name: "m".to_owned(),
        closed_on: Some("2026-12-27".to_owned()),
        ..MissionCard::default()
    });
    assert!(dropped(&closed));

    let gone = Snapshot::default();
    assert!(!dropped(&gone), "one listing can miss it");
    let long = Agreed {
        missing_ms: GONE_MS + 1,
        ..agreed(&[])
    };
    assert!(matches!(next(&gone, long), Next::Drop(_)));
}

#[test]
fn an_agent_launches_none_with_a_mode_nor_answers() {
    let agent = Caller::Agent("lead".to_owned());
    let plain = LaunchRecord::default();
    let mode = LaunchRecord {
        permission_mode: Some("auto".to_owned()),
        ..plain.clone()
    };
    let answers = LaunchRecord {
        lead_answers: Some(true),
        ..plain.clone()
    };
    assert!(may_launch_with(&agent, &plain, None).is_ok());
    for record in [&mode, &answers] {
        assert!(may_launch_with(&agent, record, None).is_err());
        assert!(may_launch_with(&agent, record, Some(&plain)).is_err());
        assert!(may_launch_with(&Caller::Person, record, None).is_ok());
        assert!(may_launch_with(&agent, record, Some(record)).is_ok());
        assert!(
            may_launch_with(&agent, &plain, Some(record)).is_err(),
            "nor takes away what the person said"
        );
    }
}

#[test]
fn an_agent_launches_none_with_options_of_its_own() {
    let agent = Caller::Agent("lead".to_owned());
    let with = |options: &str| LaunchRecord {
        options: options.split_whitespace().map(str::to_owned).collect(),
        ..LaunchRecord::default()
    };
    let plain = with("--effort low --append-system-prompt-file /b/cart.md --add-dir=/web");
    assert!(may_launch_with(&agent, &plain, None).is_ok());
    assert!(may_launch_with(&agent, &plain, Some(&plain)).is_ok());
    let wider = with("--dangerously-skip-permissions");
    assert!(may_launch_with(&agent, &wider, None).is_err());
    assert!(may_launch_with(&agent, &wider, Some(&plain)).is_err());
    assert!(may_launch_with(&Caller::Person, &wider, None).is_ok());
}

#[test]
fn a_value_says_where_it_is_known_from() {
    let snapshot = scene();
    let agent = &snapshot.agents[2];
    let record = LaunchRecord {
        model: Some("haiku".to_owned()),
        options: vec!["--effort".to_owned(), "low".to_owned()],
        ..LaunchRecord::default()
    };
    let read = |turn: &RunsWith, given: Option<&Given>, own| {
        values(&snapshot, agent, Some(&record), turn, given, (true, own))
            .into_iter()
            .map(|s| (s.value.unwrap_or_default(), s.source))
            .collect::<Vec<_>>()
    };
    let is = |value: &str, source| (value.to_owned(), source);

    let none = RunsWith::default();
    assert_eq!(
        read(&none, None, None),
        [
            is("haiku", Source::Launch),
            is("low", Source::Launch),
            is("", Source::Unknown),
            is("yes", Source::General),
        ]
    );
    let said = |value: &str, at| {
        let value = value.to_owned();
        Some(Said { value, at })
    };
    let turn = RunsWith {
        model: said("claude-haiku-5-5", 10),
        effort: said("medium", 10),
        mode: said("auto", 30),
    };
    let said = read(&turn, None, Some(false));
    assert_eq!(said[0], is("Haiku 5.5", Source::Turn));
    assert_eq!(said[1], is("medium", Source::Turn), "not its launch");
    assert_eq!(said[2], is("auto", Source::Turn));
    assert_eq!(said[3], is("no", Source::Agent));

    let given = |at| Given {
        model: Some("sonnet".to_owned()),
        permission_mode: Some("plan".to_owned()),
        at,
        ..Given::default()
    };
    let after = read(&turn, Some(&given(20)), None);
    assert_eq!(after[0], is("sonnet", Source::Change));
    assert_eq!(after[1], is("medium", Source::Turn), "it was not changed");
    assert_eq!(after[2], is("auto", Source::Turn), "said since");
    let before = read(&turn, Some(&given(5)), None);
    assert_eq!(before[0], is("Haiku 5.5", Source::Turn));
    // The mode its conversation was left in was not set by the change.
    let left = Given {
        left_in: Some("plan".to_owned()),
        at: 20,
        ..Given::default()
    };
    assert_eq!(read(&none, Some(&left), None)[2], is("plan", Source::Turn));
    assert_eq!(read(&turn, Some(&left), None)[2], is("auto", Source::Turn));
}
