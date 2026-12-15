//! The error type of this crate.

use std::io;
use std::path::Path;

/// Everything that can go wrong while storing or reading facts.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// SQLite refused an operation.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// A file operation failed.
    #[error("{context}: {source}")]
    Io {
        /// What was being done, including the path.
        context: String,
        /// The underlying error.
        #[source]
        source: io::Error,
    },
    /// A value could not be turned into JSON.
    #[error("cannot serialize to JSON: {0}")]
    Serialize(#[source] serde_json::Error),
    /// The database was written by a newer volee than this one.
    #[error(
        "the database schema is version {found}, newer than the version {supported} this \
         volee supports: upgrade volee"
    )]
    SchemaTooNew {
        /// The version found in the database.
        found: u32,
        /// The newest version this build understands.
        supported: u32,
    },
    /// The database is one of volee 0.x (schema version 1): v2 never
    /// migrates it, because 0.x refuses a database that a newer volee changed.
    #[error(
        "this database belongs to volee 0.x ({events} events) and v2 does not migrate it: doing so \
         would stop 0.x from opening it. Give v2 its own directories (VOLEE_STATE_DIR, \
         VOLEE_CONFIG_DIR and VOLEE_DATA_DIR, see the day-of-use guide) or move this file away"
    )]
    LegacyDatabase {
        /// How many events the 0.x log holds.
        events: i64,
    },
}

impl StoreError {
    /// An IO error while doing `action` to `path`.
    pub(crate) fn io_at(action: &str, path: &Path, source: io::Error) -> Self {
        Self::Io {
            context: format!("cannot {action} {}", path.display()),
            source,
        }
    }
}
