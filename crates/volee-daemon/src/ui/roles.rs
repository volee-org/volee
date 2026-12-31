//! The roles the person linked, from `roles.json` in volee's state
//! directory. They are applied last: they win over the registry of
//! rex-cockpit and over what volee launched.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RoleRecord, RolesFile};
use volee_proto::ui::{MissionCard, Place, UiAgent};

/// The file, or an empty one when it is missing or unreadable.
pub(crate) fn read(path: &Path) -> RolesFile {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// One reader and writer of the file at a time.
static LOCK: Mutex<()> = Mutex::new(());

/// Lets `change` change the file, and writes it when it says that it did.
/// Whether it did.
pub(crate) fn change(
    path: &Path,
    change: impl FnOnce(&mut RolesFile) -> bool,
) -> std::io::Result<bool> {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut file = read(path);
    let changed = change(&mut file);
    if changed {
        write(path, &file)?;
    }
    Ok(changed)
}

/// Writes the file whole, through a temporary file beside it.
pub(super) fn write(path: &Path, file: &RolesFile) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(file).map_err(std::io::Error::other)?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(temporary, path)
}

/// The listed lead `reference` names: its id, the start of its id, or its
/// name.
pub(super) fn lead_of(reference: &str, agents: &[UiAgent]) -> Option<String> {
    let leads = || agents.iter().filter(|a| a.place == Place::Lead);
    leads()
        .find(|a| a.session_id == reference || a.name.as_deref() == Some(reference))
        .or_else(|| leads().find(|a| a.session_id.starts_with(reference)))
        .map(|a| a.session_id.clone())
}

/// The one listed session `reference` names: its id, the start of its id or
/// its name; an error says why when it names none or several. A name that an
/// agent took with it into another session means that one, and not the session it
/// left (ADR 0063).
pub(super) fn session_of(reference: &str, agents: &[UiAgent]) -> Result<String, String> {
    match volee_proto::mission::agents_named(agents, reference).as_slice() {
        [one] => Ok(one.session_id.clone()),
        [] => Err(format!(
            "no listed session is named or numbered {reference}"
        )),
        many => Err(format!(
            "{reference} names {} sessions, {}: use the name of one, or more of its id",
            many.len(),
            volee_proto::mission::each_named(many)
        )),
    }
}

/// Sets the place, the mission and the parent of the sessions the file names,
/// and adds the missions their coordinators make.
pub(super) fn apply(file: &RolesFile, agents: &mut [UiAgent], missions: &mut Vec<MissionCard>) {
    let known: Vec<&RoleRecord> = file
        .roles
        .iter()
        .filter(|r| agents.iter().any(|a| a.session_id == r.session_id))
        .collect();
    for record in &known {
        let Some(agent) = agents
            .iter_mut()
            .find(|a| a.session_id == record.session_id)
        else {
            continue;
        };
        agent.parent = None;
        agent.role_source = Some(record.source);
        match &record.role {
            Role::Lead => {
                agent.place = Place::Lead;
                agent.mission = None;
                agent.objective = None;
            }
            Role::Coordinator {
                mission, objective, ..
            } => {
                agent.place = Place::Mission;
                agent.mission = Some(mission.clone());
                agent.objective.clone_from(objective);
            }
            Role::Worker { mission, .. } => {
                agent.place = Place::Worker;
                agent.mission.clone_from(mission);
                agent.objective = None;
            }
            Role::Alone => {
                agent.place = Place::Own;
                agent.mission = None;
                agent.objective = None;
            }
        }
    }
    // Parents once every place is known.
    for record in &known {
        let parent = match &record.role {
            Role::Coordinator {
                lead: Some(lead), ..
            } => lead_of(lead, agents),
            Role::Worker { mission, lead } => mission
                .as_ref()
                .and_then(|mission| {
                    agents
                        .iter()
                        .find(|a| a.place == Place::Mission && a.mission.as_ref() == Some(mission))
                })
                .map(|a| a.session_id.clone())
                .or_else(|| lead.as_deref().and_then(|lead| lead_of(lead, agents))),
            _ => None,
        };
        if let Some(agent) = agents
            .iter_mut()
            .find(|a| a.session_id == record.session_id)
        {
            agent.parent = parent;
        }
    }
    // Who was linked to a mission since it was opened leads those launched there.
    for card in missions.iter_mut().filter(|m| m.closed_on.is_none()) {
        if agents.iter().any(|a| is_line_of(a, &card.name)) {
            card.no_session = false;
        }
        let linked = crate::missions::linked_coordinator(agents, &card.name);
        let Some(id) = linked.map(|agent| agent.session_id.clone()) else {
            continue;
        };
        // Linked under nobody, it is under who asked for the mission.
        let lead = card
            .parent
            .as_deref()
            .and_then(|lead| lead_of(lead, agents));
        for agent in agents.iter_mut() {
            if agent.session_id == id {
                agent.parent = agent.parent.take().or_else(|| lead.clone());
            } else if agent.place == Place::Worker && agent.mission.as_ref() == Some(&card.name) {
                agent.parent = Some(id.clone());
            }
        }
    }
    // The launch alone said that it is in no mission.
    for agent in agents.iter_mut() {
        agent.before_missions = agent.outside_missions();
    }
    // A mission stays open until it is closed, even when the session of its
    // coordinator is gone.
    for record in &file.roles {
        if let Role::Coordinator {
            mission, objective, ..
        } = &record.role
            && !missions.iter().any(|m| &m.name == mission)
        {
            missions.push(MissionCard {
                name: mission.clone(),
                objective: objective.clone(),
                ..MissionCard::default()
            });
        }
    }
}

