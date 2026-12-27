//! Who works for whom, from what volee launched. It is applied after the
//! external agent registry, which only speaks for what volee did not launch.

use std::collections::{BTreeMap, BTreeSet};

use volee_core::AgentState;
use volee_proto::records::{LaunchRecord, Seat};
use volee_proto::ui::{MissionCard, OnMission, Place, TakenOver, UiAgent};
use volee_proto::work::{Action, Step, TreeCard, VersionCard};

impl super::LaunchStore {
    /// Closes an open launch.
    pub(crate) fn close(&self, id: &str) -> Result<(), String> {
        let now = crate::acts::now_ms();
        self.with(|store| store.close_launch(id, now).map(|_| ()))
    }
}

/// Whether a worker is done and left nothing: released, its worktree gone
/// (ADR 0050).
fn left(record: &LaunchRecord) -> bool {
    let folder = record.seat.as_ref().filter(|seat| seat.own);
    record.done_at.is_some() && folder.is_none_or(|seat| !seat.folder.is_dir())
}

/// Whether nobody else is left to show the work of its mission: one that has no
/// coordinator (ADR 0061) keeps the last agent it had until it is closed.
fn is_last(record: &LaunchRecord, records: &[LaunchRecord]) -> bool {
    let of_it = |r: &&LaunchRecord| r.mission.is_some() && r.mission == record.mission;
    let last = |r: &LaunchRecord| (r.done_at.is_none(), r.seat.as_ref().map(|s| s.given_at));
    records.iter().filter(of_it).any(|r| r.no_session)
        && records
            .iter()
            .filter(of_it)
            .filter(|r| r.kind == Place::Worker && r.id != record.id)
            .all(|r| last(r) < last(record))
}

/// The open records that must still be shown once their session ended: those
/// of a mission, those a closed one left, and those of who asked for one or for
/// a worker (its worker reports to it, and that brings it back). One that a
/// closed mission left has nothing more to report: it keeps nobody.
pub(super) fn lasting(records: &[LaunchRecord]) -> impl Iterator<Item = &LaunchRecord> {
    let asked: BTreeSet<&str> = records
        .iter()
        .filter(|record| record.left_by.is_none())
        .filter_map(|record| record.parent.as_deref())
        .collect();
    records
        .iter()
        .filter(|record| !left(record) || is_last(record, records))
        .filter(move |record| {
            record.mission.is_some()
                || record.left_by.is_some()
                || record
                    .session_id
                    .as_deref()
                    .is_some_and(|id| asked.contains(id))
        })
}

/// Marks the agents that stay listed after their session ended.
/// One a closed mission left does only while `in_worktree` says it still has
/// one, and until its work is proven merged with nothing uncommitted: after
/// that, nothing of it is left to look at. Worktrees still lists the worktree.
pub(super) fn keep(
    records: &[LaunchRecord],
    agents: &mut [UiAgent],
    in_worktree: &dyn Fn(&UiAgent) -> bool,
) {
    let kept: BTreeSet<String> = lasting(records)
        .filter_map(|record| Some((record, agent_of(record, records, agents)?)))
        .filter(|(record, agent)| {
            let landed = agent.changes.is_some_and(|c| c.merged && !c.dirty)
                // Read elsewhere, they say nothing of its work.
                && agent.worked_in.is_none();
            record.left_by.is_none() || (in_worktree(agent) && !landed)
        })
        .map(|(_, agent)| agent.session_id.clone())
        .collect();
    for agent in agents {
        agent.kept = kept.contains(&agent.session_id);
    }
}

/// The missions the open records make, by name.
pub(super) fn open_missions(records: &[LaunchRecord]) -> Vec<MissionCard> {
    let mut missions: BTreeMap<&str, MissionCard> = BTreeMap::new();
    for record in records {
        let Some(name) = &record.mission else {
            continue;
        };
        let card = missions.entry(name).or_insert_with(|| MissionCard {
            name: name.clone(),
            ..MissionCard::default()
        });
        if record.objective.is_some() {
            card.objective.clone_from(&record.objective);
        }
        if record.kind == Place::Mission {
            describe(record, card);
        }
    }
    missions.into_values().collect()
}

/// What the launch of a mission says of it (ADR 0061).
fn describe(record: &LaunchRecord, card: &mut MissionCard) {
    card.launch = Some(record.id.clone());
    card.parent.clone_from(&record.parent);
    card.no_session = record.no_session;
    card.actions.clone_from(&record.actions);
    let version = record.version.clone();
    card.version = version.map(|version| VersionCard::of(version, &record.actions));
    card.trees = record
        .trees
        .iter()
        .flatten()
        .filter(|tree| tree.made_at != 0)
        .map(|tree| TreeCard {
            repo: tree.repo.clone(),
            branch: tree.branch.clone(),
            folder: tree.folder.clone(),
            shown: tree.used_at.is_some(),
        })
        .collect();
}

