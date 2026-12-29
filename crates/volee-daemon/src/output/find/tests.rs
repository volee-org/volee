use std::cell::Cell;

use volee_proto::ui::UiAgent;

use super::*;

fn snapshot(drones: Vec<Drone>) -> Snapshot {
    Snapshot {
        agents: vec![UiAgent {
            session_id: "s1".to_owned(),
            drones,
            ..UiAgent::default()
        }],
        ..Snapshot::default()
    }
}

fn drone(id: &str, source: DroneSource) -> Drone {
    Drone {
        id: id.to_owned(),
        source,
        started_at: 1_000,
        ..Drone::default()
    }
}

#[test]
fn a_path_is_believed_only_when_it_is_whole_and_named_after_the_id() {
    assert_eq!(
        given("/tmp/run/s1/tasks/b1.output", "b1"),
        Some(PathBuf::from("/tmp/run/s1/tasks/b1.output"))
    );
    for (path, id) in [
        ("tasks/b1.output", "b1"),
        ("/tmp/run/tasks/b2.output", "b1"),
        ("/tmp/run/tasks/../../etc/b1.output", "b1"),
        ("/tmp/run/tasks/b1.output/", ""),
        ("/etc/passwd", "b1"),
        ("", "b1"),
    ] {
        assert_eq!(given(path, id), None, "{path}");
    }
}

#[test]
fn what_is_asked_is_found_among_what_the_agent_launched_and_nowhere_else() {
    let background = Drone {
        output: Some("/tmp/run/tasks/b1.output".to_owned()),
        command: Some("cargo test".to_owned()),
        ..drone("b1", DroneSource::Command)
    };
    let odd = Drone {
        output: Some("/etc/passwd".to_owned()),
        ..drone("b2", DroneSource::Command)
    };
    let front = Drone {
        front: true,
        shell: Some(77),
        ..drone("toolu_1", DroneSource::Command)
    };
    let ended = Drone {
        front: true,
        ended_at: Some(2_000),
        ..drone("toolu_0", DroneSource::Command)
    };
    let all = vec![
        background,
        odd,
        front,
        ended,
        drone("b3", DroneSource::Command),
        drone("a1", DroneSource::Subagent),
        drone("m1", DroneSource::Monitor),
        drone("4242", DroneSource::Program),
        drone("not a pid", DroneSource::Program),
    ];
    let snapshot = snapshot(all);
    let place = |id: &str| locate(&snapshot, "s1", id).place;
    let found = locate(&snapshot, "s1", "b1");
    assert_eq!(found.command.as_deref(), Some("cargo test"));
    assert_eq!(
        found.place,
        Place::Given(PathBuf::from("/tmp/run/tasks/b1.output"))
    );
    assert_eq!(place("b2"), Place::None(NoOutput::Refused));
    assert_eq!(place("b3"), Place::None(NoOutput::NoPath));
    assert_eq!(
        place("toolu_1"),
        Place::Process {
            pid: 77,
            started_at: 1_000
        }
    );
    assert_eq!(place("toolu_0"), Place::None(NoOutput::Gone));
    assert_eq!(place("a1"), Place::None(NoOutput::Subagent));
    assert_eq!(place("m1"), Place::None(NoOutput::Monitor));
    assert_eq!(
        place("4242"),
        Place::Process {
            pid: 4242,
            started_at: 1_000
        }
    );
    assert_eq!(place("not a pid"), Place::None(NoOutput::Unknown));
    assert_eq!(place("nobody"), Place::None(NoOutput::Unlisted));
    // The id of another agent's command is not this one's.
    assert_eq!(
        locate(&snapshot, "s2", "b1").place,
        Place::None(NoOutput::Unlisted)
    );
}

fn row(pid: u32, age_s: u64, start: &str) -> Row {
    Row {
        pid,
        ppid: 1,
        age_s,
        since: start.to_owned(),
        start: start.to_owned(),
        path: String::new(),
    }
}

#[test]
fn a_process_says_its_file_and_is_asked_once() {
    let asked = Cell::new(0);
    let system = System {
        row_of: &|pid| Some(row(pid, 60, "then")),
        writes_to: &|_| {
            asked.set(asked.get() + 1);
            Some(Writes::File(PathBuf::from("/tmp/run/x.output")))
        },
    };
    let mut paths = Paths::default();
    let now = 100_000;
    for _ in 0..3 {
        let (to, runs) = paths.of(("s1", "c1"), (77, now - 61_000), now, &system);
        assert_eq!(to, Ok(PathBuf::from("/tmp/run/x.output")));
        assert!(runs);
    }
    assert_eq!(asked.get(), 1);
    // Another command of the same agent is another question.
    let _ = paths.of(("s1", "c2"), (77, now - 61_000), now, &system);
    assert_eq!(asked.get(), 2);
}

#[test]
fn a_pid_taken_by_another_program_says_nothing() {
    let young = System {
        row_of: &|pid| Some(row(pid, 2, "now")),
        writes_to: &|_| Some(Writes::File(PathBuf::from("/tmp/other"))),
    };
    let mut paths = Paths::default();
    let now = 1_000_000;
    let (to, runs) = paths.of(("s1", "c1"), (77, now - 600_000), now, &young);
    assert_eq!((to, runs), (Err(NoOutput::Unknown), false));
    // It changed while the system was asked.
    let starts = Cell::new(0);
    let changing = System {
        row_of: &|pid| {
            starts.set(starts.get() + 1);
            Some(row(
                pid,
                600,
                if starts.get() == 1 { "then" } else { "later" },
            ))
        },
        writes_to: &|_| Some(Writes::File(PathBuf::from("/tmp/other"))),
    };
    let (to, runs) = paths.of(("s1", "c1"), (77, now - 600_000), now, &changing);
    assert_eq!((to, runs), (Err(NoOutput::Unknown), false));
    let gone = System {
        row_of: &|_| None,
        writes_to: &|_| None,
    };
    let (to, runs) = paths.of(("s1", "c1"), (77, now - 600_000), now, &gone);
    assert_eq!((to, runs), (Err(NoOutput::Unknown), false));
}

#[test]
fn where_nothing_can_be_read_the_case_is_said() {
    for (writes, why) in [
        (Writes::Removed, NoOutput::Removed),
        (Writes::Pipe, NoOutput::Pipe),
        (Writes::Nowhere, NoOutput::ThrownAway),
        (Writes::Other, NoOutput::NotAFile),
    ] {
        let system = System {
            row_of: &|pid| Some(row(pid, 10, "then")),
            writes_to: &|_| Some(writes.clone()),
        };
        let (to, runs) = Paths::default().of(("s1", "c1"), (77, 0), 10_000, &system);
        assert_eq!((to, runs), (Err(why), true));
    }
}
