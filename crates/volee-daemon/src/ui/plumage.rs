//! The colours of each agent, chosen once and written down (ADR 0062): in the
//! record of its launch, or in a table for the sessions volee did not launch
//! and those that work elsewhere than where they were launched.

use volee_proto::plumage::{Plumage, Rank, Wearer, choose};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, UiAgent};
use volee_store::{Store, StoredPlumage};

use super::Sources;

/// Who wears what: a launch, or a session.
struct Dressed {
    /// The launch, or the session, it is written with.
    of: String,
    mission: Option<String>,
    rank: Rank,
    worn: Plumage,
}

/// What a launch is, as far as its colours go. One a closed mission left is a
/// worker like another.
fn rank_of(record: &LaunchRecord) -> Rank {
    if record.kind == Place::Mission && record.no_session {
        Rank::Nobody
    } else {
        Rank::of(record.kind)
    }
}

fn word(rank: Rank) -> &'static str {
    match rank {
        Rank::Lead => "lead",
        Rank::Coordinator | Rank::Nobody => "coordinator",
        Rank::Worker => "worker",
    }
}

fn rank_in(row: &StoredPlumage) -> Rank {
    match row.rank.as_str() {
        "lead" => Rank::Lead,
        "coordinator" => Rank::Coordinator,
        _ => Rank::Worker,
    }
}

/// The colours of `rank` in `mission`, beside those already worn. One that wore
/// something and has no mission any more keeps its coat.
fn chosen(mission: Option<&str>, rank: Rank, before: Option<Plumage>, all: &[Dressed]) -> Plumage {
    if let (None, Rank::Worker, Some(before)) = (mission, rank, before)
        && before.coat != volee_proto::plumage::Hue::Mauve
    {
        return Plumage {
            scarf: None,
            ..before
        };
    }
    let others: Vec<Wearer<'_>> = all
        .iter()
        .map(|w| Wearer {
            mission: w.mission.as_deref(),
            rank: w.rank,
            worn: w.worn,
        })
        .collect();
    choose(mission, rank, &others)
}

/// Dresses the launches, the oldest first, then the sessions that have none or
/// work elsewhere than it says. What is new is given to `to_record` and `to_table`,
/// to be written. `known` reads the colours kept for a session.
fn dress(
    launches: &[LaunchRecord],
    of_missions: Vec<(StoredPlumage, Plumage)>,
    agents: &mut [UiAgent],
    known: &dyn Fn(&str) -> Option<(StoredPlumage, Plumage)>,
    mut to_record: impl FnMut(&str, Plumage),
    mut to_table: impl FnMut(&StoredPlumage, Plumage),
) {
    let mut all: Vec<Dressed> = Vec::new();
    // What is written counts before anything is chosen: nobody else's changes.
    for record in launches {
        if let Some(worn) = record.plumage {
            all.push(Dressed {
                of: record.id.clone(),
                mission: record.mission.clone(),
                rank: rank_of(record),
                worn,
            });
        }
    }
    for (row, worn) in of_missions {
        all.push(Dressed {
            rank: rank_in(&row),
            of: row.session_id,
            mission: row.mission,
            worn,
        });
    }
    // The sessions of no mission that are listed: the table has all there were.
    for agent in agents.iter().filter(|a| a.mission.is_none()) {
        if let Some((row, worn)) = known(&agent.session_id).filter(|(row, _)| row.mission.is_none())
        {
            all.push(Dressed {
                rank: rank_in(&row),
                of: row.session_id,
                mission: None,
                worn,
            });
        }
    }
    for record in launches.iter().filter(|r| r.plumage.is_none()) {
        let (mission, rank) = (record.mission.as_deref(), rank_of(record));
        let worn = chosen(mission, rank, None, &all);
        to_record(&record.id, worn);
        all.push(Dressed {
            of: record.id.clone(),
            mission: record.mission.clone(),
            rank,
            worn,
        });
    }
    for agent in agents {
        let rank = Rank::of(agent.place);
        let same = |w: &&Dressed| w.mission == agent.mission && w.rank == rank;
        // The session first: it was linked since it was launched.
        let of = |key: &str| all.iter().find(|w| w.of == key);
        let launch = agent.launch.as_deref();
        let found = of(&agent.session_id).filter(same);
        if let Some(found) = found.or_else(|| of(launch?).filter(same)) {
            agent.plumage = Some(match agent.mission {
                Some(_) => found.worn,
                // Its mission was closed: only the coat is its own.
                None => Plumage {
                    scarf: None,
                    ..found.worn
                },
            });
            continue;
        }
        // Its mission was closed, or it was given another role.
        let before = of(&agent.session_id)
            .map(|w| w.worn)
            .or_else(|| known(&agent.session_id).map(|(_, worn)| worn))
            .or_else(|| of(launch?).map(|w| w.worn));
        all.retain(|w| w.of != agent.session_id);
        let worn = chosen(agent.mission.as_deref(), rank, before, &all);
        let row = StoredPlumage {
            session_id: agent.session_id.clone(),
            mission: agent.mission.clone(),
            rank: word(rank).to_owned(),
            body: String::new(),
        };
        to_table(&row, worn);
        all.push(Dressed {
            of: row.session_id,
            mission: row.mission,
            rank,
            worn,
        });
        agent.plumage = Some(worn);
    }
}