/// The listed agent of a record: by session id when volee knows it, else the
/// one of that name in or under the launch directory that is of no other launch.
fn agent_of<'a>(
    record: &LaunchRecord,
    records: &[LaunchRecord],
    agents: &'a [UiAgent],
) -> Option<&'a UiAgent> {
    let of_another = |agent: &UiAgent| {
        let mut sessions = records.iter().filter_map(|r| r.session_id.as_ref());
        sessions.any(|session| *session == agent.session_id)
    };
    match &record.session_id {
        Some(session) => agents.iter().find(|a| &a.session_id == session),
        None => agents.iter().rfind(|a| {
            a.name.as_deref() == Some(record.name.as_str())
                && a.cwd.starts_with(&record.cwd)
                && !of_another(a)
        }),
    }
}

/// Whether a worker has something left to deliver. Only one that somebody
/// coordinates can be ended once it has not (ADR 0050): the branch of a mission
/// is in no base yet.
fn on_mission(seat: &Seat, agent: &UiAgent, coordinated: bool) -> OnMission {
    let rests = matches!(agent.state, Some(AgentState::Idle | AgentState::Done));
    let delivered = agent
        .changes
        .is_some_and(|changes| !changes.dirty && (!seat.own || changes.ahead == 0));
    match (coordinated && rests && delivered, seat.own) {
        (true, _) => OnMission::Delivered,
        (false, true) => OnMission::Beside,
        (false, false) => OnMission::Shared,
    }
}

/// The number of the action the agent of `record` does now.
fn doing(records: &[LaunchRecord], record: &LaunchRecord) -> Option<u32> {
    let mission = crate::missions::record_of(records, record.mission.as_deref()?)?;
    let its = |a: &&Action| a.state == Step::Doing && a.agent.as_ref() == Some(&record.id);
    mission.actions.iter().find(its).map(|a| a.id)
}

/// Sets the place, the mission, its objective and the parent of each agent
/// volee launched. `records` are the open ones, the oldest first: a later
/// one wins.
pub(super) fn link(records: &[LaunchRecord], agents: &mut [UiAgent]) -> Vec<String> {
    let found: Vec<(&LaunchRecord, String)> = records
        .iter()
        .filter_map(|record| {
            Some((
                record,
                agent_of(record, records, agents)?.session_id.clone(),
            ))
        })
        .collect();
    for (record, session) in &found {
        if let Some(agent) = agents.iter_mut().find(|a| &a.session_id == session) {
            agent.place = record.kind;
            agent.mission.clone_from(&record.mission);
            agent.objective.clone_from(&record.objective);
            agent.left_by.clone_from(&record.left_by);
            if let Some(by) = &record.taken_by {
                agent.taken_over = Some(TakenOver {
                    by: by.clone(),
                    noted: true,
                });
            }
            agent.launch = Some(record.id.clone());
            agent.wrote = record.wrote_at.is_some();
            agent.effort = crate::missions::effort_of(record).map(str::to_owned);
            agent.action = doing(records, record);
            agent.before_missions = record.kind == Place::Worker
                && record.mission.is_none()
                && record.left_by.is_none();
            // The branch of its own is only how it delivers: the work is on the
            // mission's.
            if let Some(seat) = record.seat.as_ref().filter(|seat| seat.own) {
                agent.branch = Some(seat.branch.clone());
                agent.base = Some(seat.branch.clone());
            }
            agent.on_mission = record.seat.as_ref().map(|seat| {
                let mission = record.mission.as_deref();
                let mission = mission.and_then(|m| crate::missions::record_of(records, m));
                on_mission(seat, agent, mission.is_none_or(|m| !m.no_session))
            });
            agent.parent = None;
        }
    }
    // Parents once every place is known: a worker goes under the coordinator
    // of its mission, else under who asked for it.
    for (record, session) in &found {
        let listed = |id: &String| agents.iter().any(|a| &a.session_id == id && id != session);
        let coordinator = record
            .mission
            .as_ref()
            .filter(|_| record.kind == Place::Worker)
            .and_then(|mission| {
                agents
                    .iter()
                    .find(|a| a.place == Place::Mission && a.mission.as_ref() == Some(mission))
            })
            .map(|a| a.session_id.clone());
        let parent = coordinator.or_else(|| record.parent.clone().filter(listed));
        if let Some(agent) = agents.iter_mut().find(|a| &a.session_id == session) {
            agent.parent = parent;
        }
    }
    found.into_iter().map(|(_, session)| session).collect()
}

