use super::*;
use volee_proto::hand::Handed;

/// A store and the transcripts beside it.
struct World {
    reader: Reader,
    store: Store,
    dir: tempfile::TempDir,
}

const OPUS: &str = "claude-opus-5-6";

/// A reply that was sent 10 tokens and answered `output`, at the second `at`.
fn reply(id: &str, output: u64, at: i64) -> String {
    let line = serde_json::json!({
        "type": "assistant", "requestId": "r", "timestamp": format!("1970-01-01T00:00:{at:02}.000Z"),
        "message": {"id": id, "model": OPUS,
                    "usage": {"input_tokens": 10, "output_tokens": output}}});
    format!("{line}\n")
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("v.db");
        let store = Store::open(&database).unwrap();
        let reader = Reader {
            database,
            projects: dir.path().join("projects"),
            ui: None,
            digests: None,
        };
        let it = Self { reader, store, dir };
        it.launch("m", 0, |mission| {
            mission.kind = Place::Mission;
            mission.no_session = true;
        });
        it
    }

    /// An agent of the mission `m`, whose session and launch are called `name`.
    fn launch(&self, name: &str, at: i64, change: impl FnOnce(&mut LaunchRecord)) {
        let mut launch = LaunchRecord {
            id: name.to_owned(),
            kind: Place::Worker,
            name: name.to_owned(),
            session_id: Some(name.to_owned()),
            mission: Some("m".to_owned()),
            ..LaunchRecord::default()
        };
        change(&mut launch);
        let body = serde_json::to_string(&launch).unwrap();
        self.store.put_launch(name, &body, at).unwrap();
    }

    /// Writes the transcript at `file`, in the folder of the projects.
    fn writes(&self, file: &str, lines: &[String]) {
        let path = self.dir.path().join("projects/-work").join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, lines.concat()).unwrap();
    }

    fn mission(&self, name: &str) -> MissionUse {
        let mut usage = self.reader.usage(Some(name)).unwrap().unwrap();
        usage.missions.remove(0)
    }
}

/// The name of each agent, how much was read and what it answered.
fn told(mission: &MissionUse) -> Vec<(&str, Reading, Option<u64>)> {
    let output = |agent: &AgentUse| agent.used.as_ref().map(|used| used.tokens.output);
    let agents = mission.agents.iter();
    agents
        .map(|agent| (agent.name.as_str(), agent.reading, output(agent)))
        .collect()
}

#[test]
fn a_mission_counts_a_copied_request_once_and_subagents_with_their_agent() {
    let world = World::new();
    world.launch("a", 1, |_| {});
    world.launch("b", 2, |worker| worker.done_at = Some(9));
    world.launch("c", 3, |_| {});
    world.writes("a.jsonl", &[reply("1", 1, 1), reply("1", 5, 1)]);
    world.writes("a/subagents/agent-x.jsonl", &[reply("2", 7, 2)]);
    world.writes("b.jsonl", &[reply("1", 5, 1), reply("3", 11, 3)]);
    let mission = world.mission("m");
    let expected = [
        ("a", Reading::Whole, Some(12)),
        ("b", Reading::Whole, Some(16)),
        ("c", Reading::Nothing, None),
    ];
    assert_eq!(told(&mission), expected);
    assert_eq!(mission.agents[1].gone, Some(Gone::Released));
    assert_eq!((mission.read, mission.used.requests), (2, 3));
    assert_eq!(mission.used.tokens.output, 23);
    let estimate = mission.used.estimate.unwrap();
    // 30 tokens sent at $4 and 23 answered at $20, for a million.
    assert_eq!(estimate.micro_dollars, 30 * 4 + 23 * 20);
    assert_eq!(estimate.prices_read_on, price::READ_ON);
}

