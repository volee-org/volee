//! What the requests of each transcript used (ADR 0094, point 5): numbers, the id of a
//! model and how far the file was read. No word of a conversation is ever here. They
//! stay when the agent leaves, and when its transcript is erased.

use rusqlite::{OptionalExtension, Row, params};

use crate::error::StoreError;
use crate::store::Store;

/// How far a transcript was read, and what it was then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UsageReached {
    /// The place reached, in bytes: the start of the next line.
    pub upto: i64,
    /// A digest of bytes before that place: another one means another file.
    pub print: i64,
    /// Its size then.
    pub size: i64,
    /// When it was last changed, in milliseconds since the Unix epoch.
    pub changed_at: i64,
    /// How many bytes were there and not read yet.
    pub behind: i64,
}

/// A transcript that was read, whole or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageFile {
    /// Where it is.
    pub path: String,
    /// The session it is of: a subagent's file is of the session that started it.
    pub session_id: String,
    /// How far it was read.
    pub reached: UsageReached,
}

/// One request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageRequest {
    /// The number of its file here; not read when it is written.
    pub file: i64,
    /// Whether [`Self::key`] comes from its ids. Else it is its place in the file.
    pub named: bool,
    /// What tells it from another.
    pub key: i64,
    /// When, in milliseconds since the Unix epoch.
    pub at: Option<i64>,
    /// The id of the model.
    pub model: String,
    /// From 1 (low) to 5 (max); 0 when nobody knows.
    pub effort: u8,
    /// Sent, and not from the cache.
    pub input: i64,
    /// Read again from the cache.
    pub read: i64,
    /// Written to the cache for 5 minutes.
    pub written_5m: i64,
    /// Written to the cache for an hour.
    pub written_1h: i64,
    /// Written to the cache, for how long is not said.
    pub written_unknown: i64,
    /// Answered.
    pub output: i64,
}

/// What the requests of a session used at one effort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfEffort {
    /// The session.
    pub session_id: String,
    /// The effort, from 1 to 5.
    pub effort: u8,
    /// How many requests, each once.
    pub requests: i64,
    /// What they answered.
    pub output: i64,
}

fn file(row: &Row<'_>) -> rusqlite::Result<UsageFile> {
    Ok(UsageFile {
        path: row.get(0)?,
        session_id: row.get(1)?,
        reached: UsageReached {
            upto: row.get(2)?,
            print: row.get(3)?,
            size: row.get(4)?,
            changed_at: row.get(5)?,
            behind: row.get(6)?,
        },
    })
}

/// The columns of a request, in the order every reading names them.
fn request(row: &Row<'_>) -> rusqlite::Result<UsageRequest> {
    Ok(UsageRequest {
        file: row.get(0)?,
        named: row.get(1)?,
        key: row.get(2)?,
        at: row.get(3)?,
        model: row.get(4)?,
        effort: row.get(5)?,
        input: row.get(6)?,
        read: row.get(7)?,
        written_5m: row.get(8)?,
        written_1h: row.get(9)?,
        written_unknown: row.get(10)?,
        output: row.get(11)?,
    })
}

const FILE: &str =
    "SELECT path, session_id, upto, print, size, changed_at, behind FROM usage_files";

impl Store {
    /// The transcript at `path`, when some of it was read.
    pub fn usage_file(&self, path: &str) -> Result<Option<UsageFile>, StoreError> {
        let mut read = self
            .connection
            .prepare_cached(&format!("{FILE} WHERE path = ?1"))?;
        Ok(read.query_row([path], file).optional()?)
    }