/// Names the former lead of each stopped worker that had no mission and whose
/// lead is no longer listed. After the roles are applied: the person may have
/// linked it elsewhere since.
pub(super) fn former_leads(
    records: &[LaunchRecord],
    agents: &mut [UiAgent],
    name_of: &dyn Fn(&str) -> Option<String>,
) {
    let of = |record: &LaunchRecord, agents: &[UiAgent]| {
        let lead = record.parent.as_deref()?;
        let agent = agent_of(record, records, agents)?;
        let gone = !agent.alive
            && agent.place == Place::Worker
            && (&agent.mission, &agent.left_by, &agent.parent) == (&None, &None, &None)
            && agents.iter().all(|a| a.session_id != lead);
        gone.then(|| (agent.session_id.clone(), lead.to_owned()))
    };
    let found: Vec<_> = records.iter().filter_map(|r| of(r, agents)).collect();
    for (session, lead) in found {
        if let Some(agent) = agents.iter_mut().find(|a| a.session_id == session) {
            let short = || lead.chars().take(8).collect();
            agent.former_lead = Some(name_of(&lead).unwrap_or_else(short));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, name: &str, cwd: &str) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            cwd: cwd.into(),
            ..UiAgent::default()
        }
    }

    fn record(kind: Place, name: &str, session: Option<&str>) -> LaunchRecord {
        LaunchRecord {
            id: name.to_owned(),
            kind,
            name: name.to_owned(),
            session_id: session.map(str::to_owned),
            cwd: "/work".into(),
            ..LaunchRecord::default()
        }
    }

    #[test]
    fn a_lead_its_mission_and_the_workers_are_linked() {
        let mut agents = vec![
            agent("l", "boss", "/work"),
            agent("m", "refunds", "/work"),
            agent("w", "cart", "/work/.claude/worktrees/cart"),
            agent("s", "solo", "/work"),
            agent("x", "cart", "/elsewhere"),
        ];
        let mut mission = record(Place::Mission, "refunds", Some("m"));
        mission.mission = Some("refunds".into());
        mission.objective = Some("Refunds".into());
        mission.parent = Some("l".into());
        let mut worker = record(Place::Worker, "cart", None);
        worker.mission = Some("refunds".into());
        worker.parent = Some("l".into());
        let mut solo = record(Place::Worker, "solo", Some("s"));
        solo.parent = Some("l".into());
        link(
            &[
                record(Place::Lead, "boss", Some("l")),
                mission,
                worker,
                solo,
            ],
            &mut agents,
        );
        let got: Vec<_> = agents
            .iter()
            .map(|a| (a.session_id.as_str(), a.place, a.parent.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("l", Place::Lead, None),
                ("m", Place::Mission, Some("l")),
                ("w", Place::Worker, Some("m")),
                ("s", Place::Worker, Some("l")),
                // Same name, another directory: not the launched one.
                ("x", Place::Own, None),
            ]
        );
        assert_eq!(agents[1].objective.as_deref(), Some("Refunds"));
    }

    #[test]
    fn a_stopped_worker_names_the_lead_that_is_gone() {
        let mut solo = record(Place::Worker, "solo", Some("s"));
        solo.parent = Some("0123456789".into());
        let name = |id: &str| (id == "0123456789").then(|| "boss".to_owned());
        let said = |record: &LaunchRecord, agents: &mut Vec<UiAgent>, name: &dyn Fn(&str) -> _| {
            link(std::slice::from_ref(record), agents);
            former_leads(std::slice::from_ref(record), agents, name);
            agents.remove(0).former_lead
        };
        let one = || vec![agent("s", "solo", "/work")];
        assert_eq!(said(&solo, &mut one(), &name).as_deref(), Some("boss"));
        let unknown = said(&solo, &mut one(), &|_| None);
        assert_eq!(unknown.as_deref(), Some("01234567"));
        // It runs, its lead is listed, or a mission has it or left it.
        let mut alive = one();
        alive[0].alive = true;
        assert_eq!(said(&solo, &mut alive, &name), None);
        let mut listed = one();
        listed.push(agent("0123456789", "boss", "/work"));
        assert_eq!(said(&solo, &mut listed, &name), None);
        let mut of = solo.clone();
        of.mission = Some("refunds".into());
        assert_eq!(said(&of, &mut one(), &name), None);
        let mut left = solo.clone();
        left.left_by = Some("refunds".into());
        assert_eq!(said(&left, &mut one(), &name), None);
    }

    #[test]
    fn a_mission_keeps_its_agents_and_who_asked_for_it() {
        let mut mission = record(Place::Mission, "refunds", Some("m"));
        mission.mission = Some("refunds".into());
        mission.objective = Some("Refunds".into());
        mission.parent = Some("l".into());
        let mut worker = record(Place::Worker, "cart", Some("w"));
        worker.mission = Some("refunds".into());
        let solo_boss = record(Place::Lead, "solo-boss", Some("sb"));
        let mut asked = record(Place::Worker, "asked", Some("a"));
        asked.parent = Some("sb".into());
        let records = [
            record(Place::Lead, "boss", Some("l")),
            record(Place::Lead, "idle-boss", Some("i")),
            mission,
            worker,
            record(Place::Worker, "solo", Some("s")),
            solo_boss,
            asked,
        ];
        let kept: Vec<_> = lasting(&records).map(|r| r.name.as_str()).collect();
        assert_eq!(kept, ["boss", "refunds", "cart", "solo-boss"]);
        let mut agents = vec![agent("l", "boss", "/work"), agent("s", "solo", "/work")];
        keep(&records, &mut agents, &|_| false);
        assert!(agents[0].kept && !agents[1].kept);
        assert_eq!(
            open_missions(&records),
            [MissionCard {
                name: "refunds".into(),
                objective: Some("Refunds".into()),
                launch: Some("refunds".into()),
                parent: Some("l".into()),
                ..MissionCard::default()
            }]
        );
    }

    #[test]
    fn what_a_closed_mission_left_stays_listed_while_it_has_a_worktree() {
        let mut left = record(Place::Worker, "cart", Some("w"));
        left.left_by = Some("refunds".into());
        let records = [left];
        let mut agents = vec![agent("w", "cart", "/work/.claude/worktrees/cart")];
        link(&records, &mut agents);
        assert_eq!(agents[0].left_by.as_deref(), Some("refunds"));
        assert_eq!(agents[0].mission, None);
        keep(&records, &mut agents, &|_| true);
        assert!(agents[0].kept);
        keep(&records, &mut agents, &|_| false);
        assert!(!agents[0].kept);
        // Its work landed: only what it did not commit keeps it.
        let changes = |dirty| volee_proto::ui::Changes {
            merged: true,
            dirty,
            ..volee_proto::ui::Changes::default()
        };
        agents[0].changes = Some(changes(true));
        keep(&records, &mut agents, &|_| true);
        assert!(agents[0].kept);
        agents[0].changes = Some(changes(false));
        keep(&records, &mut agents, &|_| true);
        assert!(!agents[0].kept);
    }

    #[test]
    fn what_a_closed_mission_left_does_not_keep_its_stopped_lead() {
        let mut left = record(Place::Worker, "cart", Some("w"));
        left.left_by = Some("refunds".into());
        left.parent = Some("l".into());
        let mut records = [record(Place::Lead, "boss", Some("l")), left];
        let names = |records: &[LaunchRecord]| -> Vec<String> {
            lasting(records).map(|r| r.name.clone()).collect()
        };
        assert_eq!(names(&records), ["cart"]);
        records[1].left_by = None;
        assert_eq!(names(&records), ["boss"]);
    }

    #[test]
    fn a_session_that_is_not_listed_links_nobody() {
        let mut agents = vec![agent("a", "cart", "/work")];
        link(&[record(Place::Worker, "cart", Some("gone"))], &mut agents);
        assert_eq!(agents[0].place, Place::Own);
    }

    #[test]
    fn only_a_coordinated_worker_is_said_to_be_done_with_its_mission() {
        for (no_session, said) in [(true, OnMission::Shared), (false, OnMission::Delivered)] {
            let mut agents = vec![agent("w", "cart", "/work/.claude/worktrees/cart")];
            agents[0].state = Some(AgentState::Idle);
            agents[0].changes = Some(volee_proto::ui::Changes {
                ahead: 1,
                ..Default::default()
            });
            let records = [
                LaunchRecord {
                    mission: Some("cart".to_owned()),
                    no_session,
                    ..record(Place::Mission, "mission", None)
                },
                LaunchRecord {
                    mission: Some("cart".to_owned()),
                    seat: Some(Seat {
                        branch: "mission/cart".to_owned(),
                        ..Seat::default()
                    }),
                    ..record(Place::Worker, "cart", Some("w"))
                },
            ];
            link(&records, &mut agents);
            assert_eq!(agents[0].on_mission, Some(said), "{no_session}");
        }
    }
}
