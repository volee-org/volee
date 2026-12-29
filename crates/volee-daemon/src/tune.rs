//! Changing the settings of one agent (ADR 0067).
//!
//! The person, or the lead above an agent for its model and effort, asks for a
//! change. It is written down, waits until the agent rests, and is served once.
//! What is decided here is pure: who may ask ([`may_change`]), what can be
//! asked ([`fixed`], [`valid`]) and what becomes of a request now ([`next`]).

pub(crate) mod card;
pub(crate) mod change;
pub(crate) mod claude;
pub(crate) mod kept;
pub(crate) mod plan;
mod service;
pub(crate) mod temporary;

use std::path::Path;
use std::sync::Arc;

use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::tune::{
    Busy, EFFORTS, Ends, Field, MODES, ModeMoved, Setting, Source, Temporary, Wanted, Way,
};
use volee_proto::ui::{DroneSource, Place, Snapshot, UiAgent};

use crate::delegation::{Caller, above, answers_for, lead_above, person_only};
use crate::digest::RunsWith;
use crate::follow::{Via, Ways};
use crate::server::Shared;
use crate::transcript::model_label;
pub(crate) use kept::FILE;
use kept::Given;
pub(crate) use service::{ask, cancel, hold, lead_answers_now, read, show, watch};

/// Moves the agent of the session `from` to `into`, with all that volee keeps
/// for it (ADR 0063). Asked twice, it changes nothing more.
async fn follow(shared: &Arc<Shared>, from: &str, into: &str) -> Result<(), String> {
    let (old, new) = (from.to_owned(), into.to_owned());
    let moved = crate::ui::go_on(shared, old, new, Via::Settings).await;
    if moved.map_err(|error| error.to_string())? {
        return Ok(());
    }
    // Moved already, perhaps further since, or its work went elsewhere.
    let elsewhere = crate::ui::launch_store(shared)
        .map_err(|error| error.to_string())?
        .with(|store| {
            let ways = Ways::read(store);
            let end = ways.end(from);
            Ok((end != ways.end(into)).then(|| end.to_owned()))
        })?;
    match elsewhere {
        None => Ok(()),
        Some(end) => Err(format!("its work went on in another session, {end}")),
    }
}

/// Moves what is kept of the settings of the agents that went on in another
/// session. Whether something moved.
pub(crate) fn carry(path: &Path, ways: &Ways) -> std::io::Result<bool> {
    let carried = kept::update(path, |kept| Ok(kept.carry(ways)));
    carried.map_err(std::io::Error::other)
}

/// Writes whether the lead answers for `session`, as the person's choice does.
#[cfg(test)]
pub(crate) fn choose(path: &Path, session: &str, answers: Option<bool>) {
    let session = session.to_owned();
    kept::update(path, |kept| Ok(kept.answers.insert(session, answers))).unwrap();
}

/// The sessions a choice is written for, with what it says.
#[cfg(test)]
pub(crate) fn chosen(path: &Path) -> Vec<(String, Option<bool>)> {
    kept::read(path).unwrap().answers.into_iter().collect()
}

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
            let of = |a: &&UiAgent| a.session_id == session;
            let may_be = snapshot
                .agents
                .iter()
                .find(of)
                .and_then(|a| a.may_be.as_ref());
            may_be.map_or_else(
                || {
                    "refused: only the person, or the lead above an agent, changes its model and \
                     effort"
                        .to_owned()
                },
                |launch| format!("refused: {}", launch.why()),
            )
        })
}

/// Refuses a launch that names a permission mode, or says that the lead answers,
/// to anyone but the person. What the person already wrote on it stays. Its
/// options are given again by the daemon (ADR 0067): only those volee launches an
/// agent with are taken. Those of a launch that is known are guarded by
/// [`crate::delegation::may_put`].
pub(crate) fn may_launch_with(
    caller: &Caller,
    record: &LaunchRecord,
    known: Option<&LaunchRecord>,
) -> Result<(), String> {
    if *caller != Caller::Person && plan::ours(&record.options) != record.options {
        return Err("refused: volee launches no agent with these options".to_owned());
    }
    let theirs = |record: &LaunchRecord| (record.permission_mode.clone(), record.lead_answers);
    if theirs(record) == known.map_or((None, None), theirs) {
        return Ok(());
    }
    person_only(
        caller,
        "chooses the permission mode of an agent, and whether its lead answers for it",
    )
}

