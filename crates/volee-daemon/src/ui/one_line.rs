//! A mission is one line, whoever coordinates it (ADR 0061): the interface adds a line of
//! its own to a card that says that nobody does, and none to the others.

use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RoleRecord, RoleSource, RolesFile};
use volee_proto::ui::{MissionCard, Place, Snapshot, UiAgent};

use super::{records, roles};

/// The mission `cart`, opened under `boss` without an agent, and its workers.
fn launches(workers: usize) -> Vec<LaunchRecord> {
    let lead = LaunchRecord {
        id: "boss".to_owned(),
        kind: Place::Lead,
        name: "boss".to_owned(),
        session_id: Some("boss".to_owned()),
        ..LaunchRecord::default()
    };
    let mission = LaunchRecord {
        id: "m".to_owned(),
        kind: Place::Mission,
        name: "cart".to_owned(),
        session_id: Some("m".to_owned()),
        mission: Some("cart".to_owned()),
        parent: Some("boss".to_owned()),
        no_session: true,
        ..LaunchRecord::default()
    };
    let worker = |n: usize| LaunchRecord {
        id: format!("w{n}"),
        kind: Place::Worker,
        name: format!("w{n}"),
        session_id: Some(format!("w{n}")),
        mission: Some("cart".to_owned()),
        parent: Some("boss".to_owned()),
        ..LaunchRecord::default()
    };
    let mut all = vec![lead, mission];
    all.extend((1..=workers).map(worker));
    all
}

fn coordinator(session: &str) -> RoleRecord {
    RoleRecord {
        session_id: session.to_owned(),
        name: None,
        role: Role::Coordinator {
            mission: "cart".to_owned(),
            objective: None,
            lead: None,
        },
        source: RoleSource::Linked,
        at: 1,
    }
}

/// What the snapshot says, with `linked` as its coordinators and `ended` over.
fn read(workers: usize, linked: &[&str], ended: &[&str]) -> Snapshot {
    let launches = launches(workers);
    let file = RolesFile {
        version: 1,
        roles: linked.iter().map(|id| coordinator(id)).collect(),
    };
    let known = roles::over(&file, &launches);
    let sessions = known.iter().filter(|r| !r.no_session);
    let mut agents: Vec<UiAgent> = sessions
        .filter_map(|r| r.session_id.clone())
        .map(|id| UiAgent {
            name: Some(id.clone()),
            alive: !ended.contains(&id.as_str()),
            session_id: id,
            ..UiAgent::default()
        })
        .collect();
    for session in records::link(&launches, &mut agents) {
        let agent = agents.iter_mut().find(|a| a.session_id == session);
        agent.expect("listed").role_source = Some(RoleSource::Launched);
    }
    records::keep(&known, &mut agents, false, &|_| true);
    let mut missions = records::open_missions(&launches);
    roles::apply(&file, &mut agents, &mut missions);
    Snapshot {
        agents,
        missions,
        ..Snapshot::default()
    }
}

fn card(snapshot: &Snapshot) -> &MissionCard {
    let [card] = snapshot.missions.as_slice() else {
        panic!("one mission: {:?}", snapshot.missions)
    };
    card
}

fn coordinators(snapshot: &Snapshot) -> usize {
    let agents = snapshot.agents.iter();
    agents.filter(|a| a.place == Place::Mission).count()
}

#[test]
fn a_mission_nobody_coordinates_says_so() {
    for workers in 0..3 {
        let snapshot = read(workers, &[], &[]);
        assert_eq!(coordinators(&snapshot), 0);
        assert!(card(&snapshot).no_session, "{workers}");
    }
}

#[test]
fn a_mission_with_a_linked_coordinator_has_no_line_beside_it() {
    for workers in 0..3 {
        let snapshot = read(workers, &["c"], &[]);
        assert_eq!(coordinators(&snapshot), 1);
        assert!(!card(&snapshot).no_session, "{workers}");
    }
}

/// Claude Code stops one that rested for hours: it is still its coordinator.
#[test]
fn a_coordinator_whose_session_ended_is_still_the_line_of_its_mission() {
    for workers in 0..3 {
        let snapshot = read(workers, &["c"], &["c"]);
        assert_eq!(coordinators(&snapshot), 1);
        assert!(!card(&snapshot).no_session, "{workers}");
    }
}

#[test]
fn two_coordinators_add_no_third_line() {
    for ended in [&[][..], &["c"], &["c", "d"]] {
        let snapshot = read(2, &["c", "d"], ended);
        assert_eq!(coordinators(&snapshot), 2);
        assert!(!card(&snapshot).no_session, "{ended:?}");
    }
}

/// What is written stays as it was opened: one that leaves gives the mission back.
#[test]
fn the_launch_of_the_mission_leads_only_through_one_that_runs() {
    let mission = &launches(1)[1];
    let led = |linked: &[&str], ended: &[&str]| {
        let led = crate::missions::led(mission, &read(1, linked, ended));
        led.session_id.filter(|_| !led.no_session)
    };
    assert_eq!(led(&["c"], &[]).as_deref(), Some("c"));
    // Its next actions go to its agents then, and wait for nobody.
    assert_eq!(led(&["c"], &["c"]), None);
    assert_eq!(led(&["c", "d"], &[]), None);
    assert_eq!(led(&[], &[]), None);
}
