//! What a mission has to do (ADR 0061): its list of actions, kept on its launch
//! record. Pure: who may change it is in [`rights`], and what reads and writes
//! the records is in [`launched`].

pub(crate) mod above;
mod acts;
mod alive;
mod closes;
mod door;
mod facts;
pub(crate) mod finished;
mod instead;
mod keep;
mod launched;
mod names;
mod next;
pub(crate) mod past;
pub(crate) mod pending;
mod rights;
mod split;
mod stuck;
pub(crate) mod subject;
mod under_way;
mod version;

use std::path::Path;

use volee_proto::records::{LaunchRecord, MissionTree};
use volee_proto::ui::Place;
use volee_proto::work::{Action, Asker, NEVER_CAME, Origin, Step, frozen, one_line, waiting};

use crate::ui::LaunchStore;

pub(crate) use acts::{act, done};
pub(crate) use alive::{Alive, agents_of, another_lives, harness, lives_in};
pub(crate) use closes::may_close;
pub(crate) use door::first_words;
pub(crate) use facts::{EVERY as FACTS_EVERY, Looker, look};
pub(crate) use instead::{fresh, fresh_back};
pub(crate) use keep::{Keeper, wait_for_an_agent, watch};
pub(crate) use launched::{
    Around, Halves, Told, asked_again, cleared_left, give_up, joined, judge, judged, launched_for,
    linked, not_started, open, opened, post_of, started, taken_back, told,
};
pub(crate) use names::{Names, as_called, give, rename, resolve, resolve_role, resolve_some};
pub(crate) use next::{agent_of, effort_of, is_wanted, rests};
pub(crate) use next::{cited, inline, quoted, whose};
pub(crate) use rights::{asker, called, coordinators, led, linked_coordinator, may_lead, unlink};
pub(crate) use split::split;
pub(crate) use stuck::look as look_at_stuck;
pub(crate) use under_way::{Launches, STARTS_MS, has_settings_of, preparations, starts};
pub(crate) use version::fix;

/// The open launch that makes `mission`, whether an agent coordinates it or
/// not.
pub(crate) fn record_of<'a>(
    launches: &'a [LaunchRecord],
    mission: &str,
) -> Option<&'a LaunchRecord> {
    launches
        .iter()
        .rev()
        .find(|record| record.kind == Place::Mission && record.mission.as_deref() == Some(mission))
}

/// What the agent of `session` does now in its mission, for a conversation that
/// remembers nothing of it: the last action it got, with no result yet.
pub(crate) fn in_progress(
    launches: &[LaunchRecord],
    session: &str,
    program: &str,
    called: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let its = |id: &String| {
        let mut all = launches.iter();
        all.any(|l| l.id == *id && l.session_id.as_deref() == Some(session) && l.done_at.is_none())
    };
    let all = launches
        .iter()
        .flat_map(|mission| mission.actions.iter().map(move |action| (mission, action)));
    let doing = all.filter(|(_, action)| {
        action.state == Step::Doing && action.agent.as_ref().is_some_and(its)
    });
    let (mission, action) = doing.max_by_key(|(_, action)| action.started_at)?;
    let name = mission.mission.as_deref().unwrap_or(&mission.name);
    let name = called(name).unwrap_or_else(|| name.to_owned());
    Some(format!(
        "You were on {} of the mission \"{name}\", which has no result yet: go on with it, \
         unless the person asks for something else. When it is done, say so: {program} done \
         \"<what came of it>\" --action {name}/{}.",
        cited(action),
        action.id
    ))
}

/// Whether an open mission is called `name`: launched, or made by links alone.
pub(crate) fn is_open(store: &LaunchStore, launches: &[LaunchRecord], name: &str) -> bool {
    record_of(launches, name).is_some() || store.is_linked(name)
}

/// The open mission that shows `name`, or did, without having been opened with it
/// (ADR 0068). A new one of that name could not be told from it.
pub(crate) fn shown_by(
    store: &LaunchStore,
    launches: &[LaunchRecord],
    name: &str,
) -> Option<String> {
    let names = store.names().unwrap_or_else(|why| {
        tracing::warn!(why, "a mission may be opened with a name another one shows");
        Names::default()
    });
    names.holder(launches, name).map(str::to_owned)
}

