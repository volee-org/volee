//! Erasing old hook events (ADR 0043): what they said of each session is
//! stored first, and the space they took goes back to the disk.

use rusqlite::{OptionalExtension as _, params};

use crate::error::StoreError;
use crate::store::Store;

/// The events a caller may erase: their numbers and their sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OldEvents {
    /// The number of each event, the oldest first.
    pub seqs: Vec<i64>,
    /// The sessions they belong to, each once.
    pub sessions: Vec<String>,
}

/// What the events of a session said, kept when they are erased. The store
/// does not read the body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredDigest {
    /// The Claude Code session.
    pub session_id: String,
    /// The number of the last event it counts.
    pub upto: i64,
    /// What they said, as the daemon wrote it.
    pub body: String,
}

impl Store {
    /// At most `limit` events received before `before`, the oldest first.
    pub fn old_hook_events(&self, before: i64, limit: u32) -> Result<OldEvents, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT seq, session_id FROM hook_events WHERE received_at < ?1 \
             ORDER BY received_at, seq LIMIT ?2",
        )?;
        let mut rows = statement.query(params![before, limit])?;
        let mut old = OldEvents::default();
        while let Some(row) = rows.next()? {
            old.seqs.push(row.get(0)?);
            if let Some(session) = row.get::<_, Option<String>>(1)?
                && !old.sessions.contains(&session)
            {
                old.sessions.push(session);
            }
        }
        Ok(old)
    }

    /// Stores `digests` and erases the events numbered `seqs`, all or
    /// nothing: no event goes without what it said being kept.
    pub fn erase_hook_events(
        &self,
        seqs: &[i64],
        digests: &[StoredDigest],
    ) -> Result<(), StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        for digest in digests {
            transaction.execute(
                "INSERT INTO session_digests (session_id, upto, body) VALUES (?1, ?2, ?3) \
                 ON CONFLICT (session_id) DO UPDATE SET upto = excluded.upto, \
                 body = excluded.body WHERE excluded.upto >= upto",
                params![digest.session_id, digest.upto, digest.body],
            )?;
        }
        {
            let mut statement =
                transaction.prepare_cached("DELETE FROM hook_events WHERE seq = ?1")?;
            for seq in seqs {
                statement.execute([seq])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// What the erased events of `session_id` said, when some were.
    pub fn stored_digest(&self, session_id: &str) -> Result<Option<StoredDigest>, StoreError> {
        Ok(self
            .connection
            .prepare_cached(
                "SELECT session_id, upto, body FROM session_digests WHERE session_id = ?1",
            )?
            .query_row([session_id], |row| {
                Ok(StoredDigest {
                    session_id: row.get(0)?,
                    upto: row.get(1)?,
                    body: row.get(2)?,
                })
            })
            .optional()?)
    }

    /// The sessions of which nothing but the digest is left.
    pub fn sessions_without_events(&self) -> Result<Vec<String>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT session_id FROM session_digests WHERE NOT EXISTS \
             (SELECT 1 FROM hook_events WHERE hook_events.session_id = session_digests.session_id)",
        )?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Forgets the digest of `session_id`, unless it has events again.
    pub fn forget_digest(&self, session_id: &str) -> Result<bool, StoreError> {
        let changed = self.connection.execute(
            "DELETE FROM session_digests WHERE session_id = ?1 AND NOT EXISTS \
             (SELECT 1 FROM hook_events WHERE session_id = ?1)",
            [session_id],
        )?;
        Ok(changed > 0)
    }

    /// Gives the space nothing uses any more back to the disk. A database made
    /// before 0.23 is written anew once, so that it can shrink, as soon as a
    /// tenth of it is free: that takes the room of what is left, for a moment.
    pub fn give_space_back(&self) -> Result<(), StoreError> {
        let pragma = |name: &str| -> Result<i64, StoreError> {
            Ok(self
                .connection
                .pragma_query_value(None, name, |row| row.get(0))?)
        };
        let free = pragma("freelist_count")?;
        if free == 0 {
            return Ok(());
        }
        if pragma("auto_vacuum")? == INCREMENTAL {
            // Each step gives one page back.
            let mut statement = self.connection.prepare("PRAGMA incremental_vacuum")?;
            let mut rows = statement.query([])?;
            while rows.next()?.is_some() {}
        } else if free * 10 < pragma("page_count")? {
            return Ok(());
        } else {
            self.connection
                .pragma_update(None, "auto_vacuum", INCREMENTAL)?;
            self.connection.execute("VACUUM", [])?;
        }
        // The file shrinks when the log is written back into it. A reader in
        // the way leaves that to the next time.
        self.connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }
}