#[test]
fn the_numbers_stay_when_the_transcript_is_erased_and_grow_when_it_does() {
    let world = World::new();
    world.launch("a", 1, |_| {});
    world.writes("a.jsonl", &[reply("1", 1, 1)]);
    assert_eq!(world.reader.everyone(0).unwrap(), 0);
    world.writes("a.jsonl", &[reply("1", 1, 1), reply("2", 2, 2)]);
    assert_eq!(world.mission("m").used.tokens.output, 3);
    std::fs::remove_dir_all(world.dir.path().join("projects")).unwrap();
    assert_eq!(told(&world.mission("m")), [("a", Reading::Whole, Some(3))]);
}

#[test]
fn a_conversation_that_went_on_counts_with_the_ones_before() {
    let world = World::new();
    world.launch("new", 1, |_| {});
    world.store.go_on("old", "new", "clear", 5).unwrap();
    world.writes("new.jsonl", &[reply("2", 2, 6)]);
    assert_eq!(told(&world.mission("m")), [("new", Reading::Part, Some(2))]);
    world.writes("old.jsonl", &[reply("1", 1, 1)]);
    assert_eq!(
        told(&world.mission("m")),
        [("new", Reading::Whole, Some(3))]
    );
}

#[test]
fn an_agent_handed_over_counts_in_each_mission_for_its_time_there() {
    let world = World::new();
    world.launch("n", 0, |mission| {
        mission.kind = Place::Mission;
        mission.mission = Some("n".to_owned());
        mission.no_session = true;
    });
    world.launch("a", 1, |worker| {
        worker.mission = Some("n".to_owned());
        worker.handed = Some(Handed {
            from: "m".to_owned(),
            to: "n".to_owned(),
            at: 5_000,
            ..Handed::default()
        });
    });
    world.writes(
        "a.jsonl",
        &[reply("1", 1, 4), reply("2", 2, 5), reply("3", 4, 6)],
    );
    let (left, now) = (world.mission("m"), world.mission("n"));
    assert_eq!((left.used.tokens.output, now.used.tokens.output), (1, 6));
    assert_eq!(left.agents[0].gone, Some(Gone::Moved));
    assert_eq!(now.agents[0].gone, None);
}

#[test]
fn a_mission_that_was_closed_is_told_from_the_next_one_of_its_name() {
    let world = World::new();
    world.launch("a", 1, |_| {});
    world.launch("lead", 1, |lead| {
        lead.mission = None;
        lead.kind = Place::Lead;
    });
    world.writes("a.jsonl", &[reply("1", 1, 1)]);
    world.writes("b.jsonl", &[reply("2", 2, 2)]);
    let closed = volee_store::ClosedMission {
        name: "m".to_owned(),
        closed_at: 10,
        ..volee_store::ClosedMission::default()
    };
    let launches = ["m".to_owned(), "a".to_owned()];
    world.store.close_mission(&closed, &launches, &[]).unwrap();
    let mission = world.mission("m");
    assert!(mission.closed);
    assert_eq!(told(&mission), [("a", Reading::Whole, Some(1))]);
    let all = world.reader.usage(None).unwrap().unwrap();
    assert_eq!(all.missions, []);
    assert_eq!(all.others.len(), 1, "{all:?}");
    world.launch("b", 20, |_| {});
    let mission = world.mission("m");
    assert!(!mission.closed);
    assert_eq!(told(&mission), [("b", Reading::Whole, Some(2))]);
    assert_eq!(world.reader.usage(Some("other")).unwrap(), None);
}

#[test]
fn a_launch_taken_back_that_wrote_nothing_is_no_agent() {
    let world = World::new();
    world.launch("a", 1, |_| {});
    world.store.close_launch("a", 2).unwrap();
    assert_eq!(world.mission("m").agents, []);
}

