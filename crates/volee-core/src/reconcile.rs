//! What a harness lists (for Claude Code, `claude agents --json --all`).
//! The daemon's agents view is the one reader of that listing and the one
//! list of sessions a person sees.

use std::path::PathBuf;

use crate::harness::{HarnessKind, SessionKey};
use crate::state::AgentState;
use crate::time::Timestamp;

/// One session as a harness lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedSession {
    /// The session.
    pub key: SessionKey,
    /// Its display name, when it has one.
    pub name: Option<String>,
    /// Its working directory.
    pub cwd: PathBuf,
    /// Its state, mapped by the harness adapter.
    pub state: AgentState,
    /// Whether its process is alive.
    pub alive: bool,
    /// Whether it runs in the harness's background supervisor (as opposed to
    /// a terminal).
    pub background: bool,
    /// The harness's handle for commands on the session (for Claude Code,
    /// the `id` of a background session). Sessions without one, such as
    /// Claude Code's interactive sessions, cannot be stopped, removed,
    /// previewed or attached through the harness.
    pub handle: Option<String>,
    /// Its process id, while the process is alive and the harness reports
    /// it.
    pub pid: Option<u32>,
    /// When it started, when the harness reports it.
    pub started_at: Option<Timestamp>,
}

impl ListedSession {
    /// A session known by its key, directory and state; it is neither alive
    /// nor in the background, and has no handle, process id or start time
    /// until the caller sets them.
    pub fn new(key: SessionKey, cwd: impl Into<PathBuf>, state: AgentState) -> Self {
        Self {
            key,
            name: None,
            cwd: cwd.into(),
            state,
            alive: false,
            background: false,
            handle: None,
            pid: None,
            started_at: None,
        }
    }
}

/// Every session a harness reports at one point in time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    /// The harness that produced the listing.
    pub harness: HarnessKind,
    /// The sessions.
    pub sessions: Vec<ListedSession>,
    /// Whether finished sessions are included. Only a complete listing can
    /// prove that a session is gone.
    pub complete: bool,
}
