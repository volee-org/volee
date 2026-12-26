//! A launch in a repository makes a mission or joins one (ADR 0061). Everything
//! here runs under the lock that gives the places.

use std::sync::{Arc, PoisonError};

use volee_proto::records::{CloseParams, LaunchRecord};
use volee_proto::ui::{Place, Snapshot};
use volee_proto::work::{Origin, Step, frozen};

use super::{add, asker, begin, is_only, may_lead, new, put_back, record_of};
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// Opens the mission of a worker launched for none, named after it. `None`: it
/// joins one that is there. Returns the id of the mission it opened.
pub(crate) fn opened(
    store: &LaunchStore,
    launches: &[LaunchRecord],
    worker: &mut LaunchRecord,
) -> Result<Option<String>, String> {
    if worker.kind != Place::Worker || worker.mission.is_some() {
        return Ok(None);
    }
    let name = worker.name.clone();
    if launches.iter().any(|l| l.mission.as_ref() == Some(&name)) {
        return Err(format!(
            "an open mission is already called {name}: launch it with --mission {name} to work \
             there, or choose another name"
        ));
    }
    let task = worker.task.as_deref().unwrap_or(&name);
    let id = format!("mission-{}", worker.id);
    let mission = new(id.clone(), &name, task, &worker.cwd, worker.parent.clone());
    if !store.join(&mission, None, None)? {
        return Err("the mission could not be opened: try again".to_owned());
    }
    worker.mission = Some(name);
    Ok(Some(id))
}

/// Finds the mission `worker` joins, and whether `caller` may start it there.
/// In a mission nobody coordinates, it goes under who asked for the mission,
/// whatever the client says.
pub(crate) fn joined<'a>(
    snapshot: &Snapshot,
    caller: &Caller,
    launches: &'a [LaunchRecord],
    worker: &mut LaunchRecord,
    is_new: bool,
) -> Result<Option<&'a LaunchRecord>, String> {
    let of = worker
        .mission
        .as_deref()
        .filter(|_| worker.kind == Place::Worker);
    let Some(mission) = of.and_then(|name| record_of(launches, name)) else {
        worker.action = None;
        return Ok(None);
    };
    let its = |l: &LaunchRecord| l.id != mission.id && l.mission == mission.mission;
    let named = match worker.action {
        None => None,
        Some(id) => {
            let action = mission.actions.iter().find(|a| a.id == id);
            let action = action.ok_or_else(|| format!("the mission has no action {id}"))?;
            if action.state != Step::Next {
                return Err(format!("the action {id} started already"));
            }
            Some(action)
        }
    };
    if named.is_none() && frozen(&mission.actions) {
        return Err(super::acts::CLOSED_LIST.to_owned());
    }
    // Whoever's words opened a mission starts its first agent, and only that.
    let opens = named.is_some_and(|action| {
        !action.release
            && action.origin == Origin::Asked
            && action.by == asker(snapshot, caller)
            && mission.actions.iter().filter(|a| !a.release).count() == 1
            && !launches.iter().any(its)
    });
    if !is_new && !opens && (mission.no_session || named.is_some()) {
        let release = named.is_some_and(|action| action.release);
        may_lead(snapshot, caller, mission, release, "starts work in it").map_err(|why| {
            format!("{why}. What is wrong in a repository goes in its next version: volee fix")
        })?;
    }
    if mission.no_session && worker.parent != mission.parent {
        worker.launched_by = worker.parent.take();
        worker.parent.clone_from(&mission.parent);
    }
    Ok(Some(mission))
}

/// Notes on `mission` what `worker` was started for.
pub(crate) fn started(
    mission: &mut LaunchRecord,
    worker: &LaunchRecord,
    by: volee_proto::work::Asker,
    at: i64,
) -> u32 {
    let id = worker.action.unwrap_or_else(|| {
        let task = worker.task.as_deref().unwrap_or(&worker.name);
        add(mission, task, Origin::Asked, by.clone(), at)
    });
    begin(mission, id, &worker.id, by, at);
    id
}

/// `records.close`: a client could not start what it launched.
pub(crate) async fn not_started(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: CloseParams,
) -> Result<volee_proto::methods::Empty, DaemonError> {
    let known = crate::ui::known_launch(shared, &params.id).await;
    let done = crate::ui::close_record(shared, peer, params).await?;
    if let Some(worker) = known {
        given_up(shared, worker).await?;
    }
    Ok(done)
}

/// The launch of `worker`, which never came, was closed. A mission that was only
/// that is taken back with it; else what it was started for waits again.
pub(crate) async fn given_up(
    shared: &Arc<Shared>,
    worker: LaunchRecord,
) -> Result<(), DaemonError> {
    let (Place::Worker, Some(name)) = (worker.kind, worker.mission) else {
        return Ok(());
    };
    let (store, machine) = (crate::ui::launch_store(shared)?, shared.programs);
    blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let Some(mission) = record_of(&launches, &name) else {
            return Ok(());
        };
        let its = |a: &volee_proto::work::Action| a.agent.as_ref() == Some(&worker.id);
        if mission.actions.iter().any(its)
            && is_only(mission, &worker.id, &launches)
            && crate::trees::take_back(mission, machine)
        {
            return store.close(&mission.id);
        }
        store
            .rewrite(&mission.id, |record| put_back(record, &worker.id))
            .map(|_| ())
    })
    .await?
    .map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(())
}
