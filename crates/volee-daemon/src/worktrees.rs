//! The list of the worktrees (ADR 0049): shown as soon as git names them,
//! completed row by row, kept from one reading to the next.
//!
//! What is slow is not git but the forge, a second or more for each call. So
//! a row is read in two steps: what git says of it, for every row, then what
//! the pull requests of its repository add, read in one call. The list is
//! what a screen shows. It never lets a worktree go: [`crate::acts::tidy`]
//! reads the one it removes again, whole, and nothing from here.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use volee_core::delivery::{PrState, PullRequest};
use volee_git::{BranchHead, Forge, Git, GitError, PullRequests, RepoSlug, WorktreeInfo};
use volee_mux::programs::Occupants;
use volee_proto::act::{ListWorktrees, TidyWorktree, WorktreeList, WorktreeRow};

use crate::acts::{self, Facts, Merged};
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;

/// How many worktrees are read at once. git itself runs at most
/// [`volee_git::GitCli::DEFAULT_MAX_CONCURRENT`] commands at a time.
const AT_ONCE: usize = 8;

/// How many repositories are asked for their worktrees at once.
const LISTED_AT_ONCE: usize = 4;

/// How many rows of one repository the forge completes at once.
const COMPLETED_AT_ONCE: usize = 2;

/// How long what the forge said serves the readings of a screen: they follow
/// the agents, which move often, and a forge counts its calls.
const PULLS_SERVE: Duration = Duration::from_secs(30);

/// How long after a reading the next one starts, for the same reason.
const REST: Duration = Duration::from_secs(2);

/// Why a row nothing was read of yet stays.
const UNREAD: &str = "it is still being read";

/// Why a row whose proof may come from the forge stays meanwhile.
const NO_PROOF_YET: &str = "no proof yet that its work landed, its pull requests are being read";

/// Why only the person says that a worktree goes when its work landed.
const NOT_NOTED: &str = "volee did not note that it made this worktree";

/// The rows, and the commit each was last read whole at.
#[derive(Debug, Default)]
struct Table {
    list: WorktreeList,
    whole: HashMap<PathBuf, Option<String>>,
}