/// The colours of a row; one that cannot be read is chosen again.
fn read(row: StoredPlumage) -> Option<(StoredPlumage, Plumage)> {
    let worn = serde_json::from_str(&row.body).ok()?;
    Some((row, worn))
}

impl Sources {
    /// Gives each agent its colours, and writes down those chosen now. Without
    /// a database the agents have none, and the interface follows its own rule.
    pub(super) fn dress(&self, agents: &mut [UiAgent]) {
        let Some(store) = self.store() else {
            return;
        };
        if let Err(error) = dress_in(&store, agents, crate::acts::now_ms()) {
            tracing::warn!(%error, "cannot read or keep the colours of the agents");
        }
    }
}

fn dress_in(
    store: &Store,
    agents: &mut [UiAgent],
    now: i64,
) -> Result<(), volee_store::StoreError> {
    // Read here: a launch written since the snapshot was begun counts too.
    let launches = crate::launches::open(store)?;
    let of_missions = store.mission_plumages()?;
    let mut failed = None;
    let (mut records, mut rows) = (Vec::new(), Vec::new());
    dress(
        &launches,
        of_missions.into_iter().filter_map(read).collect(),
        agents,
        &|session| store.plumage_of(session).ok().flatten().and_then(read),
        |launch, worn| records.push((launch.to_owned(), worn)),
        |row, worn| rows.push((row.clone(), worn)),
    );
    // Each on its own: one that cannot be written is chosen again next time.
    for (launch, worn) in records {
        let written = crate::launches::rewrite(store, &launch, |r| r.plumage = Some(worn));
        failed = failed.or(written.err());
    }
    for (mut row, worn) in rows {
        row.body = serde_json::to_string(&worn).unwrap_or_default();
        failed = failed.or(store.put_plumage(&row, now).err());
    }
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use volee_proto::plumage::Hue;

    use super::*;

    struct World {
        store: Store,
        _dir: tempfile::TempDir,
    }

    impl World {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::open(&dir.path().join("v.db")).unwrap();
            Self { store, _dir: dir }
        }

        fn launch(&self, id: &str, kind: Place, mission: Option<&str>) {
            self.record(&LaunchRecord {
                id: id.to_owned(),
                kind,
                mission: mission.map(str::to_owned),
                ..LaunchRecord::default()
            });
        }

        fn record(&self, record: &LaunchRecord) {
            assert!(crate::launches::join(&self.store, record, None, |_| {}, None, 1).unwrap());
        }

        /// What each of these agents wears now.
        fn see(&self, mut agents: Vec<UiAgent>) -> Vec<Plumage> {
            dress_in(&self.store, &mut agents, 5).unwrap();
            agents.into_iter().map(|a| a.plumage.unwrap()).collect()
        }
    }

    fn launched(id: &str, place: Place, mission: Option<&str>) -> UiAgent {
        UiAgent {
            launch: Some(id.to_owned()),
            ..opened(&format!("session-{id}"), place, mission)
        }
    }

    fn opened(session: &str, place: Place, mission: Option<&str>) -> UiAgent {
        UiAgent {
            session_id: session.to_owned(),
            place,
            mission: mission.map(str::to_owned),
            ..UiAgent::default()
        }
    }

    const CART: Option<&str> = Some("cart");

    fn team(world: &World) -> Vec<UiAgent> {
        world.launch("l", Place::Lead, None);
        world.launch("c", Place::Mission, CART);
        world.launch("w1", Place::Worker, CART);
        world.launch("w2", Place::Worker, CART);
        vec![
            launched("l", Place::Lead, None),
            launched("c", Place::Mission, CART),
            launched("w1", Place::Worker, CART),
            launched("w2", Place::Worker, CART),
            opened("hand", Place::Own, None),
        ]
    }

    #[test]
    fn who_comes_or_goes_changes_nobody_else() {
        let world = World::new();
        let agents = team(&world);
        let worn = world.see(agents.clone());
        assert_eq!(worn[0].coat, Hue::Mauve);
        assert!(worn[1].scarf.is_some() && worn[1].scarf == worn[2].scarf);
        assert_eq!(worn[4].scarf, None);
        // The daemon started again, and the list came in another order.
        let turned: Vec<_> = agents.iter().rev().cloned().collect();
        let mut again = world.see(turned);
        again.reverse();
        assert_eq!(again, worn);
        // One left the list: who comes does not take its colours.
        world.launch("w3", Place::Worker, CART);
        let seen = world.see(vec![
            launched("w3", Place::Worker, CART),
            agents[3].clone(),
            agents[1].clone(),
        ]);
        assert_eq!(seen[1..], [worn[3], worn[1]]);
        assert!(worn.iter().all(|w| w.coat != seen[0].coat));
        assert_eq!(world.see(agents), worn);
    }

    #[test]
    fn a_session_of_no_launch_keeps_its_colours_after_it_ended() {
        let world = World::new();
        let hand = opened("hand", Place::Own, None);
        let worn = world.see(vec![hand.clone(), opened("other", Place::Own, None)]);
        assert_ne!(worn[0].coat, worn[1].coat);
        world.see(Vec::new());
        world.see(vec![opened("third", Place::Own, None)]);
        assert_eq!(world.see(vec![hand]), worn[..1]);
    }

    #[test]
    fn agents_that_ran_before_the_colours_get_one_once() {
        let world = World::new();
        let agents = team(&world);
        let open = crate::launches::open(&world.store).unwrap();
        assert!(open.iter().all(|r| r.plumage.is_none()));
        let worn = world.see(agents.clone());
        let open = crate::launches::open(&world.store).unwrap();
        assert!(open.iter().all(|r| r.plumage.is_some()));
        assert_eq!(world.see(agents), worn);
    }

    #[test]
    fn a_closed_mission_frees_its_pair_and_who_stays_keeps_its_coat() {
        let world = World::new();
        let mut agents = team(&world);
        agents.push(opened("linked", Place::Worker, CART));
        let worn = world.see(agents);
        let closed = volee_store::ClosedMission {
            name: "cart".to_owned(),
            objective: None,
            summary: String::new(),
            closed_at: 9,
            closed_on: String::new(),
            detail: None,
        };
        let mut left = crate::launches::open(&world.store).unwrap()[2].clone();
        (left.mission, left.left_by) = (None, left.mission);
        let moved = [("w1".to_owned(), serde_json::to_string(&left).unwrap())];
        let taken = ["c".to_owned(), "w2".to_owned()];
        world.store.close_mission(&closed, &taken, &moved).unwrap();
        world.launch("c2", Place::Mission, Some("docs"));
        let seen = world.see(vec![
            launched("w1", Place::Worker, None),
            launched("c2", Place::Mission, Some("docs")),
            opened("linked", Place::Worker, None),
        ]);
        assert_eq!((seen[0].coat, seen[0].scarf), (worn[2].coat, None));
        assert_eq!(seen[1], worn[1], "the pair is free again");
        assert_eq!((seen[2].coat, seen[2].scarf), (worn[5].coat, None));
    }

    #[test]
    fn a_session_linked_to_a_mission_takes_its_colours() {
        let world = World::new();
        let mut agents = team(&world);
        let worn = world.see(agents.clone());
        agents[4] = opened("hand", Place::Worker, CART);
        let seen = world.see(agents.clone());
        assert_eq!(seen[4].scarf, worn[1].scarf);
        assert!(worn[..4].iter().all(|w| w.coat != seen[4].coat));
        assert_eq!(seen[..4], worn[..4]);
        // Made a lead, then nothing again: mauve does not stay on it.
        agents[4] = opened("hand", Place::Lead, None);
        assert_eq!(world.see(agents.clone())[4].coat, Hue::Mauve);
        agents[4] = opened("hand", Place::Own, None);
        assert_ne!(world.see(agents)[4].coat, Hue::Mauve);
    }

    #[test]
    fn a_launched_agent_linked_elsewhere_is_written_beside_its_launch() {
        let world = World::new();
        let mut agents = team(&world);
        world.launch("d", Place::Mission, Some("docs"));
        agents.push(launched("d", Place::Mission, Some("docs")));
        let worn = world.see(agents.clone());
        agents[2].mission = Some("docs".to_owned());
        let seen = world.see(agents.clone());
        assert_eq!(seen[2].scarf, worn[5].scarf);
        assert_eq!(world.see(agents), seen);
    }

    #[test]
    fn the_first_agent_of_a_mission_with_no_coordinator_wears_its_coat() {
        let world = World::new();
        for name in ["cart", "docs"] {
            world.record(&LaunchRecord {
                id: format!("m-{name}"),
                kind: Place::Mission,
                mission: Some(name.to_owned()),
                no_session: true,
                ..LaunchRecord::default()
            });
            world.launch(name, Place::Worker, Some(name));
        }
        let seen = world.see(vec![
            launched("cart", Place::Worker, CART),
            launched("docs", Place::Worker, Some("docs")),
        ]);
        assert_ne!(seen[0].coat, seen[1].coat);
        assert_ne!(seen[0].scarf, seen[1].scarf);
    }
}
