//! A launch in a repository makes a mission or joins one (ADR 0061). Everything
//! here runs under the lock that gives the places.

use std::path::Path;
use std::sync::{Arc, PoisonError};

use volee_git::{Git as _, GitCli};
use volee_proto::records::{CloseParams, LaunchRecord};
use volee_proto::roles::{LinkParams, Linked, Role};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Origin, Step, frozen};

use super::rights::open_one;
use super::{add, asker, begin, is_only, is_open, is_taken, may_lead, new, put_back, record_of};
use crate::delegation::{Caller, Doubt};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// What starting an agent in a mission is, for a refusal.
const STARTS: &str = "starts work in it";

/// An agent is left from a mission of this name.
fn taken(name: &str) -> String {
    format!("an agent is still there from another mission called {name}: choose another name")
}

/// Why nobody is started in the mission `name`: no open one has that name.
fn not_open(launches: &[LaunchRecord], name: &str, repo: &Path) -> String {
    let here = |l: &&LaunchRecord| {
        let mut trees = l.trees.iter().flatten();
        l.kind == Place::Mission && (l.cwd == repo || trees.any(|tree| tree.repo == repo))
    };
    let open: Vec<&str> = launches
        .iter()
        .filter(here)
        .filter_map(|l| l.mission.as_deref())
        .collect();
    let open = if open.is_empty() {
        "none is in this repository".to_owned()
    } else {
        format!("those of this repository are {}", open.join(", "))
    };
    format!(
        "no open mission is called {name}: {open}. Without --mission, volee launch worker opens \
         one named after the worker"
    )
}

/// The name of the mission `worker` opens: its own, or with its repository when
/// that one is somebody's in another repository.
fn free_name(
    store: &LaunchStore,
    launches: &[LaunchRecord],
    worker: &LaunchRecord,
) -> Result<String, String> {
    let name = &worker.name;
    if !is_taken(store, launches, name) {
        return Ok(name.clone());
    }
    let repo = match GitCli::new().repo_info(&worker.cwd) {
        Ok(Some(info)) => info.main_checkout,
        _ => worker.cwd.clone(),
    };
    let mut its = launches
        .iter()
        .filter(|l| l.mission.as_ref() == Some(name))
        .peekable();
    let here = |l: &LaunchRecord| {
        l.cwd.starts_with(&repo) || l.trees.iter().flatten().any(|t| t.repo == repo)
    };
    // One that is only linked to that name may be anywhere.
    if its.peek().is_none() || its.any(here) {
        return Err(if is_open(store, launches, name) {
            format!(
                "an open mission is already called {name}: launch it with --mission {name} to \
                 work there, or choose another name"
            )
        } else {
            taken(name)
        });
    }
    let folder = repo.file_name().unwrap_or_default().to_string_lossy();
    let longer = format!("{}-{name}", super::version::plain(&folder));
    if is_taken(store, launches, &longer) {
        return Err(taken(name));
    }
    Ok(longer)
}

/// Opens the mission of a worker launched for none, named after it ([`free_name`]). `None`: it
/// joins one that is there. Returns the id of the mission it opened.
pub(crate) fn opened(
    store: &LaunchStore,
    launches: &[LaunchRecord],
    worker: &mut LaunchRecord,
) -> Result<Option<String>, String> {
    if worker.kind != Place::Worker || worker.mission.is_some() {
        return Ok(None);
    }
    let name = free_name(store, launches, worker)?;
    let task = worker.task.as_deref().unwrap_or(&name);
    let id = super::opened_by(&worker.id);
    let mission = new(id.clone(), &name, task, &worker.cwd, worker.parent.clone());
    if !store.join(&mission, None, None)? {
        return Err("the mission could not be opened: try again".to_owned());
    }
    worker.mission = Some(name);
    Ok(Some(id))
}

/// Whether no agent was ever launched in a mission nobody coordinates.
pub(super) fn never_had_one(mission: &LaunchRecord, launches: &[LaunchRecord]) -> bool {
    let its = |l: &LaunchRecord| l.id != mission.id && l.mission == mission.mission;
    mission.no_session && !launches.iter().any(its)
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
    let Some(name) = of else {
        worker.action = None;
        return Ok(None);
    };
    let Some(mission) = record_of(launches, name) else {
        let linked = open_one(snapshot, launches, name)
            .ok_or_else(|| not_open(launches, name, &worker.cwd))?;
        may_lead(snapshot, caller, &linked, false, STARTS)?;
        worker.action = None;
        return Ok(None);
    };
    let named = match worker.action {
        None => None,
        Some(id) => {
            let action = mission.actions.iter().find(|a| a.id == id);
            let action = action.ok_or_else(|| format!("the mission has no action {id}"))?;
            if action.state != Step::Next || action.on_its_way() {
                return Err(format!("the action {id} started already"));
            }
            Some(action)
        }
    };
    let release = named.is_some_and(|action| action.release);
    if let Some(why) = super::closed_list(mission).filter(|_| !release) {
        return Err(why.to_owned());
    }
    // Starting it closes the list, once nothing asked waits: that is not a launch.
    if release && !frozen(&mission.actions) {
        return Err("the release did not start: volee mission start starts it".to_owned());
    }
    // Whoever asked for something starts the first agent of the mission, and
    // only that: the one of who opened it may never have come.
    let opens = never_had_one(mission, launches)
        && named.is_some_and(|action| {
            !action.release
                && action.origin == Origin::Asked
                && action.by == asker(snapshot, caller)
        });
    if !is_new && !opens {
        may_lead(snapshot, caller, mission, release, STARTS).map_err(|why| {
            let script = if *caller == Caller::Unknown(Doubt::NoTerminal) {
                ". A script with no terminal (cron, launchd) may open a mission, and adds nothing \
                 to one that is open"
            } else {
                ""
            };
            format!(
                "{why}{script}. What is wrong in a repository goes in its next version: volee fix"
            )
        })?;
    }
    if mission.no_session && worker.parent != mission.parent {
        worker.launched_by = worker.parent.take();
        worker.parent.clone_from(&mission.parent);
    }
    Ok(Some(mission))
}