impl Table {
    /// A reading of these repositories starts: what is there is old.
    fn begin(&mut self, roots: &[Repository<'_>]) {
        let rows = &mut self.list.rows;
        rows.retain(|row| roots.iter().any(|repo| repo.root == row.repo));
        for row in rows {
            row.unread = true;
        }
        self.list.errors.clear();
        self.list.silent.clear();
    }

    /// git did not answer in time in this repository.
    fn is_silent(&mut self, root: &Path) {
        let silent = &mut self.list.silent;
        if !silent.iter().any(|known| known == root) {
            silent.push(root.to_owned());
        }
    }

    /// The worktrees git names in the repository, each with its commit. One
    /// that did not move keeps what was said of it; one that is gone leaves.
    fn listed(&mut self, repo: &Path, rows: Vec<(WorktreeRow, Option<String>)>) {
        let (mut old, mut others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.list.rows)
            .into_iter()
            .partition(|row| row.repo == repo);
        let rows = rows.into_iter().map(|(row, head)| {
            let same = old.iter().position(|old| {
                old.path == row.path
                    && old.branch == row.branch
                    && old.agents == row.agents
                    && old.mission == row.mission
            });
            match same {
                Some(at) if self.whole.get(&row.path) == Some(&head) => old.swap_remove(at),
                _ => {
                    self.whole.remove(&row.path);
                    row
                }
            }
        });
        // The repositories are in the order of their paths.
        let at = others.partition_point(|row| row.repo.as_path() < repo);
        others.splice(at..at, rows.collect::<Vec<_>>());
        self.list.rows = others;
    }

    /// What git said of a row, before the forge. What an earlier reading said
    /// of it whole stays on screen while git says the same.
    fn half(&mut self, row: WorktreeRow) {
        let whole = self.whole.contains_key(&row.path);
        if let Some(old) = self.row(&row.path)
            && !(whole && old.dirty == row.dirty && old.ahead == row.ahead)
        {
            *old = row;
        }
    }

    /// A row read to its end. One that left meanwhile does not come back.
    fn whole(&mut self, row: WorktreeRow, head: Option<String>) {
        let path = row.path.clone();
        if let Some(old) = self.row(&path) {
            *old = row;
            self.whole.insert(path, head);
        }
    }

    fn row(&mut self, path: &Path) -> Option<&mut WorktreeRow> {
        self.list.rows.iter_mut().find(|row| row.path == path)
    }
}

/// Whether a reading runs.
#[derive(Debug, Default)]
struct Work {
    running: bool,
    /// Something moved since it started: another one follows.
    again: bool,
    /// When the last one ended.
    ended: Option<Instant>,
}

/// The list a screen is shown, and the one reading that completes it.
#[derive(Debug, Default)]
pub(crate) struct Board {
    table: Mutex<Table>,
    work: Mutex<Work>,
    pulls: Mutex<HashMap<PathBuf, (Instant, Arc<Pulls>)>>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    // Values that are never left half-written.
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Board {
    /// The worktree was removed: its row leaves now.
    pub(crate) fn forget(&self, path: &Path) {
        lock(&self.table).list.rows.retain(|row| row.path != path);
    }

    /// Whether the caller has to start a reading.
    fn start(&self, again: bool) -> bool {
        let mut work = lock(&self.work);
        if work.running {
            work.again |= again;
            return false;
        }
        work.running = again || work.ended.is_none();
        work.running
    }

    /// Ends a reading. Whether another one follows.
    fn end(&self) -> bool {
        let mut work = lock(&self.work);
        work.ended = Some(Instant::now());
        work.running = std::mem::take(&mut work.again);
        work.running
    }

    pub(crate) fn known(&self) -> WorktreeList {
        // Asked first: a reading that ends in between is asked about again.
        let reading = lock(&self.work).running;
        WorktreeList {
            reading,
            ..lock(&self.table).list.clone()
        }
    }

    /// What the forge says of `repo`, asked again when it is old.
    fn pulls(&self, repo: &Path) -> Arc<Pulls> {
        let mut kept = lock(&self.pulls);
        kept.retain(|_, (at, _)| at.elapsed() < PULLS_SERVE);
        let entry = kept.entry(repo.to_owned());
        let (_, pulls) = entry.or_insert_with(|| (Instant::now(), Arc::new(Pulls::all())));
        Arc::clone(pulls)
    }
}

/// `worktrees.list`.
pub(crate) async fn list(
    shared: &Arc<Shared>,
    params: ListWorktrees,
) -> Result<WorktreeList, DaemonError> {
    if params.names {
        let facts = acts::facts(shared).await?;
        let git = crate::support::git(shared)?;
        let programs = shared.programs;
        return blocking(move || names(git.as_ref(), &facts, programs)).await;
    }
    if !params.now {
        return read(shared, None).await;
    }
    acts::services(shared)?;
    let git = crate::support::git(shared)?;
    if shared.worktrees.start(params.again) {
        tokio::spawn(follow(Arc::clone(shared), git));
    }
    Ok(shared.worktrees.known())
}

/// Reads everything into the board, and again while something moves.
async fn follow(shared: Arc<Shared>, git: Arc<dyn Git>) {
    loop {
        let ended = lock(&shared.worktrees.work).ended;
        if let Some(ended) = ended {
            tokio::time::sleep(REST.saturating_sub(ended.elapsed())).await;
        }
        let read = match acts::facts(&shared).await {
            Ok(facts) => {
                let (shared, git) = (Arc::clone(&shared), Arc::clone(&git));
                blocking(move || {
                    let reading = Reading {
                        git: git.as_ref(),
                        forge: shared.forge_client.as_deref(),
                        facts: &facts,
                        only: None,
                        pulls: &|repo| shared.worktrees.pulls(repo),
                        occupants: Some(Occupants::new(shared.programs)),
                        machine: Occupants::new(shared.programs),
                    };
                    reading.run(&shared.worktrees.table);
                })
                .await
            }
            Err(error) => Err(error),
        };
        if let Err(error) = read {
            tracing::warn!(%error, "the worktrees could not be read");
            lock(&shared.worktrees.table).list.errors = vec![error.to_string()];
        }
        if !shared.worktrees.end() {
            return;
        }
    }
}

/// Every worktree, or only one, read whole and now: nothing kept is used.
pub(crate) async fn read(
    shared: &Arc<Shared>,
    only: Option<TidyWorktree>,
) -> Result<WorktreeList, DaemonError> {
    let mut facts = acts::facts(shared).await?;
    let git = crate::support::git(shared)?;
    let forge = shared.forge_client.clone();
    let programs = shared.programs;
    blocking(move || {
        if let Some(only) = &only {
            facts.repos.retain(|root, _| acts::same(root, &only.repo));
        }
        let only = only.as_ref().map(|only| only.path.as_path());
        rows_with(git.as_ref(), forge.as_deref(), &facts, only, programs)
    })
    .await
}

/// The worktrees git lists, with nothing read of them: a command that is given
/// one by its name finds it here, and only that one is then read.
fn names(git: &dyn Git, facts: &Facts, machine: volee_mux::programs::ReadMachine) -> WorktreeList {
    let table = Mutex::new(Table::default());
    let reading = Reading {
        git,
        forge: None,
        facts,
        only: None,
        pulls: &|_| Arc::default(),
        occupants: None,
        machine: Occupants::new(machine),
    };
    reading.list_all(&table);
    table
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .list
}

/// The worktrees of every repository, or only the one at `only`, as git and
/// the forge say now, on a machine where nothing runs.
#[cfg(test)]
pub(crate) fn worktree_rows(
    git: &dyn Git,
    forge: Option<&dyn Forge>,
    facts: &Facts,
    only: Option<&Path>,
) -> WorktreeList {
    rows_with(git, forge, facts, only, || Ok(Vec::new()))
}

/// The same, with the programs read by `machine`: only to tell whether a lock
/// is left, not what works in the worktrees.
fn rows_with(
    git: &dyn Git,
    forge: Option<&dyn Forge>,
    facts: &Facts,
    only: Option<&Path>,
    machine: volee_mux::programs::ReadMachine,
) -> WorktreeList {
    let table = Mutex::new(Table::default());
    let one = only.is_some();
    let pulls = Mutex::new(HashMap::<PathBuf, Arc<Pulls>>::new());
    Reading {
        git,
        forge,
        facts,
        only,
        pulls: &|repo| {
            let new = || Arc::new(if one { Pulls::one() } else { Pulls::all() });
            Arc::clone(lock(&pulls).entry(repo.to_owned()).or_insert_with(new))
        },
        occupants: None,
        machine: Occupants::new(machine),
    }
    .run(&table);
    table
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .list
}

/// What the forge says of one repository, each thing asked when it is needed
/// and once.
#[derive(Debug, Default)]
struct Pulls {
    /// `None` when it cannot be listed; an error answers for every branch.
    listed: OnceLock<Result<Option<PullRequests>, ()>>,
    /// The branches the list says nothing of, at their commit.
    asked: Mutex<HashMap<(String, String), Option<PullRequest>>>,
    merged: OnceLock<Merged>,
}

impl Pulls {
    /// For a whole repository: its pull requests are listed in one call.
    fn all() -> Self {
        Self::default()
    }

