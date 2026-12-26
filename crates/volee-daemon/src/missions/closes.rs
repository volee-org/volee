//! What closing a mission would lose of what was asked (ADR 0061).

use std::sync::PoisonError;

use volee_git::{GitCli, GitError};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot};
use volee_proto::work::{self, Action, Step};

use super::next::agent_of;
use super::record_of;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// How long an agent that is launched may take to be seen. After that
/// its launch is taken for dead, and holds nothing open.
pub(crate) const STARTS_MS: i64 = 2 * 60_000;

/// Whether `mission` may be closed, for whoever was told that the actions
/// `told` are not done: not while an agent is on its way there, nor when
/// something else was asked.
pub(crate) fn may_close(
    store: &LaunchStore,
    snapshot: &Snapshot,
    mission: &str,
    told: &[u32],
) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    let since = crate::acts::now_ms() - STARTS_MS;
    let heard = |l: &LaunchRecord| {
        l.session_id
            .as_deref()
            .is_some_and(|id| store.was_heard(id))
    };
    for launch in launches.iter().filter(|l| comes(snapshot, l, mission)) {
        if !heard(launch) && store.opened_at(&launch.id)?.is_some_and(|at| at > since) {
            return Err(format!(
                "{}\n{} is being launched in it: wait until it is there.",
                volee_proto::mission::NOT_CLOSED,
                launch.name
            ));
        }
    }
    let Some(record) = record_of(&launches, mission) else {
        return Ok(());
    };
    let mut cards = snapshot.missions.iter();
    let card = cards.find(|m| m.name == mission && m.closed_on.is_none());
    let released = card
        .and_then(|m| m.version.as_ref())
        .is_some_and(work::VersionCard::released);
    // The view may be some seconds late.
    let (git, mut actions) = (GitCli::new(), record.actions.clone());
    for action in &mut actions {
        action.landed = landed(&git, record, &launches, action).unwrap_or_default();
    }
    let undone = work::undone(&actions, released);
    if undone.iter().all(|action| told.contains(&action.id)) {
        return Ok(());
    }
    Err(work::drops(mission, &undone))
}

/// How the work of an action nobody said to be done is in the base: something was
/// committed where its agent works since it started, nothing there waits for a
/// commit, and the base has all of it. The release is not a work like that.
pub(super) fn landed(
    git: &GitCli,
    mission: &LaunchRecord,
    launches: &[LaunchRecord],
    action: &Action,
) -> Result<Option<String>, GitError> {
    if action.state != Step::Doing || action.release {
        return Ok(None);
    }
    let seat = launches
        .iter()
        .find(|l| action.agent.as_ref() == Some(&l.id))
        .and_then(|l| l.seat.as_ref());
    let Some((seat, since)) = seat.zip(action.started_at) else {
        return Ok(None);
    };
    let mut trees = mission.trees.iter().flatten();
    let tree = trees.find(|t| t.folder == seat.mission_folder && !t.start.is_empty());
    let Some(tree) = tree else {
        return Ok(None);
    };
    // One that was released delivered everything there.
    let mut folders = [&seat.folder, &tree.folder].into_iter();
    let Some(folder) = folders.find(|f| f.is_dir()) else {
        return Ok(None);
    };
    if !git.committed_since(folder, &tree.start, since)? || !git.uncommitted(folder)?.is_empty() {
        return Ok(None);
    }
    let Some(tip) = git.head(folder)? else {
        return Ok(None);
    };
    Ok(crate::acts::delivery_proof(
        &tree.repo,
        Some(&tree.base),
        &tip,
        None,
    ))
}

/// Whether the agent of this launch, in `mission`, was not seen yet.
fn comes(snapshot: &Snapshot, launch: &LaunchRecord, mission: &str) -> bool {
    launch.kind == Place::Worker
        && launch.mission.as_deref() == Some(mission)
        && agent_of(snapshot, launch).is_none()
        && launch.done_at.is_none()
}
