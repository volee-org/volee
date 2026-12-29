use super::*;
use crate::fixture::{NOW, did, minutes};

fn over(how: Option<How>, end: DroneEnd) -> Drone {
    Drone {
        kind: "bash".to_owned(),
        started_at: minutes(9),
        ended_at: Some(minutes(4)),
        how,
        end,
        ..Drone::default()
    }
}

#[test]
fn the_clear_name_comes_before_the_command_and_there_is_always_one() {
    let mut drone = Drone {
        kind: "bash".to_owned(),
        task: Some("TOKEN=abc curl x".to_owned()),
        name: Some("Ask the server\n for its state".to_owned()),
        source: DroneSource::Command,
        ..Drone::default()
    };
    assert_eq!(name(&drone), "Ask the server for its state");
    // An older daemon has nothing else to say.
    drone.name = None;
    assert_eq!(name(&drone), "TOKEN=abc curl x");
    drone.task = Some(" ".to_owned());
    assert_eq!(name(&drone), "bash");
    drone.kind.clear();
    assert_eq!(name(&drone), "a command");
}

#[test]
fn an_end_nobody_knows_is_never_said_to_be_good() {
    let words = |how, code| {
        let drone = Drone {
            code,
            ..over(how, DroneEnd::Done)
        };
        end(&drone).unwrap()
    };
    assert_eq!(
        words(Some(How::Done), Some(0)),
        ("done".into(), Color::from(theme::GREEN))
    );
    assert_eq!(
        words(Some(How::Failed), Some(101)),
        ("failed, exit 101".into(), Color::from(theme::RED))
    );
    assert_eq!(
        words(Some(How::Failed), None),
        ("failed".into(), Color::from(theme::RED))
    );
    // An older window was told that these failed: this one knows better.
    for (how, said) in [(How::Stopped, "stopped"), (How::Unknown, "ended")] {
        let drone = over(Some(how), DroneEnd::Failed);
        assert_eq!(end(&drone).unwrap(), (said.into(), Color::from(theme::DIM)));
        assert!(!failed(&drone));
        let mut app = App::new("volee");
        app.now = NOW;
        assert_eq!(state(&app, &drone).0, format!("{said} 4 min"));
    }
    // An older daemon calls done what it saw go.
    assert_eq!(words(None, None).0, "ended");
    assert!(failed(&over(None, DroneEnd::Failed)));
    let runs = Drone {
        ended_at: None,
        ..over(None, DroneEnd::Failed)
    };
    assert!(end(&runs).is_none() && !failed(&runs));
}

#[test]
fn what_it_does_is_never_the_command_when_there_are_words_for_it() {
    let mut agent = UiAgent {
        doing: Some("Bash: TOKEN=abc curl x".to_owned()),
        did: vec![did(5, "reads query.rs"), did(1, "runs curl")],
        ..UiAgent::default()
    };
    assert_eq!(now(&agent).as_deref(), Some("runs curl"));
    // The call it is at is not among those that are over.
    assert_eq!(
        calls(&agent),
        [("reads query.rs".to_owned(), None, minutes(5))]
    );
    agent.doing_for = Some("Ask the server".to_owned());
    assert_eq!(now(&agent).as_deref(), Some("Ask the server"));

    (agent.doing, agent.doing_for) = (None, None);
    assert_eq!(now(&agent), None);
    assert_eq!(last(&agent).as_deref(), Some("Last did: runs curl"));
    let failure = agent.did.last_mut().unwrap();
    (failure.failed, failure.code) = (true, Some(7));
    assert_eq!(
        last(&agent).as_deref(),
        Some("Last did: runs curl (failed, exit 7)")
    );
    let newest = calls(&agent).remove(0);
    assert_eq!(newest.1.as_deref(), Some("failed, exit 7"));

    // An older daemon has the call only.
    agent.did.clear();
    assert!(last(&agent).is_none() && calls(&agent).is_empty());
    agent.doing = Some("Edit: src/query.rs".to_owned());
    assert_eq!(now(&agent).as_deref(), Some("Edit: src/query.rs"));
    assert_eq!(calls(&agent).len(), 0);
}
