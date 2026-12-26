//! What the tags say of the versions of a repository, and the branches of
//! `origin` of a commit.

use std::collections::BTreeSet;
use std::path::Path;

use crate::mission::names;
use crate::{GitCli, GitError};

impl GitCli {
    /// The newest tags of the repository, the last made first, with when each was
    /// made in seconds since the Unix epoch: at most 50.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn newest_tags(&self, repo: &Path) -> Result<Vec<(String, i64)>, GitError> {
        let out = self
            .git(repo)
            .args([
                "for-each-ref",
                "--sort=-creatordate",
                "--count=50",
                "--format=%(creatordate:unix) %(refname:strip=2)",
                "refs/tags",
            ])
            .stdout()?;
        let text = String::from_utf8_lossy(&out);
        let tags = text.lines().filter_map(|line| {
            let (at, name) = line.split_once(' ')?;
            Some((name.to_owned(), at.parse().ok()?))
        });
        Ok(tags.collect())
    }

    /// Whether the tag `tag` holds the work of `branch` since the commit `start`:
    /// its commits, or its files as they are there, when they were squashed. A
    /// branch with no commit has no work that a tag could hold.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn tag_holds(
        &self,
        repo: &Path,
        tag: &str,
        branch: &str,
        start: &str,
    ) -> Result<bool, GitError> {
        let tag = self.commit_of(repo, &format!("refs/tags/{tag}"))?;
        let tip = self.commit_of(repo, &format!("refs/heads/{branch}"))?;
        let Some((tag, tip)) = tag.zip(tip).filter(|(_, tip)| tip != start) else {
            return Ok(false);
        };
        if self.is_ancestor(repo, &tip, &tag)? {
            return Ok(true);
        }
        let from = self.merge_base(repo, &tag, &tip)?;
        let differ = |one: &str, other: &str| {
            let git = self.git(repo).args(["diff", "--name-only", "-z"]);
            let out = git
                .args(["--no-renames", "--no-ext-diff", one, other, "--"])
                .stdout()?;
            Ok::<BTreeSet<String>, GitError>(names(&out).into_iter().collect())
        };
        let changed = differ(from.as_deref().unwrap_or(start), &tip)?;
        Ok(!changed.is_empty() && differ(&tip, &tag)?.is_disjoint(&changed))
    }

    /// Whether this repository has the remote `origin`.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn has_origin(&self, repo: &Path) -> Result<bool, GitError> {
        let remote = self.git(repo).args(["remote", "get-url", "origin"]);
        Ok(remote.run()?.code != Some(2))
    }

    /// Whether `origin` has the tag `tag`. Asks it, over the network. A
    /// repository with no `origin` has it nowhere else.
    ///
    /// # Errors
    ///
    /// When git or `origin` does not answer.
    pub fn tag_on_origin(&self, repo: &Path, tag: &str) -> Result<bool, GitError> {
        if !self.has_origin(repo)? {
            return Ok(false);
        }
        let out = self
            .git(repo)
            .args(["ls-remote", "--tags", "--end-of-options", "origin"])
            .arg(format!("refs/tags/{tag}"))
            .stdout()?;
        Ok(!out.is_empty())
    }

    /// A branch of a remote that has the commit `tip`, as this repository last
    /// heard of it.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn published_in(&self, repo: &Path, tip: &str) -> Result<Option<String>, GitError> {
        let out = self
            .git(repo)
            .args(["for-each-ref", "--format=%(refname:strip=2)", "--contains"])
            .arg(tip)
            .arg("refs/remotes")
            .stdout()?;
        let text = String::from_utf8_lossy(&out);
        // Only another name of one of them.
        let mut names = text.lines().filter(|name| !name.ends_with("/HEAD"));
        Ok(names.next().map(str::to_owned))
    }
}
