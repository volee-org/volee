//! Who works for whom, from what volee launched. It is applied after the
//! registry of rex-cockpit (`lab`), which only speaks for what volee did not
//! launch.

use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, UiAgent};

/// The listed agent of a record: by session id when volee knows it, else the
/// one of that name in or under the launch directory.
fn agent_of<'a>(record: &LaunchRecord, agents: &'a [UiAgent]) -> Option<&'a UiAgent> {
    match &record.session_id {
        Some(session) => agents.iter().find(|a| &a.session_id == session),
        None => agents.iter().rfind(|a| {
            a.name.as_deref() == Some(record.name.as_str()) && a.cwd.starts_with(&record.cwd)
        }),
    }
}

/// Sets the place, the mission, its objective and the parent of each agent
/// volee launched. `records` are the open ones, the oldest first: a later
/// one wins.
pub(super) fn link(records: &[LaunchRecord], agents: &mut [UiAgent]) {
    let found: Vec<(&LaunchRecord, String)> = records
        .iter()
        .filter_map(|record| Some((record, agent_of(record, agents)?.session_id.clone())))
        .collect();
    for (record, session) in &found {
        if let Some(agent) = agents.iter_mut().find(|a| &a.session_id == session) {
            agent.place = record.kind;
            agent.mission.clone_from(&record.mission);
            agent.objective.clone_from(&record.objective);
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
    fn a_session_that_is_not_listed_links_nobody() {
        let mut agents = vec![agent("a", "cart", "/work")];
        link(&[record(Place::Worker, "cart", Some("gone"))], &mut agents);
        assert_eq!(agents[0].place, Place::Own);
    }
}
