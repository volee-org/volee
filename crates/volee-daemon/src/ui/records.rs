//! Who works for whom, from what volee launched. It is applied after the
//! external agent registry, which only speaks for what volee did not launch.

use std::collections::{BTreeMap, BTreeSet};

use volee_core::AgentState;
use volee_proto::records::{LaunchRecord, Seat};
use volee_proto::ui::{MayBe, MissionCard, OnMission, Place, TakenOver, UiAgent};
use volee_proto::work::{Action, Step, TreeCard, VersionCard};

use crate::missions::STARTS_MS;
use crate::prepare::cards::{is_card_of, was_started};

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
                || asked.iter().any(|id| record.is_of(id))
        })
}

/// Marks the agents that stay listed after their session ended.
/// One a closed mission left does only while `in_worktree` says it still has
/// one, and until its work is proven merged with nothing uncommitted: after
/// that, nothing of it is left to look at. Worktrees still lists the worktree.
/// Until git answered for it once, nobody knows whether its work landed: it does not come
/// back for that time, nor when git is silent about work that was proven merged. An error
/// is an answer, and one may last: `failed` says that nothing could be read at all. Work
/// that nobody could read is shown.
pub(super) fn keep(
    records: &[LaunchRecord],
    agents: &mut [UiAgent],
    failed: bool,
    in_worktree: &dyn Fn(&UiAgent) -> bool,
) {
    let kept: BTreeSet<String> = lasting(records)
        .filter_map(|record| Some((record, agent_of(record, agents)?)))
        .filter(|(record, agent)| {
            let landed = agent.changes.is_some_and(|c| c.merged && !c.dirty)
                // Read elsewhere, they say nothing of its work.
                && agent.worked_in.is_none();
            let silent = agent.git_silence.as_ref().is_some_and(|it| !it.fails);
            let read = failed || agent.changes.is_some() || !(agent.unread || silent);
            record.left_by.is_none() || (read && in_worktree(agent) && !landed)
        })
        .map(|(_, agent)| agent.session_id.clone())
        .collect();
    let lasts: BTreeSet<&str> = lasting(records).map(|record| record.id.as_str()).collect();
    for agent in agents {
        let mut may_be = agent.may_be.iter().flat_map(MayBe::all);
        agent.kept = kept.contains(&agent.session_id)
            || may_be.any(|launch| lasts.contains(launch.launch.as_str()));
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
    card.grew_at = record.grew.as_ref().map(|grew| grew.at);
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

/// The listed agent of a record, by the id of its session only: a name and a
/// folder are anybody's. Before it has a session, the card that stands for it.
fn agent_of<'a>(record: &LaunchRecord, agents: &'a [UiAgent]) -> Option<&'a UiAgent> {
    let session = agents.iter().find(|a| record.is_of(&a.session_id));
    session.or_else(|| agents.iter().find(|a| is_card_of(record, a)))
}

