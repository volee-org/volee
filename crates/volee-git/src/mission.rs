//! The branch of a mission (ADR 0050): made once with its worktree, then moved
//! forward by the workers, never by force and never with a merge commit.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::carry::{copy_new, folders, plain_file};
use crate::{Git, GitCli, GitError};

/// What moving a branch forward did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Advanced {
    /// The branch had the commit already.
    Already,
    /// The branch and its worktree moved.
    Moved {
        /// How many commits came in.
        commits: u32,
        /// The files that changed in the worktree.
        files: Vec<String>,
    },
}

/// Why a branch was not moved forward. Nothing was changed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AdvanceRefusal {
    /// The commit does not descend from the tip of the branch.
    #[error("the branch has commits this work does not")]
    Behind,
    /// The worktree is on another branch or on none.
    #[error("its worktree is not on it")]
    NotOnBranch,
    /// Something is under way in the worktree.
    #[error("{0} is under way in its worktree")]
    UnderWay(&'static str),
    /// Files that would change have changes nobody committed.
    #[error("not committed in its worktree: {}", .0.join(", "))]
    Uncommitted(Vec<String>),
    /// git refused, for a reason of its own.
    #[error("git refused: {0}")]
    Refused(String),
    /// A question to git failed.
    #[error(transparent)]
    Git(#[from] GitError),
}

/// What git leaves in the directory of a worktree while something goes on.
const UNDER_WAY: [(&str, &str); 7] = [
    ("rebase-merge", "a rebase"),
    ("rebase-apply", "a rebase"),
    ("MERGE_HEAD", "a merge"),
    ("CHERRY_PICK_HEAD", "a cherry-pick"),
    ("REVERT_HEAD", "a revert"),
    ("BISECT_LOG", "a bisect"),
    ("index.lock", "a git command"),
];

/// The names of a list separated by NUL.
pub(crate) fn names(stdout: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(stdout)
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

impl GitCli {
    /// Makes the branch `branch` at `start` and its worktree at `path`.
    ///
    /// # Errors
    ///
    /// When git refuses: the branch or the folder exists.
    pub fn add_worktree(
        &self,
        repo: &Path,
        path: &Path,
        branch: &str,
        start: &str,
    ) -> Result<(), GitError> {
        self.check_branch_name(repo, branch)?;
        self.write(repo)
            // Tracking `origin/main` would make `git push` go there.
            .args(["worktree", "add", "--quiet", "--no-track", "-b", branch])
            .arg("--")
            .arg(path)
            .arg(start)
            .stdout()?;
        Ok(())
    }

    /// Makes the worktree of the branch `branch`, which is there, at `path`.
    ///
    /// # Errors
    ///
    /// When git refuses: the folder exists, or the branch is checked out.
    pub fn check_out_worktree(
        &self,
        repo: &Path,
        path: &Path,
        branch: &str,
    ) -> Result<(), GitError> {
        self.check_branch_name(repo, branch)?;
        self.write(repo)
            .args(["worktree", "add", "--quiet", "--"])
            .arg(path)
            .arg(branch)
            .stdout()?;
        Ok(())
    }

    /// Where the work of a mission starts: the default branch of `origin`, or
    /// the local one when it has all of it. The name of the branch, and what to
    /// give git. `None` in a repository without a commit or a known branch.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn mission_start(
        &self,
        repo: &Path,
        base: Option<&str>,
    ) -> Result<Option<(String, String)>, GitError> {
        let Some(name) = base
            .map(str::to_owned)
            .map_or_else(|| self.default_branch(repo), |name| Ok(Some(name)))?
        else {
            return Ok(None);
        };
        let remote = format!("origin/{name}");
        let there = self.commit_of(repo, &format!("refs/remotes/{remote}"))?;
        let here = self.commit_of(repo, &format!("refs/heads/{name}"))?;
        Ok(match (here, there) {
            (Some(here), Some(there)) if !self.is_ancestor(repo, &there, &here)? => {
                Some((name, remote))
            }
            (Some(_), _) => Some((name.clone(), name)),
            (None, Some(_)) => Some((name, remote)),
            (None, None) => None,
        })
    }

    /// What is under way in `worktree`: a rebase, a merge, a git command, or
    /// changes staged for a commit.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn under_way(&self, worktree: &Path) -> Result<Option<&'static str>, GitError> {
        let dir = self
            .git(worktree)
            .args(["rev-parse", "--absolute-git-dir"])
            .run()?
            .success()?
            .text()?;
        let dir = PathBuf::from(dir.trim_end_matches('\n'));
        if let Some((_, what)) = UNDER_WAY.iter().find(|(name, _)| dir.join(name).exists()) {
            return Ok(Some(what));
        }
        let staged = self
            .git(worktree)
            .args(["diff", "--cached", "--quiet", "--no-ext-diff"])
            .run()?;
        match staged.code {
            Some(0) => Ok(None),
            Some(1) => Ok(Some("a commit")),
            _ => Err(staged.failure()),
        }
    }

    /// Moves `branch`, checked out in `worktree`, forward to `tip` with the
    /// files of the worktree. Changes nothing when it is not a fast-forward,
    /// when something is under way there, or when a file that would change has
    /// uncommitted changes or is ignored by git.
    ///
    /// # Errors
    ///
    /// The refusal.
    pub fn advance(
        &self,
        worktree: &Path,
        branch: &str,
        tip: &str,
    ) -> Result<Advanced, AdvanceRefusal> {
        if self.current_branch(worktree)?.as_deref() != Some(branch) {
            return Err(AdvanceRefusal::NotOnBranch);
        }
        if let Some(what) = self.under_way(worktree)? {
            return Err(AdvanceRefusal::UnderWay(what));
        }
        let from = self
            .commit_of(worktree, &format!("refs/heads/{branch}"))?
            .ok_or(AdvanceRefusal::NotOnBranch)?;
        if self.is_ancestor(worktree, tip, &from)? {
            return Ok(Advanced::Already);
        }
        if !self.is_ancestor(worktree, &from, tip)? {
            return Err(AdvanceRefusal::Behind);
        }
        let files = self.files_between(worktree, &from, tip)?;
        let dirty = self.uncommitted(worktree)?;
        let both: Vec<String> = files
            .iter()
            .filter(|file| dirty.contains(*file))
            .cloned()
            .collect();
        if !both.is_empty() {
            return Err(AdvanceRefusal::Uncommitted(both));
        }
        let commits = self.count_commits(worktree, tip, Some(&from))?;
        // git looks at all of it again under its own locks: a commit made since
        // makes this no fast-forward, an edit made since keeps its file.
        let merged = self
            .write(worktree)
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "merge",
                "--ff-only",
                "--quiet",
                "--no-overwrite-ignore",
                "--no-autostash",
                "--end-of-options",
            ])
            .arg(tip)
            .run()?;
        if merged.code == Some(0) {
            return Ok(Advanced::Moved { commits, files });
        }
        if self
            .commit_of(worktree, &format!("refs/heads/{branch}"))?
            .is_some_and(|now| now != from)
        {
            return Err(AdvanceRefusal::Behind);
        }
        let said = String::from_utf8_lossy(&merged.stderr).into_owned();
        let said = said.lines().filter(|line| !line.starts_with("hint:"));
        Err(AdvanceRefusal::Refused(
            said.map(str::trim).collect::<Vec<_>>().join(" "),
        ))
    }

    fn files_between(&self, dir: &Path, from: &str, to: &str) -> Result<Vec<String>, GitError> {
        let out = self
            .git(dir)
            .args([
                "diff",
                "--name-only",
                "-z",
                "--no-renames",
                "--no-ext-diff",
                "--no-relative",
                "--ignore-submodules=none",
                from,
                to,
                "--",
            ])
            .stdout()?;
        Ok(names(&out))
    }

    /// The commit `worktree` is at. `None` before the first one.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn head(&self, worktree: &Path) -> Result<Option<String>, GitError> {
        self.commit_of(worktree, "HEAD")
    }

    /// When the commit checked out in `worktree` was made, in milliseconds.
    ///
    /// # Errors
    ///
    /// When git does not answer, or nothing is committed there.
    pub fn last_commit_at(&self, worktree: &Path) -> Result<i64, GitError> {
        let said = self
            .git(worktree)
            .args(["log", "-1", "--format=%ct", "HEAD"])
            .stdout()?;
        let text = String::from_utf8_lossy(&said);
        let seconds = text.trim().parse::<i64>();
        seconds
            .map(|at| at * 1_000)
            .map_err(|_| GitError::UnknownRevision {
                revision: "HEAD".to_owned(),
            })
    }

    /// The files with changes nobody committed, and the untracked ones that
    /// are not ignored.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn uncommitted(&self, worktree: &Path) -> Result<BTreeSet<String>, GitError> {
        self.changed_since(worktree, "HEAD")
    }

    /// The files that differ from the commit `from` in `worktree`: committed
    /// since, not committed, or untracked and not ignored.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn changed_since(&self, worktree: &Path, from: &str) -> Result<BTreeSet<String>, GitError> {
        let changed = self
            .git(worktree)
            .args([
                "diff",
                "--name-only",
                "-z",
                "--no-renames",
                "--no-ext-diff",
                "--no-relative",
                "--ignore-submodules=none",
                from,
                "--",
            ])
            .stdout()?;
        let new = self
            .git(worktree)
            .args([
                "ls-files",
                "--others",
                "--exclude-standard",
                "--full-name",
                "-z",
            ])
            .stdout()?;
        Ok(names(&changed).into_iter().chain(names(&new)).collect())
    }

    /// A name for what each of `paths` holds now in `worktree`, in the same
    /// order: the name git gives its content (`git hash-object`), `link:` and
    /// where it points for a link, and nothing for a path that is not there.
    /// `None` when the files weigh more than `most` bytes together: nothing
    /// is read then. The paths are from the top of the worktree, as
    /// [`GitCli::uncommitted`] gives them. Nothing is written.
    ///
    /// # Errors
    ///
    /// When git does not answer, or a file cannot be read.
    pub fn content_names(
        &self,
        worktree: &Path,
        paths: &[String],
        most: u64,
    ) -> Result<Option<Vec<String>>, GitError> {
        let top = self
            .git(worktree)
            .args(["rev-parse", "--path-format=absolute", "--show-toplevel"])
            .stdout()?;
        let top = PathBuf::from(String::from_utf8_lossy(&top).trim_end());
        let mut named = vec![String::new(); paths.len()];
        let (mut files, mut weight) = (Vec::new(), 0_u64);
        for (at, path) in paths.iter().enumerate() {
            // A file that is gone, or a folder: it has no content to name.
            let Ok(found) = fs::symlink_metadata(top.join(path)) else {
                continue;
            };
            if found.file_type().is_symlink() {
                let to = fs::read_link(top.join(path)).unwrap_or_default();
                named[at] = format!("link:{}", to.display());
            } else if found.is_file() {
                weight = weight.saturating_add(found.len());
                files.push(at);
            }
        }
        if weight > most {
            return Ok(None);
        }
        if files.is_empty() {
            return Ok(Some(named));
        }
        let hashed = self
            .git(&top)
            .args(["hash-object", "--"])
            .args(files.iter().map(|at| paths[*at].as_str()))
            .stdout()?;
        let hashed = String::from_utf8_lossy(&hashed);
        let mut lines = hashed.lines();
        for at in files {
            // One line per file, in the order asked: one less is no answer.
            let Some(name) = lines.next().filter(|name| !name.is_empty()) else {
                return Err(GitError::UnexpectedOutput {
                    command: "git hash-object".to_owned(),
                    detail: "fewer names than files".to_owned(),
                });
            };
            name.clone_into(&mut named[at]);
        }
        Ok(Some(named))
    }

    /// Takes off the lock of the worktree at `path`.
    ///
    /// # Errors
    ///
    /// When git refuses.
    pub fn unlock_worktree(&self, repo: &Path, path: &Path) -> Result<(), GitError> {
        self.git(repo)
            .args(["worktree", "unlock", "--"])
            .arg(path)
            .stdout()
            .map(|_| ())
    }

    /// Whether `branch` has every commit of `worktree`.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn delivered(&self, worktree: &Path, branch: &str) -> Result<bool, GitError> {
        let Some(tip) = self.head(worktree)? else {
            return Ok(true);
        };
        let common = self.merge_base(worktree, &tip, &format!("refs/heads/{branch}"))?;
        Ok(common.as_ref() == Some(&tip))
    }

    /// The files a worker changed in `worktree` and that `branch` does not have
    /// from it: since the commit both have.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn undelivered(&self, worktree: &Path, branch: &str) -> Result<BTreeSet<String>, GitError> {
        let fork = self.merge_base(worktree, &format!("refs/heads/{branch}"), "HEAD")?;
        self.changed_since(worktree, fork.as_deref().unwrap_or("HEAD"))
    }

    /// Copies into `worktree` the files of the main checkout that git ignores
    /// and `.worktreeinclude` names, as Claude Code does for the worktrees it
    /// makes. Nothing that is there is replaced, and a file for production, a key
    /// or a certificate is never copied (ADR 0053). How many were copied, and the
    /// names of those that were refused.
    ///
    /// # Errors
    ///
    /// When git does not answer or a file cannot be copied.
    pub fn copy_included(
        &self,
        checkout: &Path,
        worktree: &Path,
    ) -> Result<(u32, Vec<String>), GitError> {
        if !checkout.join(".worktreeinclude").is_file() {
            return Ok((0, Vec::new()));
        }
        let left_out = |by: &str| {
            let listed = self
                .git(checkout)
                .args(["ls-files", "--others", "--ignored", by, "-z"])
                .stdout()?;
            Ok::<_, GitError>(names(&listed))
        };
        let wanted = left_out("--exclude-from=.worktreeinclude")?;
        if wanted.is_empty() {
            return Ok((0, Vec::new()));
        }
        // Asked once for all of them: one git for each took 15 s for 1000.
        let ignored: HashSet<String> = left_out("--exclude-standard")?.into_iter().collect();
        let (mut copied, mut refused) = (0, Vec::new());
        for name in wanted {
            let path = Path::new(&name);
            let (from, to) = (checkout.join(path), worktree.join(path));
            // Never a file git would show as new, nor over what is there, were it
            // a link to nothing.
            if fs::symlink_metadata(&to).is_ok() || !ignored.contains(&name) {
                continue;
            }
            if crate::carry::refused(&name).is_some() {
                refused.push(name);
                continue;
            }
            // Never through a link, on either side: a commit can make a folder
            // one, to anywhere.
            let copy = || {
                let inside = plain_file(checkout, path)? && folders(worktree, path)?;
                if inside {
                    copy_new(&from, &to)?;
                }
                Ok::<_, io::Error>(inside)
            };
            let done = copy().map_err(|source| GitError::Io {
                action: "copy",
                path: from.clone(),
                source,
            })?;
            copied += u32::from(done);
        }
        Ok((copied, refused))
    }
}
