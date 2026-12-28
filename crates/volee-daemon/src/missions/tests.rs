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
    put_back(&mut record, "other", |_| true);
    assert_eq!(record.actions[1].state, Step::Doing);
    put_back(&mut record, "w", |_| false);
    assert_eq!(
        (record.actions[1].state, &record.actions[1].agent),
        (Step::Next, &None)
    );
    assert_eq!(record.actions[1].missed.as_deref(), Some(GONE));
}

/// Its launch failed: who asked for it, and that nobody has it, stay.
#[test]
fn what_a_launch_leaves_is_still_asked_for() {
    let mut record = mission(None);
    let id = add(&mut record, "one", Origin::Proposed, Asker::person(), 1);
    let release = add(&mut record, "release", Origin::Proposed, Asker::person(), 1);
    record.actions[1].release = true;
    for id in [id, release] {
        begin(&mut record, id, "w", Asker::person(), 3);
    }
    put_back(&mut record, "w", |_| true);
    let one = &record.actions[0];
    assert_eq!(one.missed.as_deref(), Some(NEVER_CAME));
    assert_eq!((one.agent.as_ref(), one.started_at), (None, Some(3)));
    assert!(next::is_wanted(one) && !next::is_launching(one, 4));
    // Said already, it is not said again; what else was said of it is.
    let ended = "its session ended before it read it";
    let told = [
        (NEVER_CAME, NEVER_CAME, Some(3)),
        (ended, ended, Some(3)),
        (keep::MAY_RUN, NEVER_CAME, None),
    ];
    for (missed, after, lost_at) in told {
        let action = &mut record.actions[0];
        action.agent = Some("w".to_owned());
        action.missed = Some(missed.to_owned());
        put_back(&mut record, "w", |_| true);
        let action = &record.actions[0];
        assert_eq!(action.missed.as_deref(), Some(after));
        assert_eq!(action.lost_at, lost_at, "{missed}");
    }
    // The list of a version is open again.
    assert!(!frozen(&record.actions));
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

/// One that was linked since to a mission leads it, while it runs and no other one is
/// there. What volee only read elsewhere gives nothing.
#[test]
fn a_coordinator_linked_since_leads_the_mission_and_never_its_release() {
    use volee_proto::roles::RoleSource;

    let coordinator = |id: &str, source: RoleSource| UiAgent {
        alive: true,
        mission: Some("cart".to_owned()),
        role_source: Some(source),
        ..agent(id, Place::Mission, None)
    };
    let linked = || coordinator("coord", RoleSource::Linked);
    let opened = mission(None);
    let launched = LaunchRecord {
        session_id: Some("first".to_owned()),
        no_session: false,
        ..mission(None)
    };
    let may = |agents: Vec<UiAgent>, of: &LaunchRecord, who: &str, release: bool| {
        let snapshot = Snapshot {
            agents,
            ..Snapshot::default()
        };
        let caller = Caller::Agent(who.to_owned());
        let of = led(of, &snapshot);
        may_lead(&snapshot, &caller, &of, release, "starts work in it")
    };
    for of in [&opened, &launched] {
        assert_eq!(may(vec![linked()], of, "coord", false), Ok(()));
        assert!(may(vec![linked()], of, "coord", true).is_err(), "a release");
        let read = coordinator("coord", RoleSource::Registry);
        assert!(may(vec![read], of, "coord", false).is_err(), "only read");
        let elsewhere = UiAgent {
            mission: Some("refunds".to_owned()),
            ..linked()
        };
        assert!(may(vec![elsewhere], of, "coord", false).is_err());
        let gone = UiAgent {
            alive: false,
            ..linked()
        };
        assert!(may(vec![gone], of, "coord", false).is_err());
    }
    // The first one keeps its place while it is there, and the other is told.
    let first = || coordinator("first", RoleSource::Launched);
    let both = || vec![first(), linked()];
    assert_eq!(may(both(), &launched, "first", false), Ok(()));
    let why = may(both(), &launched, "coord", false).unwrap_err();
    assert!(why.contains("and first is there too"), "{why}");
    let left = UiAgent {
        alive: false,
        ..first()
    };
    let one = vec![left, linked()];
    assert_eq!(may(one, &launched, "coord", false), Ok(()));
    // Nobody can tell which of two linked ones was first.
    let two = || vec![coordinator("first", RoleSource::Linked), linked()];
    for who in ["first", "coord"] {
        assert!(may(two(), &opened, who, false).is_err(), "{who}");
    }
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
