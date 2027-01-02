//! The sessions volee launched. The body is what the daemon was told,
//! stored as it is: the store does not read it.

use rusqlite::params;

use crate::error::StoreError;
use crate::store::Store;

/// A mission the person closed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClosedMission {
    /// Its name.
    pub name: String,
    /// What it was for.
    pub objective: Option<String>,
    /// The line left when it was closed.
    pub summary: String,
    /// When, in milliseconds since the Unix epoch.
    pub closed_at: i64,
    /// That day on this machine, as `YYYY-MM-DD`; filled when read.
    pub closed_on: String,
    /// What it was then, as its writer encoded it: repositories, version, who
    /// did it, what came of each action. `None` for one closed before that was
    /// kept.
    pub detail: Option<String>,
}

impl Store {
    /// Remembers a launch, or replaces the one of the same id and opens it
    /// again. The first opening time is kept.
    pub fn put_launch(&self, id: &str, body: &str, at: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO launch_records (id, body, opened_at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (id) DO UPDATE SET body = excluded.body, closed_at = NULL",
            params![id, body, at],
        )?;
        Ok(())
    }

    /// Remembers a new launch and changes an open one, both or neither: a daemon
    /// that dies in between leaves no half of it.
    pub fn put_launch_with(
        &self,
        (id, body): (&str, &str),
        (of, of_body): (&str, &str),
        at: i64,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        self.put_launch(id, body, at)?;
        self.rewrite_launch(of, of_body)?;
        transaction.commit()?;
        Ok(())
    }

