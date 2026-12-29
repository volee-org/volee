//! The error type of this crate.

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

/// Why a git query or operation failed.
///
/// The variants that come from running git keep the command line, so a
/// person can run it again by hand to see what went wrong.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GitError {
    /// The git executable could not be started, for example because it is
    /// not installed or not on the `PATH`.
    #[error("could not run `{}`: {source}", .program.display())]
    Spawn {
        /// The program that could not be started.
        program: PathBuf,
        /// The operating system's reason.
        #[source]
        source: io::Error,
    },
    /// git ran and reported a failure.
    #[error("`{command}` failed with {}{}", exit_description(*.code), stderr_suffix(.stderr))]
    Failed {
        /// The command line, quoted for a POSIX shell.
        command: String,
        /// The exit code; `None` when git was stopped by a signal.
        code: Option<i32>,
        /// What git printed on its standard error, trimmed.
        stderr: String,
    },
    /// git did not finish in time and was stopped.
    #[error("`{command}` did not finish within {timeout:?} and was stopped")]
    TimedOut {
        /// The command line, quoted for a POSIX shell.
        command: String,
        /// The time it was given.
        timeout: Duration,
    },
    /// It was stopped, or never started, because volee is stopping ([`crate::Leash`]).
    #[error("`{command}` was not run to its end: volee is stopping")]
    Ended {
        /// The command line, quoted for a POSIX shell.
        command: String,
    },
    /// git printed something this crate does not understand.
    #[error("unexpected output from `{command}`: {detail}")]
    UnexpectedOutput {
        /// The command line, quoted for a POSIX shell.
        command: String,
        /// What was wrong with the output.
        detail: String,
    },
    /// The name cannot be used for a branch.
    #[error("`{name}` is not a valid branch name")]
    InvalidBranchName {
        /// The rejected name.
        name: String,
    },
    /// The revision names no commit in the repository.
    #[error("`{revision}` does not name a commit")]
    UnknownRevision {
        /// The revision, for example a base branch.
        revision: String,
    },
    /// A worktree was not removed, to protect the work in it (ADR 0006).
    #[error("refusing to remove `{}`: {reason}", .path.display())]
    RemovalRefused {
        /// The worktree.
        path: PathBuf,
        /// Why it stays.
        reason: RemovalRefusal,
    },
    /// A branch was not deleted. Nothing was changed.
    #[error("the branch `{branch}` is not deleted: {reason}")]
    BranchKept {
        /// The branch.
        branch: String,
        /// Why not.
        reason: String,
    },
    /// A branch was not merged: the checkout it would be merged in is not
    /// ready for it, or the merge did not go through. Nothing was changed.
    #[error("cannot merge `{branch}` in `{}`: {reason}", .checkout.display())]
    MergeRefused {
        /// The branch.
        branch: String,
        /// The checkout the merge was to be made in.
        checkout: PathBuf,
        /// Why not.
        reason: MergeRefusal,
    },
    /// A file system operation done around git failed.
    #[error("could not {action} `{}`: {source}", .path.display())]
    Io {
        /// What was being done, such as `resolve`.
        action: &'static str,
        /// The path it was done to.
        path: PathBuf,
        /// The operating system's reason.
        #[source]
        source: io::Error,
    },
}

impl GitError {
    /// The same without the command line, for a place too short for both: the reason is
    /// what whoever reads it needs.
    #[must_use]
    pub fn reason(&self) -> String {
        match self {
            Self::Failed { code, stderr, .. } => {
                let (code, stderr) = (exit_description(*code), stderr_suffix(stderr));
                format!("git failed with {code}{stderr}")
            }
            Self::TimedOut { timeout, .. } => {
                format!("git did not finish within {timeout:?} and was stopped")
            }
            Self::UnexpectedOutput { detail, .. } => {
                format!("unexpected output from git: {detail}")
            }
            other => other.to_string(),
        }
    }
}

/// Why [`Git::merge`](crate::Git::merge) did not merge a branch.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MergeRefusal {
    /// The branch is not at the commit that was agreed to.
    Moved {
        /// The commit it points to now.
        now: String,
    },
    /// git could not make the merge, nor put the checkout back as it was.
    Unfinished {
        /// What git said.
        detail: String,
    },
    /// The checkout does not have the base branch checked out.
    NotOnBase {
        /// The base branch the merge goes into.
        base: String,
        /// What is checked out instead; `None` when `HEAD` is detached.
        checked_out: Option<String>,
    },
    /// The checkout has changes to tracked files that are not committed.
    UncommittedChanges {
        /// How many tracked files changed.
        changed: usize,
    },
    /// Both sides changed the same place. The merge was abandoned and the
    /// checkout is as it was.
    Conflict {
        /// The files in conflict, at least one, fit to be shown.
        files: Vec<String>,
        /// What git said.
        detail: String,
    },
    /// git could not make the merge for another reason, such as an untracked
    /// file in the way. The merge was abandoned and the checkout is as it was.
    Abandoned {
        /// What git said.
        detail: String,
    },
}

/// The first files, and how many more there are.
fn in_words(files: &[String]) -> String {
    const SAID: usize = 3;
    let said = files.iter().take(SAID).cloned().collect::<Vec<_>>();
    match files.len().saturating_sub(SAID) {
        0 => said.join(", "),
        1 => format!("{} and 1 more file", said.join(", ")),
        more => format!("{} and {more} more files", said.join(", ")),
    }
}