/// Whether the name `mission` is somebody's: an open mission has it, or an open
/// launch does, which was started for a mission that is no more. A new one would
/// take them in.
pub(crate) fn is_taken(store: &LaunchStore, launches: &[LaunchRecord], mission: &str) -> bool {
    let of = |record: &LaunchRecord| record.mission.as_deref() == Some(mission);
    launches.iter().any(of)
        || store.is_linked(mission)
        || shown_by(store, launches, mission).is_some()
}

/// Why nothing more goes in the version `mission` prepares.
pub(crate) fn closed_list(mission: &LaunchRecord) -> Option<&'static str> {
    if frozen(&mission.actions) {
        return Some(
            "the release of this version started: its list is closed. Drop the release to open \
             it again",
        );
    }
    let out = mission.version.as_ref()?.tagged_at.is_some();
    out.then_some("this version is released: `volee fix` puts what comes next in the next one")
}

/// Why nobody merges the branch of `mission` now.
pub(crate) fn not_merged(mission: &LaunchRecord) -> Option<String> {
    let name = mission.mission.as_deref().unwrap_or_default();
    if let Some(action) = waiting(&mission.actions).first() {
        return Some(format!(
            "{} of the mission {name} did not start. Once it is done: volee done \"<what came of it>\" \
             --action {name}/{}, or drop it",
            cited(action),
            action.id
        ));
    }
    let version = mission.version.as_ref()?;
    let release = mission.actions.iter().find(|a| a.release)?;
    Some(format!(
        "this is the version {}, which only its release merges: volee mission start {name} {}",
        version.number, release.id
    ))
}

/// Nothing new goes in a mission while it is being closed.
pub(crate) fn not_closing(store: &LaunchStore, mission: &str) -> Result<(), String> {
    if store.is_closing(mission) {
        return Err(format!(
            "the mission {mission} is being closed: ask again once that is over. `volee mission \
             close {mission}` takes up a close that stopped halfway"
        ));
    }
    Ok(())
}

/// A mission nobody coordinates in a session of its own: whoever asked for it
/// does. Its session is its own id, so that a volee that does not know
/// `no_session` takes no agent of the same name for its coordinator.
pub(crate) fn new(
    id: String,
    name: &str,
    objective: &str,
    cwd: &Path,
    parent: Option<String>,
) -> LaunchRecord {
    LaunchRecord {
        session_id: Some(id.clone()),
        id,
        kind: Place::Mission,
        name: name.to_owned(),
        mission: Some(name.to_owned()),
        objective: Some(one_line(objective)),
        parent,
        task: Some(objective.trim().to_owned()),
        cwd: cwd.to_owned(),
        trees: Some(Vec::new()),
        no_session: true,
        ..LaunchRecord::default()
    }
}

/// The next number.
fn number(actions: &[Action]) -> u32 {
    actions.iter().map(|a| a.id).max().unwrap_or(0) + 1
}

/// Adds an action that waits, before the release if there is one, and returns
/// its number.
pub(crate) fn add(
    record: &mut LaunchRecord,
    words: &str,
    origin: Origin,
    by: Asker,
    at: i64,
) -> u32 {
    let goal = one_line(words);
    let id = number(&record.actions);
    let action = Action {
        id,
        words: (words.trim() != goal).then(|| words.trim().to_owned()),
        goal,
        origin,
        by,
        at,
        ..Action::default()
    };
    let last = record.actions.iter().position(|a| a.release);
    let place = last.unwrap_or(record.actions.len());
    record.actions.insert(place, action);
    id
}

/// Notes that the action `id` goes to the agent of `launch`, which does not have
/// it yet: it is in progress once that agent got it ([`received`]).
pub(crate) fn begin(record: &mut LaunchRecord, id: u32, launch: &str, by: Asker, at: i64) {
    if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
        action.state = Step::Next;
        (action.agent, action.named) = (Some(launch.to_owned()), None);
        (action.started_by, action.started_at) = (Some(by), Some(at));
        (action.reminded_at, action.silent_at, action.missed) = (None, None, None);
    }
}

/// Notes that its agent has the action since `at`.
pub(crate) fn received(action: &mut Action, at: i64) {
    (action.state, action.missed) = (Step::Doing, None);
    action.started_at = Some(at);
}