/// Says of each session on its own that it may be the agent of a launch whose
/// session nobody knows, when it has its name and its folder, or when it is the one its
/// client named. That one goes first, then the oldest, and none hides another. It is given
/// nothing for that. `said` tells the sessions the person, or a lead, already
/// said something of. After [`link`], and once the launches that wait for their
/// project have their card.
pub(super) fn doubt(
    records: &[LaunchRecord],
    agents: &mut [UiAgent],
    said: &dyn Fn(&str) -> bool,
    now: i64,
) {
    // Its client says which session came in the time a launch takes.
    let starts = |record: &LaunchRecord| record.starts_at.is_some_and(|at| now - at < STARTS_MS);
    let may_come = |record: &LaunchRecord, agents: &[UiAgent]| {
        let its = agents
            .iter()
            .find(|a| a.launch.as_ref() == Some(&record.id));
        // The card of one that nothing showed stands for it, and it may be there. Its
        // client said so, or the time is over: nothing more comes from it.
        let lost = |a: &UiAgent| a.preparation.as_ref().is_some_and(was_started);
        its.map_or_else(|| starts(record), |agent| !lost(agent))
    };
    let open = |record: &&LaunchRecord| {
        record.is_unproven() && !record.no_session && record.done_at.is_none()
    };
    let mut found: BTreeMap<String, Vec<(bool, MayBe)>> = BTreeMap::new();
    for record in records.iter().filter(open) {
        if may_come(record, agents) {
            continue;
        }
        // One its client named may have another name by now, and work elsewhere.
        let named = record.as_said();
        let is_like = |agent: &UiAgent| {
            agent.name.as_ref() == Some(&record.name) && agent.cwd.starts_with(&record.cwd)
        };
        let its = |agent: &&UiAgent| {
            agent.place == Place::Own
                && agent.launch.is_none()
                && (named.is_of(&agent.session_id) || is_like(agent))
                && !said(&agent.session_id)
        };
        for agent in agents.iter().filter(its) {
            let may_be = MayBe {
                launch: record.id.clone(),
                place: record.kind,
                mission: record.mission.clone(),
                ..MayBe::default()
            };
            let is_named = named.is_of(&agent.session_id);
            let its = found.entry(agent.session_id.clone()).or_default();
            its.push((is_named, may_be));
        }
    }
    for agent in agents {
        if let Some(mut its) = found.remove(&agent.session_id) {
            // The records are the oldest first, and those of one kind stay so.
            its.sort_by_key(|(is_named, _)| !is_named);
            let mut its = its.into_iter().map(|(_, may_be)| may_be);
            agent.may_be = its.next().map(|first| MayBe {
                others: its.collect(),
                ..first
            });
        }
    }
}

fn alone(may_be: MayBe) -> MayBe {
    MayBe {
        others: Vec::new(),
        ..may_be
    }
}

/// Says of a session on its own that a launched agent may go on in it, after a
/// `/clear` or the left arrow that nothing proves (ADR 0063): `into` gives that
/// session for the one the agent had. The agent keeps its launch until the person
/// says what the other one is. After [`link`].
pub(super) fn may_go_on(
    agents: &mut [UiAgent],
    said: &dyn Fn(&str) -> bool,
    into: &dyn Fn(&str) -> Option<String>,
) {
    let of = |agent: &UiAgent| {
        let launch = agent.launch.clone().filter(|_| !agent.alive)?;
        let session = into(&agent.session_id)?;
        let may_be = MayBe {
            launch,
            place: agent.place,
            mission: agent.mission.clone(),
            went_from: Some(agent.session_id.clone()),
            others: Vec::new(),
        };
        Some((session, may_be))
    };
    let found: Vec<_> = agents.iter().filter_map(of).collect();
    for (session, may_be) in found {
        let mut its = agents.iter_mut().filter(|a| a.session_id == session);
        if let Some(agent) = its.next()
            && agent.place == Place::Own
            && agent.launch.is_none()
            && !said(&session)
        {
            let known = agent.may_be.take();
            agent.may_be = Some(MayBe {
                others: known
                    .iter()
                    .flat_map(MayBe::all)
                    .cloned()
                    .map(alone)
                    .collect(),
                ..may_be
            });
        }
    }
}

/// Whether git was read where `seat` says the agent works, on the branch it was
/// given there: what it commits is then on the branch of its mission, or
/// compared with it. An agent may go to another folder or another branch, and
/// what it commits there is on no branch of the mission.
fn at_its_seat(seat: &Seat, agent: &UiAgent) -> bool {
    let real = |path: &std::path::Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let on = if seat.own {
        // Its base is that branch only for the branch made to deliver there.
        agent.branch.is_some() && agent.base.as_ref() == Some(&seat.branch)
    } else {
        agent.branch.as_ref() == Some(&seat.branch)
    };
    on && (agent.cwd.starts_with(&seat.folder) || real(&agent.cwd).starts_with(real(&seat.folder)))
}

