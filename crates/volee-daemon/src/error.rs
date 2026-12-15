//! Daemon errors and their mapping to protocol errors.

use std::io;
use std::path::PathBuf;

use volee_proto::rpc::{self, RpcError};

/// Everything that can go wrong in the daemon.
#[derive(Debug, thiserror::Error)]
pub enum DaemonError {
    /// Another daemon already runs for this user.
    #[error("another volee daemon is already running (lock {0})")]
    AlreadyRunning(PathBuf),
    /// Setting up the socket or the state directory failed.
    #[error("{action} {path}: {source}")]
    Setup {
        /// What was attempted.
        action: &'static str,
        /// On which path.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: io::Error,
    },
    /// A request named something that does not exist.
    #[error("{0}")]
    NotFound(String),
    /// A request's parameters are invalid.
    #[error("{0}")]
    InvalidParams(String),
    /// The client speaks another protocol version.
    #[error("{0}")]
    VersionMismatch(String),
    /// A program the request needs (the harness, git) is not available.
    #[error("{0}")]
    Unavailable(String),
    /// The database failed, or is not one this volee may write.
    #[error(transparent)]
    Store(#[from] volee_store::StoreError),
}

impl From<DaemonError> for RpcError {
    fn from(error: DaemonError) -> Self {
        Self::new(code(&error), error.to_string())
    }
}

/// The JSON-RPC code of `error`.
fn code(error: &DaemonError) -> i64 {
    match error {
        DaemonError::NotFound(_) => rpc::NOT_FOUND,
        DaemonError::InvalidParams(_) => rpc::INVALID_PARAMS,
        DaemonError::VersionMismatch(_) => rpc::VERSION_MISMATCH,
        DaemonError::Unavailable(_) => rpc::UNAVAILABLE,
        _ => rpc::INTERNAL_ERROR,
    }
}