/// Whether a coordinator linked to the mission `name` is its line on screen: also once its
/// session ended, or while another one is there too. That gives no right.
fn is_line_of(agent: &UiAgent, name: &str) -> bool {
    agent.place == Place::Mission
        && agent.mission.as_deref() == Some(name)
        && crate::trees::is_linked(agent)
        && (agent.alive || agent.kept)
}

/// The mission a role is part of.
fn mission_of(role: &Role) -> Option<&str> {
    match role {
        Role::Coordinator { mission, .. } => Some(mission),
        Role::Worker { mission, .. } => mission.as_deref(),
        Role::Lead | Role::Alone => None,
    }
}

/// Leaves out the links that are not of the mission that has their name now:
/// one that is not newer than `begun`, when that mission was opened or, for one
/// that only links make, when the last of that name was closed.
pub(super) fn of_now(file: &mut RolesFile, begun: &dyn Fn(&str) -> Option<i64>) {
    file.roles.retain(|linked| {
        let begun = mission_of(&linked.role).and_then(begun);
        begun.is_none_or(|begun| linked.at > begun)
    });
}

/// The linked sessions of `mission` as launches, so that closing treats them
/// as those volee launched.
pub(super) fn as_launches(
    file: &RolesFile,
    mission: &str,
    agents: &[UiAgent],
) -> Vec<LaunchRecord> {
    file.roles
        .iter()
        .filter(|record| mission_of(&record.role) == Some(mission))
        .map(|record| {
            let agent = agents.iter().find(|a| a.session_id == record.session_id);
            let (kind, objective, lead) = match &record.role {
                Role::Coordinator {
                    objective, lead, ..
                } => (Place::Mission, objective.clone(), lead.as_deref()),
                _ => (Place::Worker, None, None),
            };
            LaunchRecord {
                id: format!("linked-{}", record.session_id),
                kind,
                name: record
                    .name
                    .clone()
                    .unwrap_or_else(|| record.session_id.chars().take(8).collect()),
                session_id: Some(record.session_id.clone()),
                mission: Some(mission.to_owned()),
                objective,
                parent: lead.and_then(|lead| lead_of(lead, agents)),
                cwd: agent.map(|a| a.cwd.clone()).unwrap_or_default(),
                ..LaunchRecord::default()
            }
        })
        .collect()
}