    /// The transcripts of `session` that were read.
    pub fn usage_files(&self, session: &str) -> Result<Vec<UsageFile>, StoreError> {
        let mut read = self
            .connection
            .prepare_cached(&format!("{FILE} WHERE session_id = ?1 ORDER BY id"))?;
        let rows = read.query_map([session], file)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Keeps what was read of a transcript since `known`: the place and its requests, or
    /// neither. With `anew`, what was kept of it goes first. `false`, and nothing
    /// written, when somebody else read it meanwhile.
    pub fn put_usage(
        &self,
        read: &UsageFile,
        known: Option<UsageReached>,
        anew: bool,
        requests: &[UsageRequest],
    ) -> Result<bool, StoreError> {
        // Takes the write lock before it looks. Dropped before its commit, it writes nothing.
        let transaction = rusqlite::Transaction::new_unchecked(
            &self.connection,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let now = self.usage_file(&read.path)?.map(|file| file.reached);
        if now != known {
            return Ok(false);
        }
        let to = read.reached;
        let id: i64 = transaction.query_row(
            "INSERT INTO usage_files (path, session_id, upto, print, size, changed_at, behind) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT (path) DO UPDATE SET session_id = excluded.session_id, \
             upto = excluded.upto, print = excluded.print, size = excluded.size, \
             changed_at = excluded.changed_at, behind = excluded.behind RETURNING id",
            params![
                read.path,
                read.session_id,
                to.upto,
                to.print,
                to.size,
                to.changed_at,
                to.behind
            ],
            |row| row.get(0),
        )?;
        if anew {
            transaction.execute("DELETE FROM usage_requests WHERE file = ?1", [id])?;
        }
        {
            let mut put = transaction.prepare_cached(
                "INSERT OR REPLACE INTO usage_requests (file, named, key, at, model, effort, \
                 input, read, written_5m, written_1h, written_unknown, output) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            for one in requests {
                put.execute(params![
                    id,
                    one.named,
                    one.key,
                    one.at,
                    one.model,
                    one.effort,
                    one.input,
                    one.read,
                    one.written_5m,
                    one.written_1h,
                    one.written_unknown,
                    one.output
                ])?;
            }
        }
        transaction.commit()?;
        Ok(true)
    }

    /// The requests of `session`, file by file, in the order the files were found.
    pub fn usage_requests(&self, session: &str) -> Result<Vec<UsageRequest>, StoreError> {
        let mut read = self.connection.prepare_cached(
            "SELECT r.file, r.named, r.key, r.at, r.model, r.effort, r.input, r.read, \
             r.written_5m, r.written_1h, r.written_unknown, r.output \
             FROM usage_files f JOIN usage_requests r ON r.file = f.id \
             WHERE f.session_id = ?1 ORDER BY r.file",
        )?;
        let rows = read.query_map([session], request)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The requests made since `at`, each with its session.
    pub fn usage_since(&self, at: i64) -> Result<Vec<(String, UsageRequest)>, StoreError> {
        let mut read = self.connection.prepare_cached(
            "SELECT r.file, r.named, r.key, r.at, r.model, r.effort, r.input, r.read, \
             r.written_5m, r.written_1h, r.written_unknown, r.output, f.session_id \
             FROM usage_requests r JOIN usage_files f ON f.id = r.file WHERE r.at >= ?1",
        )?;
        let rows = read.query_map([at], |row| Ok((row.get(12)?, request(row)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// What a mission that was closed at `closed_at` used, when only its sums are kept.
    pub fn usage_kept(&self, mission: &str, closed_at: i64) -> Result<Option<String>, StoreError> {
        let mut read = self
            .connection
            .prepare_cached("SELECT body FROM usage_kept WHERE mission = ?1 AND closed_at = ?2")?;
        let body = read.query_row(params![mission, closed_at], |row| row.get(0));
        Ok(body.optional()?)
    }

    /// Keeps the sums of a mission that was closed at `closed_at`, and drops what was
    /// read of `sessions`, request by request: both, or neither. What these used at each
    /// effort stays.
    pub fn keep_usage(
        &self,
        mission: &str,
        closed_at: i64,
        body: &str,
        sessions: &[String],
    ) -> Result<(), StoreError> {
        let transaction = rusqlite::Transaction::new_unchecked(
            &self.connection,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO usage_kept (mission, closed_at, body) VALUES (?1, ?2, ?3)",
            params![mission, closed_at, body],
        )?;
        let efforts = self.usage_by_effort()?;
        for session in sessions {
            for of in efforts.iter().filter(|of| of.session_id == *session) {
                transaction.execute(
                    "INSERT OR REPLACE INTO usage_efforts (session_id, effort, requests, output) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![of.session_id, of.effort, of.requests, of.output],
                )?;
            }
            transaction.execute(
                "DELETE FROM usage_requests WHERE file IN \
                 (SELECT id FROM usage_files WHERE session_id = ?1)",
                [session],
            )?;
            transaction.execute("DELETE FROM usage_files WHERE session_id = ?1", [session])?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// What each session used at each effort that is known, a request that was copied in
    /// another file once. What is read now counts before what was kept of it.
    pub fn usage_by_effort(&self) -> Result<Vec<OfEffort>, StoreError> {
        let mut read = self.connection.prepare_cached(
            "SELECT session_id, effort, count(*), sum(output) FROM ( \
                 SELECT min(f.session_id) AS session_id, max(r.effort) AS effort, \
                 max(r.output) AS output \
                 FROM usage_requests r JOIN usage_files f ON f.id = r.file \
                 WHERE r.effort > 0 AND r.named = 1 GROUP BY r.key \
             ) GROUP BY session_id, effort \
             UNION ALL SELECT session_id, effort, requests, output FROM usage_efforts \
             WHERE session_id NOT IN (SELECT session_id FROM usage_files) \
             ORDER BY 1, 2",
        )?;
        let rows = read.query_map([], |row| {
            Ok(OfEffort {
                session_id: row.get(0)?,
                effort: row.get(1)?,
                requests: row.get(2)?,
                output: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(path: &str, session: &str, upto: i64) -> UsageFile {
        UsageFile {
            path: path.to_owned(),
            session_id: session.to_owned(),
            reached: UsageReached {
                upto,
                size: upto,
                ..UsageReached::default()
            },
        }
    }

    fn request(key: i64, output: i64, effort: u8) -> UsageRequest {
        UsageRequest {
            named: true,
            key,
            model: "m".to_owned(),
            output,
            effort,
            ..UsageRequest::default()
        }
    }

    fn outputs(store: &Store, session: &str) -> Vec<i64> {
        let all = store.usage_requests(session).unwrap();
        all.iter().map(|one| one.output).collect()
    }

    #[test]
    fn the_place_and_the_requests_are_kept_together_and_a_repeat_replaces() {
        let store = Store::open_in_memory().unwrap();
        let first = read("/a", "s", 10);
        assert!(
            store
                .put_usage(&first, None, false, &[request(1, 5, 0)])
                .unwrap()
        );
        // Somebody who did not see that reading writes nothing.
        assert!(
            !store
                .put_usage(&first, None, false, &[request(2, 9, 0)])
                .unwrap()
        );
        let next = read("/a", "s", 20);
        let known = Some(first.reached);
        let more = [request(1, 7, 0), request(3, 1, 0)];
        assert!(store.put_usage(&next, known, false, &more).unwrap());
        assert_eq!(outputs(&store, "s"), [7, 1]);
        assert_eq!(store.usage_files("s").unwrap(), std::slice::from_ref(&next));
        let again = read("/a", "s", 4);
        let known = Some(next.reached);
        assert!(
            store
                .put_usage(&again, known, true, &[request(8, 2, 0)])
                .unwrap()
        );
        assert_eq!(outputs(&store, "s"), [2]);
        assert_eq!(store.usage_file("/b").unwrap(), None);
    }

    #[test]
    fn a_copied_request_counts_once_by_effort_and_an_unknown_effort_is_left_out() {
        let store = Store::open_in_memory().unwrap();
        let put = |path, session, requests: &[UsageRequest]| {
            store
                .put_usage(&read(path, session, 1), None, false, requests)
                .unwrap()
        };
        put("/a", "s", &[request(1, 5, 5), request(2, 6, 5)]);
        put("/b", "t", &[request(1, 5, 5), request(3, 4, 3)]);
        put("/c", "u", &[request(4, 100, 0)]);
        let of = |session: &str, effort, requests, output| OfEffort {
            session_id: session.to_owned(),
            effort,
            requests,
            output,
        };
        let expected = [of("s", 5, 2, 11), of("t", 3, 1, 4)];
        assert_eq!(store.usage_by_effort().unwrap(), expected);
    }

    #[test]
    fn sums_take_the_place_of_the_requests_and_the_efforts_stay() {
        let store = Store::open_in_memory().unwrap();
        for (path, session) in [("/a", "s"), ("/b", "t")] {
            let key = i64::from(session == "t");
            let file = read(path, session, 1);
            let wrote = store.put_usage(&file, None, false, &[request(key, 5, 5)]);
            assert!(wrote.unwrap());
        }
        let efforts = store.usage_by_effort().unwrap();
        store.keep_usage("m", 7, "{}", &["s".to_owned()]).unwrap();
        assert_eq!(store.usage_kept("m", 7).unwrap().as_deref(), Some("{}"));
        assert_eq!(store.usage_kept("m", 8).unwrap(), None);
        assert_eq!(outputs(&store, "s"), [0_i64; 0]);
        assert_eq!(store.usage_files("s").unwrap(), []);
        assert_eq!(outputs(&store, "t"), [5]);
        assert_eq!(store.usage_by_effort().unwrap(), efforts);
    }
}
