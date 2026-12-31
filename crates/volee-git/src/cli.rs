//! [`GitCli`]: the [`Git`] implementation that runs the `git` executable.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use volee_core::delivery::{Delivery, DiffStat, PushState};

use crate::command::{Completed, Request, Runner};
use crate::parse::{self, StatusSummary};
use crate::{
    BaseGuess, BaseSource, DeliveryQuery, DeliveryReport, Fingerprint, Git, GitError, Head,
    MergeRefusal, RemovalRefusal, RepoInfo, RepoSlug, WorktreeInfo,
};

/// How many times [`Git::delivery`] reads the evidence before it accepts a
/// read during which the branch moved. A branch rarely moves twice within
/// one read; an agent that commits in a tight loop gets its latest read.
const SNAPSHOT_ATTEMPTS: usize = 3;

/// Diff options that keep the output the same whatever the person's
/// configuration says: no colors, no external diff program, paths from the
/// top of the worktree, and the usual `a/` and `b/` prefixes.
const STABLE_DIFF: [&str; 5] = [
    "--no-color",
    "--no-ext-diff",
    "--no-relative",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// Answers [`Git`] queries by running the `git` executable.
///
/// Every command runs as `git -C <dir> --no-optional-locks ...`, with
/// standard input closed, `LC_ALL=C`, prompts disabled
/// (`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`,
/// `SSH_ASKPASS_REQUIRE=never`, and ssh in batch mode for fetches and
/// checkouts unless the person chose their own ssh command), and without the
/// environment variables that would tie git to another repository
/// (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`...). Only porcelain and
/// plumbing formats are parsed. The person's git configuration applies, so
/// the answers match what they see, except where it would change the
/// evidence (untracked files are always looked for) or the format of a diff.
///
/// Queries, writes and fetches have their own timeouts. A command that
/// overruns its timeout is stopped with everything it started: SIGTERM
/// first, so git can clean up, then SIGKILL. At most
/// [`max_concurrent`](GitCli::max_concurrent) commands run at the same time
/// across all the threads that share one `GitCli`; one that takes long then
/// counts for its own repository only.
///
/// # Example
///
/// ```
/// use std::time::Duration;
///
/// use volee_git::GitCli;
///
/// let git = GitCli::with_program("/usr/bin/git").timeout(Duration::from_secs(10));
/// ```
#[derive(Debug)]
pub struct GitCli {
    runner: Runner,
    timeout: Duration,
    write_timeout: Duration,
}

impl GitCli {
    /// How long a query may run before it is stopped, unless set with
    /// [`GitCli::timeout`].
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

    /// How long creating or removing a worktree may run before it is
    /// stopped, unless set with [`GitCli::write_timeout`]. A checkout can be
    /// slow: large repositories, Git LFS filters, hooks.
    pub const DEFAULT_WRITE_TIMEOUT: Duration = Duration::from_secs(600);

    /// How many commands may run at the same time, unless set with
    /// [`GitCli::max_concurrent`].
    pub const DEFAULT_MAX_CONCURRENT: NonZeroUsize = NonZeroUsize::new(4).expect("4 is not zero");

    /// Runs `git` from the `PATH`.
    pub fn new() -> Self {
        Self::with_program("git")
    }

    /// Runs the given git executable.
    pub fn with_program(program: impl Into<PathBuf>) -> Self {
        Self {
            runner: Runner::git(program.into(), Self::DEFAULT_MAX_CONCURRENT),
            timeout: Self::DEFAULT_TIMEOUT,
            write_timeout: Self::DEFAULT_WRITE_TIMEOUT,
        }
    }

    /// Sets an environment variable for every git command. It wins over the
    /// variables `GitCli` sets or removes itself.
    ///
    /// Tests use it to keep git away from the person's configuration, for
    /// example with `GIT_CONFIG_GLOBAL=/dev/null` and a temporary `HOME`.
    #[must_use]
    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.runner.set_env(key.into(), value.into());
        self
    }

    /// Sets how long a query may run before it is stopped.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets how long creating or removing a worktree may run before it is
    /// stopped.
    #[must_use]
    pub fn write_timeout(mut self, timeout: Duration) -> Self {
        self.write_timeout = timeout;
        self
    }

    /// Sets how many git commands may run at the same time. Callers beyond
    /// the limit wait for a running command to finish.
    #[must_use]
    pub fn max_concurrent(mut self, limit: NonZeroUsize) -> Self {
        self.runner.set_max_concurrent(limit);
        self
    }

    /// A query in `dir`.
    pub(crate) fn git<'a>(&'a self, dir: &'a Path) -> Request<'a> {
        self.runner.request(dir, self.timeout)
    }

    /// A command in `dir` with a time limit of its own.
    pub(crate) fn runner_request<'a>(&'a self, dir: &'a Path, limit: Duration) -> Request<'a> {
        self.runner.request(dir, limit)
    }

    /// A command in `dir` that writes to the repository.
    pub(crate) fn write<'a>(&'a self, dir: &'a Path) -> Request<'a> {
        self.runner.request(dir, self.write_timeout)
    }

    /// The commit `revision` names, or `None` when it names none.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn commit_of(&self, dir: &Path, revision: &str) -> Result<Option<String>, GitError> {
        let completed = self
            .git(dir)
            .args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
            .arg(format!("{revision}^{{commit}}"))
            .run()?;
        match completed.code {
            Some(0) => completed.object_id().map(Some),
            Some(1) => Ok(None),
            _ => Err(completed.failure()),
        }
    }

    /// Whether `name` is a branch of the repository: local, or on `origin`.
    fn branch_exists(&self, dir: &Path, name: &str) -> Result<bool, GitError> {
        // A revision such as `main~3` or `HEAD^` is not a branch, although
        // rev-parse resolves it behind `refs/heads/`.
        if name.is_empty() || name.contains(['~', '^', ':', '@', ' ']) || name.contains("..") {
            return Ok(false);
        }
        Ok(self
            .commit_of(dir, &format!("refs/heads/{name}"))?
            .or(self.commit_of(dir, &format!("refs/remotes/origin/{name}"))?)
            .is_some())
    }

    /// A git setting of `branch`, such as `merge`; `None` when unset.
    fn branch_setting(
        &self,
        dir: &Path,
        branch: &str,
        key: &str,
    ) -> Result<Option<String>, GitError> {
        let completed = self
            .git(dir)
            .args(["config", "--get", &format!("branch.{branch}.{key}")])
            .run()?;
        match completed.code {
            Some(0) => Ok(Some(completed.text()?.trim().to_owned()).filter(|v| !v.is_empty())),
            Some(1) => Ok(None),
            _ => Err(completed.failure()),
        }
    }

    /// The branch `branch` tracks, when it is another branch of the
    /// repository (a branch that tracks its own copy on the remote says
    /// nothing about where it came from).
    fn upstream_base(&self, dir: &Path, branch: &str) -> Result<Option<String>, GitError> {
        let Some(merge) = self.branch_setting(dir, branch, "merge")? else {
            return Ok(None);
        };
        let Some(name) = merge.strip_prefix("refs/heads/") else {
            return Ok(None);
        };
        if name == branch || !self.branch_exists(dir, name)? {
            return Ok(None);
        }
        Ok(Some(name.to_owned()))
    }

    /// The reflog entry that created `branch`: the commit it was created at
    /// and what it was created from. `None` without one (expired, fetched).
    fn creation(&self, dir: &Path, branch: &str) -> Result<Option<(String, String)>, GitError> {
        let completed = self
            .git(dir)
            .args([
                "reflog",
                "show",
                "--format=%H %gs",
                &format!("refs/heads/{branch}"),
            ])
            .run()?;
        if completed.code != Some(0) {
            return Ok(None);
        }
        let text = completed.text()?;
        // Newest first: the creation is the last line.
        Ok(text.lines().rev().find_map(|line| {
            let (commit, subject) = line.trim().split_once(' ')?;
            let from = subject.strip_prefix("branch: Created from ")?;
            Some((commit.to_owned(), from.trim().to_owned()))
        }))
    }

    /// The branch the reflog of `branch` says it was created from, when
    /// that is a branch of the repository (not `HEAD`, not a commit).
    fn reflog_base(&self, dir: &Path, branch: &str) -> Result<Option<String>, GitError> {
        let Some((_, from)) = self.creation(dir, branch)? else {
            return Ok(None);
        };
        let name = from.strip_prefix("origin/").unwrap_or(&from);
        if name == branch || name == "HEAD" || !self.branch_exists(dir, name)? {
            return Ok(None);
        }
        Ok(Some(name.to_owned()))
    }

    /// The branch of the main checkout, when the commit `branch` was created
    /// at is part of it.
    fn main_checkout_base(&self, dir: &Path, branch: &str) -> Result<Option<String>, GitError> {
        let Some(info) = self.repo_info(dir)? else {
            return Ok(None);
        };
        let completed = self
            .git(&info.main_checkout)
            .args(["symbolic-ref", "--quiet", "--short", "HEAD"])
            .run()?;
        // Code 1: a detached `HEAD`, or a bare repository without one.
        if completed.code != Some(0) {
            return Ok(None);
        }
        let name = completed.text()?.trim().to_owned();
        if name == branch {
            return Ok(None);
        }
        let Some(head) = self.commit_of(dir, &format!("refs/heads/{name}"))? else {
            return Ok(None);
        };
        let Some((fork, _)) = self.creation(dir, branch)? else {
            return Ok(None);
        };
        Ok(self.is_ancestor(dir, &fork, &head)?.then_some(name))
    }

    /// Whether git leaves `path`, relative to `dir`, out of the repository:
    /// ignored and not tracked.
    pub fn is_ignored(&self, dir: &Path, path: &Path) -> Result<bool, GitError> {
        let completed = self
            .git(dir)
            .args(["check-ignore", "--quiet", "--"])
            .arg(path)
            .run()?;
        match completed.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(completed.failure()),
        }
    }

    /// The branch `origin/HEAD` names, when there is a remote that says.
    pub fn remote_default(&self, dir: &Path) -> Result<Option<String>, GitError> {
        let origin_head = self
            .git(dir)
            .args(["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"])
            .run()?;
        match origin_head.code {
            Some(0) => Ok(origin_head
                .text()?
                .trim()
                .strip_prefix("refs/remotes/origin/")
                .map(str::to_owned)),
            Some(1) => Ok(None),
            _ => Err(origin_head.failure()),
        }
    }

    /// Of `commits`, those no other of them contains.
    fn independent(&self, dir: &Path, commits: &[String]) -> Result<Vec<String>, GitError> {
        if commits.len() < 2 {
            return Ok(commits.to_vec());
        }
        let mut request = self.git(dir).args(["merge-base", "--independent"]);
        for commit in commits {
            request = request.arg(commit);
        }
        let text = request.run()?.success()?.text()?;
        Ok(text.lines().map(|line| line.trim().to_owned()).collect())
    }

    /// The local branch closest to `branch` (whose tip is `tip`), looking at
    /// the first [`NEAREST_CANDIDATES`] branches.
    fn nearest_branch(
        &self,
        dir: &Path,
        branch: &str,
        tip: &str,
        default: Option<&str>,
    ) -> Result<Option<String>, GitError> {
        let names = self
            .git(dir)
            .args(["for-each-ref", "--format=%(refname:short)", "refs/heads"])
            .run()?
            .success()?
            .text()?;
        let mut candidates: Vec<&str> = names
            .lines()
            .map(str::trim)
            .filter(|n| !n.is_empty() && *n != branch)
            .collect();
        // The default branch is always looked at, however many there are.
        candidates.sort_by_key(|name| (default != Some(*name), *name));
        candidates.truncate(NEAREST_CANDIDATES);
        let mut heads = Vec::new();
        for name in candidates {
            if let Some(head) = self.commit_of(dir, &format!("refs/heads/{name}"))? {
                heads.push((name, head));
            }
        }
        let commits: Vec<String> = heads.iter().map(|(_, head)| head.clone()).collect();
        let unmerged = self.independent(dir, &commits)?;
        let mut best: Option<((u32, bool, u32), String)> = None;
        for (name, candidate) in heads {
            // Merged into another candidate: finished work, not a base. The
            // default branch may be contained by another long-lived branch.
            if default != Some(name) && !unmerged.contains(&candidate) {
                continue;
            }
            if self.merge_base(dir, &candidate, tip)?.is_none() {
                continue;
            }
            let ahead = self.count_commits(dir, tip, Some(&candidate))?;
            let behind = self.count_commits(dir, &candidate, Some(tip))?;
            // A branch that contains this one (nothing of ours missing from
            // it, and more besides) is a descendant, never a base.
            if ahead == 0 && behind > 0 {
                continue;
            }
            let key = (ahead, default != Some(name), behind);
            if best.as_ref().is_none_or(|(known, _)| key < *known) {
                best = Some((key, name.to_owned()));
            }
        }
        Ok(best.map(|(_, name)| name))
    }

    /// The branch to compare with: `origin/<base>` when it exists, `<base>`
    /// otherwise.
    fn resolve_base(&self, dir: &Path, base: &str) -> Result<Base, GitError> {
        if !base.is_empty() {
            let remote = format!("origin/{base}");
            if let Some(commit) = self.commit_of(dir, &format!("refs/remotes/{remote}"))? {
                return Ok(Base {
                    name: remote,
                    commit,
                });
            }
            if let Some(commit) = self.commit_of(dir, base)? {
                return Ok(Base {
                    name: base.to_owned(),
                    commit,
                });
            }
        }
        Err(GitError::UnknownRevision {
            revision: base.to_owned(),
        })
    }

    /// The best common ancestor of two commits; `None` for unrelated
    /// histories.
    pub(crate) fn merge_base(
        &self,
        dir: &Path,
        one: &str,
        two: &str,
    ) -> Result<Option<String>, GitError> {
        let completed = self.git(dir).args(["merge-base", one, two]).run()?;
        match completed.code {
            Some(0) => completed.object_id().map(Some),
            Some(1) => Ok(None),
            _ => Err(completed.failure()),
        }
    }

    /// Whether `ancestor` is `descendant` or one of its ancestors.
    pub(crate) fn is_ancestor(
        &self,
        dir: &Path,
        ancestor: &str,
        descendant: &str,
    ) -> Result<bool, GitError> {
        let completed = self
            .git(dir)
            .args(["merge-base", "--is-ancestor", ancestor, descendant])
            .run()?;
        match completed.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(completed.failure()),
        }
    }

    /// Commits reachable from `tip` and not from `exclude`.
    /// Commits of `tip` that `base` does not have, left out when `base`
    /// already has the same change as a patch (`git cherry`).
    fn unique_commits(&self, dir: &Path, base: &str, tip: &str) -> Result<u32, GitError> {
        let output = self
            .git(dir)
            .args(["cherry", base, tip])
            .run()?
            .success()?
            .text()?;
        let unique = output.lines().filter(|line| line.starts_with('+')).count();
        Ok(u32::try_from(unique).unwrap_or(u32::MAX))
    }

    pub(crate) fn count_commits(
        &self,
        dir: &Path,
        tip: &str,
        exclude: Option<&str>,
    ) -> Result<u32, GitError> {
        let mut request = self.git(dir).args(["rev-list", "--count", tip]);
        if let Some(exclude) = exclude {
            request = request.arg(format!("^{exclude}"));
        }
        request.parse(|stdout| parse::parse_count(&String::from_utf8_lossy(stdout)))
    }

    /// What a working tree has checked out and what it changes. Untracked
    /// files are always looked for, whatever `status.showUntrackedFiles`
    /// says, and changes inside submodules count, whatever
    /// `diff.ignoreSubmodules` says.
    fn status(&self, dir: &Path) -> Result<StatusSummary, GitError> {
        self.git(dir)
            .args([
                "status",
                "--porcelain=v2",
                "--branch",
                "--no-ahead-behind",
                "--untracked-files=normal",
                "--ignore-submodules=none",
                "-z",
            ])
            .parse(|stdout| Ok(parse::parse_status_porcelain_v2(stdout)))
    }

    /// The files an unfinished merge of `dir` leaves in conflict, none when git
    /// does not say. A name is somebody's: it is shown on one line.
    fn in_conflict(&self, dir: &Path) -> Vec<String> {
        let args = ["diff", "--name-only", "--diff-filter=U", "-z"];
        let Ok(listed) = self.git(dir).args(args).run().and_then(Completed::success) else {
            return Vec::new();
        };
        let names = listed.stdout.split(|byte| *byte == 0);
        names
            .filter(|name| !name.is_empty())
            .map(|name| String::from_utf8_lossy(name).replace(char::is_control, "?"))
            .collect()
    }

    /// The size of the changes from `from` to `to`, or to the working tree
    /// when `to` is `None`.
    fn shortstat(&self, dir: &Path, from: &str, to: Option<&str>) -> Result<DiffStat, GitError> {
        self.git(dir)
            .args(["diff", "--shortstat"])
            .args(STABLE_DIFF)
            .arg(from)
            .args(to)
            .arg("--")
            .parse(|stdout| parse::parse_shortstat(&String::from_utf8_lossy(stdout)))
    }

    /// The empty tree, to diff against when there is no merge base: before
    /// the first commit, or for unrelated histories. Asking git keeps it
    /// right for SHA-256 repositories.
    fn empty_tree(&self, dir: &Path) -> Result<String, GitError> {
        self.git(dir)
            .args(["hash-object", "-t", "tree", "/dev/null"])
            .run()?
            .success()?
            .object_id()
    }

    /// What the agent's branch changes against its merge base: the working
    /// tree when the branch is checked out, so uncommitted changes count, and
    /// its tip otherwise.
    fn branch_diff(
        &self,
        dir: &Path,
        tip: Option<&str>,
        merge_base: Option<&str>,
        on_branch: bool,
    ) -> Result<DiffStat, GitError> {
        if tip.is_none() && !on_branch {
            return Ok(DiffStat::default());
        }
        let from = match merge_base {
            Some(commit) => commit.to_owned(),
            None => self.empty_tree(dir)?,
        };
        let to = if on_branch { None } else { tip };
        self.shortstat(dir, &from, to)
    }

    /// The push state of `branch` at `tip`, and the remote-tracking branch
    /// it was compared with: its upstream when that is a remote-tracking
    /// branch, otherwise `origin/<branch>`, for a branch pushed without
    /// `-u`.
    fn push_state(
        &self,
        dir: &Path,
        branch: &str,
        tip: &str,
    ) -> Result<(PushState, Option<String>), GitError> {
        let configured = self
            .git(dir)
            .args(["for-each-ref", "--format=%(upstream)"])
            .arg(format!("refs/heads/{branch}"))
            .run()?
            .success()?
            .text()?;
        let candidates = parse::remote_upstream(&configured)
            .into_iter()
            .chain([format!("refs/remotes/origin/{branch}")]);
        for reference in candidates {
            if let Some(remote) = self.commit_of(dir, &reference)? {
                let ahead = self.count_commits(dir, tip, Some(&remote))?;
                return Ok((
                    parse::push_state(ahead),
                    Some(parse::remote_branch_name(&reference)),
                ));
            }
        }
        Ok((PushState::NoUpstream, None))
    }

    /// The checked-out branch, `None` when `HEAD` is detached.
    ///
    /// # Errors
    ///
    /// When git does not answer.
    pub fn current_branch(&self, dir: &Path) -> Result<Option<String>, GitError> {
        let completed = self
            .git(dir)
            .args(["symbolic-ref", "--quiet", "HEAD"])
            .run()?;
        match completed.code {
            Some(0) => Ok(Some(parse::branch_name(&completed.text()?))),
            Some(1) => Ok(None),
            _ => Err(completed.failure()),
        }
    }

    /// The main checkout of a repository seen from one of its linked
    /// worktrees.
    fn main_checkout_of_linked(&self, dir: &Path, common_dir: &Path) -> Result<PathBuf, GitError> {
        if let Some(checkout) = parse::checkout_of_git_dir(common_dir) {
            return Ok(checkout);
        }
        // A submodule records its working tree in `core.worktree`, relative
        // to its git directory.
        let completed = self
            .git(dir)
            .args(["config", "--get", "core.worktree"])
            .run()?;
        match completed.code {
            Some(0) => {
                let checkout = common_dir.join(completed.parse(parse::parse_path_line)?);
                Ok(fs::canonicalize(&checkout).unwrap_or(checkout))
            }
            // A bare repository: like `git worktree list`, name the
            // repository itself.
            Some(1) => Ok(common_dir.to_path_buf()),
            _ => Err(completed.failure()),
        }
    }

    pub(crate) fn check_branch_name(&self, repo: &Path, branch: &str) -> Result<(), GitError> {
        let invalid = || GitError::InvalidBranchName {
            name: branch.to_owned(),
        };
        // git refuses these too, but a leading dash reaches `git branch` as
        // an option and fails with a usage message instead of a reason.
        if branch.is_empty() || branch.starts_with('-') || branch == "HEAD" {
            return Err(invalid());
        }
        let completed = self
            .git(repo)
            .arg("check-ref-format")
            .arg(format!("refs/heads/{branch}"))
            .run()?;
        match completed.code {
            Some(0) => Ok(()),
            Some(1) => Err(invalid()),
            _ => Err(completed.failure()),
        }
    }

    /// Why the worktree at `path` must stay, if it must.
    fn removal_refusal(
        &self,
        repo: &Path,
        path: &Path,
    ) -> Result<Option<RemovalRefusal>, GitError> {
        let worktrees = self.worktrees(repo)?;
        let Some((position, worktree)) = worktrees
            .iter()
            .enumerate()
            .find(|(_, worktree)| same_path(&worktree.path, path))
        else {
            return Ok(Some(RemovalRefusal::NotAWorktree));
        };
        if position == 0 {
            return Ok(Some(RemovalRefusal::MainCheckout));
        }
        if let Some(reason) = &worktree.locked {
            return Ok(Some(RemovalRefusal::Locked {
                reason: reason.clone(),
            }));
        }
        if let Some(reason) = &worktree.prunable {
            return Ok(Some(RemovalRefusal::Prunable {
                reason: reason.clone(),
            }));
        }
        let status = self.status(path)?;
        if status.is_dirty() {
            return Ok(Some(RemovalRefusal::UncommittedChanges {
                changed: status.changed,
                untracked: status.untracked,
            }));
        }
        if let (true, Some(head)) = (worktree.detached, &worktree.head) {
            // The worktree's own `HEAD` and reflog go with it: a detached
            // commit is lost unless a branch here keeps it. What `origin` had at
            // the last fetch may be gone from there, and a tag moves.
            let keeper = self
                .git(repo)
                .args([
                    "for-each-ref",
                    "--count=1",
                    "--format=%(refname)",
                    "--contains",
                ])
                .arg(head)
                .arg("refs/heads/")
                .run()?
                .success()?
                .text()?;
            if keeper.is_empty() {
                return Ok(Some(RemovalRefusal::UnreachableCommits {
                    head: head.clone(),
                }));
            }
        }
        Ok(None)
    }

    /// Reads the delivery evidence once: see [`Git::delivery`].
    fn read_delivery(
        &self,
        worktree: &Path,
        query: &DeliveryQuery<'_>,
    ) -> Result<DeliveryReport, GitError> {
        let status = self.status(worktree)?;
        let on_branch = status.branch.as_deref() == Some(query.branch);
        let tip = self.commit_of(worktree, &format!("refs/heads/{}", query.branch))?;
        let previous = match query.unmerged_tip {
            Some(revision) => self.commit_of(worktree, revision)?,
            None => None,
        };
        let base = if tip.is_some() || previous.is_some() {
            Some(self.resolve_base(worktree, query.base)?)
        } else {
            None
        };
        let (behind, unique_commits) = match (&tip, &base) {
            (Some(tip), Some(base)) => (
                self.count_commits(worktree, &base.commit, Some(tip))?,
                self.unique_commits(worktree, &base.commit, tip)?,
            ),
            _ => (0, 0),
        };
        let (commits, merge_base) = match (&tip, &base) {
            (Some(tip), Some(base)) => (
                self.count_commits(worktree, tip, Some(&base.commit))?,
                self.merge_base(worktree, &base.commit, tip)?,
            ),
            _ => (0, None),
        };
        let diff = self.branch_diff(worktree, tip.as_deref(), merge_base.as_deref(), on_branch)?;
        let (push, upstream) = match &tip {
            Some(tip) => self.push_state(worktree, query.branch, tip)?,
            None => (PushState::NoUpstream, None),
        };
        // The memory that proves a merge: the tip while it has commits of
        // its own, the previous one otherwise.
        let unmerged_tip = if commits > 0 {
            tip.clone()
        } else {
            query.unmerged_tip.map(str::to_owned)
        };
        let merged_into_base = match (commits, &previous, &base) {
            (0, Some(previous), Some(base)) => {
                self.is_ancestor(worktree, previous, &base.commit)?
            }
            _ => false,
        };
        // A repository without any remote: nowhere to push, no forge.
        let no_remote = self
            .git(worktree)
            .arg("remote")
            .run()?
            .success()?
            .text()?
            .trim()
            .is_empty();
        Ok(DeliveryReport {
            delivery: Delivery {
                commits,
                dirty: status.is_dirty(),
                diff,
                push: if no_remote { PushState::NoRemote } else { push },
                merged_into_base,
                tip,
                unmerged_tip,
                ..Delivery::default()
            },
            head: Head {
                branch: status.branch,
                commit: status.oid,
            },
            on_branch,
            base: base.map(|base| base.name),
            upstream,
            behind,
            unique_commits,
        })
    }

    /// Whether `branch` held still while `report` was read: it still points
    /// at the tip the report used, and when it is checked out, `HEAD` (as the
    /// status of the tree saw it) was that tip. Otherwise a commit landed in
    /// between, and the report mixes two moments.
    fn held_still(
        &self,
        worktree: &Path,
        branch: &str,
        report: &DeliveryReport,
    ) -> Result<bool, GitError> {
        if report.on_branch && report.head.commit != report.delivery.tip {
            return Ok(false);
        }
        let now = self.commit_of(worktree, &format!("refs/heads/{branch}"))?;
        Ok(now == report.delivery.tip)
    }
}

