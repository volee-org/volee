//! A launch in a repository makes a mission or joins one (ADR 0061). Everything
//! here runs under the lock that gives the places.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use volee_git::{Git as _, GitCli};
use volee_mux::programs::ReadMachine;
use volee_proto::records::{CloseParams, FailedParams, LaunchRecord, LaunchedFor};
use volee_proto::roles::{LinkParams, Linked, Role};
use volee_proto::subject::Opened;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Origin, Step, frozen};

use super::acts::{Here, launches_one};
use super::rights::open_one;
use super::subject::{self, Ask, Gate, Opens, Stopped};
use super::under_way::{Launches, STARTS_MS, preparations};
use super::{GIVEN_UP, letter_key, put_back, record_of, who_is_told};
use super::{above, pending};
use super::{
    add, asker, begin, is_only, is_open, is_taken, led, may_lead, new, next, opened_by, shown_by,
};
use crate::delegation::{Caller, Doubt};
use crate::error::DaemonError;
use crate::grow::place::Projects;
use crate::practice::{Practices, Table};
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

/// The open mission opened as `holder` is, or was, called `name` (ADR 0068).
fn shown_so(holder: &str, name: &str) -> String {
    format!(
        "{name} is a name of the open mission {holder}: launch it with --mission {name} to work \
         there, or choose another name"
    )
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

/// The launch `asked` was given already, when it is asked a second time and its
/// agent did not come yet: its client had no answer from a daemon that stopped.
pub(crate) fn asked_again(
    store: &LaunchStore,
    asked: &LaunchRecord,
) -> Result<Option<LaunchRecord>, String> {
    let launches = store.open()?;
    let mut known = launches.into_iter().filter(|l| l.id == asked.id);
    Ok(known.find(|known| known.seat.is_some() && is_the_same(store, known, asked)))
}

fn is_the_same(store: &LaunchStore, known: &LaunchRecord, asked: &LaunchRecord) -> bool {
    let what = |l: &LaunchRecord| {
        let words = (l.name.clone(), l.task.clone(), l.options.clone());
        (l.kind, l.as_said().session_id, l.cwd.clone(), words)
    };
    let said = known.as_said();
    let heard = said.session_id.as_deref();
    what(known) == what(asked)
        && (asked.mission.is_none() || asked.mission == known.mission)
        && !heard.is_some_and(|session| store.was_heard(session))
}

/// Takes away the mission `mission` when it is only what is left of a launch
/// that never came: its daemon, or its client, died halfway. Whoever asks again
/// finds the name free. Nothing goes while its agent may still come.
fn cleared(
    all: &Launches<'_>,
    launches: &[LaunchRecord],
    mission: &LaunchRecord,
    machine: ReadMachine,
) -> Result<bool, String> {
    let store = all.store;
    let mut its = launches
        .iter()
        .filter(|l| l.id != mission.id && l.mission == mission.mission);
    let (first, more) = (its.next(), its.next());
    if more.is_some() || !is_a_start(mission, first) {
        return Ok(false);
    }
    if let Some(launch) = first {
        let said = launch.as_said();
        let heard = said.session_id.as_deref();
        if next::agent_of(all.snapshot, launch).is_some()
            || heard.is_some_and(|session| store.was_heard(session))
            || all.why(launch)?.is_some()
        {
            return Ok(false);
        }
    }
    if !crate::trees::take_back(mission, machine) {
        return Ok(false);
    }
    if let Some(launch) = first {
        store.close(&launch.id)?;
    }
    store.close(&mission.id)?;
    Ok(true)
}

/// Whether a mission holds nothing but the start of the launch that opened it,
/// `launch`, or one that is not written.
fn is_a_start(mission: &LaunchRecord, launch: Option<&LaunchRecord>) -> bool {
    let by = |id: &String| opened_by(id) == mission.id;
    let its = match mission.actions.as_slice() {
        [] => launch.is_none() && mission.id.starts_with(&opened_by("")),
        [action] => action.state != Step::Done && action.agent.as_ref().is_some_and(by),
        _ => false,
    };
    mission.no_session && its && launch.is_none_or(|launch| by(&launch.id))
}

/// How long something half done is left to whoever may be doing it.
const HALF_MS: i64 = 5_000;

/// The missions where a launch was left half done, and since when they are seen.
#[derive(Debug, Default)]
pub(crate) struct Halves(HashMap<String, i64>);

impl Halves {
    /// Clears what is left of the launches no daemon or client finished: a
    /// mission with no agent, and an action given to one whose launch is closed.
    pub(super) fn clear(
        &mut self,
        all: &Launches<'_>,
        launches: &[LaunchRecord],
        machine: ReadMachine,
        now: i64,
    ) -> Result<bool, String> {
        let store = all.store;
        let mut changed = false;
        let mut seen = HashMap::new();
        for mission in launches.iter().filter(|l| l.kind == Place::Mission) {
            let its = |l: &LaunchRecord| l.id != mission.id && l.mission == mission.mission;
            let start = is_a_start(mission, None) && !launches.iter().any(its);
            let gone: Vec<&String> = mission
                .actions
                .iter()
                .filter(|a| a.state != Step::Done)
                .filter_map(|a| a.agent.as_ref())
                .filter(|id| !launches.iter().any(|l| l.id == **id))
                .collect();
            if !start && gone.is_empty() {
                continue;
            }
            // The client of one that got no agent may ask for it again.
            let wait = if gone.is_empty() { STARTS_MS } else { HALF_MS };
            let since = *self.0.get(&mission.id).unwrap_or(&now);
            if now - since < wait {
                seen.insert(mission.id.clone(), since);
            } else if start && cleared(all, launches, mission, machine)? {
                changed = true;
            } else {
                for launch in gone {
                    // One it got from volee went by a letter.
                    let mut new = Vec::new();
                    for action in mission.actions.iter().filter(|a| a.state == Step::Next) {
                        if store.letter_of(&letter_key(&mission.id, action))?.is_none() {
                            new.push(action.id);
                        }
                    }
                    changed |= store.rewrite(&mission.id, |record| {
                        put_back(record, launch, |a| new.contains(&a.id));
                    })?;
                }
            }
        }
        self.0 = seen;
        Ok(changed)
    }
}

/// The name of the mission `worker` opens: its own, or with its repository when
/// that one is somebody's in another repository.
fn free_name(
    all: &Launches<'_>,
    launches: &[LaunchRecord],
    worker: &LaunchRecord,
    machine: ReadMachine,
) -> Result<String, String> {
    let (store, name) = (all.store, &worker.name);
    if !is_taken(store, launches, name) {
        return Ok(name.clone());
    }
    if let Some(holder) = shown_by(store, launches, name) {
        return Err(shown_so(&holder, name));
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
        if let Some(mission) = record_of(launches, name)
            && cleared(all, launches, mission, machine)?
        {
            return Ok(name.clone());
        }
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
    all: &Launches<'_>,
    launches: &[LaunchRecord],
    worker: &mut LaunchRecord,
    machine: ReadMachine,
) -> Result<Option<String>, String> {
    if worker.kind != Place::Worker || worker.mission.is_some() {
        return Ok(None);
    }
    let id = opened_by(&worker.id);
    // A daemon that stopped opened it, and its client asks again.
    if let Some(left) = launches.iter().find(|l| l.id == id) {
        worker.mission.clone_from(&left.mission);
        return Ok(Some(id));
    }
    let name = free_name(all, launches, worker, machine)?;
    let task = worker.task.as_deref().unwrap_or(&name);
    let mission = new(id.clone(), &name, task, &worker.cwd, worker.parent.clone());
    if !all.store.join(&mission, None, |_| {}, None)? {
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
            // Missed or not, it is that one's until somebody gives it again. Who starts it
            // leaves it to nobody, and the one that is launched for it comes in.
            let has = action.agent.as_ref().or(action.named.as_ref());
            if let Some(other) = has.filter(|has| **has != worker.id) {
                let other = launches.iter().find(|l| l.id == *other);
                let other = other.map_or("another agent", |l| l.name.as_str());
                return Err(format!(
                    "the action {id} is {other}'s: `volee mission start {name} {id}` gives it again"
                ));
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
    let led = led(mission, snapshot);
    // Whoever asked for something starts the first agent of the mission, and
    // only that: the one of who opened it may never have come.
    let opens = never_had_one(mission, launches)
        && named.is_some_and(|action| {
            !action.release
                && action.origin == Origin::Asked
                && action.by == asker(snapshot, caller)
        });
    if !is_new && !opens {
        may_lead(snapshot, caller, &led, release, STARTS).map_err(|why| {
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
    if led.no_session && worker.parent != mission.parent {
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
        Place::Mission if is_taken(store, launches, name) => Err(shown_by(store, launches, name)
            .map_or_else(|| taken(name), |holder| shown_so(&holder, name))),
        Place::Worker => {
            let mission = open_one(snapshot, launches, name)
                .ok_or_else(|| not_open(launches, name, &record.cwd))?;
            may_lead(snapshot, caller, &mission, false, STARTS)
        }
        _ => Ok(()),
    }
}

/// What became of a launch that a client put.
pub(crate) enum Told {
    /// It is written.
    Open(Opens),
    /// It was closed meanwhile.
    Closed,
    /// It would open a mission, and does not ([`subject`]).
    Stopped(Box<Stopped>),
}

/// Writes a launch a client put. The one of a coordinator opens a mission: it is
/// judged first, with what its client says in `ask` (ADR 0093).
pub(crate) async fn told(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    mut record: LaunchRecord,
    ask: Option<Ask>,
) -> Result<Told, DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    crate::launches::from_client(&mut record, caller == Caller::Person);
    let store = crate::ui::launch_store(shared)?;
    let (preparations, post) = (preparations(shared), post_of(shared));
    let practice = Arc::clone(&shared.practice);
    let told = blocking(move || {
        let failed = DaemonError::Unavailable;
        let dirs = subject::dirs_of(&record, ask.as_ref());
        let opens = record.kind == Place::Mission && record.mission.is_some();
        let around = Around::read(&practice, &record, ask.as_ref(), &dirs);
        // Git is read before the lock, and never under it.
        let ground = if opens {
            Some(subject::read(&store.open().map_err(failed)?, &dirs))
        } else {
            None
        };
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open().map_err(failed)?;
        let all = Launches {
            store: &store,
            snapshot: &snapshot,
            preparations: &preparations,
        };
        let mut opens = Opens::default();
        let new = !launches.iter().any(|known| known.id == record.id);
        if new {
            let judges = (ground.as_ref(), &around);
            let gate = judged(&all, &launches, &caller, &mut record, judges, ask.as_ref());
            match gate.map_err(DaemonError::InvalidParams)? {
                Gate::Opens(more) => opens = more,
                Gate::Stops(stopped) => return Ok(Told::Stopped(stopped)),
            }
        }
        let mut who = crate::launches::Who::of(&record, &snapshot, &caller, &launches);
        if let Some(waited) = opens.yes.as_ref().filter(|waited| !waited.by.is_person()) {
            who.wrote = Some(waited.by.clone());
        }
        if new {
            may_add(&store, &snapshot, &caller, &launches, &record)
                .map_err(DaemonError::InvalidParams)?;
        }
        let mission = record.mission.clone();
        if !store.told(record, peer, who).map_err(failed)? {
            return Ok(Told::Closed);
        }
        let post = post.as_deref();
        pending::opened(&store, post, &snapshot, &opens, mission.as_deref()).map_err(failed)?;
        Ok(Told::Open(opens))
    });
    told.await?
}

/// Where a message is left for an agent, when this daemon has one.
pub(crate) fn post_of(shared: &Shared) -> Option<Arc<crate::letters::Post>> {
    shared.services.get().and_then(|s| s.post.clone())
}

/// The launches as `caller` is linked to them.
fn as_linked(all: &Launches<'_>, launches: &[LaunchRecord], caller: &Caller) -> Vec<LaunchRecord> {
    let launches = launches.to_vec();
    match caller {
        Caller::Agent(session) => crate::trees::with_caller(launches, all.snapshot, session),
        _ => crate::trees::with_links(launches, all.snapshot),
    }
}

fn here<'a>(
    all: &Launches<'a>,
    launches: &'a [LaunchRecord],
    caller: &'a Caller,
    table: &'a Table,
) -> Here<'a> {
    Here {
        snapshot: all.snapshot,
        caller,
        by: asker(all.snapshot, caller),
        launches,
        store: all.store,
        preparations: all.preparations,
        now: crate::acts::now_ms(),
        table,
        row: None,
        // What joins a mission by a launch goes through the watch, like the rest.
        scale: None,
    }
}

/// `subject.judge`: read only, so it takes no lock.
pub(crate) async fn judge(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: volee_proto::subject::JudgeParams,
) -> Result<volee_proto::subject::Judged, DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    let store = crate::ui::launch_store(shared)?;
    let preparations = preparations(shared);
    let found = blocking(move || {
        let launches = store.open()?;
        let ground = subject::read(&launches, &params.repos);
        let all = Launches {
            store: &store,
            snapshot: &snapshot,
            preparations: &preparations,
        };
        let launches = as_linked(&all, &launches, &caller);
        let table = Table::default();
        let here = here(&all, &launches, &caller, &table);
        subject::judge(&here, &ground, &params.name, &params.task)
    });
    found.await?.map_err(DaemonError::Unavailable)
}

/// What a launch is judged on beside the launches: read before the lock.
pub(crate) struct Around {
    table: Table,
    projects: Projects,
}

impl Around {
    /// Of the launch `record`, which works in `dirs`. Blocking: it may ask git. Nothing
    /// is read for one that names nothing: it is not made to wait.
    pub(crate) fn read(
        practice: &Practices,
        record: &LaunchRecord,
        ask: Option<&Ask>,
        dirs: &[PathBuf],
    ) -> Self {
        let named = record.model.is_some() || super::effort_of(record).is_some();
        if !named && ask.is_none() {
            return Self {
                table: Table::default(),
                projects: Projects::default(),
            };
        }
        let table = practice.table();
        let projects = above::projects(&table, dirs, true);
        Self { table, projects }
    }
}

/// Judges `record`: its subject when it would open a mission (ADR 0093), then what it
/// names (ADR 0094). One the person says yes to is the launch of whoever asked: it
/// goes under the same agent.
pub(crate) fn judged(
    all: &Launches<'_>,
    launches: &[LaunchRecord],
    caller: &Caller,
    record: &mut LaunchRecord,
    (ground, around): (Option<&subject::Ground>, &Around),
    ask: Option<&Ask>,
) -> Result<Gate, String> {
    let launches = as_linked(all, launches, caller);
    let here = here(all, &launches, caller, &around.table);
    let now = here.now;
    let gate = match ground {
        Some(ground) => subject::gate(&here, ground, record, ask)?,
        None => Gate::Opens(Opens::default()),
    };
    let gate = match gate {
        Gate::Opens(opens) => above::gate(&here, &around.projects, record, ask, opens)?,
        stops @ Gate::Stops(_) => stops,
    };
    match &gate {
        Gate::Opens(opens) => {
            if let Some(waited) = &opens.yes {
                record.parent.clone_from(&waited.record.parent);
            }
        }
        Gate::Stops(stopped) => {
            if let Opened::Joined(answer) = &stopped.opened {
                launches_one(all.store, answer, now)?;
            }
        }
    }
    Ok(gate)
}

/// Takes away the mission called `name` when it is only what is left of a launch
/// that never came: it has no subject any more. Whether it went.
pub(crate) fn cleared_left(
    all: &Launches<'_>,
    launches: &[LaunchRecord],
    name: &str,
    machine: ReadMachine,
) -> Result<bool, String> {
    let left = record_of(launches, name);
    left.map_or(Ok(false), |left| cleared(all, launches, left, machine))
}

/// `launch.open`.
pub(crate) async fn open(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: volee_proto::subject::OpenParams,
) -> Result<Opened, DaemonError> {
    let volee_proto::subject::OpenParams {
        record,
        more,
        because,
        yes,
        subject,
        pick,
    } = params;
    let ask = Some(Ask {
        more,
        because,
        yes,
        subject,
        pick,
    });
    match (record.kind, &record.mission) {
        (Place::Worker, _) => crate::trees::give_place(shared, peer, record, ask).await,
        (Place::Mission, Some(_)) | (Place::Lead, _) => {
            let name = record.mission.clone().unwrap_or_default();
            crate::ui::may_put_record(shared, peer, &record).await?;
            let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
            match told(shared, peer, record.clone(), ask).await? {
                Told::Open(opens) => {
                    crate::ui::launches_changed(shared);
                    let mut record = Box::new(record);
                    record.model = opens.model.clone().or(record.model);
                    let said = opens.say(shared, &name, &asker(&snapshot, &caller));
                    Ok(Opened::Alone { record, said })
                }
                Told::Closed => Err(DaemonError::InvalidParams(
                    "this launch was closed meanwhile".to_owned(),
                )),
                Told::Stopped(stopped) => Ok(stopped.say(shared, &asker(&snapshot, &caller))),
            }
        }
        _ => Err(DaemonError::InvalidParams(
            "this launch opens no mission".to_owned(),
        )),
    }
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

/// The action `id` of `mission`, as the launch of its agent keeps it.
pub(crate) fn launched_for(mission: &LaunchRecord, id: u32) -> Option<LaunchedFor> {
    let action = mission.actions.iter().find(|a| a.id == id)?;
    Some(LaunchedFor {
        mission: mission.id.clone(),
        action: id,
        at: action.at,
    })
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

/// `records.close`: a client could not start what it launched. One whose agent may come
/// all the same keeps its launch, and its action: nobody else is told to do it, and after
/// the time a start takes it is judged as any other (ADR 0061).
pub(crate) async fn not_started(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: FailedParams,
) -> Result<volee_proto::methods::Empty, DaemonError> {
    let known = crate::ui::known_launch(shared, &params.id).await;
    let in_a_mission = |l: &LaunchRecord| l.kind == Place::Worker && l.mission.is_some();
    if params.may_come && known.as_ref().is_some_and(in_a_mission) {
        tracing::info!(
            launch = params.id,
            "a failed launch may still bring its agent"
        );
        return Ok(volee_proto::methods::Empty {});
    }
    // The launch of a mission is closed and its action put back as one fact: a round of
    // the missions that came between the two found an action on its way to a launch that
    // is over, and said of it "it is gone" for good.
    if let Some(worker) = known.filter(|l| in_a_mission(l)) {
        crate::ui::may_close(shared, peer, &worker).await?;
        left(shared, worker, None, true).await?;
        return Ok(volee_proto::methods::Empty {});
    }
    crate::ui::close_record(shared, peer, CloseParams { id: params.id }).await
}

/// The actions of a mission that was only one launch, given up: its lead is not told
/// that they wait while its worktree is looked at, since the mission may go with it.
pub(crate) struct Only(Vec<u32>);

/// `by` gives up the launch of `worker`, which never came: nothing failed. The launch is
/// closed and what it was started for says "given up" and waits again, as one fact (see
/// [`left`]): the worktree is removed after, and a daemon that dies before that finds
/// the action given up and the worktree left. A mission that was only that launch is
/// not taken back here, for its worktree may hold something: [`taken_back`] looks, once
/// it was removed or kept. `None` when the mission is more than that launch.
pub(crate) async fn give_up(
    shared: &Arc<Shared>,
    worker: LaunchRecord,
    by: Caller,
) -> Result<Option<Only>, DaemonError> {
    left(shared, worker, Some(by), false).await
}

/// The end of [`give_up`], once the worktree of `worker` was removed or kept: a mission
/// that was only its launch is taken back with it. One that holds something stays, and
/// the next round of the daemon tells who did not give it up that its action waits.
pub(crate) async fn taken_back(
    shared: &Arc<Shared>,
    worker: LaunchRecord,
    by: Caller,
    Only(quiet): Only,
) -> Result<(), DaemonError> {
    let Some(name) = worker.mission else {
        return Ok(());
    };
    let (store, machine) = (crate::ui::launch_store(shared)?, shared.programs);
    blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let Some(mission) = record_of(&launches, &name) else {
            return Ok(());
        };
        // Somebody took it, or asked for more, while the worktree was looked at: it is a
        // mission as any other.
        let waits = |a: &Action| a.agent.is_none() && a.state == Step::Next;
        let still = quiet
            .iter()
            .all(|id| mission.actions.iter().any(|a| a.id == *id && waits(a)));
        if still
            && is_only(mission, &worker.id, &launches)
            && crate::trees::take_back(mission, machine)
        {
            return store.close(&mission.id);
        }
        let told = who_is_told(mission);
        if matches!(&by, Caller::Agent(by) if told == Some(by.as_str())) {
            return Ok(());
        }
        store
            .rewrite(&mission.id, |record| {
                let given_up = |a: &&mut Action| {
                    quiet.contains(&a.id) && a.missed.as_deref() == Some(GIVEN_UP)
                };
                for action in record.actions.iter_mut().filter(given_up) {
                    (action.lost_at, action.nobody_at) = (None, None);
                }
            })
            .map(|_| ())
    })
    .await?
    .map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(())
}

/// Closes the launch of `worker`, which never came, and puts what it was started for
/// back, as one fact under the lock of the round: a round of the missions that came
/// between the two found an action on its way to a launch that is over, and said of it
/// "it is gone" for good. `by` gave it up: nothing failed. A mission that was only that
/// launch is taken back with it when `takes_back`; else it stays and its actions are
/// given, for [`taken_back`].
async fn left(
    shared: &Arc<Shared>,
    worker: LaunchRecord,
    by: Option<Caller>,
    takes_back: bool,
) -> Result<Option<Only>, DaemonError> {
    let (Place::Worker, Some(name)) = (worker.kind, worker.mission) else {
        return Ok(None);
    };
    let (store, machine) = (crate::ui::launch_store(shared)?, shared.programs);
    let now = crate::acts::now_ms();
    let only = blocking(move || {
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let launches = store.open()?;
        let Some(mission) = record_of(&launches, &name) else {
            return store.close(&worker.id).map(|()| None);
        };
        let its = |a: &Action| a.agent.as_ref() == Some(&worker.id);
        let only = mission.actions.iter().any(its) && is_only(mission, &worker.id, &launches);
        if only && takes_back {
            store.close(&worker.id)?;
            if crate::trees::take_back(mission, machine) {
                store.close(&mission.id)?;
                return Ok(None);
            }
        }
        let mut quiet = Vec::new();
        store.rewrite(&mission.id, |record| {
            put_back(record, &worker.id, |a| worker.action == Some(a.id));
            let Some(by) = &by else {
                return;
            };
            let told = who_is_told(record);
            let knows = matches!(by, Caller::Agent(by) if told == Some(by.as_str()));
            let its = |a: &&mut Action| {
                let nobody = a.agent.is_none() && a.missed.is_some();
                nobody && worker.action == Some(a.id)
            };
            for action in record.actions.iter_mut().filter(its) {
                action.missed = Some(GIVEN_UP.to_owned());
                // Else the next round of the daemon tells them: not of a mission that
                // may go with its worktree, which `taken_back` settles.
                if knows || only {
                    (action.lost_at, action.nobody_at) = (action.started_at, Some(now));
                }
                if only {
                    quiet.push(action.id);
                }
            }
        })?;
        // The note first: a daemon that dies here finds a launch to give up again, and
        // never one that is over with its action still on its way to it.
        store.close(&worker.id)?;
        Ok(only.then_some(Only(quiet)))
    })
    .await?
    .map_err(DaemonError::Unavailable)?;
    crate::ui::launches_changed(shared);
    Ok(only)
}