/// The settings of an agent today. `turn` is what its hooks said, `given` what
/// the last change gave it, `general` whether leads answer for the others.
///
/// What a turn ran with is the truth: a launch or a change only says what was
/// asked, until the next one.
pub(crate) fn values(
    snapshot: &Snapshot,
    agent: &UiAgent,
    record: Option<&LaunchRecord>,
    turn: &RunsWith,
    given: Option<&Given>,
    (general, own): (bool, Option<bool>),
) -> Vec<Setting> {
    let effort = record.and_then(crate::missions::effort_of);
    let left_in = given.and_then(|given| given.left_in.as_ref());
    let of = |field| {
        let (now, asked, launch) = match field {
            Field::Model => (
                &turn.model,
                given.and_then(|g| g.model.as_ref()),
                record.and_then(|r| r.model.as_deref()),
            ),
            Field::Effort => (&turn.effort, given.and_then(|g| g.effort.as_ref()), effort),
            _ => (
                &turn.mode,
                given.and_then(|g| g.permission_mode.as_ref()),
                record.and_then(|r| r.permission_mode.as_deref()),
            ),
        };
        let since = |at: i64| given.is_none_or(|given| at > given.at);
        match (now, asked) {
            (Some(said), _) if since(said.at) => Some((said.value.clone(), Source::Turn)),
            (_, Some(asked)) => Some((asked.clone(), Source::Change)),
            // Nobody set it: its last turn ran in it, before the change.
            _ if left_in.is_some() && field == Field::PermissionMode => {
                left_in.map(|mode| (mode.clone(), Source::Turn))
            }
            (Some(said), None) => Some((said.value.clone(), Source::Turn)),
            (None, None) => launch.map(|value| (value.to_owned(), Source::Launch)),
        }
    };
    let answers = (
        if answers_for(general, own) {
            "yes"
        } else {
            "no"
        }
        .to_owned(),
        if own.is_some() {
            Source::Agent
        } else {
            Source::General
        },
    );
    Field::ALL
        .into_iter()
        .map(|field| {
            let found = match field {
                Field::LeadAnswers => Some(answers.clone()),
                Field::Model => of(field).map(|(value, source)| (model_label(&value), source)),
                _ => of(field),
            };
            let (value, source) = found.map_or((None, Source::Unknown), |(v, s)| (Some(v), s));
            Setting {
                field,
                value,
                source,
                fixed: fixed(snapshot, agent, record, field),
            }
        })
        .collect()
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
    // What would be kept for it now would be lost with the session it gets.
    let unstarted = || {
        let view = agent.preparation.as_ref()?;
        let name = display_name(agent);
        let why = crate::prepare::cards::unstarted(view, &name);
        Some(format!("it {why}"))
    };
    if field == Field::LeadAnswers {
        let none = match lead_above(snapshot, &agent.session_id) {
            _ if agent.place == Place::Lead => "it is a lead: its questions are for you",
            None => "no lead is above it",
            Some(_) => return unstarted(),
        };
        return Some(none.to_owned());
    }
    let why = if record.is_none() {
        if let Some(launch) = &agent.may_be {
            return Some(launch.why());
        }
        "volee did not launch it, and does not know the options it runs with"
    } else if let Some(why) = unstarted() {
        return Some(why);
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
/// that it launched it without `-w`, and knows that it has no temporary file:
/// taking a session out of Claude Code's list also removes the worktree it made,
/// and the folder of its temporary files. In doubt, a copy, which removes nothing.
pub(crate) fn way(record: &LaunchRecord, temporary: &Temporary) -> Way {
    match (record.in_worktree, temporary) {
        (Some(false), Temporary::Empty) => Way::Same,
        _ => Way::Copy,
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
        uncertain: drone.uncertain,
        what: match &drone.task {
            Some(task) => format!("{}: {task}", drone.kind),
            None => drone.kind.clone(),
        },
    })
    .collect()
}

/// Whether one of `commands` shows `session` in a terminal: words can be typed
/// there and not sent yet. `claude agents` shows one too, and says nowhere which.
pub(crate) fn is_open<'a>(mut commands: impl Iterator<Item = &'a str>, session: &str) -> bool {
    commands.any(|command| {
        let words: Vec<&str> = command.split_whitespace().collect();
        let shows =
            |two: &[&str]| two[0] == "attach" && two[1].len() >= 8 && session.starts_with(two[1]);
        words.windows(2).any(shows)
    })
}

/// Why the person says whether the agent restarts, when a lead asked for it: its
/// mode was changed in the session, and a lead neither sees nor chooses modes.
pub(crate) fn person_says(by_a_lead: bool, moved: Option<&ModeMoved>) -> Option<String> {
    let moved = moved.filter(|_| by_a_lead)?;
    Some(format!(
        "its permission mode is {} in its session, not {} as the person had chosen: they say \
         whether it restarts",
        moved.now, moved.chosen
    ))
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

/// Why the agent whose launch is `of` is not to be started again: once its mission
/// is closed, or it is released, that launch is no open one any more, and Claude Code
/// can go on listing the session.
pub(crate) fn taken_back(
    launches: &[LaunchRecord],
    of: impl Fn(&LaunchRecord) -> bool,
) -> Option<String> {
    let open = |record: &LaunchRecord| record.left_by.is_none() && of(record);
    (!launches.iter().any(open)).then(|| "its mission is closed, or it was released".to_owned())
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
    Busy::of(snapshot, agent).map_or(Next::Go, |busy| wait(busy.why()))
}

#[cfg(test)]
mod tests;
