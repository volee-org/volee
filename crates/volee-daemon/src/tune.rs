//! Changing the settings of one agent (ADR 0067).
//!
//! The person, or the lead above an agent for its model and effort, asks for a
//! change. It is written down, waits until the agent rests, and is served once.
//! What is decided here is pure: who may ask ([`may_change`]), what can be
//! asked ([`fixed`], [`valid`]) and what becomes of a request now ([`next`]).

mod change;

use volee_core::state::AgentState;
use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::tune::{EFFORTS, Ends, Field, MODES, Wanted, Way};
use volee_proto::ui::{DroneSource, Place, Snapshot, UiAgent};

use crate::delegation::{Caller, above, lead_above, person_only};

/// The names Claude Code itself gives to models: each is the newest of its
/// family.
const ALIASES: [&str; 4] = ["haiku", "sonnet", "opus", "fable"];

/// How long an agent may be missing from the list before it is gone: one
/// listing can miss a session.
const GONE_MS: i64 = 60_000;

/// Whether `caller` may ask `wanted` of `session`. Returns the lead that asks,
/// `None` for the person.
///
/// No agent widens a right, its own or another's: the permission mode and "the
/// lead answers for it" are the person's.
pub(crate) fn may_change<'a>(
    snapshot: &'a Snapshot,
    caller: &Caller,
    session: &str,
    wanted: &Wanted,
) -> Result<Option<&'a UiAgent>, String> {
    let Caller::Agent(id) = caller else {
        return person_only(caller, "changes the settings of an agent").map(|()| None);
    };
    if id == session {
        return Err("refused: an agent does not change its own settings".to_owned());
    }
    let theirs = |field: &Field| matches!(field, Field::PermissionMode | Field::LeadAnswers);
    if let Some(field) = wanted.fields().into_iter().find(theirs) {
        let what = format!("changes the {} of an agent", field.word());
        return person_only(caller, &what).map(|()| None);
    }
    above(snapshot, session)
        .into_iter()
        .find(|agent| agent.place == Place::Lead && agent.session_id == *id)
        .map(Some)
        .ok_or_else(|| {
            "refused: only the person, or the lead above an agent, changes its model and effort"
                .to_owned()
        })
}

/// Whether what is asked is something to give Claude Code. `seen` are the
/// models that already worked here: Claude Code takes any name, and only its
/// next turn fails on a wrong one.
pub(crate) fn valid(wanted: &Wanted, seen: &[String]) -> Result<(), String> {
    if wanted.fields().is_empty() {
        return Err("nothing to change was named".to_owned());
    }
    if let Some(model) = &wanted.model {
        let bare = model.strip_suffix("[1m]").unwrap_or(model);
        if !ALIASES.contains(&bare) && !seen.contains(model) {
            return Err(format!(
                "volee does not know the model {model}: name {}, or one that already worked here",
                ALIASES.join(", ")
            ));
        }
    }
    let one_of = |what: &str, value: &Option<String>, all: &[&str]| match value {
        Some(value) if !all.contains(&value.as_str()) => Err(format!(
            "{value} is not {what} volee sets: {}",
            all.join(", ")
        )),
        _ => Ok(()),
    };
    one_of("an effort", &wanted.effort, &EFFORTS)?;
    one_of("a permission mode", &wanted.permission_mode, &MODES)
}

/// Why `field` cannot be changed for `agent`; `None` when it can. `record` is
/// its launch.
pub(crate) fn fixed(
    snapshot: &Snapshot,
    agent: &UiAgent,
    record: Option<&LaunchRecord>,
    field: Field,
) -> Option<String> {
    if field == Field::LeadAnswers {
        let none = match lead_above(snapshot, &agent.session_id) {
            _ if agent.place == Place::Lead => "it is a lead: its questions are for you",
            None => "no lead is above it",
            Some(_) => return None,
        };
        return Some(none.to_owned());
    }
    let why = if record.is_none() {
        "volee did not launch it, and does not know the options it runs with"
    } else if agent.preparation.is_some() {
        "it has not started yet"
    } else if !agent.alive {
        "it is stopped: open it again first"
    } else if !agent.background {
        "it runs in a terminal, which volee does not close under you"
    } else {
        return None;
    };
    Some(why.to_owned())
}

