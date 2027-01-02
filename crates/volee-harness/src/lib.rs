//! Harness adapters: how volee reads the coding agents that run on this
//! machine.
//!
//! A harness is the program that runs the model for an agent. volee observes
//! it through its documented commands ([ADR 0003]) and never starts, stops or
//! types into a session through it.
//!
//! [`ClaudeCode`] is the first harness: it reads the installed version and
//! lists every session (`claude agents --json --all`).
//!
//! The daemon talks to every harness through the [`Harness`] trait, so a
//! second harness can be added without touching it, and the daemon's tests
//! use fakes.
//!
//! # Processes and blocking
//!
//! Every program runs through a [`CommandRunner`] with a timeout. The real one
//! is [`SystemRunner`]; tests use a runner that records calls and replays
//! fixtures (see `testing::FakeRunner`, behind the `testing` feature), so no
//! test needs a real `claude`. Calls block until the program exits: async
//! callers run them on a blocking thread, for example with
//! `tokio::task::spawn_blocking`.
//!
//! # Example
//!
//! ```
//! use volee_harness::{ClaudeCode, CommandRunner, Invocation, Output, RunError, Version};
//!
//! /// A runner that answers every command with the same output.
//! #[derive(Debug)]
//! struct Canned(&'static str);
//!
//! impl CommandRunner for Canned {
//!     fn run(&self, _invocation: &Invocation) -> Result<Output, RunError> {
//!         Ok(Output::success(self.0))
//!     }
//! }
//!
//! let claude = ClaudeCode::new(Canned("2.1.330 (Claude Code)\n"));
//! assert_eq!(claude.version()?, Version::new(2, 1, 330));
//! # Ok::<(), volee_harness::HarnessError>(())
//! ```
//!
//! [ADR 0003]: https://volee-org.github.io/volee/adr/0003-sources-of-truth.html
#![warn(missing_docs)]

pub mod claude;
mod error;
mod harness;
mod lenient;
mod runner;
pub mod status_line;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod version;

pub use claude::ClaudeCode;
pub use error::{HarnessError, ParseError};
pub use harness::{Capabilities, Harness};
pub use runner::{CommandRunner, Invocation, Output, RunError, SystemRunner};
pub use version::{ParseVersionError, Version};
