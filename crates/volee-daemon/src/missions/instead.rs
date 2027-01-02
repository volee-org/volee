//! A fresh agent for the next action, instead of the one that is free and whose
//! conversation is heavy (ADR 0094, point 3). The client launches it: this gives it
//! the launch, and takes the action back when nothing starts.

use std::sync::Arc;

use volee_proto::fresh::{Next, NextBackParams};
use volee_proto::records::LaunchRecord;
use volee_proto::work::{Action, Answer, Step};

use super::acts::{Did, Here, alone, new_agent, rewritten};
use super::next::{self, Who};
use super::under_way::STARTS_MS;
use super::{may_lead, record_of};
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::fresh::next::{Free, Key, Weighed};
use crate::server::Shared;

/// Who does an action whose agent is free.
pub(super) enum Instead {
    /// That agent, with what is said more.
    Goes(String),
    /// A fresh one: the setting says that volee looks after it.
    Starts(Box<Free>),
}

fn key(mission: &LaunchRecord, id: u32) -> Key {
    (mission.mission.clone().unwrap_or_default(), id)
}

/// Whether a fresh agent does the action `id` instead of the one of `launch`.
pub(super) fn of(here: &Here, mission: &LaunchRecord, id: u32, launch: &LaunchRecord) -> Instead {
    let goes = || Instead::Goes(String::new());
    let Some(scale) = here.scale else {
        return goes();
    };
    if scale.board().is_settled(&key(mission, id)) {
        return goes();
    }
    match scale.weigh(here.snapshot, here.store, here.launches, mission, launch) {
        Weighed::Free(free) if free.does => Instead::Starts(free),
        Weighed::Free(free) => Instead::Goes(format!(
            ", unless the person takes a fresh agent for it: {}",
            free.heavy
        )),
        Weighed::Holds { heavy, why } => {
            Instead::Goes(format!(", and no fresh agent does it ({heavy}): {why}"))
        }
        Weighed::Goes => goes(),
    }
}

/// The launch of the fresh agent: the other one is released first, or nothing starts.
pub(super) fn start(
    here: &Here,
    mission: &LaunchRecord,
    action: &Action,
    free: &Free,
    what: &str,
) -> Result<Did, String> {
    let id = action.id;
    // It was said to go to the one that is released: it is nobody's until the fresh one
    // takes it.
    rewritten(here, mission, |record| {
        if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
            action.named = None;
        }
    })?;
    let mut agent = new_agent(here, mission, action);
    agent.release_first = Some(free.session.clone());
    agent.instead = true;
    if let Some(left) = free.left() {
        let task = agent.record.task.get_or_insert_default();
        task.push_str("\n\n");
        task.push_str(&left);
    }
    let name = mission.mission.clone().unwrap_or_default();
    let message = format!("action {id} is {what}: a new agent does it, {}", free.why());
    let mut did = Did::done(&name, Some(id), message);
    did.answer.launch = Some(Box::new(agent));
    Ok(did)
}

/// `fresh.next`: an open interface takes the launch it was asked for. Everything is
/// judged again: a minute may have passed since.
pub(crate) async fn fresh(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: Next,
) -> Result<Answer, DaemonError> {
    alone(shared, peer, None, move |here| {
        if *here.caller != Caller::Person {
            return Err("refused: an open volee of the person starts it".to_owned());
        }
        let late = || "its next action went on already".to_owned();
        let scale = here.scale.ok_or_else(late)?;
        if !scale.board().is_offered(&params) {
            return Err(late());
        }
        let mission = record_of(here.launches, &params.mission).ok_or_else(late)?;
        super::not_closing(here.store, &params.mission)?;
        let action = mission.actions.iter().find(|a| a.id == params.action);
        let waits = |action: &&Action| {
            next::is_wanted(action)
                && action.agent.is_none()
                && !next::is_launching(action, here.now)
                && next::nobody_came(action, here.now).is_none()
        };
        let action = action.filter(waits).ok_or_else(late)?;
        let who = next::who(here.snapshot, mission, action, here.launches, false);
        let Who::Free(launch) = who else {
            return Err(late());
        };
        match scale.weigh(here.snapshot, here.store, here.launches, mission, launch) {
            Weighed::Free(free) => start(here, mission, action, &free, "started"),
            Weighed::Goes => {
                scale.board().settle(&key(mission, action.id));
                Err(late())
            }
            Weighed::Holds { heavy, why } => {
                scale.board().settle(&key(mission, action.id));
                let said = format!(
                    "action {} goes to {} all the same, and no fresh agent does it: {why} ({heavy})",
                    action.id, launch.name
                );
                let mut did = Did::refused(said.clone());
                did.noted = Some(format!("{}: {said}", params.mission));
                Ok(did)
            }
        }
    })
    .await
}

/// `fresh.next_back`: no fresh agent started. The action goes to the agent there, or,
/// when that one was released already, it is said at once that nobody has it: who
/// leads starts it again, or takes the conversation before up.
pub(crate) async fn fresh_back(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: NextBackParams,
) -> Result<Answer, DaemonError> {
    alone(shared, peer, params.by.clone(), move |here| {
        let mission = record_of(here.launches, &params.mission)
            .ok_or_else(|| format!("no open mission is called {}", params.mission))?;
        let id = params.action;
        let action = mission.actions.iter().find(|a| a.id == id);
        let action = action.ok_or_else(|| format!("{} has no action {id}", params.mission))?;
        let own = action.by == here.by || action.started_by.as_ref() == Some(&here.by);
        if !own {
            let what = "says that no fresh agent does an action";
            may_lead(here.snapshot, here.caller, mission, false, what)?;
        }
        let why = crate::letters::cleaned(&params.why);
        if action.state != Step::Next || action.agent.is_some() {
            return Err(format!("action {id} has its agent"));
        }
        if let Some(scale) = here.scale {
            scale.board().settle(&key(mission, id));
        }
        let who = next::who(here.snapshot, mission, action, here.launches, false);
        let (started_at, said) = match who {
            Who::Free(launch) | Who::Busy(launch) => {
                let said = format!(
                    "no fresh agent does action {id}, {} does: {why}",
                    launch.name
                );
                (None, said)
            }
            // The time it had to come is over: the watch says so now, to who is told,
            // unless the launch that was taken back had it said already.
            Who::New(_) => (
                match action.missed {
                    Some(_) => action.started_at,
                    None => Some(here.now - STARTS_MS),
                },
                format!("no fresh agent started for action {id}, which waits: {why}"),
            ),
        };
        rewritten(here, mission, |record| {
            if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
                action.started_at = started_at;
                if started_at.is_none() {
                    (action.missed, action.lost_at, action.nobody_at) = (None, None, None);
                }
            }
            next::name_one(here.snapshot, record, id, here.launches, false);
        })?;
        Ok(Did::done(&params.mission, Some(id), said))
    })
    .await
}
