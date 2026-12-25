//! Whether a stopped worker can be started again by a message: its place on
//! the branch of its mission may be gone, or another worker's (ADR 0050).
//!
//! A worker that was released keeps its conversation. Started again, it has its
//! place again: under the lock that gives the places, so that no worker
//! launched at the same moment gets it too.

use std::path::PathBuf;
use std::sync::PoisonError;

use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::Snapshot;

use crate::actions::fix::Subject;
use crate::trees::ONE;
use crate::ui::LaunchStore;

/// The launch of `session` that gave it a place.
fn seated<'a>(launches: &'a [LaunchRecord], session: &str) -> Option<&'a LaunchRecord> {
    let of = |record: &&LaunchRecord| record.session_id.as_deref() == Some(session);
    launches
        .iter()
        .rev()
        .find(of)
        .filter(|record| record.seat.is_some())
}

/// Why `session` cannot be started again in its place, when it had one.
fn lost(launches: &[LaunchRecord], snapshot: &Snapshot, session: &str) -> Option<String> {
    let record = seated(launches, session)?;
    let folder = &record.seat.as_ref()?.folder;
    if !folder.is_dir() {
        return Some(format!(
            "{} is stopped, and its directory {} no longer exists: it cannot be started again",
            record.name,
            folder.display()
        ));
    }
    // Until it was released, its place is its own.
    record.done_at?;
    let given = launches.iter().rev().find(|other| {
        other.id != record.id
            && other.done_at.is_none()
            && other.seat.as_ref().is_some_and(|s| s.folder == *folder)
    });
    let lives = || {
        let mut agents = snapshot.agents.iter();
        agents
            .find(|a| a.alive && a.session_id != session && crate::acts::same(&a.cwd, folder))
            .map(display_name)
    };
    let by = given.map(|other| other.name.clone()).or_else(lives)?;
    Some(format!(
        "{} was released, and {by} works in its directory now: it is not started again there. \
         Give the task to {by}, or to a new worker",
        record.name
    ))
}

/// The place a session was started again in.
#[derive(Debug, Default)]
pub(crate) struct Taken {
    /// Where it works, when volee gave it a place.
    pub(crate) folder: Option<PathBuf>,
    /// Its launch as it was, when it was released.
    released: Option<LaunchRecord>,
}

impl Taken {
    /// It was not started: its place is free again.
    pub(crate) fn give_back(self, store: &LaunchStore) {
        let Some(released) = self.released else {
            return;
        };
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(why) = store.rewrite(&released.id, |record| record.done_at = released.done_at) {
            tracing::warn!(why, "a worker that was not started again keeps its place");
        }
    }
}

/// [`lost`], read now.
pub(crate) fn why_not(store: &LaunchStore, snapshot: &Snapshot, session: &str) -> Option<String> {
    // Without records there are no places.
    lost(&store.open().ok()?, snapshot, session)
}

/// Whether `session` had a place and was released.
fn is_released(store: &LaunchStore, session: &str) -> bool {
    let launches = store.open().unwrap_or_default();
    seated(&launches, session).is_some_and(|record| record.done_at.is_some())
}

/// Gives `agent` its place again before it is started. One that runs needs
/// nothing; `runs` says so for a released one, which may have just died.
///
/// # Errors
///
/// Why it is not to be started.
pub(crate) fn take_back(
    store: &LaunchStore,
    snapshot: &Snapshot,
    agent: &Subject,
    runs: impl FnOnce() -> bool,
) -> Result<Taken, String> {
    let session = agent.session_id.as_str();
    if agent.alive && (!is_released(store, session) || runs()) {
        return Ok(Taken::default());
    }
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    if let Some(why) = lost(&launches, snapshot, session) {
        return Err(why);
    }
    let Some(record) = seated(&launches, session) else {
        return Ok(Taken::default());
    };
    let released = record.done_at.is_some().then(|| record.clone());
    if released.is_some() {
        // Closed meanwhile: it has no place to take.
        store.rewrite(&record.id, |record| record.done_at = None)?;
    }
    Ok(Taken {
        folder: record.seat.as_ref().map(|seat| seat.folder.clone()),
        released,
    })
}