/// Whether a client may write `record`, which nobody wrote before. Two open
/// missions never have the same name, which would hide one of them, and only who
/// leads a mission puts an agent in it.
fn may_add(
    store: &LaunchStore,
    snapshot: &Snapshot,
    caller: &Caller,
    launches: &[LaunchRecord],
    record: &LaunchRecord,
) -> Result<(), String> {
    let Some(name) = record.mission.as_deref() else {
        return Ok(());
    };
    match record.kind {
        Place::Mission if is_open(store, launches, name) => Err(format!(
            "an open mission is already called {name}: choose another name"
        )),
        Place::Mission if is_taken(store, launches, name) => Err(taken(name)),
        Place::Worker => {
            let mission = open_one(snapshot, launches, name)
                .ok_or_else(|| not_open(launches, name, &record.cwd))?;
            may_lead(snapshot, caller, &mission, false, STARTS)
        }
        _ => Ok(()),
    }
}

/// Writes a launch a client put. `false` when it was closed meanwhile.
pub(crate) async fn told(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    record: LaunchRecord,
) -> Result<bool, DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    let store = crate::ui::launch_store(shared)?;
    let told = blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open().map_err(DaemonError::Unavailable)?;
        if !launches.iter().any(|known| known.id == record.id) {
            may_add(&store, &snapshot, &caller, &launches, &record)
                .map_err(DaemonError::InvalidParams)?;
        }
        store.told(record, peer).map_err(DaemonError::Unavailable)
    });
    told.await?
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

/// What a role puts in the hands of whoever links it: a lead moves its own
/// missions and agents only, as when it launches them. The person moves any.
async fn may_move(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: &LinkParams,
) -> Result<(), DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, params.by.clone()).await;
    if caller == Caller::Person {
        return Ok(());
    }
    let store = crate::ui::launch_store(shared)?;
    let launches = blocking(move || store.open())
        .await?
        .map_err(DaemonError::Unavailable)?;
    let from = crate::ui::session_named(&params.session, &snapshot).ok();
    let from = from.and_then(|id| {
        let mut agents = snapshot.agents.iter();
        agents.find(|a| a.session_id == id)?.mission.clone()
    });
    let into = match &params.role {
        Role::Coordinator { mission, .. } => Some(mission.clone()),
        Role::Worker { mission, .. } => mission.clone(),
        Role::Lead | Role::Alone => None,
    };
    let new = into
        .as_ref()
        .filter(|name| open_one(&snapshot, &launches, name).is_none());
    if let Some(name) = new {
        return Err(DaemonError::InvalidParams(format!(
            "refused: no open mission is called {name}, and only the person links somebody to \
             one that is not there. volee launch mission opens one"
        )));
    }
    for name in [from, into].into_iter().flatten() {
        if let Some(mission) = open_one(&snapshot, &launches, &name) {
            may_lead(
                &snapshot,
                &caller,
                &mission,
                false,
                "moves an agent in or out of it",
            )
            .map_err(DaemonError::InvalidParams)?;
        }
    }
    Ok(())
}

/// `roles.link`: the only agent of a mission nobody coordinates takes its
/// mission along when it is linked to a lead.
pub(crate) async fn linked(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    mut params: LinkParams,
) -> Result<Linked, DaemonError> {
    may_move(shared, peer, &params).await?;
    let moved = match &mut params.role {
        Role::Worker {
            mission: mission @ None,
            lead: Some(_),
        } => {
            let whole = whole_mission(shared, &params.session).await?;
            *mission = whole.as_ref().and_then(|record| record.mission.clone());
            whole
        }
        _ => None,
    };
    let linked = crate::ui::link_role(shared, peer, params).await?;
    if let Some(mission) = moved {
        let snapshot = shared.ui.get().and_then(|ui| ui.with_roles());
        let lead = snapshot.as_ref().and_then(|now| {
            let mut agents = now.agents.iter();
            let agent = agents.find(|a| a.session_id == linked.session_id)?;
            agent.parent.clone()
        });
        let store = crate::ui::launch_store(shared)?;
        blocking(move || {
            let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
            store.rewrite(&mission.id, |record| record.parent = lead)
        })
        .await?
        .map_err(DaemonError::Unavailable)?;
        crate::ui::launches_changed(shared);
    }
    Ok(linked)
}

/// The mission nobody coordinates whose only agent is `session`.
async fn whole_mission(
    shared: &Arc<Shared>,
    session: &str,
) -> Result<Option<LaunchRecord>, DaemonError> {
    let Some(snapshot) = shared.ui.get().and_then(|ui| ui.with_roles()) else {
        return Ok(None);
    };
    let Ok(session) = crate::ui::session_named(session, &snapshot) else {
        return Ok(None);
    };
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    let Some(name) = agent.and_then(|a| a.mission.as_deref()) else {
        return Ok(None);
    };
    let of_it = |a: &&UiAgent| a.mission.as_deref() == Some(name);
    if snapshot.agents.iter().filter(of_it).count() != 1 {
        return Ok(None);
    }
    let store = crate::ui::launch_store(shared)?;
    let launches = blocking(move || store.open())
        .await?
        .map_err(DaemonError::Unavailable)?;
    Ok(record_of(&launches, name)
        .filter(|mission| mission.no_session)
        .cloned())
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