/// `auto_vacuum` that gives space back when asked.
pub(crate) const INCREMENTAL: i64 = 2;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::hooks::{HookFilter, NewHookEvent};

    fn fill(store: &Store, events: std::ops::Range<i64>) {
        for at in events {
            store
                .append_hook_event(&NewHookEvent {
                    received_at: at,
                    event: "PostToolUse".to_owned(),
                    session_id: (at % 5 != 0).then(|| format!("s{}", at % 2)),
                    cwd: None,
                    payload: "x".repeat(4_000),
                })
                .unwrap();
        }
    }

    fn digest(session: &str, upto: i64) -> StoredDigest {
        StoredDigest {
            session_id: session.to_owned(),
            upto,
            body: format!("{{\"upto\":{upto}}}"),
        }
    }

    fn size(path: &Path) -> u64 {
        std::fs::metadata(path).unwrap().len()
    }

    #[test]
    fn old_events_are_the_ones_received_before_even_when_stored_after() {
        let store = Store::open_in_memory().unwrap();
        fill(&store, 100..103);
        fill(&store, 1..4);
        let old = store.old_hook_events(100, 10).unwrap();
        assert_eq!(old.seqs, [4, 5, 6]);
        assert_eq!(old.sessions, ["s1", "s0"]);
        assert_eq!(store.old_hook_events(100, 2).unwrap().seqs, [4, 5]);
    }

    #[test]
    fn events_go_only_with_what_they_said_kept() {
        let store = Store::open_in_memory().unwrap();
        fill(&store, 1..5);
        store
            .erase_hook_events(&[1, 2], &[digest("s1", 3), digest("s0", 4)])
            .unwrap();
        assert_eq!(store.hook_event_count().unwrap(), 2);
        assert_eq!(store.stored_digest("s1").unwrap(), Some(digest("s1", 3)));
        // An older digest never replaces a newer one.
        store.erase_hook_events(&[], &[digest("s1", 1)]).unwrap();
        assert_eq!(store.stored_digest("s1").unwrap().unwrap().upto, 3);
        // One is forgotten only once its events are gone.
        assert_eq!(
            store.sessions_without_events().unwrap(),
            Vec::<String>::new()
        );
        assert!(!store.forget_digest("s1").unwrap());
        store.erase_hook_events(&[3, 4], &[]).unwrap();
        assert_eq!(store.sessions_without_events().unwrap(), ["s0", "s1"]);
        assert!(store.forget_digest("s1").unwrap());
        assert_eq!(store.stored_digest("s1").unwrap(), None);
    }

    #[test]
    fn the_file_shrinks_a_new_one_and_one_made_before() {
        for made_before in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("volee.db");
            if made_before {
                // As volee 0.22 made it: SQLite's default, which never
                // shrinks a file.
                let old = rusqlite::Connection::open(&path).unwrap();
                old.execute_batch("CREATE TABLE t (x);").unwrap();
            }
            let store = Store::open(&path).unwrap();
            fill(&store, 0..1000);
            store
                .connection
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
                .unwrap();
            let before = size(&path);
            let all: Vec<i64> = (1..=900).collect();
            store.erase_hook_events(&all, &[]).unwrap();
            // Another connection reads, as each part of the daemon does.
            let reader = Store::open(&path).unwrap();
            reader.hook_event_count().unwrap();
            store.give_space_back().unwrap();
            let after = size(&path);
            assert!(
                after * 5 < before,
                "{before} to {after}, made before: {made_before}"
            );
            assert_eq!(
                reader.hook_events(&HookFilter::default()).unwrap().len(),
                100
            );
            // It shrinks again later, without being written anew.
            store.erase_hook_events(&[901, 902, 903], &[]).unwrap();
            store.give_space_back().unwrap();
            assert!(size(&path) < after);
        }
    }

    #[test]
    fn a_database_made_before_is_written_anew_only_for_something_and_until_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch("CREATE TABLE t (x);").unwrap();
        let store = Store::open(&path).unwrap();
        fill(&store, 0..200);
        let mode = || -> i64 {
            Store::open(&path)
                .unwrap()
                .connection
                .pragma_query_value(None, "auto_vacuum", |row| row.get(0))
                .unwrap()
        };
        store.erase_hook_events(&[1, 2], &[]).unwrap();
        store.give_space_back().unwrap();
        assert_eq!(mode(), 0, "next to nothing is free");
        // It fails, as on a full disk: someone else writes.
        let all: Vec<i64> = (3..=150).collect();
        store.erase_hook_events(&all, &[]).unwrap();
        store
            .connection
            .busy_timeout(std::time::Duration::ZERO)
            .unwrap();
        old.execute_batch("BEGIN IMMEDIATE").unwrap();
        store.give_space_back().unwrap_err();
        old.execute_batch("ROLLBACK").unwrap();
        // Nothing more was erased: the next time does it all the same.
        store.give_space_back().unwrap();
        assert_eq!(mode(), INCREMENTAL);
    }
}