/// The open launches with the roles the person linked over them, and those of
/// the sessions volee did not launch: who stays listed once its session ended
/// is asked of both. A session linked to nothing says nothing of that.
pub(crate) fn over(file: &RolesFile, launches: &[LaunchRecord]) -> Vec<LaunchRecord> {
    let mut records = launches.to_vec();
    for linked in &file.roles {
        let (kind, mission, lead) = match &linked.role {
            Role::Lead => (Place::Lead, None, &None),
            Role::Coordinator { mission, lead, .. } => (Place::Mission, Some(mission), lead),
            Role::Worker { mission, lead } => (Place::Worker, mission.as_ref(), lead),
            Role::Alone => continue,
        };
        // A lead is named by its id or, by an older volee, by its name.
        let parent = lead.as_deref().map(|lead| {
            let named = |r: &&RoleRecord| r.role == Role::Lead && r.name.as_deref() == Some(lead);
            let boss = |r: &&LaunchRecord| r.kind == Place::Lead && r.name == lead;
            let by_link = file.roles.iter().rfind(named).map(|r| &r.session_id);
            by_link
                .or_else(|| launches.iter().rfind(boss)?.session_id.as_ref())
                .map_or_else(|| lead.to_owned(), Clone::clone)
        });
        let session = Some(&linked.session_id);
        let at = records
            .iter()
            .rposition(|r| r.session_id.as_ref() == session);
        let at = at.unwrap_or_else(|| {
            records.push(LaunchRecord {
                id: format!("linked-{}", linked.session_id),
                name: linked
                    .name
                    .clone()
                    .unwrap_or_else(|| linked.session_id.chars().take(8).collect()),
                session_id: session.cloned(),
                ..LaunchRecord::default()
            });
            records.len() - 1
        });
        records[at].kind = kind;
        records[at].mission = mission.cloned();
        records[at].parent = parent;
    }
    records
}

/// Takes back the roles of a mission that is closed.
pub(super) fn forget(path: &Path, mission: &str) -> std::io::Result<()> {
    let mut file = read(path);
    let before = file.roles.len();
    file.roles
        .retain(|record| mission_of(&record.role) != Some(mission));
    if file.roles.len() == before {
        return Ok(());
    }
    write(path, &file)
}

#[cfg(test)]
mod tests {
    use volee_proto::roles::RoleSource;

    use super::*;

