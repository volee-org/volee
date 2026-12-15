//! Domain model of volee.
//!
//! This crate holds the types and rules shared by every part of volee:
//! agents and their sessions, roles and states, messages and threads,
//! missions and delivery evidence. It performs no IO and never reads the
//! clock, so everything in it is tested without a terminal, a database, git
//! or a coding harness.
//!
//! The state is event-sourced: [`event::Event`]s are applied in order to a
//! [`registry::Registry`], and [`reconcile::reconcile`] turns a harness's
//! session listing into new events.
//!
//! See the [architecture overview](https://volee-org.github.io/volee/architecture/overview.html)
//! for how the crates fit together.

pub mod agent;
pub mod chord;
pub mod delivery;
pub mod event;
pub mod finished;
pub mod harness;
pub mod ids;
pub mod message;
pub mod mission;
pub mod reconcile;
pub mod registry;
pub mod role;
pub mod state;
pub mod supervisor;
pub mod time;
pub mod workspace;

pub use agent::Agent;
pub use event::{Event, EventKind};
pub use ids::{AgentId, MessageId, MissionId, ThreadId};
pub use registry::Registry;
pub use state::AgentState;

/// The version of volee, as declared in the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version and, when the build knew it, its commit: what `--version` and
/// `daemon status` print, such as `0.18.0 (v2 695a8fd)`.
pub const LONG_VERSION: &str = env!("VOLEE_LONG_VERSION");

#[cfg(test)]
mod tests {
    use super::{LONG_VERSION, VERSION};

    #[test]
    fn the_long_version_adds_the_commit_to_the_version() {
        let rest = LONG_VERSION.strip_prefix(VERSION).unwrap();
        if !rest.is_empty() {
            let commit = rest
                .strip_prefix(" (v2 ")
                .unwrap()
                .strip_suffix(')')
                .unwrap();
            assert!(commit.len() >= 7 && commit.chars().all(|c| c.is_ascii_hexdigit()));
        }
    }

    #[test]
    fn version_is_semver() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "unexpected version {VERSION}");
        assert!(parts.iter().all(|p| p.parse::<u64>().is_ok()));
    }
}