    /// Changes an open launch; `false`, and nothing written, when there is none
    /// open of that id.
    pub fn rewrite_launch(&self, id: &str, body: &str) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE launch_records SET body = ?2 WHERE id = ?1 AND closed_at IS NULL",
            params![id, body],
        )?;
        Ok(changed > 0)
    }

    /// Replaces the body of the open launch `id` only if it is still `known`:
    /// `false`, and nothing written, when it was changed or closed meanwhile.
    pub fn swap_launch(&self, id: &str, known: &str, body: &str) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE launch_records SET body = ?3 \
             WHERE id = ?1 AND body = ?2 AND closed_at IS NULL",
            params![id, known, body],
        )?;
        Ok(changed > 0)
    }

    /// Changes several open launches as one fact, with the launch `new` when there
    /// is one: each of `swaps` is its id, its body as it is known and the one it
    /// gets. `false`, and nothing written, when one of them was changed or closed
    /// meanwhile.
    pub fn swap_launches(
        &self,
        new: Option<(&str, &str)>,
        swaps: &[(String, String, String)],
        at: i64,
    ) -> Result<bool, StoreError> {
        // Dropped before its commit, it writes nothing.
        let transaction = self.connection.unchecked_transaction()?;
        for (id, known, body) in swaps {
            if !self.swap_launch(id, known, body)? {
                return Ok(false);
            }
        }
        if let Some((id, body)) = new {
            self.put_launch(id, body, at)?;
        }
        transaction.commit()?;
        Ok(true)
    }

    /// When the open launch `id` was first written, in milliseconds since the
    /// Unix epoch.
    pub fn launch_opened_at(&self, id: &str) -> Result<Option<i64>, StoreError> {
        let mut found = self
            .connection
            .prepare("SELECT opened_at FROM launch_records WHERE id = ?1 AND closed_at IS NULL")?;
        let mut rows = found.query([id])?;
        Ok(rows.next()?.map(|row| row.get(0)).transpose()?)
    }

    /// The body of the launch `id`, when it was closed.
    pub fn closed_launch(&self, id: &str) -> Result<Option<String>, StoreError> {
        let mut found = self
            .connection
            .prepare("SELECT body FROM launch_records WHERE id = ?1 AND closed_at IS NOT NULL")?;
        let mut rows = found.query([id])?;
        Ok(rows.next()?.map(|row| row.get(0)).transpose()?)
    }

    /// Writes `body` as a launch closed already. `false`, and nothing written,
    /// when there is, or was, one of that id.
    pub fn put_closed_launch(&self, id: &str, body: &str, at: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "INSERT INTO launch_records (id, body, opened_at, closed_at) VALUES (?1, ?2, ?3, ?3) \
             ON CONFLICT (id) DO NOTHING",
            params![id, body, at],
        )?;
        Ok(changed > 0)
    }

    /// Closes a launch; `false` when there was none open of that id.
    pub fn close_launch(&self, id: &str, at: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE launch_records SET closed_at = ?2 WHERE id = ?1 AND closed_at IS NULL",
            params![id, at],
        )?;
        Ok(changed > 0)
    }

    /// Records that a mission was closed and takes its launches back, all or
    /// nothing. `launches` are the ids of the records that made it;
    /// `rewritten` are records that stay open with a new body, as `(id,
    /// body)`: the workers that move under the lead.
    pub fn close_mission(
        &self,
        mission: &ClosedMission,
        launches: &[String],
        rewritten: &[(String, String)],
    ) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute(
            "INSERT INTO closed_missions (name, objective, summary, closed_at, detail) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                mission.name,
                mission.objective,
                mission.summary,
                mission.closed_at,
                mission.detail
            ],
        )?;
        // Its colours are free; whoever stays keeps its coat (ADR 0062).
        transaction.execute(
            "UPDATE plumages SET mission = NULL WHERE mission = ?1",
            [&mission.name],
        )?;
        for id in launches {
            transaction.execute(
                "UPDATE launch_records SET closed_at = ?2 WHERE id = ?1 AND closed_at IS NULL",
                params![id, mission.closed_at],
            )?;
        }
        for (id, body) in rewritten {
            transaction.execute(
                "UPDATE launch_records SET body = ?2 WHERE id = ?1 AND closed_at IS NULL",
                params![id, body],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// The newest `limit` closed missions, the newest first.
    pub fn closed_missions(&self, limit: u32) -> Result<Vec<ClosedMission>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT name, objective, summary, closed_at, \
             date(closed_at / 1000, 'unixepoch', 'localtime'), detail FROM closed_missions \
             ORDER BY closed_at DESC, id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map([limit], |row| {
            Ok(ClosedMission {
                name: row.get(0)?,
                objective: row.get(1)?,
                summary: row.get(2)?,
                closed_at: row.get(3)?,
                closed_on: row.get(4)?,
                detail: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The bodies of the open launches, the oldest first.
    pub fn open_launches(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT body FROM launch_records WHERE closed_at IS NULL ORDER BY opened_at, rowid",
        )?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// When each open launch was first written, by its id, in milliseconds since
    /// the Unix epoch. Writing one again never moves it.
    pub fn open_launch_times(&self) -> Result<Vec<(String, i64)>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT id, opened_at FROM launch_records WHERE closed_at IS NULL")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every launch with when it was first written and when it was taken back, the
    /// oldest first.
    pub fn launch_times(&self) -> Result<Vec<(String, i64, Option<i64>)>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT body, opened_at, closed_at FROM launch_records ORDER BY opened_at, rowid",
        )?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every launch, taken back or not, the oldest first: who the sessions
    /// that are gone were.
    pub fn all_launches(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT body FROM launch_records ORDER BY opened_at, rowid")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launches_change_together_or_not_at_all() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        store.put_launch("a", "one", 1).unwrap();
        store.put_launch("b", "two", 2).unwrap();
        let swap = |id: &str, known: &str, body: &str| [id, known, body].map(str::to_owned);
        let swaps = |second: &str| {
            [swap("a", "one", "one more"), swap("b", second, "two more")].map(Into::into)
        };
        // The second was changed meanwhile: neither the first nor the new one is written.
        let new = Some(("c", "three"));
        assert!(!store.swap_launches(new, &swaps("older"), 3).unwrap());
        assert_eq!(store.open_launches().unwrap(), ["one", "two"]);
        assert!(store.swap_launches(new, &swaps("two"), 3).unwrap());
        let all = store.open_launches().unwrap();
        assert_eq!(all, ["one more", "two more", "three"]);
    }

    #[test]
    fn a_launch_is_replaced_closed_and_opened_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        store.put_launch("a", "one", 2).unwrap();
        store.put_launch("b", "other", 1).unwrap();
        store.put_launch("a", "two", 9).unwrap();
        assert_eq!(store.open_launches().unwrap(), ["other", "two"]);
        assert!(store.close_launch("a", 10).unwrap());
        assert!(!store.close_launch("a", 11).unwrap());
        assert_eq!(store.open_launches().unwrap(), ["other"]);
        store.put_launch("a", "three", 12).unwrap();
        assert_eq!(store.open_launches().unwrap(), ["other", "three"]);
    }

    #[test]
    fn a_closed_mission_takes_its_launches_and_is_listed_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        for id in ["coordinator", "worker", "other"] {
            store.put_launch(id, id, 1).unwrap();
        }
        let mission = |name: &str, closed_at| ClosedMission {
            name: name.to_owned(),
            objective: Some("Sell".to_owned()),
            summary: format!("{name} is over"),
            closed_at,
            closed_on: String::new(),
            detail: None,
        };
        store.close_mission(&mission("old", 5), &[], &[]).unwrap();
        store
            .close_mission(
                &mission("new", 9),
                &["coordinator".into()],
                &[("worker".into(), "moved".into())],
            )
            .unwrap();
        // The coordinator is taken back; the worker stays, with its new body.
        assert_eq!(store.open_launches().unwrap(), ["moved", "other"]);
        // The day depends on the machine's time zone, near the epoch too.
        let read = |limit| {
            let mut missions = store.closed_missions(limit).unwrap();
            for mission in &mut missions {
                assert!(["1969-12-31", "1970-01-01"].contains(&mission.closed_on.as_str()));
                mission.closed_on.clear();
            }
            missions
        };
        assert_eq!(read(10), [mission("new", 9), mission("old", 5)]);
        assert_eq!(read(1), [mission("new", 9)]);
    }

    #[test]
    fn what_a_closed_mission_was_is_given_back_as_it_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        let closed = ClosedMission {
            name: "cart".to_owned(),
            summary: "Sold".to_owned(),
            closed_at: 7,
            detail: Some(r#"{"repos":["shop"]}"#.to_owned()),
            ..ClosedMission::default()
        };
        store.close_mission(&closed, &[], &[]).unwrap();
        let read = store.closed_missions(5).unwrap();
        assert_eq!(read[0].detail, closed.detail);
    }
}