/// Whether a worker has something left to deliver. Only one that somebody
/// coordinates can be ended once it has not (ADR 0050): the branch of a mission
/// is in no base yet.
///
/// `None` when it has no open mission, or works elsewhere than on its branch:
/// the numbers are then its own, and nothing is said to be delivered.
fn on_mission(
    records: &[LaunchRecord],
    record: &LaunchRecord,
    agent: &UiAgent,
) -> Option<OnMission> {
    let seat = record.seat.as_ref()?;
    let mission = crate::missions::record_of(records, record.mission.as_deref()?)?;
    if !at_its_seat(seat, agent) {
        return None;
    }
    let coordinated = !mission.no_session;
    let rests = matches!(agent.state, Some(AgentState::Idle | AgentState::Done));
    // One that wrote nothing yet has delivered nothing.
    let delivered = record.wrote_at.is_some()
        && agent.git_silence.is_none()
        && agent
            .changes
            .is_some_and(|changes| !changes.dirty && (!seat.own || changes.ahead == 0));
    Some(match (coordinated && rests && delivered, seat.own) {
        (true, _) => OnMission::Delivered,
        (false, true) => OnMission::Beside,
        (false, false) => OnMission::Shared,
    })
}

/// Says when the launch of each agent was first written: the order they were
/// launched in. One that volee did not launch has none.
pub(super) fn since(opened: &BTreeMap<String, i64>, agents: &mut [UiAgent]) {
    for agent in agents {
        let launch = agent.launch.as_ref();
        agent.launched_at = launch.and_then(|id| opened.get(id).copied());
    }
}

/// The number of the action the agent of `record` does now.
fn doing(records: &[LaunchRecord], record: &LaunchRecord) -> Option<u32> {
    let mission = crate::missions::record_of(records, record.mission.as_deref()?)?;
    let its = |a: &&Action| a.state == Step::Doing && a.agent.as_ref() == Some(&record.id);
    let doing = mission.actions.iter().filter(its);
    doing.max_by_key(|a| a.started_at).map(|a| a.id)
}

