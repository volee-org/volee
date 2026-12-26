//! What closing a mission would lose of what was asked (ADR 0061).

use std::sync::PoisonError;

use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot};
use volee_proto::work;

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
    let undone = work::undone(&record.actions, released);
    if undone.iter().all(|action| told.contains(&action.id)) {
        return Ok(());
    }
    Err(work::drops(mission, &undone))
}

/// Whether the agent of this launch, in `mission`, was not seen yet.
fn comes(snapshot: &Snapshot, launch: &LaunchRecord, mission: &str) -> bool {
    launch.kind == Place::Worker
        && launch.mission.as_deref() == Some(mission)
        && agent_of(snapshot, launch).is_none()
        && launch.done_at.is_none()
}