#[test]
fn a_round_is_bounded_and_says_what_is_left() {
    let world = World::new();
    world.launch("a", 1, |_| {});
    world.launch("b", 2, |_| {});
    world.writes(
        "a.jsonl",
        &[reply("1", 1, 1), reply("2", 2, 2), reply("3", 3, 3)],
    );
    world.writes("b.jsonl", &[reply("4", 4, 1)]);
    let known = world.reader.known(&world.store).unwrap();
    let listed = transcript::all(&world.reader.projects);
    let sessions = ["a", "b"].map(str::to_owned).into();
    let round = |budget| {
        let read = world
            .reader
            .round(&world.store, &known, &listed, &sessions, budget);
        read.unwrap()
    };
    let line = reply("1", 1, 1).len() as u64;
    // The short one first, then a line of the long one.
    assert_eq!(round(line + 1), 2 * line);
    let output = |session: &str| -> i64 {
        let all = world.store.usage_requests(session).unwrap();
        all.iter().map(|one| one.output).sum()
    };
    assert_eq!((output("a"), output("b")), (1, 4));
    assert_eq!(round(ROUND), 0);
    assert_eq!(output("a"), 6);
}

#[test]
fn effort_max_is_compared_only_when_three_agents_were_measured_on_each_side() {
    let row = |session: &str, effort, requests, output| OfEffort {
        session_id: session.to_owned(),
        effort,
        requests,
        output,
    };
    let mut rows = vec![
        row("a", 5, 1, 4_000),
        row("b", 5, 3, 4_000),
        row("c", 5, 1, 2_000),
        row("d", 3, 1, 900),
        row("e", 4, 1, 1_100),
    ];
    assert_eq!(compared(&rows, &[]), None);
    rows.push(row("f", 2, 2, 1_000));
    let said = compared(&rows, &[]).unwrap();
    assert_eq!(
        said,
        "here 2000 tokens written a request at max, 750 below it (3 and 3 agents)"
    );
    // `c` went on from `b`: they are one agent.
    let step = WentOn {
        session_id: "b".to_owned(),
        into: "c".to_owned(),
        via: "clear".to_owned(),
        at: 1,
    };
    assert_eq!(compared(&rows, &[step]), None);
}

#[test]
fn the_effort_of_a_launch_is_kept_with_what_it_used() {
    let world = World::new();
    for (name, effort) in [
        ("a", "max"),
        ("b", "max"),
        ("c", "max"),
        ("d", "low"),
        ("e", "high"),
        ("f", "low"),
    ] {
        world.launch(name, 1, |worker| {
            worker.options = vec!["--effort".to_owned(), effort.to_owned()];
        });
        let output = if effort == "max" { 50 } else { 20 };
        world.writes(&format!("{name}.jsonl"), &[reply(name, output, 1)]);
    }
    assert_eq!(at_max(&world.store), None);
    world.reader.everyone(0).unwrap();
    let said = at_max(&world.store).unwrap();
    assert!(
        said.contains("50 tokens written a request at max, 20 below it"),
        "{said}"
    );
}

#[test]
fn a_mission_closed_for_long_keeps_its_sums_and_not_its_requests() {
    let world = World::new();
    world.launch("a", 1, |_| {});
    world.launch("lead", 1, |lead| {
        lead.mission = None;
        lead.kind = Place::Lead;
    });
    world.writes("a.jsonl", &[reply("1", 1, 1), reply("2", 2, 2)]);
    world.writes("lead.jsonl", &[reply("3", 4, 1)]);
    let closed = volee_store::ClosedMission {
        name: "m".to_owned(),
        closed_at: 10,
        ..volee_store::ClosedMission::default()
    };
    let launches = ["m".to_owned(), "a".to_owned()];
    world.store.close_mission(&closed, &launches, &[]).unwrap();
    let before = world.mission("m");
    let after = 10 + KEPT_AFTER_CLOSE_MS;
    assert_eq!(world.reader.everyone(after - 1).unwrap(), 0);
    assert_eq!(world.store.usage_requests("a").unwrap().len(), 2);
    assert_eq!(world.reader.everyone(after).unwrap(), 0);
    assert_eq!(world.store.usage_requests("a").unwrap(), []);
    assert_eq!(world.store.usage_requests("lead").unwrap().len(), 1);
    std::fs::remove_dir_all(world.dir.path().join("projects")).unwrap();
    assert_eq!(world.mission("m"), before);
    // A later round has nothing more to do, and reads nothing again.
    assert_eq!(world.reader.everyone(after).unwrap(), 0);
    assert_eq!(world.mission("m"), before);
}
