//! The colours of the sessions volee did not launch, or that the person linked
//! elsewhere since (ADR 0062). Those of a launch are in its record. The store
//! does not read them: it is given text.

use rusqlite::{OptionalExtension, Row, params};

use crate::error::StoreError;
use crate::store::Store;

/// How many are kept, the last chosen first: a session of long ago that comes
/// back past that is given colours again.
const KEPT: u32 = 5000;

/// The colours of one session, and what they were chosen for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredPlumage {
    /// The session.
    pub session_id: String,
    /// The open mission it had then.
    pub mission: Option<String>,
    /// What it was then: a lead, a coordinator or another agent.
    pub rank: String,
    /// The colours.
    pub body: String,
}

fn read(row: &Row<'_>) -> rusqlite::Result<StoredPlumage> {
    Ok(StoredPlumage {
        session_id: row.get(0)?,
        mission: row.get(1)?,
        rank: row.get(2)?,
        body: row.get(3)?,
    })
}

impl Store {
    /// Keeps the colours of a session, in the place of those it had.
    pub fn put_plumage(&self, plumage: &StoredPlumage, at: i64) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute(
            "INSERT INTO plumages (session_id, mission, rank, body, at) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (session_id) DO UPDATE SET mission = excluded.mission, \
             rank = excluded.rank, body = excluded.body, at = excluded.at",
            params![
                plumage.session_id,
                plumage.mission,
                plumage.rank,
                plumage.body,
                at
            ],
        )?;
        transaction.execute(
            "DELETE FROM plumages WHERE mission IS NULL AND at < \
             (SELECT at FROM plumages ORDER BY at DESC LIMIT 1 OFFSET ?1)",
            [KEPT],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// The colours of a session, when some were kept.
    pub fn plumage_of(&self, session_id: &str) -> Result<Option<StoredPlumage>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT session_id, mission, rank, body FROM plumages WHERE session_id = ?1",
        )?;
        Ok(statement.query_row([session_id], read).optional()?)
    }

    /// The colours kept for the sessions of the open missions.
    pub fn mission_plumages(&self) -> Result<Vec<StoredPlumage>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT session_id, mission, rank, body FROM plumages \
             WHERE mission IS NOT NULL ORDER BY at, session_id",
        )?;
        let rows = statement.query_map([], read)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClosedMission;

    fn plumage(session: &str, mission: Option<&str>, body: &str) -> StoredPlumage {
        StoredPlumage {
            session_id: session.to_owned(),
            mission: mission.map(str::to_owned),
            rank: "worker".to_owned(),
            body: body.to_owned(),
        }
    }

    #[test]
    fn colours_are_kept_and_replaced() {
        let store = Store::open_in_memory().unwrap();
        store.put_plumage(&plumage("s", None, "blue"), 1).unwrap();
        let cart = plumage("s", Some("cart"), "green");
        store.put_plumage(&cart, 2).unwrap();
        assert_eq!(store.plumage_of("s").unwrap(), Some(cart.clone()));
        assert_eq!(store.plumage_of("t").unwrap(), None);
        assert_eq!(store.mission_plumages().unwrap(), [cart]);
    }

    #[test]
    fn a_closed_mission_holds_no_colour_and_its_sessions_keep_theirs() {
        let store = Store::open_in_memory().unwrap();
        let cart = plumage("s", Some("cart"), "green");
        store.put_plumage(&cart, 1).unwrap();
        store
            .put_plumage(&plumage("t", Some("docs"), "blue"), 1)
            .unwrap();
        let closed = ClosedMission {
            name: "cart".to_owned(),
            objective: None,
            summary: "done".to_owned(),
            closed_at: 2,
            closed_on: String::new(),
            detail: None,
        };
        store.close_mission(&closed, &[], &[]).unwrap();
        let kept = store.plumage_of("s").unwrap().unwrap();
        assert_eq!((kept.mission.as_deref(), &*kept.body), (None, "green"));
        assert_eq!(store.mission_plumages().unwrap().len(), 1);
    }

    #[test]
    fn the_oldest_of_too_many_go_unless_their_mission_is_open() {
        let store = Store::open_in_memory().unwrap();
        store
            .put_plumage(&plumage("cart", Some("cart"), "sky"), 0)
            .unwrap();
        for at in 1..=i64::from(KEPT) + 2 {
            let session = format!("s{at}");
            store
                .put_plumage(&plumage(&session, None, "blue"), at)
                .unwrap();
        }
        assert!(store.plumage_of("cart").unwrap().is_some());
        assert!(store.plumage_of("s1").unwrap().is_none());
        assert!(store.plumage_of("s3").unwrap().is_some());
    }
}