    /// For one worktree: only its branch is asked about.
    fn one() -> Self {
        Self {
            listed: OnceLock::from(Ok(None)),
            ..Self::default()
        }
    }

    fn listed(&self, forge: &dyn Forge, repo: &Path) -> &Result<Option<PullRequests>, ()> {
        self.listed.get_or_init(|| {
            forge.pull_requests(repo).map_err(|error| {
                tracing::debug!(%error, repo = %repo.display(), "no pull requests");
            })
        })
    }

    /// The branch's own pull request: opened from it, at its tip.
    fn of(&self, forge: &dyn Forge, repo: &Path, head: &BranchHead<'_>) -> Option<PullRequest> {
        // A forge that does not answer is not asked once for each branch.
        let listed = self.listed(forge, repo).as_ref().ok()?;
        if let Some(said) = listed.as_ref().and_then(|list| list.of(head)) {
            return said;
        }
        let key = (head.branch.to_owned(), head.tip.to_owned());
        if let Some(said) = lock(&self.asked).get(&key) {
            return said.clone();
        }
        let said = forge.pull_request(repo, head).ok()?;
        lock(&self.asked).insert(key, said.clone());
        said
    }
}

/// What the worktrees of one repository share.
struct Repository<'a> {
    root: &'a Path,
    name: String,
    configured: Option<&'a str>,
    /// What git lists, with the place of each: the main checkout is first.
    worktrees: OnceLock<Vec<WorktreeInfo>>,
    origin: OnceLock<Option<RepoSlug>>,
    /// git did not answer in time here: the other rows do not wait for it.
    stuck: AtomicBool,
}

impl Repository<'_> {
    fn worktrees(&self) -> &[WorktreeInfo] {
        self.worktrees.get().map_or(&[], Vec::as_slice)
    }
}

