//! One question to git whose exit code is an answer too.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use crate::GitError;
use crate::cli::GitCli;
use crate::command::Runner;

/// What git says to `args` in `repo`: its exit code and its output, trimmed. Only for what
/// reads: it ends with the [`crate::Leash`] this thread is on.
///
/// # Errors
///
/// git could not start, did not answer in time, or was stopped with volee.
pub fn ask(repo: &Path, args: &[&str]) -> Result<(Option<i32>, String), GitError> {
    let said = Runner::git(PathBuf::from("git"), NonZeroUsize::MIN)
        .request(repo, GitCli::DEFAULT_TIMEOUT)
        .args(args)
        .run()?;
    let out = String::from_utf8_lossy(&said.stdout);
    Ok((said.code, out.trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::Leash;

    #[test]
    fn an_exit_code_is_an_answer_and_the_leash_ends_it() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path();
        assert_eq!(ask(repo, &["init", "-q"]).unwrap().0, Some(0));
        let args = ["rev-parse", "--verify", "--quiet", "refs/heads/gone"];
        assert_eq!(ask(repo, &args).unwrap(), (Some(1), String::new()));
        let leash = Arc::new(Leash::default());
        assert!(leash.pull());
        let ended = leash.hold(|| ask(repo, &args));
        assert!(matches!(ended, Err(GitError::Ended { .. })), "{ended:?}");
    }
}
