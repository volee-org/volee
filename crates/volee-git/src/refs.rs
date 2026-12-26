//! What the tags say of the versions of a repository, and the branches of
//! `origin` of a commit.

use std::path::Path;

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
