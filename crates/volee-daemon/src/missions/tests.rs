use volee_proto::ui::{Snapshot, UiAgent};

use super::*;
use crate::delegation::{Caller, Doubt};

fn mission(parent: Option<&str>) -> LaunchRecord {
    new(
        "m".to_owned(),
        "cart",
        "Fix the cart\nand its tests",
        Path::new("/shop"),
        parent.map(str::to_owned),
    )
}

fn agent(id: &str, place: Place, parent: Option<&str>) -> UiAgent {
    UiAgent {
        session_id: id.to_owned(),
        name: Some(id.to_owned()),
        place,
        parent: parent.map(str::to_owned),
        ..UiAgent::default()
    }
}

#[test]
fn an_action_goes_before_the_release_and_keeps_its_number() {
    let mut record = mission(None);
    assert_eq!(record.objective.as_deref(), Some("Fix the cart"));
    let person = Asker::person;
    assert_eq!(add(&mut record, "one", Origin::Asked, person(), 1), 1);
    let release = add(&mut record, "release", Origin::Proposed, person(), 1);
    record.actions[1].release = true;
    let three = add(&mut record, "three\nmore", Origin::Asked, person(), 2);
    let order: Vec<_> = record.actions.iter().map(|a| a.id).collect();
    assert_eq!(order, [1, three, release]);
    assert_eq!(record.actions[1].words.as_deref(), Some("three\nmore"));
    assert_eq!(record.actions[0].words, None);
    begin(&mut record, three, "w", person(), 3);
    assert!(record.actions[1].on_its_way());
    received(&mut record.actions[1], 4);
    put_back(&mut record, "other");
    assert_eq!(record.actions[1].state, Step::Doing);
    put_back(&mut record, "w");
    assert_eq!(
        (record.actions[1].state, &record.actions[1].agent),
        (Step::Next, &None)
    );
}

#[test]
fn the_person_the_lead_above_and_the_coordinator_lead_a_mission() {
    let tree = Snapshot {
        agents: vec![
            agent("boss", Place::Lead, None),
            agent("coord", Place::Mission, Some("boss")),
            agent("api", Place::Worker, Some("coord")),
            agent("solo-worker", Place::Worker, Some("boss")),
            agent("other", Place::Lead, None),
            agent("own", Place::Own, None),
        ],
        ..Snapshot::default()
    };
    let by = |id: &str| Caller::Agent(id.to_owned());
    let may = |caller: &Caller, of: &LaunchRecord, release| {
        may_lead(&tree, caller, of, release, "starts work in it").is_ok()
    };
    let alone = mission(Some("boss"));
    let led = LaunchRecord {
        session_id: Some("coord".to_owned()),
        no_session: false,
        ..mission(Some("boss"))
    };
    let unknown = Caller::Unknown(Doubt::Unlisted);
    for release in [false, true] {
        for of in [&alone, &led] {
            assert!(may(&Caller::Person, of, release));
            assert!(may(&by("boss"), of, release));
            for no in ["other", "own", "api", "solo-worker"] {
                assert!(!may(&by(no), of, release), "{no}");
            }
            assert!(!may(&unknown, of, release));
        }
        assert!(!may(&by("coord"), &alone, release));
        assert_eq!(may(&by("coord"), &led, release), !release);
        // The person's mission is nobody else's.
        assert!(!may(&by("boss"), &mission(None), release));
    }
    assert!(!asker(&tree, &unknown).is_person());
}

/// Setting aside the only work of a mission closes it, unless something that
/// somebody asked for or chose waits there.
#[test]
fn a_mission_with_something_chosen_is_more_than_its_work() {
    let folder = Path::new("/work/shop/.claude/worktrees/cart");
    let tree = MissionTree {
        folder: folder.to_owned(),
        ..Default::default()
    };
    let mut record = new(
        "m".to_owned(),
        "cart",
        "Fix it",
        Path::new("/work/shop"),
        None,
    );
    record.trees = Some(vec![tree]);
    let by = Asker::agent("s", "cart");
    let step = add(&mut record, "Write the guide", Origin::Proposed, by, 1);
    assert!(is_all_of(&record, &[], folder), "nobody chose it");
    let action = record.actions.iter_mut().find(|a| a.id == step).unwrap();
    action.started_by = Some(Asker::default());
    assert!(!is_all_of(&record, &[], folder));
}
