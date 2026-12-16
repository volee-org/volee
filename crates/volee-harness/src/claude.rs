//! The Claude Code adapter.
//!
//! volee reads Claude Code only through its documented commands, never
//! through its internal files
//! ([ADR 0003](https://volee-org.github.io/volee/adr/0003-sources-of-truth.html)).
//!
//! | Need | Command |
//! | --- | --- |
//! | Version | `claude --version` |
//! | Every session | `claude agents --json --all` |
//!
//! Every `claude` runs without the variables that tie a process to a Claude
//! Code session ([`SESSION_VARIABLES`]), so a daemon started from inside an
//! agent never reads as that agent. Queries run from a directory that always
//! exists ([`ClaudeCode::with_query_dir`]), never from a worktree that
//! cleanup may delete.

mod listing;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::time::Duration;

use volee_core::harness::HarnessKind;
use volee_core::reconcile::Listing;

pub use listing::{parse_listing, session_state};

use crate::error::{HarnessError, ParseError};
use crate::harness::{Capabilities, Harness};
use crate::runner::{CommandRunner, Invocation, Output, RunError, SystemRunner};
use crate::version::Version;

/// The oldest Claude Code volee works with: the one `claude agents --json`
/// and the hooks it relies on were measured on. Setup, `doctor` and the
/// daemon all check this one constant.
pub const MINIMUM_VERSION: Version = Version::new(2, 1, 330);

/// The environment variables that Claude Code sets for the processes it
/// starts (its shell commands, hooks, MCP servers and background sessions)
/// and that tie a process to one session: its id, its messaging socket and
/// token, its job directory, its process id, its effort level.
///
/// volee removes them from the environment of every `claude` it runs. The
/// user's own configuration variables, such as `CLAUDE_CODE_SUBAGENT_MODEL`,
/// are kept, and so are the variables of the user's terminal (`TMUX` and the
/// like). The list covers every Claude Code
/// variable that the command line removes when it starts the daemon.
pub const SESSION_VARIABLES: &[&str] = &[
    "CLAUDECODE",
    "CLAUDE_CODE_AGENT",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_HOST_SHORT_TEMP_DIRS",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_REMOTE_SESSION_ID",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_CODE_SSE_PORT",
    "CLAUDE_EFFORT",
    "CLAUDE_ENV_FILE",
    "CLAUDE_JOB_DIR",
    "CLAUDE_PID",
    "CLAUDE_PROJECT_DIR",
];

/// What [`MINIMUM_VERSION`] is needed for, in error messages.
const NEEDED_FOR: &str = "the listing and the hooks it was tested with";

/// How long a failure message from Claude Code may be, in characters.
const MAX_FAILURE_MESSAGE: usize = 500;

/// How long Claude Code commands may run before they are killed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeouts {
    /// `--version` and `agents`.
    pub query: Duration,
}

impl Default for Timeouts {
    /// 15 seconds.
    fn default() -> Self {
        Self {
            query: Duration::from_secs(15),
        }
    }
}

/// The Claude Code adapter: runs `claude` through a [`CommandRunner`].
///
/// Use [`ClaudeCode::default`] for the `claude` on the `PATH` with real
/// processes, and [`ClaudeCode::new`] with a fake runner in tests.
#[derive(Debug)]
pub struct ClaudeCode<R = SystemRunner> {
    runner: R,
    program: PathBuf,
    query_dir: PathBuf,
    timeouts: Timeouts,
}

impl Default for ClaudeCode {
    fn default() -> Self {
        Self::new(SystemRunner)
    }
}

impl<R: CommandRunner> ClaudeCode<R> {
    /// The adapter for `claude` on the `PATH`, run by `runner`, with the
    /// default [`Timeouts`], running its queries from `/`.
    pub fn new(runner: R) -> Self {
        Self {
            runner,
            program: PathBuf::from("claude"),
            query_dir: PathBuf::from("/"),
            timeouts: Timeouts::default(),
        }
    }

