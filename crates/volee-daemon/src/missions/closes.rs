//! What closing a mission would lose of what was asked (ADR 0061).

use std::sync::PoisonError;

use volee_proto::mission::{display_name, parts};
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
/// `told` are not done, and saw the `agents` there. It is refused while somebody
/// else is there or on their way: nobody would stop them.
pub(crate) fn may_close(
    store: &LaunchStore,
    snapshot: &Snapshot,
    mission: &str,
    told: &[u32],
    agents: Option<&[String]>,
) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    let not_closed = volee_proto::mission::NOT_CLOSED;
    let seen = |session: &String| agents.is_some_and(|agents| agents.contains(session));
    let since = crate::acts::now_ms() - STARTS_MS;
    for launch in launches.iter().filter(|l| comes(snapshot, l, mission)) {
        let recent = store.opened_at(&launch.id)?.is_some_and(|at| at > since);
        if recent && !launch.session_id.as_ref().is_some_and(seen) {
            return Err(format!(
                "{not_closed}\n{} is being launched in it: close it again once it is there.",
                launch.name
            ));
        }
    }
    let mut there = parts(snapshot, mission).into_iter();
    if agents.is_some()
        && let Some(new) = there.find(|a| a.alive && a.place != Place::Lead && !seen(&a.session_id))
    {
        return Err(format!(
            "{not_closed}\n{} came in it meanwhile: close it again.",
            display_name(new)
        ));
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
