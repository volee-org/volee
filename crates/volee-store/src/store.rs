//! The database file.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rusqlite::config::DbConfig;
use rusqlite::{Connection, OpenFlags};

use crate::error::StoreError;
use crate::migrations;

/// How long a connection waits for another one to release a lock.
pub(crate) const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// volee's database, in SQLite.
#[derive(Debug)]
pub struct Store {
    pub(crate) connection: Connection,
}

impl Store {
    /// Opens the database at `path`, creating it (and its parent directories)
    /// when missing, and migrates it to the current schema.
    ///
    /// On Unix the file is created readable and writable by its owner only:
    /// it holds commands and paths that belong to the user.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        refuse_earlier(path)?;
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|source| StoreError::io_at("create directory", parent, source))?;
        }
        create_private_file(path)?;
        let connection = Connection::open(path)?;
        Self::configure(connection, true)
    }

    /// Opens a private in-memory database. Meant for tests.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::configure(Connection::open_in_memory()?, false)
    }

    fn configure(mut connection: Connection, durable: bool) -> Result<Self, StoreError> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        if durable {
            // Lets the file shrink when old events are erased. SQLite takes it
            // only before the first table, so a file made before stays as it
            // is until `give_space_back`.
            // Only then: it takes the write lock, even to change nothing.
            let pages: i64 = connection.pragma_query_value(None, "page_count", |row| row.get(0))?;
            if pages == 0 {
                connection.pragma_update(None, "auto_vacuum", crate::history::INCREMENTAL)?;
            }
            // WAL lets the daemon write while a reader (a CLI command) reads.
            write_ahead(&connection)?;
            connection.pragma_update(None, "synchronous", "NORMAL")?;
        }
        connection.pragma_update(None, "foreign_keys", true)?;
        // SQLite's stable planner: a statement keeps the plan it was prepared
        // with, whatever is bound to it. Without it, SQLite looks at the bound
        // values to know whether an index that covers part of the rows may be
        // used, and parses and plans the statement again each time one is
        // bound: the hooks of a session, asked at each build of what the
        // interfaces show, were a kept statement prepared again at every call.
        // It holds for every statement: `plans` checks that none changes its
        // plan.
        connection.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_QPSG, true)?;
        migrations::run(&mut connection)?;
        Ok(Self { connection })
    }
}

/// Turns the write-ahead log on. SQLite does not wait for its busy timeout
/// there: when several processes open a new database at once, it tells all
/// but one, at once, that it is locked. So this asks again.
fn write_ahead(connection: &Connection) -> rusqlite::Result<()> {
    let asked = Instant::now();
    loop {
        let set = connection
            .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0));
        match set {
            Err(error)
                if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy)
                    && asked.elapsed() < BUSY_TIMEOUT =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            set => return set.map(drop),
        }
    }
}

/// Refuses the database of volee 0.18 and earlier (schema version 1) before
/// anything is written to it, not even its permissions or its journal mode,
/// and without creating a file beside it. A missing file, or one SQLite
/// cannot read, passes: opening it says why.
///
/// It is read as `immutable`, which creates no `-wal` or `-shm` file but
/// ignores the write-ahead log. So when that log holds changes (a daemon
/// still runs, or one was killed), it is read as SQLite normally would: the
/// files are there already.
pub fn refuse_earlier(path: &Path) -> Result<(), StoreError> {
    // SQLite keeps the log beside the file a link leads to.
    let Ok(path) = fs::canonicalize(path) else {
        return Ok(());
    };
    let logged = fs::metadata(beside(&path, "-wal")).is_ok_and(|wal| wal.len() > 0);
    if logged && beside(&path, "-shm").exists() {
        return judge(&path, Read::WithLog);
    }
    judge(&path, Read::Immutable)?;
    // A log without its index is what a copy leaves. A main file that has no
    // version yet then says nothing: only the log does.
    if logged && version(&path, Read::Immutable)? == Some(0) {
        return judge_copy(&path);
    }
    Ok(())
}