impl Default for GitCli {
    fn default() -> Self {
        Self::new()
    }
}

impl Git for GitCli {
    // The methods of `GitCli` itself have the same names, and come first.
    fn uncommitted(&self, worktree: &Path) -> Result<BTreeSet<String>, GitError> {
        GitCli::uncommitted(self, worktree)
    }

    fn undelivered(&self, worktree: &Path, branch: &str) -> Result<BTreeSet<String>, GitError> {
        GitCli::undelivered(self, worktree, branch)
    }

    fn repo_info(&self, dir: &Path) -> Result<Option<RepoInfo>, GitError> {
        let probe = self
            .git(dir)
            .args([
                "rev-parse",
                "--path-format=absolute",
                "--is-inside-work-tree",
                "--git-dir",
                "--git-common-dir",
            ])
            .run()?;
        if probe.code != Some(0) {
            return if parse::reports_no_repository(&probe.stderr) {
                Ok(None)
            } else {
                Err(probe.failure())
            };
        }
        let (inside, git_dir, common_dir) = probe.parse(parse::parse_repository_probe)?;
        if !inside {
            // A bare repository or a `.git` directory: no working tree.
            return Ok(None);
        }
        let top_level = self
            .git(dir)
            .args(["rev-parse", "--show-toplevel"])
            .parse(parse::parse_path_line)?;
        let is_linked_worktree = git_dir != common_dir;
        // Outside linked worktrees, the top level is the main checkout, even
        // for a submodule or a repository whose git directory lives
        // elsewhere.
        let main_checkout = if is_linked_worktree {
            self.main_checkout_of_linked(dir, &common_dir)?
        } else {
            top_level.clone()
        };
        Ok(Some(RepoInfo {
            name: parse::repository_name(&main_checkout),
            branch: self.current_branch(dir)?,
            head: self.commit_of(dir, "HEAD")?,
            top_level,
            main_checkout,
            is_linked_worktree,
        }))
    }

