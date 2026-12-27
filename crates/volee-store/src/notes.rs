//! One text by name, in the `meta` table: small things the daemon must find
//! again after a restart.

use rusqlite::{OptionalExtension, params};

use crate::error::StoreError;
use crate::store::Store;

impl Store {
    /// What was kept under `key`.
    pub fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        let mut read = self
            .connection
            .prepare_cached("SELECT value FROM meta WHERE key = ?1")?;
        Ok(read.query_row([key], |row| row.get(0)).optional()?)
    }

    /// Keeps `value` under `key`, instead of what was there.
    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2) \
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_value_is_kept() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.meta("a").unwrap(), None);
        store.set_meta("a", "1").unwrap();
        store.set_meta("a", "2").unwrap();
        assert_eq!(store.meta("a").unwrap().as_deref(), Some("2"));
        assert_eq!(store.meta("b").unwrap(), None);
    }
}
