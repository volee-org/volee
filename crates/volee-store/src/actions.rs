//! The journal of what was done on finished changes.

use rusqlite::params;
use serde::Serialize;

use crate::error::StoreError;
use crate::store::Store;

/// An action to write in the journal.
#[derive(Clone, Copy, Debug)]
pub struct NewJournalEntry<'a> {
    /// When, in milliseconds.
    pub at: i64,
    /// The repository's main checkout.
    pub repo: &'a str,
    /// The branch the action is about.
    pub branch: &'a str,
    /// Its tip then.
    pub tip: &'a str,
    /// `merge`, `fix` or `tidy`.
    pub kind: &'a str,
    /// Whether it worked.
    pub ok: bool,
    /// Volee did it by itself, by a rule, rather than on a click.
    pub automatic: bool,
    /// What happened, in a sentence.
    pub message: &'a str,
}

/// An entry of the journal, as read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct JournalEntry {
    /// Its id, growing.
    pub id: i64,
    /// When, in milliseconds.
    pub at: i64,
    /// The repository's main checkout.
    pub repo: String,
    /// The branch.
    pub branch: String,
    /// Its tip then.
    pub tip: String,
    /// `merge`, `fix` or `tidy`.
    pub kind: String,
    /// Whether it worked.
    pub ok: bool,
    /// Volee did it by itself.
    pub automatic: bool,
    /// What happened.
    pub message: String,
}

/// A delivery that worked, as the journal has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    /// When, in milliseconds.
    pub at: i64,
    /// The repository's main checkout.
    pub repo: String,
    /// The branch it went into.
    pub branch: String,
    /// What was delivered, in a sentence.
    pub message: String,
}

impl Store {
    /// Writes an action in the journal.
    pub fn journal_add(&self, entry: &NewJournalEntry<'_>) -> Result<i64, StoreError> {
        self.connection.execute(
            "INSERT INTO journal (at, repo, branch, tip, kind, ok, automatic, message) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entry.at,
                entry.repo,
                entry.branch,
                entry.tip,
                entry.kind,
                entry.ok,
                entry.automatic,
                entry.message
            ],
        )?;
        Ok(self.connection.last_insert_rowid())
    }

    /// The latest `limit` entries of the journal, newest first.
    pub fn journal(&self, limit: u32) -> Result<Vec<JournalEntry>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT id, at, repo, branch, tip, kind, ok, automatic, message \
             FROM journal ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit], |row| {
            Ok(JournalEntry {
                id: row.get(0)?,
                at: row.get(1)?,
                repo: row.get(2)?,
                branch: row.get(3)?,
                tip: row.get(4)?,
                kind: row.get(5)?,
                ok: row.get(6)?,
                automatic: row.get(7)?,
                message: row.get(8)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The last message of `kind` about each tip, for those that name one.
    pub fn journal_last(&self, kind: &str) -> Result<Vec<(String, String)>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT tip, message FROM journal WHERE id IN \
             (SELECT MAX(id) FROM journal WHERE kind = ?1 AND tip <> '' GROUP BY tip) \
             ORDER BY id",
        )?;
        let rows = statement.query_map(params![kind], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The deliveries that worked which the journal has after the entry `after`,
    /// the oldest first, and the id of its last entry, to go on from there.
    pub fn deliveries(&self, after: i64) -> Result<(i64, Vec<Delivery>), StoreError> {
        let last = "SELECT COALESCE(MAX(id), 0) FROM journal";
        let last: i64 = self.connection.query_row(last, [], |row| row.get(0))?;
        if last <= after {
            return Ok((after, Vec::new()));
        }
        let mut statement = self.connection.prepare(
            "SELECT at, repo, branch, message FROM journal \
             WHERE id > ?1 AND id <= ?2 AND kind = 'deliver' AND ok ORDER BY id",
        )?;
        let rows = statement.query_map(params![after, last], |row| {
            Ok(Delivery {
                at: row.get(0)?,
                repo: row.get(1)?,
                branch: row.get(2)?,
                message: row.get(3)?,
            })
        })?;
        Ok((last, rows.collect::<Result<_, _>>()?))
    }

    /// Whether the journal has an action of `kind` for the change at `tip`
    /// (any outcome): what keeps an automatic action from repeating.
    pub fn journal_has(&self, repo: &str, tip: &str, kind: &str) -> Result<bool, StoreError> {
        let count: i64 = self.connection.query_row(
            "SELECT COUNT(*) FROM journal WHERE repo = ?1 AND tip = ?2 AND kind = ?3",
            params![repo, tip, kind],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_journal_lists_newest_first_and_remembers_what_was_tried() {
        let store = Store::open_in_memory().unwrap();
        let entry = |kind, at, ok| NewJournalEntry {
            at,
            repo: "/r",
            branch: "feat",
            tip: "abc",
            kind,
            ok,
            automatic: kind == "merge",
            message: "m",
        };
        store.journal_add(&entry("fix", 1, true)).unwrap();
        store.journal_add(&entry("merge", 2, false)).unwrap();
        let all = store.journal(10).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].kind, "merge");
        assert!(!all[0].ok && all[0].automatic);
        assert_eq!(store.journal(1).unwrap().len(), 1);
        assert!(store.journal_has("/r", "abc", "merge").unwrap());
        assert!(!store.journal_has("/r", "def", "merge").unwrap());
        // The last word on each tip, for one kind.
        for (tip, message, at) in [("abc", "back", 3), ("def", "stopped", 4), ("", "n", 5)] {
            let said = NewJournalEntry {
                tip,
                message,
                ..entry("fix", at, true)
            };
            store.journal_add(&said).unwrap();
        }
        let last = store.journal_last("fix").unwrap();
        let of = |tip: &str, said: &str| (tip.to_owned(), said.to_owned());
        assert_eq!(last, [of("abc", "back"), of("def", "stopped")]);
    }
    #[test]
    fn only_the_deliveries_after_the_last_ones_read_are_read() {
        let store = Store::open_in_memory().unwrap();
        let add = |kind, ok, message| {
            store
                .journal_add(&NewJournalEntry {
                    at: 5,
                    repo: "/r",
                    branch: "mission/cart",
                    tip: "abc",
                    kind,
                    ok,
                    automatic: false,
                    message,
                })
                .unwrap()
        };
        assert_eq!(store.deliveries(0).unwrap(), (0, Vec::new()));
        add("deliver", true, "one");
        add("deliver", false, "refused");
        let last = add("merge", true, "merged");
        let (read, first) = store.deliveries(0).unwrap();
        assert_eq!((read, first.len()), (last, 1), "past what is no delivery");
        assert_eq!(store.deliveries(read).unwrap(), (last, Vec::new()));
        let newest = add("deliver", true, "two");
        let (read, next) = store.deliveries(read).unwrap();
        assert_eq!((read, next[0].message.as_str()), (newest, "two"));
        assert_eq!(next.len(), 1);
    }
}
