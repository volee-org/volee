//! What the rule of ADR 0093 remembers, in the database, so that a daemon that
//! starts again goes on with it: the launches it refused a moment ago, and those
//! that wait for the person.

use std::mem::discriminant;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use volee_proto::above::Door;
use volee_proto::records::LaunchRecord;
use volee_proto::subject::Waiting;
use volee_proto::work::Asker;
use volee_store::{Store, StoreError};

use crate::ui::LaunchStore;

/// Where it is, in what the daemon keeps of its own.
const KEY: &str = "mission-subjects";

/// A launch that an agent was refused because volee was not sure.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::missions) struct Refused {
    /// The session of the agent.
    pub(in crate::missions) by: String,
    /// The repositories it was for.
    pub(in crate::missions) roots: Vec<PathBuf>,
    /// The folders that name an area there.
    #[serde(default)]
    pub(in crate::missions) areas: Vec<String>,
    /// The name and the short line it asked with.
    pub(in crate::missions) name: String,
    pub(in crate::missions) words: String,
    /// The missions it may have been the subject of, by the id of their launch.
    pub(in crate::missions) beside: Vec<String>,
    /// When, in milliseconds since the Unix epoch.
    pub(in crate::missions) at: i64,
}

/// All of it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    #[serde(default)]
    pub(in crate::missions) refused: Vec<Refused>,
    /// The oldest first.
    #[serde(default)]
    pub(in crate::missions) waiting: Vec<Waiting>,
    /// The open missions where the person lets the strongest model be named, each time,
    /// by the id of their launch (ADR 0094).
    #[serde(default)]
    pub(in crate::missions) always: Vec<String>,
    /// The last number given: one is never used again.
    #[serde(default)]
    last: u32,
}

/// Whether `one` is the launch `record` of `by`, or the same thing asked, through
/// `door`.
pub(in crate::missions) fn is_it(
    one: &Waiting,
    by: &Asker,
    record: &LaunchRecord,
    door: &Door,
) -> bool {
    let of = |record: &LaunchRecord| (record.name.clone(), record.task.clone());
    let into = |record: &LaunchRecord| record.mission.clone();
    one.by.session == by.session
        && of(&one.record) == of(record)
        && into(&one.record) == into(record)
        && discriminant(&one.door) == discriminant(door)
}

impl Kept {
    /// What is kept at `now`, without the refusals older than `within`. What
    /// cannot be read is an error: nothing is written over a request.
    pub(in crate::missions) fn read(
        store: &LaunchStore,
        now: i64,
        within: i64,
    ) -> Result<Self, String> {
        let text = store.with(|store| store.kept(KEY))?;
        let mut kept = match text {
            Some(text) => serde_json::from_str::<Self>(&text)
                .map_err(|error| format!("the launches that wait cannot be read: {error}"))?,
            None => Self::default(),
        };
        kept.refused.retain(|refused| now - refused.at < within);
        Ok(kept)
    }

    /// Takes away what waits of a launch that is asked again within the table: the
    /// question goes (ADR 0094). One that waits for its subject stays.
    pub(in crate::missions) fn within(
        &mut self,
        by: &Asker,
        record: &LaunchRecord,
        door: &Door,
        store: &LaunchStore,
    ) -> Result<(), String> {
        let before = self.waiting.len();
        let asked = |one: &Waiting| one.above.is_some() && is_it(one, by, record, door);
        self.waiting.retain(|one| !asked(one));
        if self.waiting.len() == before {
            return Ok(());
        }
        self.write(store)
    }

    /// The launches that wait for the person, to show them. `launches` are the open
    /// ones: a request whose mission closed is taken away by the next round.
    pub(crate) fn shown(store: &Store, launches: &[LaunchRecord]) -> Vec<Waiting> {
        let text = store.kept(KEY).unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the launches that wait for the person");
            None
        });
        let kept = text.and_then(|text| serde_json::from_str::<Self>(&text).ok());
        let mut waiting = kept.unwrap_or_default().waiting;
        waiting.retain(|one| super::closed_one(launches, |_| false, one).is_none());
        waiting
    }

    /// Whether a launch waits for the person beside the mission `launch`.
    pub(crate) fn is_beside(&self, launch: &str) -> bool {
        let mut beside = self.waiting.iter().flat_map(|waiting| &waiting.beside);
        beside.any(|one| one.launch == launch)
    }

    pub(in crate::missions) fn write(&self, store: &LaunchStore) -> Result<(), String> {
        let text = serde_json::to_string(self).map_err(|error| error.to_string())?;
        store.with(|store| store.keep(KEY, &text))
    }

    /// Adds a request, and returns its number.
    pub(in crate::missions) fn wait(&mut self, waiting: Waiting) -> u32 {
        self.last += 1;
        self.waiting.push(Waiting {
            id: self.last,
            ..waiting
        });
        self.last
    }

    /// Gives what is kept of an agent to the session that has its work now (ADR
    /// 0063). Whether something moved.
    pub(crate) fn carry(store: &Store, ways: &crate::follow::Ways) -> Result<bool, StoreError> {
        let Some(mut kept) =
            (store.kept(KEY)?).and_then(|text| serde_json::from_str::<Self>(&text).ok())
        else {
            return Ok(false);
        };
        let mut moved = false;
        for refused in &mut kept.refused {
            moved |= ways.lead(&mut refused.by);
        }
        for waiting in &mut kept.waiting {
            let its = [&mut waiting.by.session, &mut waiting.record.parent];
            for session in its.into_iter().flatten() {
                moved |= ways.lead(session);
            }
        }
        if moved {
            let text = serde_json::to_string(&kept).map_err(StoreError::Serialize)?;
            store.keep(KEY, &text)?;
        }
        Ok(moved)
    }
}