/// Judges the database and its log from a copy in a temporary directory:
/// reading the log of a file that has no index would make SQLite create one
/// beside it, and nothing may be left beside an earlier database. The copy
/// is removed whatever happens.
fn judge_copy(path: &Path) -> Result<(), StoreError> {
    let Some(name) = path.file_name() else {
        return Ok(());
    };
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let dir = std::env::temp_dir().join(format!("volee-check-{}-{stamp}", std::process::id()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|source| StoreError::Io {
            context: format!("cannot create {} to check the database", dir.display()),
            source,
        })?;
    let copy = dir.join(name);
    let judged = (|| {
        for suffix in ["", "-wal"] {
            fs::copy(beside(path, suffix), beside(&copy, suffix)).ok()?;
        }
        Some(judge(&copy, Read::WithLog))
    })();
    let _ = fs::remove_dir_all(&dir);
    judged.unwrap_or(Ok(()))
}

#[derive(Clone, Copy)]
enum Read {
    Immutable,
    WithLog,
}

fn judge(path: &Path, read: Read) -> Result<(), StoreError> {
    let Some(connection) = read_only(path, read)? else {
        return Ok(());
    };
    match user_version(&connection) {
        Ok(version) => migrations::refuse(&connection, version),
        Err(_) => Ok(()),
    }
}

fn version(path: &Path, read: Read) -> Result<Option<u32>, StoreError> {
    Ok(read_only(path, read)?.and_then(|connection| user_version(&connection).ok()))
}

fn user_version(connection: &Connection) -> rusqlite::Result<u32> {
    connection.pragma_query_value(None, "user_version", |row| row.get(0))
}

fn read_only(path: &Path, read: Read) -> Result<Option<Connection>, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let Ok(connection) = Connection::open_with_flags(uri(path, read), flags) else {
        return Ok(None);
    };
    connection.busy_timeout(BUSY_TIMEOUT)?;
    Ok(Some(connection))
}

/// The SQLite URI of an absolute path: what a URI would read as its own
/// syntax (`?`, `#`, `%`) is escaped.
fn uri(path: &Path, read: Read) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri.push_str(match read {
        Read::Immutable => "?mode=ro&immutable=1",
        Read::WithLog => "?mode=ro",
    });
    uri
}

