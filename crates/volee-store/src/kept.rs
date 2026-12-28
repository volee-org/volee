//! What the daemon keeps of its own, a text by name.

use rusqlite::{OptionalExtension, params};

use crate::error::StoreError;
use crate::store::Store;

impl Store {
    /// What is kept as `key`.
    pub fn kept(&self, key: &str) -> Result<Option<String>, StoreError> {
        let mut statement = self
            .connection
            .prepare("SELECT value FROM meta WHERE key = ?1")?;
        Ok(statement.query_row([key], |row| row.get(0)).optional()?)
    }

    /// Keeps `value` as `key`, over what was there.
    pub fn keep(&self, key: &str, value: &str) -> Result<(), StoreError> {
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
    fn a_text_is_kept_by_name_and_replaced() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.kept("settings").unwrap(), None);
        store.keep("settings", "a").unwrap();
        store.keep("settings", "b").unwrap();
        store.keep("other", "c").unwrap();
        assert_eq!(store.kept("settings").unwrap().as_deref(), Some("b"));
    }
}