/// The key of the letter that takes `action` to its agent: another one each time
/// it is handed over.
pub(crate) fn letter_key(mission: &str, action: &Action) -> String {
    let at = action.started_at.unwrap_or(action.at);
    format!("action:{mission}:{}:{at}", action.id)
}

/// Why nobody has an action whose new agent was given up before it started: nothing failed,
/// and whoever did that knows it.
pub(crate) const GIVEN_UP: &str = "the launch of its new agent was given up";

/// Why an action has no agent when it had one.
const GONE: &str = "its agent is gone";

/// Who is told of what waits in a mission: its coordinator, or the lead above when nobody
/// coordinates it.
fn who_is_told(mission: &LaunchRecord) -> Option<&str> {
    let above = if mission.no_session {
        &mission.parent
    } else {
        &mission.session_id
    };
    above.as_deref()
}

/// Takes what the agent of `launch` had from it: that launch is closed. What was asked
/// stays asked, and says why nobody has it: it goes to no other agent in silence.
/// `is_new` says of an action whether that agent was launched for it.
pub(crate) fn put_back(record: &mut LaunchRecord, launch: &str, is_new: impl Fn(&Action) -> bool) {
    let its = |a: &&mut Action| a.agent.as_deref() == Some(launch) && a.state != Step::Done;
    for action in record.actions.iter_mut().filter(its) {
        let new = action.state == Step::Next && is_new(action);
        // Who was told already that it waits is not told twice. Who was told not to give
        // it again is.
        let told = action.missed.as_deref();
        if told.is_some_and(|why| !keep::forbids(why)) {
            action.lost_at = action.started_at;
        } else {
            action.missed = Some(if new { NEVER_CAME } else { GONE }.to_owned());
            (action.lost_at, action.nobody_at) = (None, None);
        }
        (action.state, action.agent) = (Step::Next, None);
        if action.release {
            // Nothing starts it but a choice, and its list is open until then.
            (action.started_by, action.started_at) = (None, None);
            (action.missed, action.lost_at, action.nobody_at) = (None, None, None);
        }
    }
}

/// The id of the mission the launch of a worker opens.
pub(crate) fn opened_by(launch: &str) -> String {
    format!("mission-{launch}")
}

/// Whether a mission is only the start of the agent of `launch`, which never
/// came: nothing else was asked of it and no other agent is, or was, in it. Not
/// one `volee fix` opened: what somebody asked there is not lost.
pub(crate) fn is_only(record: &LaunchRecord, launch: &str, launches: &[LaunchRecord]) -> bool {
    let others = launches
        .iter()
        .any(|l| l.id != record.id && l.id != launch && l.mission == record.mission);
    let asked = record.actions.iter().filter(|a| !a.release).count();
    record.id == opened_by(launch) && !others && asked <= 1
}

/// The branch and the worktree made with the mission that the launch of `worker`
/// opened, while that launch is all there is in it.
pub(crate) fn made_with<'a>(
    worker: &LaunchRecord,
    launches: &'a [LaunchRecord],
) -> Option<&'a MissionTree> {
    let mission = record_of(launches, worker.mission.as_deref()?)?;
    let folder = &worker.seat.as_ref()?.folder;
    let mut trees = mission.trees.iter().flatten();
    trees
        .find(|tree| tree.folder == *folder)
        .filter(|_| is_only(mission, &worker.id, launches))
}

/// Whether the work in `folder` is all there is of the mission of `record`:
/// nobody coordinates it, it has this one worktree, no other agent is in it and
/// nothing asked, or chosen, waits. Setting that work aside is setting the mission aside.
pub(crate) fn is_all_of(record: &LaunchRecord, launches: &[LaunchRecord], folder: &Path) -> bool {
    let trees = record.trees.as_deref().unwrap_or_default();
    let mut crew = next::crew(record, launches).into_iter();
    record.no_session
        && matches!(trees, [tree] if tree.folder == folder)
        && crew.all(|l| l.seat.as_ref().is_some_and(|seat| seat.folder == folder))
        && !record.actions.iter().any(is_wanted)
}

#[cfg(test)]
mod tests;
