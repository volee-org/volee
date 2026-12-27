//! What closing a mission would lose of what was asked (ADR 0061).

use std::sync::PoisonError;

use volee_proto::records::LaunchRecord;
use volee_proto::work;

use super::Launches;
use super::record_of;
use crate::trees::ONE;

/// Whether `mission` may be closed, for whoever was told that the actions
/// `told` are not done. It is refused while somebody is on their way: nobody
/// would stop them. Who lives in it is for [`super::another_lives`].
pub(crate) fn may_close(all: &Launches<'_>, mission: &str, told: &[u32]) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let (launches, snapshot) = (all.store.open()?, all.snapshot);
    let not_closed = volee_proto::mission::NOT_CLOSED;
    let of_it = |l: &&LaunchRecord| l.mission.as_deref() == Some(mission);
    for launch in launches.iter().filter(of_it) {
        if let Some(why) = all.why(launch)? {
            return Err(format!("{not_closed}\n{} {why}.", launch.name));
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