    fn worktrees(&self, repo: &Path) -> Result<Vec<WorktreeInfo>, GitError> {
        self.git(repo)
            .args(["worktree", "list", "--porcelain", "-z"])
            .parse(parse::parse_worktree_porcelain)
    }

    fn default_branch(&self, repo: &Path) -> Result<Option<String>, GitError> {
        if let Some(branch) = self.remote_default(repo)? {
            return Ok(Some(branch));
        }
        let references = self
            .git(repo)
            .args([
                "for-each-ref",
                "--format=%(refname)",
                "refs/heads/main",
                "refs/heads/master",
                "refs/heads/develop",
            ])
            .run()?
            .success()?
            .text()?;
        Ok(parse::pick_default_branch(&references))
    }

    fn remove_worktree(&self, repo: &Path, path: &Path) -> Result<(), GitError> {
        let path = absolute(repo, path)?;
        if let Some(reason) = self.removal_refusal(repo, &path)? {
            return Err(GitError::RemovalRefused { path, reason });
        }
        // Never `--force` (ADR 0006). git checks again that the worktree is
        // clean; make that check see untracked files whatever the
        // configuration says.
        self.write(repo)
            .args([
                "-c",
                "status.showUntrackedFiles=normal",
                "worktree",
                "remove",
                "--",
            ])
            .arg(&path)
            .stdout()?;
        Ok(())
    }

