//! What the crates of volee share: the states of an agent, what a harness
//! lists, delivery evidence, finished work, a change read as a pull request and
//! the order it is read in, key chords and times. It performs
//! no IO and never reads the clock.
//!
//! See the [architecture overview](https://volee-org.github.io/volee/architecture/overview.html)
//! for how the crates fit together.

pub mod change;
pub mod choice;
pub mod chord;
pub mod delivery;
pub mod finished;
pub mod harness;
pub mod named;
pub mod parts;
pub mod plain;
pub mod practice;
pub mod price;
pub mod proof;
pub mod reading;
pub mod reconcile;
pub mod state;
pub mod subject;
pub mod time;
pub mod usage;
pub mod words;

pub use state::AgentState;

/// The version of volee, as declared in the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version and, when the build knew it, its commit: what `--version` and
/// `daemon status` print, such as `0.19.0 (695a8fd)`.
pub const LONG_VERSION: &str = env!("VOLEE_LONG_VERSION");

#[cfg(test)]
mod tests {
    use super::{LONG_VERSION, VERSION};

    #[test]
    fn the_long_version_adds_the_commit_to_the_version() {
        let rest = LONG_VERSION.strip_prefix(VERSION).unwrap();
        if !rest.is_empty() {
            let commit = rest.strip_prefix(" (").unwrap().strip_suffix(')').unwrap();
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