    /// Runs another `claude` program, for example an absolute path when the
    /// daemon's `PATH` does not include it.
    #[must_use]
    pub fn with_program(mut self, program: impl Into<PathBuf>) -> Self {
        self.program = program.into();
        self
    }

    /// Uses other timeouts.
    #[must_use]
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// Runs queries and controls (`--version`, `agents`) from `dir`. It must outlive every agent, so never a worktree;
    /// the default, `/`, always exists and holds no project settings.
    #[must_use]
    pub fn with_query_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.query_dir = dir.into();
        self
    }

    /// The runner, for example to inspect a fake in tests.
    pub fn runner(&self) -> &R {
        &self.runner
    }

    /// The `claude` program this adapter runs.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The directory queries and controls run from.
    pub fn query_dir(&self) -> &Path {
        &self.query_dir
    }

    /// The timeouts this adapter uses.
    pub fn timeouts(&self) -> Timeouts {
        self.timeouts
    }

    /// The installed Claude Code version, from `claude --version`.
    pub fn version(&self) -> Result<Version, HarnessError> {
        let command = self.describe("--version");
        let output = self.run(&command, &self.query().arg("--version"))?;
        let text = String::from_utf8_lossy(&output.stdout);
        Version::find_in(&text).ok_or_else(|| HarnessError::UnexpectedOutput {
            command,
            source: ParseError::NoVersion(text.trim().to_owned()),
        })
    }

    /// An invocation of `claude` without the session variables of the
    /// environment volee runs in.
    fn invocation(&self, timeout: Duration) -> Invocation {
        Invocation::new(self.program.clone(), timeout).env_remove(SESSION_VARIABLES.iter().copied())
    }

    /// An invocation of `claude` for a query or a control.
    fn query(&self) -> Invocation {
        self.invocation(self.timeouts.query).cwd(&self.query_dir)
    }

    /// A command as shown in error messages.
    fn describe(&self, args: &str) -> String {
        format!("{} {args}", self.program.display())
    }

    /// Runs `invocation` and turns a missing program or a failure status into
    /// an error.
    fn run(&self, command: &str, invocation: &Invocation) -> Result<Output, HarnessError> {
        let output = self.runner.run(invocation).map_err(|error| match error {
            RunError::NotFound { program } => HarnessError::NotInstalled { program },
            error => HarnessError::Run(error),
        })?;
        if output.is_success() {
            Ok(output)
        } else {
            Err(HarnessError::CommandFailed {
                command: command.to_owned(),
                code: output.code,
                message: failure_message(&output),
            })
        }
    }
}

impl<R: CommandRunner> Harness for ClaudeCode<R> {
    fn kind(&self) -> HarnessKind {
        HarnessKind::ClaudeCode
    }

    /// Runs `claude --version` and requires [`MINIMUM_VERSION`].
    fn capabilities(&self) -> Result<Capabilities, HarnessError> {
        let version = self.version()?;
        if version < MINIMUM_VERSION {
            return Err(HarnessError::UnsupportedVersion {
                harness: HarnessKind::ClaudeCode,
                found: version,
                minimum: MINIMUM_VERSION,
                needed_for: NEEDED_FOR,
            });
        }
        Ok(Capabilities { version })
    }

    /// Runs `claude agents --json --all` and maps it with [`parse_listing`].
    /// The listing is complete: it includes finished background sessions.
    fn list(&self) -> Result<Listing, HarnessError> {
        let command = self.describe("agents --json --all");
        let output = self.run(&command, &self.query().args(["agents", "--json", "--all"]))?;
        parse_listing(&output.stdout)
            .map_err(|source| HarnessError::UnexpectedOutput { command, source })
    }
}

/// What a failed command printed about its failure: stderr, or stdout when
/// stderr is empty, trimmed and shortened.
fn failure_message(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = if stderr.trim().is_empty() {
        String::from_utf8_lossy(&output.stdout)
    } else {
        stderr
    };
    let text = text.trim();
    match text.char_indices().nth(MAX_FAILURE_MESSAGE) {
        Some((cut, _)) => format!("{}\u{2026}", &text[..cut]),
        None => text.to_owned(),
    }
}