    fn branch_tip(&self, repo: &Path, branch: &str) -> Result<Option<String>, GitError> {
        self.commit_of(repo, &format!("refs/heads/{branch}"))
    }

    fn branch_created_at(&self, repo: &Path, branch: &str) -> Result<Option<i64>, GitError> {
        let completed = self
            .git(repo)
            .args([
                "reflog",
                "show",
                "--date=unix",
                "--format=%gd %gs",
                &format!("refs/heads/{branch}"),
            ])
            .run()?;
        if completed.code != Some(0) {
            return Ok(None);
        }
        let text = completed.text()?;
        // `refs/heads/x@{1798081609} branch: Created from ...`
        let mut created = text.lines().filter_map(|line| {
            let (when, _) = line.split_once(" branch: Created from ")?;
            let seconds = when.rsplit_once("@{")?.1.strip_suffix('}')?;
            seconds.parse::<i64>().ok()
        });
        Ok(created.next().filter(|_| created.next().is_none()))
    }

    fn worktree_created_at(&self, path: &Path) -> Result<Option<i64>, GitError> {
        let log = self
            .git(path)
            .args(["rev-parse", "--git-path", "logs/HEAD"])
            .run()?
            .success()?
            .text()?;
        let Ok(text) = fs::read_to_string(path.join(log.trim())) else {
            return Ok(None);
        };
        // `<old> <new> <name> <email> <seconds> <zone>\t<message>`: the first
        // line of a new worktree comes from no commit.
        let first = text.lines().next().unwrap_or_default();
        let who = first.split('\t').next().unwrap_or_default();
        let from_nothing = who
            .split(' ')
            .next()
            .is_some_and(|old| old.len() >= 40 && old.bytes().all(|b| b == b'0'));
        Ok(who
            .rsplit(' ')
            .nth(1)
            .filter(|_| from_nothing)
            .and_then(|seconds| seconds.parse().ok()))
    }

