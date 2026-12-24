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

    /// The payloads of the oldest `limit` prompts of a session, oldest first.
    pub fn first_prompts(&self, session_id: &str, limit: u32) -> Result<Vec<String>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT payload FROM hook_events \
             WHERE session_id = ?1 AND event = 'UserPromptSubmit' \
             ORDER BY seq ASC LIMIT ?2",
        )?;
        let rows = statement.query_map(params![session_id, limit], |row| row.get(0))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// What `read` makes of the newest prompt of a session it accepts, among
    /// those whose payload has at least `min` characters.
    pub fn newest_prompt<T>(
        &self,
        session_id: &str,
        min: usize,
        read: impl Fn(&str) -> Option<T>,
    ) -> Result<Option<T>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT payload FROM hook_events \
             WHERE session_id = ?1 AND event = 'UserPromptSubmit' AND length(payload) >= ?2 \
             ORDER BY seq DESC",
        )?;
        let min = i64::try_from(min).unwrap_or(i64::MAX);
        let mut rows = statement.query(params![session_id, min])?;
        while let Some(row) = rows.next()? {
            if let Some(found) = read(&row.get::<_, String>(0)?) {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::NewHookEvent;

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

    #[test]
    fn the_first_and_the_last_prompt_of_a_session_are_read() {
        let store = Store::open_in_memory().unwrap();
        for (at, session, event, body) in [
            (1, "s1", "UserPromptSubmit", "first"),
            (2, "s1", "Stop", "stop"),
            (3, "s2", "UserPromptSubmit", "elsewhere"),
            (4, "s1", "UserPromptSubmit", "second"),
            (5, "s1", "UserPromptSubmit", "third"),
        ] {
            store
                .append_hook_event(&NewHookEvent {
                    received_at: at,
                    event: event.to_owned(),
                    session_id: Some(session.to_owned()),
                    cwd: None,
                    payload: body.to_owned(),
                })
                .unwrap();
        }
        assert_eq!(
            store.first_prompts("s1", 2).unwrap(),
            ["first".to_owned(), "second".to_owned()]
        );
        let newest = |session: &str, min: usize, not: &str| {
            let read = |text: &str| (text != not).then(|| text.to_owned());
            store.newest_prompt(session, min, read).unwrap()
        };
        assert_eq!(newest("s1", 0, "").as_deref(), Some("third"));
        assert_eq!(newest("s1", 0, "third").as_deref(), Some("second"));
        assert_eq!(newest("s1", 6, "").as_deref(), Some("second"));
        assert_eq!(newest("none", 0, ""), None);
    }
}
