//! One module per subcommand.

/// How the person calls this program: the `volee2` wrapper says its own name,
/// so that the commands suggested are the right ones. Plain `volee` could be
/// another version, with a daemon of its own.
pub(crate) fn name() -> String {
    std::env::var("VOLEE_COMMAND").unwrap_or_else(|_| "volee".to_owned())
}

pub(crate) mod agent;
pub(crate) mod agents;
pub(crate) mod config;
pub(crate) mod daemon;
pub(crate) mod doctor;
pub(crate) mod events;
pub(crate) mod hook;
pub(crate) mod launch;

pub(crate) mod login;
pub(crate) mod ls;
pub(crate) mod mcp;
pub(crate) mod mission;
pub(crate) mod msg;
pub(crate) mod summary;
pub(crate) mod tidy;
pub(crate) mod tui;
pub(crate) mod ui;
