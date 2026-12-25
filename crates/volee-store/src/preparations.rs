//! What prepares the worktrees of a project, as the person agreed, and what
//! became of each preparation (ADR 0053). The bodies are stored as they are
//! given: the store does not read them.

use rusqlite::{OptionalExtension as _, params};

use crate::error::StoreError;
use crate::store::Store;

impl Store {
    /// Keeps what the person chose for a project, replacing what they chose
    /// before.
    pub fn put_prepare_choice(&self, repo: &str, body: &str, at: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO prepare_choices (repo, body, at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (repo) DO UPDATE SET body = excluded.body, at = excluded.at",
            params![repo, body, at],
        )?;
        Ok(())
    }

    /// What the person chose for a project.
    pub fn prepare_choice(&self, repo: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT body FROM prepare_choices WHERE repo = ?1",
                [repo],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Keeps the state of the preparation of a launch.
    pub fn put_preparation(&self, launch: &str, body: &str, at: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO preparations (launch, body, at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (launch) DO UPDATE SET body = excluded.body, at = excluded.at",
            params![launch, body, at],
        )?;
        Ok(())
    }

    /// Forgets the preparation of a launch.
    pub fn drop_preparation(&self, launch: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM preparations WHERE launch = ?1", [launch])?;
        Ok(())
    }

    /// The preparations kept, the oldest first.
    pub fn preparations(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT body FROM preparations ORDER BY at, launch")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The folder is no longer prepared.
    pub fn drop_prepared(&self, folder: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM prepared_folders WHERE folder = ?1", [folder])?;
        Ok(())
    }

    /// Notes that a folder is prepared. `identity` tells it from another folder
    /// made later at the same place.
    pub fn put_prepared(&self, folder: &str, identity: &str, at: i64) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO prepared_folders (folder, identity, at) VALUES (?1, ?2, ?3) \
             ON CONFLICT (folder) DO UPDATE SET identity = excluded.identity, at = excluded.at",
            params![folder, identity, at],
        )?;
        Ok(())
    }

    /// Whether this very folder is prepared.
    pub fn is_prepared(&self, folder: &str, identity: &str) -> Result<bool, StoreError> {
        let known: Option<String> = self
            .connection
            .query_row(
                "SELECT identity FROM prepared_folders WHERE folder = ?1",
                [folder],
                |row| row.get(0),
            )
            .optional()?;
        Ok(known.as_deref() == Some(identity))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_choice_of_a_project_stands() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.prepare_choice("/a").unwrap(), None);
        store.put_prepare_choice("/a", "one", 1).unwrap();
        store.put_prepare_choice("/a", "two", 2).unwrap();
        assert_eq!(store.prepare_choice("/a").unwrap().as_deref(), Some("two"));
        assert_eq!(store.prepare_choice("/b").unwrap(), None);
    }

    #[test]
    fn another_folder_at_the_same_place_is_not_prepared() {
        let store = Store::open_in_memory().unwrap();
        store.put_prepared("/a/x", "1", 1).unwrap();
        assert!(store.is_prepared("/a/x", "1").unwrap());
        assert!(!store.is_prepared("/a/x", "2").unwrap());
        assert!(!store.is_prepared("/a/y", "1").unwrap());
    }

    #[test]
    fn a_preparation_is_replaced_then_forgotten() {
        let store = Store::open_in_memory().unwrap();
        store.put_preparation("l1", "one", 1).unwrap();
        store.put_preparation("l1", "two", 2).unwrap();
        assert_eq!(store.preparations().unwrap(), ["two"]);
        store.drop_preparation("l1").unwrap();
        assert_eq!(store.preparations().unwrap(), [""; 0]);
    }
}
