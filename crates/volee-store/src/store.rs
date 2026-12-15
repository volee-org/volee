//! The database file.

use std::fs::{self, OpenOptions};
use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::error::StoreError;
use crate::migrations;

/// How long a connection waits for another one to release a lock.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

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
            // WAL lets the daemon write while a reader (a CLI command) reads.
            connection.pragma_update_and_check(None, "journal_mode", "WAL", |row| {
                row.get::<_, String>(0)
            })?;
            connection.pragma_update(None, "synchronous", "NORMAL")?;
        }
        connection.pragma_update(None, "foreign_keys", true)?;
        migrations::run(&mut connection)?;
        Ok(Self { connection })
    }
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
