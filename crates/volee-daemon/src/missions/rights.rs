//! Who changes what a mission has to do (ADR 0061). In doubt, it is not the
//! person (ADR 0059).

use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::roles::RoleSource;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::Asker;

use super::record_of;
use crate::delegation::{self, Caller};

/// Who asks, as an action keeps it. One volee cannot tell is never the person.
pub(crate) fn asker(snapshot: &Snapshot, caller: &Caller) -> Asker {
    match caller {
        Caller::Person => Asker::person(),
        Caller::Agent(id) => {
            let known = snapshot.agents.iter().find(|a| a.session_id == *id);
            Asker {
                session: Some(id.clone()),
                name: known.map(display_name),
            }
        }
        Caller::Unknown(_) => Asker::agent("", "an agent volee does not know"),
    }
}

/// The agents that are seen to coordinate the mission `name`, and run.
pub(crate) fn coordinators<'a>(
    agents: &'a [UiAgent],
    name: &'a str,
) -> impl Iterator<Item = &'a UiAgent> {
    agents.iter().filter(move |a| {
        a.alive
            && a.ended.is_none()
            && a.place == Place::Mission
            && a.mission.as_deref() == Some(name)
            // What volee only read in another registry gives no right.
            && a.role_source.is_some_and(|source| source != RoleSource::Registry)
    })
}

/// What names `agent` in a command: its name, unless another one has it too.
pub(crate) fn called(agent: &UiAgent, agents: &[UiAgent]) -> String {
    let name = display_name(agent);
    let same = agents.iter().filter(|a| display_name(a) == name).count();
    volee_mux::shell::quote(if same == 1 { &name } else { &agent.session_id })
}

/// What takes the role of coordinator back from `agent`, for the person.
pub(crate) fn unlink(agent: &UiAgent, agents: &[UiAgent]) -> String {
    format!(
        "press `L` on it and choose \"on its own\", or run `volee link {} alone`",
        called(agent, agents)
    )
}

/// The agent the person, or the lead above it, linked since as the coordinator of the
/// mission `name`, while it runs. Nobody while another one is there too.
pub(crate) fn linked_coordinator<'a>(agents: &'a [UiAgent], name: &'a str) -> Option<&'a UiAgent> {
    let mut there = coordinators(agents, name);
    match (there.next(), there.next()) {
        (Some(only), None) => Some(only).filter(|a| crate::trees::is_linked(a)),
        _ => None,
    }
}

/// The launch of a mission as it is led now: by the agent that was linked to it since
/// it was opened, when there is one. What is written does not change, so that a
/// mission that agent leaves is again what it was.
pub(crate) fn led(record: &LaunchRecord, snapshot: &Snapshot) -> LaunchRecord {
    let mut led = record.clone();
    let name = record.mission.as_deref();
    let name = name.filter(|_| record.kind == Place::Mission);
    if let Some(linked) = name.and_then(|name| linked_coordinator(&snapshot.agents, name)) {
        led.session_id = Some(linked.session_id.clone());
        led.no_session = false;
    }
    led
}

/// The open mission `name`, for [`may_lead`]: its launch, or what is shown of
/// one whose coordinator was linked by hand and has none.
pub(super) fn open_one(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    name: &str,
) -> Option<LaunchRecord> {
    if let Some(record) = record_of(launches, name) {
        return Some(led(record, snapshot));
    }
    let mut cards = snapshot.missions.iter().filter(|m| m.closed_on.is_none());
    let card = cards.find(|m| m.name == name)?;
    let coordinates =
        |a: &&UiAgent| a.place == Place::Mission && a.mission.as_deref() == Some(name);
    let coordinator = snapshot.agents.iter().find(coordinates);
    Some(LaunchRecord {
        kind: Place::Mission,
        name: name.to_owned(),
        mission: Some(name.to_owned()),
        parent: card.parent.clone(),
        session_id: coordinator.map(|a| a.session_id.clone()),
        ..LaunchRecord::default()
    })
}

/// Whether `caller` leads `mission`: the person, a lead above it, or its
/// coordinator, who does not `release`: `mission` is as it is [`led`] now. `what` is the
/// act, for the refusal.
pub(crate) fn may_lead(
    snapshot: &Snapshot,
    caller: &Caller,
    mission: &LaunchRecord,
    release: bool,
    what: &str,
) -> Result<(), String> {
    let who = if release {
        "the person or the lead above the mission"
    } else {
        "the person, the lead above the mission or its coordinator"
    };
    let id = match caller {
        Caller::Person => return Ok(()),
        Caller::Agent(id) => id,
        Caller::Unknown(doubt) => {
            return Err(format!(
                "refused: only {who} {what}, and volee cannot tell who asks: {doubt}"
            ));
        }
    };
    let coordinator = mission
        .session_id
        .as_deref()
        .filter(|_| !mission.no_session);
    let find = |id: &str| snapshot.agents.iter().find(|a| a.session_id == id);
    let leads = |a: &UiAgent| a.session_id == *id && a.place == Place::Lead;
    let is_coordinator =
        coordinator == Some(id) && find(id).is_some_and(|a| a.place == Place::Mission);
    // Above its coordinator as it is linked now, else above who asked for it.
    let above = [coordinator, mission.parent.as_deref()]
        .into_iter()
        .flatten()
        .any(|from| {
            find(from).is_some_and(leads)
                || delegation::above(snapshot, from).into_iter().any(leads)
        });
    if above || is_coordinator && !release {
        Ok(())
    } else {
        // Two agents linked as one: the first keeps its place.
        let name = mission.mission.as_deref().unwrap_or_default();
        let mut others = coordinators(&snapshot.agents, name).filter(|a| a.session_id != *id);
        let other = others.next();
        let seems = coordinators(&snapshot.agents, name).any(|a| a.session_id == *id);
        let twice = other.filter(|_| seems && !is_coordinator);
        let twice = twice.map_or_else(String::new, |other| {
            format!(
                ". You are linked as its coordinator, and {} is there too: the person, or the \
                 lead above, says which one it is. To take the role back from that one: {}",
                display_name(other),
                unlink(other, &snapshot.agents)
            )
        });
        Err(format!("refused: only {who} {what}{twice}"))
    }
}
