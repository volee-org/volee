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
    /// The database is one of volee 0.18 or earlier (schema version 1): it is
    /// never migrated, because that volee refuses a database a newer one
    /// changed.
    #[error(
        "this database belongs to volee 0.18 or earlier (events in its log: {events}): it is left as it is. \
         Unset VOLEE_STATE_DIR so that volee uses its own directory, or point it at another one"
    )]
    LegacyDatabase {
        /// How many events its log holds.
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