/// Sets the place, the mission, its objective and the parent of each agent
/// volee launched. `records` are the open ones, the oldest first: a later
/// one wins.
pub(super) fn link(records: &[LaunchRecord], agents: &mut [UiAgent]) -> Vec<String> {
    let found: Vec<(&LaunchRecord, String)> = records
        .iter()
        .filter_map(|record| Some((record, agent_of(record, agents)?.session_id.clone())))
        .collect();
    for (record, session) in &found {
        if let Some(agent) = agents.iter_mut().find(|a| &a.session_id == session) {
            // Claude Code, or the person in it, can give its session another one:
            // people and leads go on with the name it was launched with.
            let now = agent.name.replace(record.name.clone());
            agent.session_name = now.filter(|now| *now != record.name);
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
            agent.on_mission = on_mission(records, record, agent);
            // The branch of its own is only how it delivers: the work is on the
            // mission's.
            if let Some(seat) = record.seat.as_ref().filter(|seat| seat.own)
                && agent.on_mission.is_some()
            {
                agent.branch = Some(seat.branch.clone());
                agent.base = Some(seat.branch.clone());
            }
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
        let agent = agent_of(record, agents)?;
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

    #[test]
    fn an_agent_says_when_its_launch_was_first_written() {
        let mut agents = [agent("a", "billing", "/w"), agent("b", "alone", "/w")];
        agents[0].launch = Some("lead".to_owned());
        let opened = BTreeMap::from([("lead".to_owned(), 100), ("other".to_owned(), 200)]);
        since(&opened, &mut agents);
        assert_eq!(agents[0].launched_at, Some(100));
        assert_eq!(agents[1].launched_at, None, "volee did not launch it");
        // A launch that is closed has no time: the agent has none either.
        since(&BTreeMap::new(), &mut agents);
        assert_eq!(agents[0].launched_at, None);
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
        let mut worker = record(Place::Worker, "cart", Some("w"));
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

    const CAME: &str = "28ea197e-1111-4222-8333-444455556666";

    #[test]
    fn an_agent_is_called_by_its_launch_whatever_its_session_is_called() {
        let mut worker = record(Place::Worker, "cart", None);
        worker.session_id = Some(CAME.into());
        worker.mission = Some("refunds".into());
        let mut agents = vec![
            agent(CAME, "rhone river question", "/work/.claude/worktrees/cart"),
            agent("mine", "notes", "/work"),
        ];
        link(std::slice::from_ref(&worker), &mut agents);
        assert_eq!(agents[0].name.as_deref(), Some("cart"));
        assert_eq!(agents[1].name.as_deref(), Some("notes"), "not launched");
        // As `volee tell` looks for it.
        let snapshot = volee_proto::ui::Snapshot {
            agents,
            ..Default::default()
        };
        let found = crate::letters::addressee(&snapshot, "cart").unwrap();
        assert_eq!(found.session_id, CAME);
        // And by the name its session has now.
        assert_eq!(
            snapshot.agents[0].session_name.as_deref(),
            Some("rhone river question")
        );
        let found = crate::letters::addressee(&snapshot, "rhone river question").unwrap();
        assert_eq!(found.session_id, CAME);
        assert_eq!(snapshot.agents[1].session_name, None);
    }

    #[test]
    fn a_name_and_a_folder_give_no_role() {
        let mut worker = record(Place::Worker, "cart", None);
        worker.mission = Some("refunds".into());
        worker.parent = Some("l".into());
        let both = || {
            vec![
                agent("mine", "cart", "/work/.claude/worktrees/cart"),
                agent(CAME, "cart", "/work/.claude/worktrees/cart"),
                agent("l", "boss", "/work"),
            ]
        };
        let nobody = |_: &str| false;
        // Nothing says which came: the two may be it, and neither is.
        let mut agents = both();
        let none: [String; 0] = [];
        assert_eq!(link(std::slice::from_ref(&worker), &mut agents), none);
        doubt(std::slice::from_ref(&worker), &mut agents, &nobody, 0);
        for agent in &agents[..2] {
            assert_eq!(
                (agent.place, &agent.mission, &agent.parent, &agent.launch),
                (Place::Own, &None, &None, &None)
            );
            assert_eq!(
                agent.may_be.as_ref().unwrap().what(),
                "the worker of refunds"
            );
        }
        assert_eq!(agents[2].may_be, None);
        // It is still looked at once it stopped.
        keep(std::slice::from_ref(&worker), &mut agents, false, &|_| {
            false
        });
        assert_eq!(agents.iter().filter(|a| a.kept).count(), 2);
        // What the person said of one settles it.
        let mut agents = both();
        doubt(
            std::slice::from_ref(&worker),
            &mut agents,
            &|s| s == "mine",
            0,
        );
        assert_eq!(
            (agents[0].may_be.is_none(), agents[1].may_be.is_some()),
            (true, true)
        );
        // The start of an id does: the other is nothing to it.
        worker.short_id = Some("28ea197e".into());
        let mut agents = both();
        assert_eq!(link(std::slice::from_ref(&worker), &mut agents), [CAME]);
        doubt(std::slice::from_ref(&worker), &mut agents, &nobody, 0);
        assert_eq!((agents[0].place, &agents[0].may_be), (Place::Own, &None));
        assert_eq!((agents[1].place, &agents[1].may_be), (Place::Worker, &None));
    }

    /// Two missions may each have a worker of one name in one repository.
    #[test]
    fn a_session_that_may_be_of_two_launches_says_both() {
        let of = |id: &str, mission: &str| {
            let mut worker = record(Place::Worker, "cart", None);
            (worker.id, worker.mission) = (id.to_owned(), Some(mission.to_owned()));
            worker
        };
        let nobody = |_: &str| false;
        let launches = |agents: &[UiAgent]| -> Vec<String> {
            let its = agents[0].may_be.iter().flat_map(MayBe::all);
            its.map(|its| its.launch.clone()).collect()
        };
        let scene = || vec![agent(CAME, "cart", "/work"), agent("old", "x", "/work")];
        let mut both = [of("a", "refunds"), of("b", "taxes")];
        let mut agents = scene();
        doubt(&both, &mut agents, &nobody, 0);
        assert_eq!(launches(&agents), ["a", "b"], "the oldest first");
        // The one whose client named it goes first.
        both[1].said = Some(volee_proto::records::SaidSession {
            session_id: None,
            short_id: Some("28ea197e".to_owned()),
        });
        let mut agents = scene();
        doubt(&both, &mut agents, &nobody, 0);
        assert_eq!(launches(&agents), ["b", "a"]);
        // Where another agent may go on hides neither.
        agents[1].launch = Some("c".to_owned());
        agents[1].alive = false;
        let into = |session: &str| (session == "old").then(|| CAME.to_owned());
        may_go_on(&mut agents, &nobody, &into);
        assert_eq!(launches(&agents), ["c", "b", "a"]);
    }

    #[test]
    fn a_launch_that_starts_or_was_released_is_nobody_yet() {
        let mut worker = record(Place::Worker, "cart", None);
        let of = |worker: &LaunchRecord, now: i64| {
            let mut agents = vec![agent("s", "cart", "/work")];
            doubt(std::slice::from_ref(worker), &mut agents, &|_| false, now);
            agents.remove(0).may_be.is_some()
        };
        assert!(of(&worker, 0));
        worker.starts_at = Some(1_000);
        assert!(!of(&worker, 1_000 + STARTS_MS - 1));
        assert!(of(&worker, 1_000 + STARTS_MS));
        worker.done_at = Some(1);
        assert!(!of(&worker, 1_000 + STARTS_MS));
        // Its project is prepared: its card stands for it.
        worker.done_at = None;
        let mut card = agent("launch:cart", "cart", "/work");
        card.launch = Some("cart".to_owned());
        let mut agents = vec![agent("s", "cart", "/work"), card];
        doubt(&[worker], &mut agents, &|_| false, i64::MAX);
        assert_eq!(agents[0].may_be, None);
        // It was to start, and nothing showed it: the other may be it.
        agents[1].preparation = Some(volee_proto::prepare::Preparation {
            phase: volee_proto::prepare::Phase::Failed,
            step: crate::prepare::STARTING.to_owned(),
            ..Default::default()
        });
        doubt(&[worker_of_cart()], &mut agents, &|_| false, i64::MAX);
        assert!(agents[0].may_be.is_some());
    }

    fn worker_of_cart() -> LaunchRecord {
        record(Place::Worker, "cart", None)
    }

    /// A `/clear` nothing proves: the role stays with the session that is gone, and
    /// the one that runs says whose it may be.
    #[test]
    fn a_session_an_agent_may_go_on_in_says_so() {
        let mut worker = record(Place::Worker, "cart", Some("old"));
        worker.mission = Some("refunds".into());
        let scene = || {
            let mut gone = agent("old", "cart", "/work");
            gone.alive = false;
            let mut agents = vec![
                gone,
                agent("new", "other", "/work"),
                agent("x", "cart", "/work"),
            ];
            link(std::slice::from_ref(&worker), &mut agents);
            agents
        };
        let into = |session: &str| (session == "old").then(|| "new".to_owned());
        let mut agents = scene();
        may_go_on(&mut agents, &|_| false, &into);
        let may_be = agents[1].may_be.clone().unwrap();
        assert_eq!(may_be.what(), "the worker of refunds");
        assert!(may_be.why().contains("may go on"), "{}", may_be.why());
        assert_eq!((agents[1].place, &agents[1].launch), (Place::Own, &None));
        assert_eq!(agents[2].may_be, None, "a name alone says nothing");
        // Said, running, or with no doubt: nothing to add.
        let mut agents = scene();
        may_go_on(&mut agents, &|session| session == "new", &into);
        assert_eq!(agents[1].may_be, None);
        let mut agents = scene();
        agents[0].alive = true;
        may_go_on(&mut agents, &|_| false, &into);
        assert_eq!(agents[1].may_be, None);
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
        keep(&records, &mut agents, false, &|_| false);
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
        keep(&records, &mut agents, false, &|_| true);
        assert!(agents[0].kept);
        keep(&records, &mut agents, false, &|_| false);
        assert!(!agents[0].kept);
        // Its work landed: only what it did not commit keeps it.
        let changes = |dirty| volee_proto::ui::Changes {
            merged: true,
            dirty,
            ..volee_proto::ui::Changes::default()
        };
        agents[0].changes = Some(changes(true));
        keep(&records, &mut agents, false, &|_| true);
        assert!(agents[0].kept);
        agents[0].changes = Some(changes(false));
        keep(&records, &mut agents, false, &|_| true);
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

    const TREE: &str = "/work/.claude/worktrees/cart";

    /// A worker at rest with one commit, its mission, and its seat; `change`
    /// says what differs.
    fn rests(own: bool, change: impl Fn(&mut Vec<LaunchRecord>, &mut UiAgent)) -> UiAgent {
        let mut one = agent("w", "cart", TREE);
        one.alive = true;
        one.state = Some(AgentState::Idle);
        one.changes = Some(volee_proto::ui::Changes {
            ahead: u32::from(!own),
            ..Default::default()
        });
        let of_it = Some("cart".to_owned());
        (one.branch, one.base) = if own {
            (Some("worktree-cart".into()), Some("mission/cart".into()))
        } else {
            (Some("mission/cart".into()), Some("main".into()))
        };
        let mut records = vec![
            LaunchRecord {
                mission: of_it.clone(),
                ..record(Place::Mission, "mission", None)
            },
            LaunchRecord {
                mission: of_it,
                seat: Some(Seat {
                    branch: "mission/cart".to_owned(),
                    folder: TREE.into(),
                    own,
                    ..Seat::default()
                }),
                wrote_at: Some(1),
                ..record(Place::Worker, "cart", Some("w"))
            },
        ];
        change(&mut records, &mut one);
        let mut agents = [one];
        link(&records, &mut agents);
        let [one] = agents;
        one
    }

    #[test]
    fn only_a_coordinated_worker_is_said_to_be_done_with_its_mission() {
        for (own, alone) in [(false, OnMission::Shared), (true, OnMission::Beside)] {
            let said = rests(own, |_, _| {}).on_mission;
            assert_eq!(said, Some(OnMission::Delivered), "{own}");
            let said = rests(own, |records, _| records[0].no_session = true);
            assert_eq!(said.on_mission, Some(alone), "{own}");
        }
        // It was just launched: nothing is ahead, and nothing was delivered.
        let new = rests(true, |records, _| records[1].wrote_at = None);
        assert_eq!(new.on_mission, Some(OnMission::Beside));
        let late = rests(true, |_, agent| {
            agent.changes = Some(volee_proto::ui::Changes {
                ahead: 1,
                ..Default::default()
            });
        });
        assert_eq!(late.on_mission, Some(OnMission::Beside));
    }

    #[test]
    fn nothing_is_said_delivered_when_the_commit_is_on_no_branch_of_the_mission() {
        type Change = fn(&mut Vec<LaunchRecord>, &mut UiAgent);
        let ways: [(&str, Change); 6] = [
            ("its mission was closed", |records, _| {
                records.remove(0);
                records[0].mission = None;
                records[0].left_by = Some("cart".to_owned());
            }),
            ("its mission is no longer open", |records, _| {
                records.remove(0);
            }),
            ("it went to another branch", |_, agent| {
                agent.branch = Some("try".to_owned());
                agent.base = Some("main".to_owned());
            }),
            ("it is on no branch", |_, agent| {
                (agent.branch, agent.base) = (None, Some("mission/cart".to_owned()));
            }),
            ("it works in another folder", |_, agent| {
                agent.cwd = "/work/other".into();
            }),
            ("git was not read", |_, agent| {
                (agent.branch, agent.base, agent.changes) = (None, None, None);
            }),
        ];
        for own in [false, true] {
            for (why, change) in &ways {
                let before = rests(own, |_, _| {});
                let after = rests(own, change);
                assert_eq!(after.on_mission, None, "{own} {why}");
                // Nor in words, for its lead: these are not the mission's.
                let shown = after.branch.is_some() && after.branch == after.base;
                assert!(!shown, "{own} {why}");
                assert_eq!(before.branch.as_deref(), Some("mission/cart"));
            }
        }
    }
}
