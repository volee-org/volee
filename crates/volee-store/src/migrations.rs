//! Schema migrations, tracked with `PRAGMA user_version`.
//!
//! # Adding a migration
//!
//! Append one SQL script to [`MIGRATIONS`]. Never edit or reorder an entry
//! that has shipped: databases in the wild already ran it. The database
//! version is the number of scripts applied, so the new script runs once, in
//! its own transaction, the next time a store is opened. Add a test in this
//! module that checks the new shape.

use std::time::Duration;

use rusqlite::Connection;

use crate::error::StoreError;

/// Ordered, append-only list of schema scripts. Entry `n` upgrades the
/// database from version `n` to version `n + 1`.
const MIGRATIONS: &[&str] = &[
    // 1: the event log and the settings table.
    "
    CREATE TABLE events (
        seq     INTEGER PRIMARY KEY AUTOINCREMENT,
        at      INTEGER NOT NULL,
        kind    TEXT    NOT NULL,
        agent   TEXT,
        payload TEXT    NOT NULL
    );
    CREATE INDEX events_agent ON events (agent, seq) WHERE agent IS NOT NULL;
    CREATE TABLE meta (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    ",
    // 2: the hook events Claude Code posts to the daemon.
    "
    CREATE TABLE hook_events (
        seq         INTEGER PRIMARY KEY AUTOINCREMENT,
        received_at INTEGER NOT NULL,
        event       TEXT    NOT NULL,
        session_id  TEXT,
        cwd         TEXT,
        payload     TEXT    NOT NULL
    );
    CREATE INDEX hook_events_session ON hook_events (session_id, seq)
        WHERE session_id IS NOT NULL;
    ",
    // 3: what the agents view remembers about branches.
    "
    CREATE TABLE branch_memory (
        repo         TEXT    NOT NULL,
        branch       TEXT    NOT NULL,
        unmerged_tip TEXT    NOT NULL,
        updated_at   INTEGER NOT NULL,
        PRIMARY KEY (repo, branch)
    );
    CREATE TABLE pull_request_cache (
        repo       TEXT    NOT NULL,
        branch     TEXT    NOT NULL,
        tip        TEXT    NOT NULL,
        state      TEXT    NOT NULL,
        number     INTEGER,
        url        TEXT,
        checked_at INTEGER NOT NULL,
        PRIMARY KEY (repo, branch, tip)
    );
    ",
    // 4: the AI pre-reviews of a branch tip and their findings.
    "
    CREATE TABLE reviews (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        repo         TEXT    NOT NULL,
        branch       TEXT    NOT NULL,
        tip          TEXT    NOT NULL,
        base         TEXT    NOT NULL,
        status       TEXT    NOT NULL,
        reviewers    INTEGER NOT NULL,
        model        TEXT    NOT NULL,
        requested_at INTEGER NOT NULL,
        started_at   INTEGER,
        finished_at  INTEGER,
        error        TEXT,
        raw          TEXT,
        cost_usd     REAL,
        UNIQUE (repo, branch, tip)
    );
    CREATE TABLE review_findings (
        review_id        INTEGER NOT NULL REFERENCES reviews (id) ON DELETE CASCADE,
        position         INTEGER NOT NULL,
        file             TEXT    NOT NULL,
        line             INTEGER,
        severity         TEXT    NOT NULL,
        summary          TEXT    NOT NULL,
        failure_scenario TEXT,
        PRIMARY KEY (review_id, position)
    );
    ",
    // 5: the risk a person set by hand on a branch tip. It is
    // per tip: a new commit is judged by the rules again.
    "
    CREATE TABLE risk_overrides (
        repo   TEXT    NOT NULL,
        tip    TEXT    NOT NULL,
        level  TEXT    NOT NULL,
        set_at INTEGER NOT NULL,
        PRIMARY KEY (repo, tip)
    );
    ",
    // 6: what the person does on a finished change: the line
    // comments, per branch tip, and the journal of actions.
    "
    CREATE TABLE line_comments (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        repo       TEXT    NOT NULL,
        tip        TEXT    NOT NULL,
        file       TEXT    NOT NULL,
        line       INTEGER NOT NULL,
        text       TEXT    NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX line_comments_tip ON line_comments (repo, tip);
    CREATE TABLE journal (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        at        INTEGER NOT NULL,
        repo      TEXT    NOT NULL,
        branch    TEXT    NOT NULL,
        tip       TEXT    NOT NULL,
        kind      TEXT    NOT NULL,
        ok        INTEGER NOT NULL,
        automatic INTEGER NOT NULL,
        message   TEXT    NOT NULL
    );
    CREATE INDEX journal_tip ON journal (repo, tip, kind);
    ",
    // 7: the sessions volee launched (lead, mission, worker), until closed.
    "
    CREATE TABLE launch_records (
        id        TEXT    PRIMARY KEY,
        body      TEXT    NOT NULL,
        opened_at INTEGER NOT NULL,
        closed_at INTEGER
    );
    ",
    // 8: the missions the person closed, with what they left to say.
    "
    CREATE TABLE closed_missions (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        name      TEXT    NOT NULL,
        objective TEXT,
        summary   TEXT    NOT NULL,
        closed_at INTEGER NOT NULL
    );
    ",
    // 9: the questions agents ask the person with `ask_human`.
    "
    CREATE TABLE questions (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        asked_by    TEXT    NOT NULL,
        harness     TEXT    NOT NULL,
        cwd         TEXT    NOT NULL,
        question    TEXT    NOT NULL,
        options     TEXT    NOT NULL,
        asked_at    INTEGER NOT NULL,
        answer      TEXT,
        answered_at INTEGER,
        read_at     INTEGER
    );
    ",
    // 10: what each agent is for, in a line (ADR 0033).
    "
    CREATE TABLE agent_descriptions (
        session_id TEXT    PRIMARY KEY,
        text       TEXT    NOT NULL,
        by         TEXT    NOT NULL,
        basis      TEXT    NOT NULL,
        written_at INTEGER NOT NULL
    );
    ",
    // 11: what the erased hook events of a session said (ADR 0043), what
    // finds the old ones, and the few that carry a message between agents
    // (ADR 0044).
    "
    CREATE TABLE session_digests (
        session_id TEXT    PRIMARY KEY,
        upto       INTEGER NOT NULL,
        body       TEXT    NOT NULL
    ) WITHOUT ROWID;
    CREATE INDEX hook_events_received ON hook_events (received_at);
    CREATE INDEX hook_events_messages ON hook_events (seq)
        WHERE instr(payload, 'SendMessage') OR instr(payload, 'cross-session-message');
    ",
    // 12: the messages written in volee for an agent (ADR 0051).
    "
    CREATE TABLE letters (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        key         TEXT    NOT NULL UNIQUE,
        session_id  TEXT    NOT NULL,
        name        TEXT    NOT NULL,
        sender      TEXT,
        sender_name TEXT,
        text        TEXT    NOT NULL,
        nonce       TEXT    NOT NULL,
        state       TEXT    NOT NULL,
        created_at  INTEGER NOT NULL,
        sent_at     INTEGER,
        settled_at  INTEGER,
        via         TEXT,
        why         TEXT
    );
    CREATE INDEX letters_state ON letters (state);
    CREATE INDEX letters_session ON letters (session_id, id);
    ",
    // 13: what prepares the worktrees of a project, as the person agreed, and
    // what became of each preparation (ADR 0053).
    "
    CREATE TABLE prepare_choices (
        repo TEXT    PRIMARY KEY,
        body TEXT    NOT NULL,
        at   INTEGER NOT NULL
    ) WITHOUT ROWID;
    CREATE TABLE preparations (
        launch TEXT    PRIMARY KEY,
        body   TEXT    NOT NULL,
        at     INTEGER NOT NULL
    ) WITHOUT ROWID;
    CREATE TABLE prepared_folders (
        folder   TEXT    PRIMARY KEY,
        identity TEXT    NOT NULL,
        at       INTEGER NOT NULL
    ) WITHOUT ROWID;
    ",
    // 14: the colours of the sessions volee did not launch (ADR 0062).
    "
    CREATE TABLE plumages (
        session_id TEXT    PRIMARY KEY,
        mission    TEXT,
        rank       TEXT    NOT NULL,
        body       TEXT    NOT NULL,
        at         INTEGER NOT NULL
    ) WITHOUT ROWID;
    CREATE INDEX plumages_at ON plumages (at);
    ",
    // 15: the sessions whose conversation went on in another one (ADR 0063).
    "
    CREATE TABLE went_on (
        session_id TEXT    PRIMARY KEY,
        into_id    TEXT    NOT NULL,
        via        TEXT    NOT NULL,
        at         INTEGER NOT NULL
    ) WITHOUT ROWID;
    CREATE INDEX letters_sender ON letters (sender);
    ",
    // 16: a question may not block (ADR 0072): what it shows, its subject, the
    // session that asked, and how it ended. Those of before all block.
    "
    ALTER TABLE questions ADD COLUMN blocks     INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE questions ADD COLUMN look       TEXT;
    ALTER TABLE questions ADD COLUMN about      TEXT;
    ALTER TABLE questions ADD COLUMN session_id TEXT;
    ALTER TABLE questions ADD COLUMN ended      TEXT;
    ALTER TABLE questions ADD COLUMN ended_at   INTEGER;
    UPDATE questions SET ended = 'answered', ended_at = answered_at
        WHERE answer IS NOT NULL;
    CREATE INDEX questions_open ON questions (blocks, id) WHERE ended IS NULL;
    ",
    // 17: the message of the person that answers an opinion, or is taken for one.
    "
    ALTER TABLE questions ADD COLUMN letter INTEGER;
    CREATE INDEX questions_letter ON questions (letter) WHERE letter IS NOT NULL;
    ",
    // 18: what a mission was when it was closed, for the page History.
    "
    ALTER TABLE closed_missions ADD COLUMN detail TEXT;
    ",
    // 19: the runs of the declared check of a repository that volee saw, and
    // the tree of the files each ran on (ADR 0079, 5.4).
    "
    CREATE TABLE check_runs (
        id          INTEGER PRIMARY KEY,
        repo        TEXT NOT NULL,
        session_id  TEXT NOT NULL,
        call_id     TEXT NOT NULL,
        folder      TEXT NOT NULL,
        command     TEXT NOT NULL,
        started_at  INTEGER NOT NULL,
        ended_at    INTEGER,
        ended       TEXT,
        code        INTEGER,
        tree_before TEXT,
        tree        TEXT,
        UNIQUE (session_id, call_id)
    );
    CREATE INDEX check_runs_repo ON check_runs (repo, command, id);
    ",
    // 20: how far each transcript was read for what it used, and its requests, in
    // numbers (ADR 0094, point 5). The key of a request is a digest of its ids, or
    // its place in the file when it has none; the effort goes from 1 (low) to 5
    // (max), 0 when nobody knows.
    "
    CREATE TABLE usage_files (
        id         INTEGER PRIMARY KEY,
        path       TEXT    NOT NULL UNIQUE,
        session_id TEXT    NOT NULL,
        upto       INTEGER NOT NULL,
        print      INTEGER NOT NULL,
        size       INTEGER NOT NULL,
        changed_at INTEGER NOT NULL,
        behind     INTEGER NOT NULL
    );
    CREATE INDEX usage_files_session ON usage_files (session_id);
    CREATE TABLE usage_requests (
        file            INTEGER NOT NULL REFERENCES usage_files (id),
        named           INTEGER NOT NULL,
        key             INTEGER NOT NULL,
        at              INTEGER,
        model           TEXT    NOT NULL,
        effort          INTEGER NOT NULL,
        input           INTEGER NOT NULL,
        read            INTEGER NOT NULL,
        written_5m      INTEGER NOT NULL,
        written_1h      INTEGER NOT NULL,
        written_unknown INTEGER NOT NULL,
        output          INTEGER NOT NULL,
        PRIMARY KEY (file, named, key)
    ) WITHOUT ROWID;
    ",
    // 21: what a mission closed for long used, added up, in place of its requests: by
    // agent, model and kind of token (`body`, JSON), and what its sessions used at each
    // effort.
    "
    CREATE TABLE usage_kept (
        mission   TEXT    NOT NULL,
        closed_at INTEGER NOT NULL,
        body      TEXT    NOT NULL,
        PRIMARY KEY (mission, closed_at)
    ) WITHOUT ROWID;
    CREATE TABLE usage_efforts (
        session_id TEXT    NOT NULL,
        effort     INTEGER NOT NULL,
        requests   INTEGER NOT NULL,
        output     INTEGER NOT NULL,
        PRIMARY KEY (session_id, effort)
    ) WITHOUT ROWID;
    ",
];

/// The newest schema version this build understands.
pub(crate) fn latest() -> u32 {
    u32::try_from(MIGRATIONS.len()).unwrap_or(u32::MAX)
}

/// A database at version 1 is the event log of volee 0.18 and earlier (this
/// volee applies all its scripts in one transaction, so it never leaves one there).
/// Those refuse a database that a newer volee changed, so it is not touched.
pub(crate) fn refuse(connection: &Connection, version: u32) -> Result<(), StoreError> {
    if version == 1 {
        let events = connection
            .query_row("SELECT count(*) FROM events", [], |row| row.get(0))
            .unwrap_or(0);
        return Err(StoreError::LegacyDatabase { events });
    }
    Ok(())
}

/// Brings the database to [`latest`]. Safe to call on every open, by several
/// processes at once: a database that is up to date is only read, and the
/// steps are one transaction, which takes the write lock before it reads
/// where to start. Nobody ever sees a version in between: version 1 would be
/// taken for the database of volee 0.18.
pub(crate) fn run(connection: &mut Connection) -> Result<(), StoreError> {
    if checked(connection)? == latest() {
        return Ok(());
    }
    // Longer than for a write: another process may be migrating a large file.
    connection.busy_timeout(MIGRATED_WITHIN)?;
    let done = migrate(connection);
    connection.busy_timeout(crate::store::BUSY_TIMEOUT)?;
    done
}

/// How long to wait for a process that migrates the same database.
const MIGRATED_WITHIN: Duration = Duration::from_secs(60);

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // Another process may have done it meanwhile.
    let current = checked(&transaction)?;
    for script in MIGRATIONS.iter().skip(current as usize) {
        transaction.execute_batch(script)?;
    }
    if current != latest() {
        // `PRAGMA` cannot take bound parameters; this is our own integer.
        transaction.pragma_update(None, "user_version", latest())?;
        transaction.commit()?;
        tracing::debug!(from = current, to = latest(), "migrated the schema");
    }
    Ok(())
}

/// The version of the database, when this build can bring it to its own.
fn checked(connection: &Connection) -> Result<u32, StoreError> {
    let current: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current > latest() {
        return Err(StoreError::SchemaTooNew {
            found: current,
            supported: latest(),
        });
    }
    refuse(connection, current)?;
    Ok(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(connection: &Connection) -> u32 {
        connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn a_fresh_database_reaches_the_latest_version() {
        let mut connection = Connection::open_in_memory().unwrap();
        run(&mut connection).unwrap();
        assert_eq!(version(&connection), latest());
    }

    #[test]
    fn many_can_open_a_database_to_migrate_at_once() {
        for from in [0_u32, 9, 10] {
            for _ in 0..10 {
                let dir = tempfile::tempdir().unwrap();
                let path = dir.path().join("v.db");
                if from > 0 {
                    let old = Connection::open(&path).unwrap();
                    old.execute_batch("PRAGMA journal_mode = WAL").unwrap();
                    for script in &MIGRATIONS[..from as usize] {
                        old.execute_batch(script).unwrap();
                    }
                    old.pragma_update(None, "user_version", from).unwrap();
                }
                let together = std::sync::Barrier::new(6);
                std::thread::scope(|scope| {
                    for _ in 0..6 {
                        scope.spawn(|| {
                            together.wait();
                            crate::Store::open(&path).unwrap();
                        });
                    }
                });
            }
        }
    }

    #[test]
    fn a_long_migration_by_another_process_is_waited_for() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.db");
        let other = Connection::open(&path).unwrap();
        other
            .execute_batch("PRAGMA journal_mode = WAL; BEGIN IMMEDIATE")
            .unwrap();
        std::thread::scope(|scope| {
            let opened = scope.spawn(|| crate::Store::open(&path).map(drop));
            std::thread::sleep(crate::store::BUSY_TIMEOUT + Duration::from_secs(1));
            other.execute_batch("COMMIT").unwrap();
            opened.join().unwrap().unwrap();
        });
    }

    #[test]
    fn running_twice_keeps_the_data() {
        let mut connection = Connection::open_in_memory().unwrap();
        run(&mut connection).unwrap();
        connection
            .execute("INSERT INTO meta (key, value) VALUES ('k', 'v')", [])
            .unwrap();
        run(&mut connection).unwrap();
        let value: String = connection
            .query_row("SELECT value FROM meta WHERE key = 'k'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(value, "v");
    }

    #[test]
    fn a_0_21_database_gets_the_new_table_and_keeps_what_it_held() {
        let mut connection = Connection::open_in_memory().unwrap();
        // What volee 0.21 leaves: the first nine scripts, and its data.
        for script in &MIGRATIONS[..9] {
            connection.execute_batch(script).unwrap();
        }
        connection.pragma_update(None, "user_version", 9).unwrap();
        connection
            .execute_batch(
                "INSERT INTO hook_events (received_at, event, session_id, payload)
                     VALUES (1, 'Stop', 's1', '{}');
                 INSERT INTO launch_records (id, body, opened_at) VALUES ('l1', '{}', 2);
                 INSERT INTO closed_missions (name, summary, closed_at) VALUES ('m', 'done', 3);",
            )
            .unwrap();

        run(&mut connection).unwrap();

        assert_eq!(version(&connection), latest());
        let count = |table: &str| -> i64 {
            connection
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(count("hook_events"), 1);
        assert_eq!(count("launch_records"), 1);
        assert_eq!(count("closed_missions"), 1);
        assert_eq!(count("agent_descriptions"), 0);
        assert_eq!(count("plumages"), 0);
    }

    #[test]
    fn the_questions_of_before_all_block_and_the_answered_ones_have_ended() {
        let mut connection = Connection::open_in_memory().unwrap();
        for script in &MIGRATIONS[..15] {
            connection.execute_batch(script).unwrap();
        }
        connection.pragma_update(None, "user_version", 15).unwrap();
        connection
            .execute_batch(
                "INSERT INTO questions (asked_by, harness, cwd, question, options, asked_at)
                     VALUES ('a', 'codex', '/w', 'Open?', '[]', 1);
                 INSERT INTO questions
                     (asked_by, harness, cwd, question, options, asked_at, answer, answered_at)
                     VALUES ('a', 'codex', '/w', 'Done?', '[]', 2, 'yes', 3);",
            )
            .unwrap();

        run(&mut connection).unwrap();

        let mut statement = connection
            .prepare("SELECT blocks, ended, ended_at, look, about, session_id FROM questions")
            .unwrap();
        let rows: Vec<(bool, Option<String>, Option<i64>)> = statement
            .query_map([], |r| {
                for unsaid in 3..6 {
                    assert_eq!(r.get::<_, Option<String>>(unsaid)?, None);
                }
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            rows,
            [
                (true, None, None),
                (true, Some("answered".to_owned()), Some(3))
            ]
        );
    }

    #[test]
    fn a_newer_database_is_refused() {
        let mut connection = Connection::open_in_memory().unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();
        let error = run(&mut connection).unwrap_err();
        assert!(matches!(error, StoreError::SchemaTooNew { found: 999, .. }));
    }

    #[test]
    fn a_0_18_database_is_refused_and_left_exactly_as_it_was() {
        let mut connection = Connection::open_in_memory().unwrap();
        // What volee 0.18 leaves: its event log at schema version 1.
        connection.execute_batch(MIGRATIONS[0]).unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
        connection
            .execute(
                "INSERT INTO events (at, kind, agent, payload) VALUES (1, 'x', NULL, '{}')",
                [],
            )
            .unwrap();
        let error = run(&mut connection).unwrap_err();
        assert!(
            matches!(error, StoreError::LegacyDatabase { events: 1 }),
            "{error:?}"
        );
        assert!(error.to_string().contains("volee 0.18"));
        assert_eq!(version(&connection), 1, "the version is untouched");
        let tables: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'hook_events'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0, "no table was added");
    }

    #[test]
    fn a_failed_script_rolls_back_entirely() {
        let mut connection = Connection::open_in_memory().unwrap();
        let transaction = connection.transaction().unwrap();
        transaction.execute_batch("CREATE TABLE t (x);").unwrap();
        assert!(transaction.execute_batch("CREATE TABLE t (x);").is_err());
        drop(transaction);
        let tables: i64 = connection
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE name = 't'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }
}
