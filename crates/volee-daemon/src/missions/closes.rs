//! What closing a mission would lose of what was asked (ADR 0061).

use std::sync::PoisonError;

use volee_proto::mission::{display_name, parts};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::Place;
use volee_proto::work;

use super::Launches;
use super::record_of;
use crate::trees::ONE;

/// Whether `mission` may be closed, for whoever was told that the actions
/// `told` are not done, and saw the `agents` there. It is refused while somebody
/// else is there or on their way: nobody would stop them.
pub(crate) fn may_close(
    all: &Launches<'_>,
    mission: &str,
    told: &[u32],
    agents: Option<&[String]>,
) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (launches, snapshot) = (all.store.open()?, all.snapshot);
    let not_closed = volee_proto::mission::NOT_CLOSED;
    let seen = |session: &String| agents.is_some_and(|agents| agents.contains(session));
    let of_it = |l: &&LaunchRecord| l.mission.as_deref() == Some(mission);
    for launch in launches.iter().filter(of_it) {
        if let Some(why) = all.why(launch)? {
            return Err(format!("{not_closed}\n{} {why}.", launch.name));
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
