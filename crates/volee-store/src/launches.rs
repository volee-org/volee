//! The sessions volee launched. The body is what the daemon was told,
//! stored as it is: the store does not read it.

use rusqlite::params;

use crate::error::StoreError;
use crate::store::Store;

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

    /// Closes a launch; `false` when there was none open of that id.
    pub fn close_launch(&self, id: &str, at: i64) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "UPDATE launch_records SET closed_at = ?2 WHERE id = ?1 AND closed_at IS NULL",
            params![id, at],
        )?;
        Ok(changed > 0)
    }

    /// The bodies of the open launches, the oldest first.
    pub fn open_launches(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT body FROM launch_records WHERE closed_at IS NULL ORDER BY opened_at, rowid",
        )?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
