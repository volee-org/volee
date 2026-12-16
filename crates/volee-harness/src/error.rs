//! Errors of the harness adapters.

use std::path::PathBuf;

use volee_core::harness::HarnessKind;

use crate::runner::RunError;
use crate::version::Version;

/// Why a harness operation failed.
#[derive(Debug, thiserror::Error)]
pub enum HarnessError {
    /// The harness program is not installed, or not on the `PATH`.
    #[error("`{}` was not found: is the harness installed and on the PATH?", program.display())]
    NotInstalled {
        /// The program volee tried to run.
        program: PathBuf,
    },
    /// The program could not run to completion.
    #[error(transparent)]
    Run(#[from] RunError),
    /// The program ran and reported a failure.
    #[error("`{command}` failed ({}): {message}", describe_exit(*.code))]
    CommandFailed {
        /// The command, without its free-text arguments.
        command: String,
        /// The exit code, or `None` when a signal ended the program.
        code: Option<i32>,
        /// What the program printed about the failure (stderr, or stdout
        /// when stderr is empty), trimmed and shortened.
        message: String,
    },
    /// The program succeeded but its output is not what volee expects.
    #[error("unexpected output from `{command}`")]
    UnexpectedOutput {
        /// The command.
        command: String,
        /// What was wrong with the output.
        #[source]
        source: ParseError,
    },
    /// The installed harness is too old for what volee needs.
    #[error("{harness} {found} is too old: volee needs {minimum} or newer for {needed_for}")]
    UnsupportedVersion {
        /// The harness.
        harness: HarnessKind,
        /// The installed version.
        found: Version,
        /// The oldest version volee supports.
        minimum: Version,
        /// The features that need the minimum version.
        needed_for: &'static str,
    },
}

/// Why the output of a harness command could not be understood.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    /// No `major.minor.patch` version in the output.
    #[error("no version number in {0:?}")]
    NoVersion(String),
    /// The session listing is not a JSON array.
    #[error("the session listing is not a JSON array")]
    Listing(#[source] serde_json::Error),
}

fn describe_exit(code: Option<i32>) -> String {
    code.map_or_else(
        || "ended by a signal".to_owned(),
        |code| format!("exit status {code}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_failures_name_the_command_and_the_status() {
        let error = HarnessError::CommandFailed {
            command: "claude agents".into(),
            code: Some(1),
            message: "boom".into(),
        };
        assert_eq!(
            error.to_string(),
            "`claude agents` failed (exit status 1): boom"
        );
        let killed = HarnessError::CommandFailed {
            command: "claude --version".into(),
            code: None,
            message: String::new(),
        };
        assert!(killed.to_string().contains("ended by a signal"));
    }

    #[test]
    fn version_errors_explain_the_minimum() {
        let error = HarnessError::UnsupportedVersion {
            harness: HarnessKind::ClaudeCode,
            found: Version::new(2, 1, 250),
            minimum: Version::new(2, 1, 300),
            needed_for: "the listing",
        };
        assert_eq!(
            error.to_string(),
            "claude-code 2.1.250 is too old: volee needs 2.1.300 or newer for the listing"
        );
    }
}