    fn delete_branch(&self, repo: &Path, branch: &str, tip: &str) -> Result<(), GitError> {
        self.check_branch_name(repo, branch)?;
        let kept = |reason: String| GitError::BranchKept {
            branch: branch.to_owned(),
            reason,
        };
        // An empty or short id would make git check nothing, or something else.
        if !matches!(tip.len(), 40 | 64) || !tip.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(kept(format!("`{tip}` is not a full commit id")));
        }
        if let Some(worktree) = self
            .worktrees(repo)?
            .into_iter()
            .find(|worktree| worktree.branch.as_deref() == Some(branch))
        {
            return Err(kept(format!(
                "it is checked out in {}",
                worktree.path.display()
            )));
        }
        match self.branch_tip(repo, branch)? {
            Some(now) if now == tip => {}
            Some(now) => return Err(kept(format!("it moved to {now}"))),
            None => return Err(kept("it is gone".to_owned())),
        }
        // git compares the old value again under its lock.
        self.write(repo)
            .args(["update-ref", "-d", &format!("refs/heads/{branch}"), tip])
            .stdout()?;
        Ok(())
    }

    fn delivery(
        &self,
        worktree: &Path,
        query: &DeliveryQuery<'_>,
    ) -> Result<DeliveryReport, GitError> {
        // Evidence takes several git commands. A commit that lands while
        // they run would mix the tree before it with the branch after it, a
        // state that never existed: read again until the branch held still.
        let mut report = self.read_delivery(worktree, query)?;
        for _ in 1..SNAPSHOT_ATTEMPTS {
            if self.held_still(worktree, query.branch, &report)? {
                break;
            }
            tracing::debug!(
                branch = query.branch,
                "the branch moved while it was read; reading again"
            );
            report = self.read_delivery(worktree, query)?;
        }
        Ok(report)
    }

    fn merge(&self, repo: &Path, branch: &str, tip: &str, base: &str) -> Result<String, GitError> {
        self.check_branch_name(repo, branch)?;
        let info = self
            .repo_info(repo)?
            .ok_or_else(|| GitError::UnknownRevision {
                revision: branch.to_owned(),
            })?;
        let checkout = info.main_checkout;
        let refused = |reason| GitError::MergeRefused {
            branch: branch.to_owned(),
            checkout: checkout.clone(),
            reason,
        };
        let now = self
            .commit_of(&checkout, &format!("refs/heads/{branch}"))?
            .ok_or_else(|| GitError::UnknownRevision {
                revision: branch.to_owned(),
            })?;
        if now != tip {
            return Err(refused(MergeRefusal::Moved { now }));
        }
        let status = self.status(&checkout)?;
        if status.branch.as_deref() != Some(base) {
            return Err(refused(MergeRefusal::NotOnBase {
                base: base.to_owned(),
                checked_out: status.branch,
            }));
        }
        if status.changed > 0 {
            return Err(refused(MergeRefusal::UncommittedChanges {
                changed: status.changed,
            }));
        }
        let merged = self
            .write(&checkout)
            .args(["merge", "--no-ff", "--no-edit", "--quiet", "--message"])
            .arg(format!("Merge branch '{branch}'"))
            .arg("--end-of-options")
            .arg(tip)
            .run()
            .and_then(Completed::success);
        if let Err(error) = merged {
            // Leave the checkout as it was: an unfinished merge is not the
            // person's to clean up. The files in conflict are only known before.
            let files = self.in_conflict(&checkout);
            let _ = self.write(&checkout).args(["merge", "--abort"]).run();
            let detail = match &error {
                GitError::Failed { stderr, .. } if !stderr.is_empty() => {
                    stderr.lines().next().unwrap_or_default().to_owned()
                }
                other => other.to_string(),
            };
            let reason = if self.commit_of(&checkout, "MERGE_HEAD")?.is_some() {
                MergeRefusal::Unfinished { detail }
            } else if !files.is_empty() {
                MergeRefusal::Conflict { files, detail }
            } else {
                MergeRefusal::Abandoned { detail }
            };
            return Err(refused(reason));
        }
        self.commit_of(&checkout, "HEAD")?
            .ok_or_else(|| GitError::UnknownRevision {
                revision: "HEAD".to_owned(),
            })
    }

    fn base_of(
        &self,
        repo: &Path,
        branch: Option<&str>,
        configured: Option<&str>,
    ) -> Result<Option<BaseGuess>, GitError> {
        if let Some(base) = configured.filter(|base| !base.is_empty()) {
            return Ok((branch != Some(base)).then(|| guess(base.to_owned(), BaseSource::Config)));
        }
        let remote = self.remote_default(repo)?;
        let default = self.default_branch(repo)?;
        let fallback = || {
            default
                .clone()
                .filter(|default| branch != Some(default))
                .map(|default| {
                    let source = if remote.as_ref() == Some(&default) {
                        BaseSource::RemoteDefault
                    } else {
                        BaseSource::Guess
                    };
                    guess(default, source)
                })
        };
        let Some(branch) = branch else {
            return Ok(fallback());
        };
        let Some(tip) = self.commit_of(repo, &format!("refs/heads/{branch}"))? else {
            return Ok(fallback());
        };
        if let Some(base) = self.upstream_base(repo, branch)? {
            return Ok(Some(guess(base, BaseSource::Upstream)));
        }
        if let Some(base) = self.reflog_base(repo, branch)? {
            return Ok(Some(guess(base, BaseSource::Reflog)));
        }
        if default.as_deref() == Some(branch) {
            // The default branch is what the others are made from.
            return Ok(None);
        }
        if let Some(base) = self.main_checkout_base(repo, branch)? {
            return Ok(Some(guess(base, BaseSource::MainCheckout)));
        }
        if let Some(remote) = remote {
            return Ok(Some(guess(remote, BaseSource::RemoteDefault)));
        }
        // All of it is in the default branch: it landed there, or has
        // nothing of its own yet. The nearest branch would be a sibling.
        if let Some(default) = default.as_deref()
            && let Some(head) = self.commit_of(repo, &format!("refs/heads/{default}"))?
            && self.count_commits(repo, &tip, Some(&head))? == 0
        {
            return Ok(Some(guess(default.to_owned(), BaseSource::Guess)));
        }
        let nearest = self.nearest_branch(repo, branch, &tip, default.as_deref())?;
        Ok(nearest
            .or(default)
            .map(|base| guess(base, BaseSource::Guess)))
    }

    fn fingerprint(&self, dir: &Path) -> Result<Option<Fingerprint>, GitError> {
        match self.status(dir) {
            Ok(status) => Ok(Some(Fingerprint {
                dirty: status.is_dirty(),
                branch: status.branch,
                head: status.oid,
            })),
            Err(GitError::Failed { stderr, .. })
                if parse::reports_no_repository(stderr.as_bytes()) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn origin(&self, repo: &Path) -> Result<Option<RepoSlug>, GitError> {
        let completed = self.git(repo).args(["remote", "get-url", "origin"]).run()?;
        match completed.code {
            Some(0) => Ok(RepoSlug::from_remote_url(&String::from_utf8_lossy(
                &completed.stdout,
            ))),
            // "No such remote".
            Some(2) => Ok(None),
            _ => Err(completed.failure()),
        }
    }
}

/// How many local branches [`GitCli::base_of`] compares a branch with at most.
const NEAREST_CANDIDATES: usize = 40;

fn guess(branch: String, source: BaseSource) -> BaseGuess {
    BaseGuess { branch, source }
}

/// A base branch, resolved to a commit.
#[derive(Debug)]
struct Base {
    /// `origin/<base>` or `<base>`.
    name: String,
    /// The commit it points to.
    commit: String,
}

/// `path` relative to `repo`, made absolute without touching the file
/// system, so git and this process agree on what it names.
fn absolute(repo: &Path, path: &Path) -> Result<PathBuf, GitError> {
    let joined = repo.join(path);
    std::path::absolute(&joined).map_err(|source| GitError::Io {
        action: "resolve",
        path: joined,
        source,
    })
}

/// Whether `listed`, a worktree path as git prints it (with symbolic links
/// resolved), is `path`.
fn same_path(listed: &Path, path: &Path) -> bool {
    listed == path || fs::canonicalize(path).is_ok_and(|resolved| resolved == listed)
}