/// How the conversation goes on. The same session only when volee wrote down
/// that it launched it without `-w`: taking a session out of Claude Code's list
/// also removes the worktree it made. In doubt, a copy.
pub(crate) fn way(record: &LaunchRecord) -> Way {
    match record.in_worktree {
        Some(false) => Way::Same,
        Some(true) | None => Way::Copy,
    }
}

/// What runs with `agent` and ends with it. Its subagents are not there: the
/// change waits for them.
pub(crate) fn ends_with(agent: &UiAgent) -> Vec<Ends> {
    let runs = agent
        .drones
        .iter()
        .filter(|drone| drone.ended_at.is_none() && drone.source != DroneSource::Subagent);
    runs.map(|drone| Ends {
        id: drone.id.clone(),
        what: match &drone.task {
            Some(task) => format!("{}: {task}", drone.kind),
            None => drone.kind.clone(),
        },
    })
    .collect()
}

/// What becomes of a request now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// Not yet.
    Wait(String),
    /// Not what was agreed to any more: a new yes is needed.
    AskAgain(String),
    /// Never: nothing was touched.
    Drop(String),
    /// Now.
    Go,
}

/// What a request was agreed on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Agreed<'a> {
    /// The agent.
    pub(crate) session: &'a str,
    /// The ids of what was shown to end with it.
    pub(crate) seen: &'a [String],
    /// Whether it needs a new yes already.
    pub(crate) asks_again: bool,
    /// For how long the agent is missing from the list.
    pub(crate) missing_ms: i64,
    /// Something else of volee starts it or ends it now.
    pub(crate) claimed: bool,
}

/// What becomes of a request that stops the agent.
pub(crate) fn next(snapshot: &Snapshot, agreed: Agreed<'_>) -> Next {
    let wait = |why: &str| Next::Wait(why.to_owned());
    let find = |a: &&UiAgent| a.session_id == agreed.session;
    let Some(agent) = snapshot.agents.iter().find(find) else {
        return if agreed.missing_ms > GONE_MS {
            Next::Drop("its session is gone".to_owned())
        } else {
            wait("volee does not see its session now")
        };
    };
    let name = display_name(agent);
    let closed = |mission: &str| {
        let mut cards = snapshot.missions.iter().filter(|m| m.name == mission);
        cards.clone().any(|m| m.closed_on.is_some()) && cards.all(|m| m.closed_on.is_some())
    };
    if agent.ended.is_some() {
        return Next::Drop(format!("{name} was ended"));
    }
    if agent.left_by.is_some() || agent.mission.as_deref().is_some_and(closed) {
        return Next::Drop(format!("the mission of {name} is closed"));
    }
    if agreed.claimed {
        return wait("volee starts it or ends it for something else");
    }
    if !agent.alive {
        return Next::Drop(format!("{name} stopped before it"));
    }
    let new: Vec<String> = ends_with(agent)
        .into_iter()
        .filter(|ends| !agreed.seen.contains(&ends.id))
        .map(|ends| ends.what)
        .collect();
    if !new.is_empty() {
        return Next::AskAgain(format!(
            "{name} started something since, which would end: {}",
            new.join(", ")
        ));
    }
    if agreed.asks_again {
        return Next::AskAgain(format!("{name} changed since the yes"));
    }
    if snapshot
        .decisions
        .iter()
        .any(|card| card.session_id == agent.session_id)
    {
        return wait("it waits for an answer");
    }
    if agent.runs_a_subagent() {
        return wait("a subagent of it works");
    }
    match agent.state {
        Some(AgentState::Idle | AgentState::Done) => Next::Go,
        _ => wait("it works: the change waits for the end of its turn"),
    }
}

#[cfg(test)]
mod tests;
