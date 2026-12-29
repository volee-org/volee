//! The tree of the files of a worktree as they are now, uncommitted changes
//! included, and the tree of a commit: what the proof of a check is tied to
//! (ADR 0079, 5.4).
//!
//! The agent's own index and its files are never touched: a copy of the index
//! is given to git as `GIT_INDEX_FILE`, every file that is not ignored is
//! added to that copy, and the tree is written from it. The only trace in the
//! repository is loose objects nothing refers to, which git prunes by itself.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{GitCli, GitError};

/// What a git directory holds while an operation is under way: the files are
/// then half somebody else's, and their tree says nothing.
const UNDER_WAY: [&str; 6] = [
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "BISECT_LOG",
    "rebase-merge",
    "rebase-apply",
];

/// The files of a worktree, as one tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesTree {
    /// The root of the worktree.
    pub root: PathBuf,
    /// The id of the tree of every file there that is not ignored.
    pub tree: String,
}

impl GitCli {
    /// The tree of the files of the worktree `dir` is in, as they are now.
    /// `scratch` is a file of the caller's that does not exist: the copy of
    /// the index lives there and is removed before this returns. `None`
    /// outside a worktree, and while a merge, a rebase, a cherry-pick, a
    /// revert or a bisect is under way.
    ///
    /// # Errors
    ///
    /// When git does not answer within `limit`, or fails.
    pub fn files_tree(
        &self,
        dir: &Path,
        scratch: &Path,
        limit: Duration,
    ) -> Result<Option<FilesTree>, GitError> {
        let found = self
            .runner_request(dir, limit)
            .args([
                "rev-parse",
                "--path-format=absolute",
                "--absolute-git-dir",
                "--git-path",
                "index",
                "--show-toplevel",
            ])
            .run()?;
        if found.code != Some(0) {
            return Ok(None);
        }
        let text = found.text()?;
        let mut lines = text.lines().map(PathBuf::from);
        let (Some(git_dir), Some(index), Some(root)) = (lines.next(), lines.next(), lines.next())
        else {
            return Ok(None);
        };
        if UNDER_WAY.iter().any(|name| git_dir.join(name).exists()) {
            return Ok(None);
        }
        if index.is_file() {
            fs::copy(&index, scratch).map_err(|source| GitError::Io {
                action: "copy the index",
                path: scratch.to_owned(),
                source,
            })?;
        }
        let written = self.tree_from(&root, scratch, limit);
        let _ = fs::remove_file(scratch);
        let mut lock = scratch.as_os_str().to_owned();
        lock.push(".lock");
        let _ = fs::remove_file(lock);
        Ok(Some(FilesTree {
            root,
            tree: written?,
        }))
    }

    fn tree_from(&self, root: &Path, index: &Path, limit: Duration) -> Result<String, GitError> {
        self.runner_request(root, limit)
            .env("GIT_INDEX_FILE", index)
            .args(["add", "--all", "--", "."])
            .stdout()?;
        self.runner_request(root, limit)
            .env("GIT_INDEX_FILE", index)
            .arg("write-tree")
            .run()?
            .success()?
            .object_id()
    }

    /// The tree of the commit `revision` names; `None` when it names none.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn tree_of(&self, dir: &Path, revision: &str) -> Result<Option<String>, GitError> {
        let completed = self
            .git(dir)
            .args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
            .arg(format!("{revision}^{{tree}}"))
            .run()?;
        match completed.code {
            Some(0) => completed.object_id().map(Some),
            Some(1) => Ok(None),
            _ => Err(completed.failure()),
        }
    }

    /// How many files differ between two trees; `None` when one of them is
    /// not in the repository any more.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn files_that_differ(
        &self,
        dir: &Path,
        one: &str,
        other: &str,
    ) -> Result<Option<usize>, GitError> {
        let hex = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit());
        if !hex(one) || !hex(other) {
            return Ok(None);
        }
        let completed = self
            .git(dir)
            .args(["diff-tree", "-r", "--no-renames", "--name-only", "-z"])
            .args([one, other])
            .run()?;
        if completed.code != Some(0) {
            return Ok(None);
        }
        Ok(Some(
            completed.stdout.iter().filter(|byte| **byte == 0).count(),
        ))
    }
}
