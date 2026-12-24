//! What each agent is for, in one line.
//!
//! One row per session. `basis` names what the line was written from (the
//! task, the language asked for), so that the line is written again only when
//! that changes.

use std::collections::HashMap;

use rusqlite::params;

use crate::error::StoreError;
use crate::store::Store;

/// A stored description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredDescription {
    /// The sentence.
    pub text: String,
    /// `model` or `excerpt`.
    pub by: String,
    /// What it was written from.
    pub basis: String,
    /// When, in milliseconds since the Unix epoch.
    pub written_at: i64,
}

impl Store {
    /// Keeps the description of a session, replacing the one it had.
    pub fn put_description(
        &self,
        session_id: &str,
        description: &StoredDescription,
    ) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO agent_descriptions (session_id, text, by, basis, written_at) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (session_id) DO UPDATE SET text = excluded.text, by = excluded.by, \
             basis = excluded.basis, written_at = excluded.written_at",
            params![
                session_id,
                description.text,
                description.by,
                description.basis,
                description.written_at
            ],
        )?;
        Ok(())
    }

    /// Every stored description, by session id.
    pub fn descriptions(&self) -> Result<HashMap<String, StoredDescription>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT session_id, text, by, basis, written_at FROM agent_descriptions",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                StoredDescription {
                    text: row.get(1)?,
                    by: row.get(2)?,
                    basis: row.get(3)?,
                    written_at: row.get(4)?,
                },
            ))
        })?;
        rows.collect::<Result<HashMap<_, _>, _>>()
            .map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn description(text: &str, basis: &str) -> StoredDescription {
        StoredDescription {
            text: text.to_owned(),
            by: "model".to_owned(),
            basis: basis.to_owned(),
            written_at: 5,
        }
    }

    #[test]
    fn a_description_is_kept_and_replaced() {
        let store = Store::open_in_memory().unwrap();
        store
            .put_description("s1", &description("one", "a"))
            .unwrap();
        store
            .put_description("s1", &description("two", "b"))
            .unwrap();
        store
            .put_description("s2", &description("other", "a"))
            .unwrap();
        let all = store.descriptions().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all["s1"].text, "two");
        assert_eq!(all["s1"].basis, "b");
    }
}