impl fmt::Display for MergeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Moved { now } => write!(
                f,
                "the branch moved to {} since it was read: read it again",
                now.get(..7).unwrap_or(now)
            ),
            Self::Unfinished { detail } => write!(
                f,
                "git could not make the merge and left it unfinished there: `git merge --abort` \
                 ends it ({detail})"
            ),
            Self::NotOnBase {
                base,
                checked_out: Some(branch),
            } => write!(
                f,
                "it has `{branch}` checked out, not `{base}`: check `{base}` out there first"
            ),
            Self::NotOnBase {
                base,
                checked_out: None,
            } => write!(f, "its HEAD is detached: check `{base}` out there first"),
            Self::UncommittedChanges { changed } => write!(
                f,
                "it has uncommitted changes ({changed} file{}): commit or stash them first",
                if *changed == 1 { "" } else { "s" }
            ),
            Self::Conflict { files, detail } => write!(
                f,
                "a conflict in {}, the checkout is as it was ({detail})",
                in_words(files)
            ),
            Self::Abandoned { detail } => write!(
                f,
                "git could not make the merge and it was abandoned, the checkout is as it was \
                 ({detail})"
            ),
        }
    }
}

/// Why [`Git::remove_worktree`](crate::Git::remove_worktree) keeps a
/// worktree.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum RemovalRefusal {
    /// The path is not a worktree of the repository.
    NotAWorktree,
    /// It is the main checkout of the repository, which is never removed.
    MainCheckout,
    /// The worktree is locked with `git worktree lock`.
    Locked {
        /// The reason given when it was locked; empty when none was.
        reason: String,
    },
    /// git considers the worktree prunable, typically because its directory
    /// is gone: `git worktree prune` forgets it, removing cannot.
    Prunable {
        /// git's explanation.
        reason: String,
    },
    /// The worktree has changes that are not committed.
    UncommittedChanges {
        /// Changed tracked files, conflicts included.
        changed: usize,
        /// Untracked files and directories that are not ignored.
        untracked: usize,
    },
    /// `HEAD` is detached on a commit that no local branch contains: removing
    /// the worktree could lose it.
    UnreachableCommits {
        /// The detached commit.
        head: String,
    },
}

impl fmt::Display for RemovalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAWorktree => f.write_str("it is not a worktree of this repository"),
            Self::MainCheckout => f.write_str("it is the main checkout of the repository"),
            Self::Locked { reason } if reason.is_empty() => f.write_str("it is locked"),
            Self::Locked { reason } => write!(f, "it is locked: {reason}"),
            Self::Prunable { reason } => write!(f, "git would prune it ({reason})"),
            Self::UncommittedChanges { changed, untracked } => write!(
                f,
                "it has uncommitted changes ({changed} changed, {untracked} untracked)"
            ),
            Self::UnreachableCommits { head } => write!(
                f,
                "HEAD is detached at {head}, which no local branch contains"
            ),
        }
    }
}

fn exit_description(code: Option<i32>) -> String {
    code.map_or_else(
        || "no exit code (stopped by a signal)".to_owned(),
        |code| format!("exit code {code}"),
    )
}

fn stderr_suffix(stderr: &str) -> String {
    if stderr.is_empty() {
        String::new()
    } else {
        format!(": {stderr}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_shows_the_command_the_code_and_stderr() {
        let error = GitError::Failed {
            command: "git -C /work worktree remove -- /work/wt".into(),
            code: Some(128),
            stderr: "fatal: '/work/wt' contains modified or untracked files".into(),
        };
        assert_eq!(
            error.to_string(),
            "`git -C /work worktree remove -- /work/wt` failed with exit code 128: \
             fatal: '/work/wt' contains modified or untracked files"
        );
    }

    #[test]
    fn a_silent_failure_has_no_dangling_colon() {
        let error = GitError::Failed {
            command: "git status".into(),
            code: None,
            stderr: String::new(),
        };
        assert_eq!(
            error.to_string(),
            "`git status` failed with no exit code (stopped by a signal)"
        );
    }

    #[test]
    fn a_timeout_says_how_long_git_was_given() {
        let error = GitError::TimedOut {
            command: "git merge --no-ff feat".into(),
            timeout: Duration::from_secs(300),
        };
        assert_eq!(
            error.to_string(),
            "`git merge --no-ff feat` did not finish within 300s and was stopped"
        );
    }

    #[test]
    fn refusals_say_why_the_worktree_stays() {
        let refused = |reason| GitError::RemovalRefused {
            path: "/work/wt".into(),
            reason,
        };
        let cases = [
            (
                RemovalRefusal::UncommittedChanges {
                    changed: 1,
                    untracked: 2,
                },
                "it has uncommitted changes (1 changed, 2 untracked)",
            ),
            (
                RemovalRefusal::Locked {
                    reason: String::new(),
                },
                "it is locked",
            ),
            (
                RemovalRefusal::Locked {
                    reason: "on a usb disk".into(),
                },
                "it is locked: on a usb disk",
            ),
            (
                RemovalRefusal::UnreachableCommits {
                    head: "6adc11f".into(),
                },
                "HEAD is detached at 6adc11f, which no local branch contains",
            ),
        ];
        for (reason, expected) in cases {
            assert_eq!(
                refused(reason).to_string(),
                format!("refusing to remove `/work/wt`: {expected}")
            );
        }
    }
}