    fn agent(id: &str, name: &str, place: Place) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            place,
            ..UiAgent::default()
        }
    }

    fn record(session: &str, role: Role) -> RoleRecord {
        RoleRecord {
            session_id: session.to_owned(),
            name: None,
            role,
            source: RoleSource::Linked,
            at: 1,
        }
    }

    #[test]
    fn a_mission_launched_under_a_lead_linked_by_hand_is_under_it() {
        let agent = |id: &str| UiAgent {
            session_id: id.to_owned(),
            name: Some(id.to_owned()),
            cwd: "/work".into(),
            ..UiAgent::default()
        };
        let mut agents = vec![agent("hand"), agent("coord")];
        let launched = LaunchRecord {
            id: "l1".to_owned(),
            kind: Place::Mission,
            name: "coord".to_owned(),
            session_id: Some("coord".to_owned()),
            mission: Some("m2".to_owned()),
            parent: Some("hand".to_owned()),
            cwd: "/work".into(),
            ..LaunchRecord::default()
        };
        crate::ui::records::link(&[launched], &mut agents);
        let mut file = RolesFile::default();
        file.roles.push(record("hand", Role::Lead));
        apply(&file, &mut agents, &mut Vec::new());
        assert_eq!(agents[0].place, Place::Lead);
        assert_eq!(agents[1].place, Place::Mission);
        assert_eq!(agents[1].parent.as_deref(), Some("hand"));
    }

    /// Launched before the missions, then linked to one, given back, and left by
    /// a mission that closed.
    #[test]
    fn an_agent_linked_to_a_mission_is_not_outside_them() {
        let launched = LaunchRecord {
            id: "l1".to_owned(),
            kind: Place::Worker,
            name: "proto".to_owned(),
            session_id: Some("p".to_owned()),
            ..LaunchRecord::default()
        };
        let cart = record(
            "c",
            Role::Coordinator {
                mission: "cart".to_owned(),
                objective: None,
                lead: None,
            },
        );
        let worker = |mission: Option<&str>| {
            let mission = mission.map(str::to_owned);
            record(
                "p",
                Role::Worker {
                    mission,
                    lead: None,
                },
            )
        };
        // As the snapshot does: the launches, then the links.
        let read = |mut roles: Vec<RoleRecord>, closed: Option<i64>| {
            let mut agents = vec![
                agent("c", "coord", Place::Own),
                agent("p", "proto", Place::Own),
            ];
            crate::ui::records::link(std::slice::from_ref(&launched), &mut agents);
            assert!(agents[1].before_missions, "its launch names no mission");
            roles.push(cart.clone());
            let mut file = RolesFile { version: 1, roles };
            of_now(&mut file, &|name| closed.filter(|_| name == "cart"));
            apply(&file, &mut agents, &mut Vec::new());
            agents.remove(1)
        };
        let linked = read(vec![worker(Some("cart"))], None);
        assert_eq!(linked.mission.as_deref(), Some("cart"));
        assert_eq!(linked.parent.as_deref(), Some("c"));
        assert!(!linked.before_missions);
        let under_a_lead = read(vec![worker(None)], None);
        assert!(under_a_lead.before_missions, "still in no mission");
        let alone = read(vec![record("p", Role::Alone)], None);
        assert_eq!(alone.place, Place::Own);
        assert!(!alone.before_missions, "the person said that it is alone");
        for back in [
            read(Vec::new(), None),
            read(vec![worker(Some("cart"))], Some(9)),
        ] {
            assert_eq!((back.place, &back.mission), (Place::Worker, &None));
            assert!(back.before_missions, "as its launch says again");
        }
    }

    #[test]
    fn a_link_older_than_its_mission_says_nothing() {
        let worker = |at: i64, mission: Option<&str>| RoleRecord {
            at,
            ..record(
                "w",
                Role::Worker {
                    mission: mission.map(str::to_owned),
                    lead: None,
                },
            )
        };
        let mut file = RolesFile {
            version: 1,
            roles: vec![
                worker(4, Some("cart")),
                worker(5, Some("cart")),
                worker(6, Some("cart")),
                worker(1, Some("other")),
                worker(1, None),
            ],
        };
        of_now(&mut file, &|name| (name == "cart").then_some(5));
        let left: Vec<i64> = file.roles.iter().map(|r| r.at).collect();
        assert_eq!(left, [6, 1, 1]);
    }

    #[test]
    fn a_lead_and_a_mission_linked_by_hand_stay_once_their_sessions_ended() {
        let coordinator = Role::Coordinator {
            mission: "refunds".to_owned(),
            objective: None,
            lead: Some("boss".to_owned()),
        };
        let mut file = RolesFile::default();
        for (session, name, role) in [
            ("b", "boss", Role::Lead),
            ("i", "idle", Role::Lead),
            ("m", "refunds", coordinator),
            ("a", "alone", Role::Alone),
        ] {
            let mut linked = record(session, role);
            linked.name = Some(name.to_owned());
            file.roles.push(linked);
        }
        let stay = |launches: &[LaunchRecord]| -> Vec<String> {
            let records = over(&file, launches);
            let names = crate::ui::records::lasting(&records).map(|r| r.name.clone());
            names.collect()
        };
        assert_eq!(stay(&[]), ["boss", "refunds"]);
        // The same with a lead volee launched, and only its mission linked.
        file.roles.retain(|r| r.session_id != "b");
        let boss = LaunchRecord {
            kind: Place::Lead,
            name: "boss".to_owned(),
            session_id: Some("b".to_owned()),
            ..LaunchRecord::default()
        };
        let records = over(&file, std::slice::from_ref(&boss));
        let names = crate::ui::records::lasting(&records).map(|r| r.name.as_str());
        assert_eq!(names.collect::<Vec<_>>(), ["boss", "refunds"]);
        // Closed after the link, which an older volee left in the file: nobody
        // stays. Linked again since, the mission is open.
        for (closed, stay) in [(1, 0), (0, 2)] {
            let mut file = file.clone();
            of_now(&mut file, &|name| (name == "refunds").then_some(closed));
            let records = over(&file, std::slice::from_ref(&boss));
            assert_eq!(crate::ui::records::lasting(&records).count(), stay);
        }
    }

    #[test]
    fn a_link_wins_over_what_the_registry_said_and_unlinking_clears_it() {
        let mut agents = vec![
            agent("lead1", "boss", Place::Lead),
            agent("w1", "w", Place::Worker),
            agent("x1", "x", Place::Own),
        ];
        agents[1].parent = Some("lead1".to_owned());
        let file = RolesFile {
            version: 1,
            roles: vec![
                record("w1", Role::Alone),
                record(
                    "x1",
                    Role::Coordinator {
                        mission: "m".to_owned(),
                        objective: Some("goal".to_owned()),
                        lead: Some("boss".to_owned()),
                    },
                ),
            ],
        };
        let mut missions = Vec::new();
        apply(&file, &mut agents, &mut missions);
        assert_eq!(
            (agents[1].place, agents[1].parent.clone()),
            (Place::Own, None)
        );
        // Saying "on its own" is a choice: the session is not "without a role".
        assert_eq!(agents[1].role_source, Some(RoleSource::Linked));
        assert_eq!(agents[2].place, Place::Mission);
        assert_eq!(agents[2].parent.as_deref(), Some("lead1"));
        assert_eq!(agents[2].role_source, Some(RoleSource::Linked));
        assert_eq!(missions.len(), 1);
        assert_eq!(missions[0].objective.as_deref(), Some("goal"));
    }

    #[test]
    fn a_worker_goes_under_the_coordinator_of_its_mission_else_under_its_lead() {
        let mut agents = vec![
            agent("lead1", "boss", Place::Lead),
            agent("c", "coord", Place::Own),
            agent("w", "w", Place::Own),
            agent("v", "v", Place::Own),
        ];
        let file = RolesFile {
            version: 1,
            roles: vec![
                record(
                    "c",
                    Role::Coordinator {
                        mission: "m".to_owned(),
                        objective: None,
                        lead: None,
                    },
                ),
                record(
                    "w",
                    Role::Worker {
                        mission: Some("m".to_owned()),
                        lead: None,
                    },
                ),
                record(
                    "v",
                    Role::Worker {
                        mission: None,
                        lead: Some("boss".to_owned()),
                    },
                ),
            ],
        };
        apply(&file, &mut agents, &mut Vec::new());
        assert_eq!(agents[2].parent.as_deref(), Some("c"));
        assert_eq!(agents[3].parent.as_deref(), Some("lead1"));
    }

    #[test]
    fn a_session_is_named_by_id_prefix_or_name_and_the_choice_is_single() {
        let agents = vec![
            agent("abc123", "alpha", Place::Own),
            agent("ade456", "alpha-2", Place::Own),
        ];
        assert_eq!(session_of("alpha", &agents).unwrap(), "abc123");
        assert_eq!(session_of("ade", &agents).unwrap(), "ade456");
        assert!(session_of("a", &agents).unwrap_err().contains("2 sessions"));
        assert!(session_of("zzz", &agents).is_err());
    }

    #[test]
    fn a_name_means_the_session_that_has_the_role_now_after_the_way_back() {
        // ADR 0080: the person went back from a fresh lead. Both conversations are
        // listed with the name of the lead; the role is in the earlier one again.
        let back = UiAgent {
            earlier: vec![volee_proto::ui::Earlier {
                session: "fresh789".to_owned(),
                pid: None,
            }],
            ..agent("old123", "boss", Place::Lead)
        };
        let agents = vec![back, agent("fresh789", "boss", Place::Own)];
        assert_eq!(session_of("boss", &agents).unwrap(), "old123");
        assert_eq!(session_of("fresh789", &agents).unwrap(), "fresh789");
        // Two sessions of one name that nothing ties: refused, as before.
        let twins = vec![
            agent("old123", "boss", Place::Lead),
            agent("fresh789", "boss", Place::Own),
        ];
        let refused = session_of("boss", &twins).unwrap_err();
        assert!(refused.contains("boss names 2 sessions"), "{refused}");
    }

    #[test]
    fn the_file_is_written_whole_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/roles.json");
        let mut file = RolesFile::default();
        file.set(record("a", Role::Lead));
        file.set(record("a", Role::Alone));
        write(&path, &file).unwrap();
        assert_eq!(read(&path), file);
        assert_eq!(file.roles.len(), 1);
        assert_eq!(read(&dir.path().join("none.json")), RolesFile::default());
    }
}