/// A row as git says it, which the forge completes.
struct Half {
    row: WorktreeRow,
    waits: Waits,
    head: Option<String>,
    locked: Option<String>,
}

/// What the proofs of the forge are looked for with.
struct Waits {
    tip: String,
    /// The base that can prove something.
    base: Option<String>,
    /// The branch it started from, when it is gone: the base of the row took
    /// its place, and proves nothing alone.
    gone: Option<String>,
}

/// One reading of the worktrees.
struct Reading<'a> {
    git: &'a dyn Git,
    forge: Option<&'a dyn Forge>,
    facts: &'a Facts,
    only: Option<&'a Path>,
    pulls: &'a (dyn Fn(&Path) -> Arc<Pulls> + Sync),
    /// The programs in them, looked at when it is some.
    occupants: Option<Occupants>,
    /// Whether the process that locked a worktree is gone.
    machine: Occupants,
}

impl Reading<'_> {
    /// The rows as git lists them.
    fn list_all(&self, into: &Mutex<Table>) -> Vec<Repository<'_>> {
        let repos = self.repositories();
        lock(into).begin(&repos);
        each(LISTED_AT_ONCE, &repos, |repo| self.list(repo, into));
        repos
    }

    fn run(&self, into: &Mutex<Table>) {
        let repos = self.list_all(into);
        let jobs: Vec<(usize, usize)> = repos
            .iter()
            .enumerate()
            .flat_map(|(at, repo)| {
                let shown = (0..repo.worktrees().len()).filter(|n| self.shows(repo, *n));
                shown.map(move |n| (at, n)).collect::<Vec<_>>()
            })
            .collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            // Each repository waits for the forge on its own: one that is slow
            // holds back neither git nor the others.
            let mut senders: Vec<Option<Sender<Half>>> = Vec::new();
            for (at, repo) in repos.iter().enumerate() {
                if !jobs.iter().any(|(of, n)| *of == at && *n > 0) {
                    senders.push(None);
                    continue;
                }
                let (sender, halves) = channel();
                senders.push(Some(sender));
                let halves = Arc::new(Mutex::new(halves));
                for _ in 0..COMPLETED_AT_ONCE {
                    let halves = Arc::clone(&halves);
                    scope.spawn(move || self.complete_all(repo, &halves, into));
                }
            }
            for _ in 0..AT_ONCE.min(jobs.len()) {
                let (senders, next, jobs, repos) = (senders.clone(), &next, &jobs, &repos);
                scope.spawn(move || {
                    while let Some((at, n)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                        self.by_git(&repos[*at], *n, senders[*at].as_ref(), into);
                    }
                });
            }
        });
    }

    /// The known repositories, each once.
    fn repositories(&self) -> Vec<Repository<'_>> {
        let mut repos: Vec<Repository<'_>> = Vec::new();
        for (root, configured) in &self.facts.repos {
            if repos.iter().any(|repo| acts::same(repo.root, root)) {
                continue;
            }
            repos.push(Repository {
                root,
                name: root
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                configured: configured.as_deref(),
                worktrees: OnceLock::new(),
                origin: OnceLock::new(),
                stuck: AtomicBool::new(false),
            });
        }
        repos
    }

    fn shows(&self, repo: &Repository<'_>, n: usize) -> bool {
        let worktree = &repo.worktrees()[n];
        !worktree.bare
            && self
                .only
                .is_none_or(|only| acts::same(only, &worktree.path))
            && worktree.path.is_dir()
    }

    /// The lock of `worktree`, unless Claude Code left it: the process it names
    /// is gone (ADR 0050).
    fn lock_of<'w>(&self, worktree: &'w WorktreeInfo) -> Option<&'w str> {
        let reason = worktree.locked.as_deref()?;
        let left = locked_by_claude(reason).is_some_and(|pid| self.machine.gone(pid));
        (!left).then_some(reason)
    }

    /// Why nothing is lost with a worktree on no branch: its commit is in the
    /// base here, or in the branch of a mission.
    fn held_detached(&self, root: &Path, base: Option<&str>, tip: &str) -> Option<String> {
        let missions = self.facts.bases.trees();
        let missions = missions.filter(|(_, tree)| tree.repo == root);
        base.into_iter()
            .chain(missions.map(|(_, tree)| tree.branch.as_str()))
            .find(|branch| acts::has_commit(root, branch, tip))
            .map(|branch| format!("its commit is in {branch}"))
    }

    /// Where the commit of a worktree on no branch was at the last fetch, when
    /// that is all that keeps it. No proof: the branch may be gone from `origin`,
    /// or pushed over, and the next fetch forgets it. The person looks.
    fn once_published(row: &WorktreeRow, locked: Option<&str>, tip: &str) -> Option<String> {
        let proven = WorktreeRow {
            delivered: Some(String::new()),
            ..row.clone()
        };
        if row.delivered.is_some() || proven.why_kept(locked, &[]).is_some() {
            return None;
        }
        let at = volee_git::GitCli::new().published_in(&row.repo, tip);
        let at = at.map_err(|error| tracing::debug!(%error, "cannot read the branches"));
        Some(format!("its commit was in {} at the last fetch", at.ok()??))
    }

    /// The rows of a repository, with what is known without reading them.
    fn list(&self, repo: &Repository<'_>, into: &Mutex<Table>) {
        let found = match self.git.worktrees(repo.root) {
            Ok(found) => found,
            Err(error) => {
                let mut table = lock(into);
                table.listed(repo.root, Vec::new());
                if matches!(error, GitError::TimedOut { .. }) {
                    table.is_silent(repo.root);
                }
                let error = format!("{}: {error}", repo.root.display());
                table.list.errors.push(error);
                return;
            }
        };
        let found = repo.worktrees.get_or_init(|| found);
        let rows = (0..found.len())
            .filter(|n| self.shows(repo, *n))
            .map(|n| {
                let worktree = &found[n];
                let mut row = self.bare_row(repo, n);
                let sure = row.main
                    || !row.agents.is_empty()
                    || row.branch.is_none()
                    || self.lock_of(worktree).is_some();
                row.kept_because = if sure {
                    row.why_kept(self.lock_of(worktree), &[])
                } else {
                    Some(UNREAD.to_owned())
                };
                row.unread = true;
                (row, worktree.head.clone())
            })
            .collect();
        lock(into).listed(repo.root, rows);
    }

    fn bare_row(&self, repo: &Repository<'_>, n: usize) -> WorktreeRow {
        let worktree = &repo.worktrees()[n];
        WorktreeRow {
            repo: repo.root.to_owned(),
            repo_name: repo.name.clone(),
            path: worktree.path.clone(),
            branch: worktree.branch.clone(),
            main: n == 0,
            agents: acts::agents_in(worktree, repo.worktrees(), self.facts),
            mission: acts::mission_of(self.facts, repo.root, &worktree.path),
            ..WorktreeRow::default()
        }
    }

    /// Reads what git says of one worktree, and hands it over when the forge
    /// may add to it.
    fn by_git(
        &self,
        repo: &Repository<'_>,
        n: usize,
        next: Option<&Sender<Half>>,
        into: &Mutex<Table>,
    ) {
        let worktree = &repo.worktrees()[n];
        // A row whose reading panics is a row that could not be read.
        let read = catch_unwind(AssertUnwindSafe(|| self.git_row(repo, n)))
            .unwrap_or_else(|_| Err("it could not be read".to_owned()));
        let (row, waits) = match read {
            Ok(read) => read,
            Err(why) => {
                let mut row = self.bare_row(repo, n);
                row.kept_because = row
                    .why_kept(self.lock_of(worktree), &[])
                    .filter(|_| row.main || !row.agents.is_empty())
                    .or_else(|| Some(format!("git could not read it: {why}")));
                let error = format!("{}: {why}", worktree.path.display());
                let mut table = lock(into);
                table.list.errors.push(error);
                if repo.stuck.load(Ordering::Relaxed) {
                    table.is_silent(repo.root);
                }
                drop(table);
                (row, None)
            }
        };
        match (waits, next) {
            (Some(waits), Some(next)) => {
                lock(into).half(row.clone());
                let half = Half {
                    row,
                    waits,
                    head: worktree.head.clone(),
                    locked: self.lock_of(worktree).map(str::to_owned),
                };
                if let Err(unsent) = next.send(half) {
                    // Nobody completes it: it stays unread, and stays.
                    tracing::warn!(path = %unsent.0.row.path.display(), "not completed");
                }
            }
            _ => lock(into).whole(row, worktree.head.clone()),
        }
    }

    /// The row as git says it; with what to look for, when the forge has
    /// something to add.
    fn git_row(
        &self,
        repo: &Repository<'_>,
        n: usize,
    ) -> Result<(WorktreeRow, Option<Waits>), String> {
        if repo.stuck.load(Ordering::Relaxed) {
            return Err("git did not answer in time in this repository".to_owned());
        }
        let failed = |error: &GitError| {
            if matches!(error, GitError::TimedOut { .. }) {
                repo.stuck.store(true, Ordering::Relaxed);
            }
            error.to_string()
        };
        let worktree = &repo.worktrees()[n];
        let branch = worktree.branch.as_deref();
        let known = self.facts.bases.still_there(repo.root, branch);
        let base = known.base.or(repo.configured);
        let compared = volee_git::base_and_comparison(self.git, repo.root, branch, base);
        let (found, compare) = match compared {
            Err(error @ GitError::TimedOut { .. }) => return Err(failed(&error)),
            other => other.unwrap_or_default(),
        };
        let guessed = found
            .as_ref()
            .is_some_and(|found| found.source == volee_git::BaseSource::Guess);
        let mut row = self.bare_row(repo, n);
        row.base_source = found.as_ref().map(|found| found.source.label().to_owned());
        row.base = found.map(|found| found.branch);
        let mut tip = worktree.head.clone();
        if let (Some(branch), Some(base)) = (branch, &compare) {
            let query = volee_git::DeliveryQuery {
                branch,
                base,
                unmerged_tip: None,
            };
            // Without it nobody knows what is uncommitted: it stays.
            let report = self
                .git
                .delivery(&worktree.path, &query)
                .map_err(|error| failed(&error))?;
            row.ahead = report.delivery.commits;
            row.dirty = report.delivery.dirty;
            tip = report.delivery.tip.or(tip);
        }
        let mut under_way = None;
        if let (false, None, Some(tip)) = (row.main, branch, &tip) {
            let git = volee_git::GitCli::new();
            under_way = git
                .under_way(&worktree.path)
                .map_err(|error| failed(&error))?;
            let changed = git.uncommitted(&worktree.path);
            row.dirty = !changed.map_err(|error| failed(&error))?.is_empty();
            let base = acts::proving(row.base.as_deref(), guessed, tip, self.facts)
                .filter(|_| known.gone.is_none());
            row.delivered = self.held_detached(repo.root, base, tip);
        }
        let mut waits = None;
        if let (false, Some(tip), Some(_), Some(base)) = (row.main, tip, branch, &row.base) {
            // A guessed base proves nothing about delivery.
            let base = acts::proving(Some(base), guessed, &tip, self.facts)
                .filter(|_| known.gone.is_none())
                .map(str::to_owned);
            row.delivered = acts::delivery_proof(repo.root, base.as_deref(), &tip, None);
            waits = Some(Waits {
                tip,
                base,
                gone: known.gone.map(str::to_owned),
            });
        }
        self.judge(&mut row, self.lock_of(worktree));
        if let (false, None, Some(tip)) = (row.main, branch, &worktree.head)
            && let Some(why) = Self::once_published(&row, self.lock_of(worktree), tip)
        {
            row.kept_because = Some(why);
        }
        // In the middle of a rebase the commit it is at says nothing of the work.
        if let Some(what) = under_way {
            row.delivered = None;
            row.if_agreed = None;
            row.holds_ignored = false;
            row.kept_because = Some(format!("{what} is under way in it"));
        }
        if waits.is_some() {
            row.unread = true;
            // Only the proof is missing: nothing else keeps it.
            let proven = WorktreeRow {
                delivered: Some(String::new()),
                ..row.clone()
            };
            if row.delivered.is_none() && proven.why_kept(self.lock_of(worktree), &[]).is_none() {
                row.kept_because = Some(NO_PROOF_YET.to_owned());
            }
        }
        Ok((row, waits))
    }

    /// Whether the worktree stays, and why.
    fn judge(&self, row: &mut WorktreeRow, locked: Option<&str>) {
        row.kept_because = row.why_kept(locked, &[]);
        let landed = WorktreeRow {
            delivered: Some(String::new()),
            ..row.clone()
        };
        row.unproven_only = row.delivered.is_none()
            && row.if_agreed.is_none()
            && row.branch.is_some()
            && landed.why_kept(locked, &[]).is_none();
        // Read only for a worktree that could otherwise go.
        if row.kept_because.is_some() && row.if_agreed.is_none() {
            return;
        }
        let there = volee_git::sensitive::inspect(&row.path, None);
        let more = if let Some(lost) = there.lost_words() {
            // The person is asked about one thing at a time, and never to lose what
            // is not known.
            row.holds_ignored = row.if_agreed.is_none() && there.unknown().is_none();
            Some(lost)
        } else {
            self.occupants.as_ref().and_then(|who| who.of(&row.path))
        };
        if more.is_some() {
            row.kept_because = more;
            row.if_agreed = None;
        }
    }

    /// Completes the rows of a repository as git hands them over.
    fn complete_all(
        &self,
        repo: &Repository<'_>,
        halves: &Mutex<Receiver<Half>>,
        into: &Mutex<Table>,
    ) {
        let origin = repo
            .origin
            .get_or_init(|| self.git.origin(repo.root).ok().flatten());
        let pulls = (self.pulls)(repo.root);
        if let (Some(forge), Some(_)) = (self.forge, origin) {
            // Asked for now, while git reads the rows.
            let _ = pulls.listed(forge, repo.root);
        }
        loop {
            // The guard is dropped at the end of this line, so that the other
            // thread takes the next one.
            let Ok(half) = lock(halves).recv() else {
                return;
            };
            let head = half.head.clone();
            let mut kept = half.row.clone();
            let row = catch_unwind(AssertUnwindSafe(|| {
                self.complete(repo, origin.as_ref(), &pulls, half)
            }))
            .unwrap_or_else(|_| {
                kept.delivered = None;
                kept.kept_because = Some("it could not be read".to_owned());
                kept
            });
            lock(into).whole(row, head);
        }
    }

    /// What the forge adds to a row: its pull request, and the proofs that
    /// come from one.
    fn complete(
        &self,
        repo: &Repository<'_>,
        origin: Option<&RepoSlug>,
        pulls: &Pulls,
        half: Half,
    ) -> WorktreeRow {
        let Half {
            mut row,
            waits: Waits { tip, base, gone },
            head,
            locked,
        } = half;
        row.unread = false;
        let base = base.as_deref();
        // Asked once, and only for a worktree volee created whose work nothing
        // else proves.
        let by_merged = |base: Option<&str>, tip: &str| {
            let merged = pulls
                .merged
                .get_or_init(|| acts::merged_pull_requests(self.forge, repo.root));
            acts::held_by_merged(repo.root, base, tip, merged)
        };
        let pull_request = match (self.forge, origin, &row.branch) {
            (Some(forge), Some(_), Some(branch)) => {
                let head = BranchHead {
                    branch,
                    origin,
                    tip: &tip,
                };
                pulls.of(forge, repo.root, &head)
            }
            _ => None,
        };
        row.pull_request = pull_request.as_ref().map(|pr| pr.number);
        let proven = row.delivered.is_some();
        if let Some(pr) = pull_request
            && pr.state == PrState::Merged
            && base.is_some()
            && pr.base.as_deref() == base
        {
            row.delivered = Some(format!("pull request #{} is merged", pr.number));
        } else if !proven {
            let judged = acts::worktree_is_ours(self.git, &row, head.as_deref(), self.facts)
                .map_err(|why| why.map(str::to_owned))
                .and_then(|()| by_merged(base, &tip).map_err(Some));
            match judged {
                Ok(proof) => row.delivered = Some(proof),
                Err(why) => row.unproven = why,
            }
            if let (Some(gone), Some(now)) = (&gone, &row.base) {
                row.unproven = Some(format!(
                    "it started from {gone}, which is gone, and was never said to land in {now}"
                ));
            }
            let landed = WorktreeRow {
                delivered: Some(String::new()),
                ..row.clone()
            };
            // Looked at only when it decides something: its `HEAD` is its
            // branch, and only the proof is missing.
            if row.delivered.is_none()
                && let (Some(_), Some(_)) = (self.forge, origin)
                && head.as_deref() == Some(tip.as_str())
                && landed.why_kept(locked.as_deref(), &[]).is_none()
            {
                let merged = pulls
                    .merged
                    .get_or_init(|| acts::merged_pull_requests(self.forge, repo.root));
                match acts::held_anyway(repo.root, base, &tip, merged) {
                    // Its commits were carried there: not the same proof, and
                    // the person agrees to it all the same.
                    Err(why) => {
                        let pulls = merged.as_ref().map_or(&[][..], Vec::as_slice);
                        let taken = crate::landed::taken_by_merged(repo.root, base, &tip, pulls);
                        row.if_agreed = taken.map(|proof| proof.why().to_owned());
                        row.unproven.get_or_insert(why);
                    }
                    Ok(proof) => {
                        let why = row.unproven.get_or_insert_with(|| NOT_NOTED.to_owned());
                        tracing::debug!(path = %row.path.display(), %proof, %why, "to agree on");
                        row.if_agreed = Some(proof);
                    }
                }
            }
            if gone.is_some()
                && row.if_agreed.is_none()
                && head.as_deref() == Some(tip.as_str())
                && landed.why_kept(locked.as_deref(), &[]).is_none()
            {
                // The person agrees to it: it is there, whatever it started from.
                row.if_agreed = acts::delivery_proof(repo.root, row.base.as_deref(), &tip, None);
            }
            if row.delivered.is_none() && row.if_agreed.is_none() && row.ahead > 0 && !row.dirty {
                row.taken_by = crate::landed::taken_by_branch(repo.root, base, &tip);
            }
        }
        if row.delivered.is_some() {
            row.branches = acts::branch_fates(
                self.git,
                &row,
                &tip,
                repo.configured,
                self.facts,
                &by_merged,
            );
        }
        if !proven {
            self.judge(&mut row, locked.as_deref());
        }
        row
    }
}

/// The process Claude Code locked a worktree for: `claude session … (pid 12
/// start …)`.
pub(crate) fn locked_by_claude(reason: &str) -> Option<u32> {
    let rest = reason.strip_prefix("claude ")?.split_once("(pid ")?.1;
    let pid = rest.split([' ', ')']).next()?.parse().ok()?;
    (pid > 1).then_some(pid)
}

/// Runs `work` on each item, `at_once` of them at a time.
fn each<T: Sync>(at_once: usize, items: &[T], work: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..at_once.min(items.len()) {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    work(item);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests;