/// The file SQLite keeps beside a database: its name and a suffix.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Creates the database file with owner-only permissions before SQLite opens
/// it, so it is never readable by others, not even briefly. SQLite gives its
/// `-wal` and `-shm` files the mode of the main file.
fn create_private_file(path: &Path) -> Result<(), StoreError> {
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .map(drop)
        .map_err(|source| StoreError::io_at("create database", path, source))?;
    #[cfg(unix)]
    {
        // Also tightens a file created by an older or foreign process.
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
            .map_err(|source| StoreError::io_at("restrict permissions of", path, source))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// What volee 0.18 leaves: its event log, in WAL mode, at schema version 1.
    fn earlier_database(path: &Path) -> Connection {
        let connection = Connection::open(path).unwrap();
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE events (seq INTEGER PRIMARY KEY, at INTEGER, kind TEXT,
                                      agent TEXT, payload TEXT);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
                 INSERT INTO events (at, kind, payload) VALUES (1, 'x', '{}');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        connection
    }

    #[test]
    fn a_database_someone_writes_to_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        // One made before 0.23, then one of now.
        for incremental in [0, crate::history::INCREMENTAL] {
            let mut writer = Connection::open(&path).unwrap();
            writer
                .execute_batch(&format!(
                    "PRAGMA auto_vacuum = {incremental}; PRAGMA journal_mode = WAL;"
                ))
                .unwrap();
            migrations::run(&mut writer).unwrap();
            writer.execute_batch("BEGIN IMMEDIATE").unwrap();
            let asked = Instant::now();
            Store::open(&path).unwrap().hook_event_count().unwrap();
            assert!(
                asked.elapsed() < BUSY_TIMEOUT / 2,
                "it waited for the writer"
            );
            drop(writer);
            fs::remove_file(&path).unwrap();
        }
    }

    #[test]
    fn the_database_of_0_18_is_refused_and_not_one_byte_of_it_changes() {
        for running in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("volee.db");
            // A daemon still running keeps its connection, and its changes
            // may still be in the write-ahead log only.
            let daemon = running.then(|| earlier_database(&path));
            if !running {
                drop(earlier_database(&path));
            }
            fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
            let before = fs::read(&path).unwrap();
            let error = Store::open(&path).unwrap_err();
            assert!(
                matches!(error, StoreError::LegacyDatabase { events: 1 }),
                "{error:?}"
            );
            assert_eq!(fs::read(&path).unwrap(), before, "running: {running}");
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o640);
            drop(daemon);
        }
    }

    fn files(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn reading_the_database_of_0_18_creates_no_file_beside_it() {
        // The second name holds what a URI would read as its own syntax.
        for folder in ["state", "a b?c#d%20e"] {
            let root = tempfile::tempdir().unwrap();
            let dir = root.path().join(folder);
            fs::create_dir(&dir).unwrap();
            let path = dir.join("volee.db");
            drop(earlier_database(&path));
            assert_eq!(files(&dir), ["volee.db"], "the fixture, closed cleanly");

            for error in [
                refuse_earlier(&path).unwrap_err(),
                Store::open(&path).unwrap_err(),
            ] {
                assert!(
                    matches!(error, StoreError::LegacyDatabase { events: 1 }),
                    "{error:?}"
                );
            }
            assert_eq!(files(&dir), ["volee.db"], "{folder}");
            assert_eq!(files(root.path()), [folder]);
        }
    }

    #[test]
    fn reading_a_running_database_adds_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        let daemon = earlier_database(&path);
        let before = files(dir.path());
        assert!(refuse_earlier(&path).is_err());
        assert_eq!(files(dir.path()), before);
        drop(daemon);
    }

    #[test]
    fn a_log_without_its_index_is_read_from_a_copy_and_leaves_nothing_beside_it() {
        let running = tempfile::tempdir().unwrap();
        let daemon = earlier_database(&running.path().join("volee.db"));
        let copy = tempfile::tempdir().unwrap();
        for name in ["volee.db", "volee.db-wal"] {
            fs::copy(running.path().join(name), copy.path().join(name)).unwrap();
        }
        drop(daemon);
        let bytes = |name: &str| fs::read(copy.path().join(name)).unwrap();
        let (db, wal) = (bytes("volee.db"), bytes("volee.db-wal"));
        assert_ne!(wal.len(), 0);
        let before = files(copy.path());
        assert_eq!(before, ["volee.db", "volee.db-wal"]);

        let error = refuse_earlier(&copy.path().join("volee.db")).unwrap_err();
        assert!(
            matches!(error, StoreError::LegacyDatabase { events: 1 }),
            "{error:?}"
        );
        assert_eq!(files(copy.path()), before, "no -shm or other file added");
        assert_eq!(bytes("volee.db"), db);
        assert_eq!(bytes("volee.db-wal"), wal);
    }

    #[test]
    fn a_version_that_is_only_in_the_log_is_still_refused() {
        let running = tempfile::tempdir().unwrap();
        let daemon = earlier_database(&running.path().join("volee.db"));
        // A copy of the database and its log, without the index of the log.
        let copy = tempfile::tempdir().unwrap();
        for name in ["volee.db", "volee.db-wal"] {
            fs::copy(running.path().join(name), copy.path().join(name)).unwrap();
        }
        drop(daemon);
        let error = Store::open(&copy.path().join("volee.db")).unwrap_err();
        assert!(
            matches!(error, StoreError::LegacyDatabase { events: 1 }),
            "{error:?}"
        );
    }

    #[test]
    fn the_database_of_this_volee_passes_without_a_new_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("volee.db");
        drop(Store::open(&path).unwrap());
        let before = files(dir.path());
        refuse_earlier(&path).unwrap();
        refuse_earlier(&dir.path().join("missing.db")).unwrap();
        assert_eq!(files(dir.path()), before);
    }

    #[test]
    fn the_database_is_private_in_wal_mode_and_keeps_its_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state/volee.db");
        let store = Store::open(&path).unwrap();
        store
            .set_risk_override("/r", "abc", Some("low"), 1)
            .unwrap();
        let mode: String = store
            .connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        let permissions = fs::metadata(&path).unwrap().permissions();
        assert_eq!(permissions.mode() & 0o777, 0o600);
        drop(store);
        let reopened = Store::open(&path).unwrap();
        assert!(reopened.risk_override("/r", "abc").unwrap().is_some());
    }
}
