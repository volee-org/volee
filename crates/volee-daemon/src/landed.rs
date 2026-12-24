//! Whether what an ended agent left is in its base, by the proofs of the
//! Worktrees view: its commits went in through a branch that is not its own,
//! which neither the history nor its own pull request says (ADR 0012).
//!
//! Only its commits are proven, never guessed from a mission that closed:
//! what is not known stays to read.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use volee_git::Forge;

use crate::acts::{self, Merged, Within};

/// How long the lack of a proof, and the merged pull requests of a
/// repository, are kept before they are asked again.
const ASK_AGAIN: Duration = Duration::from_secs(5 * 60);

/// How long a work without a proof is left alone while neither its base nor
/// the merged pull requests changed. Reading them all again would say the same,
/// but for a git that failed or commits fetched since.
const SAME_ANSWER: Duration = Duration::from_secs(60 * 60);

/// How long one search may look at pull requests, and at how many of them for
/// replayed commits: the daemon runs all day on the person's machine.
const SEARCH: Duration = Duration::from_secs(5);
const REPLAYS: usize = 30;

/// When the refs of a base last changed.
type Stamps = Vec<Option<SystemTime>>;

/// The commits of a branch, at its tip.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Work {
    /// The main checkout.
    pub(crate) repo: PathBuf,
    /// The base branch, known and not guessed.
    pub(crate) base: String,
    pub(crate) tip: String,
}

/// What was found of a work.
struct Judged {
    proof: Option<String>,
    /// The commits of the base it was judged against: the local branch, its
    /// copy on `origin`.
    bases: [Option<String>; 2],
    stamps: Stamps,
    /// The merged pull requests it was compared with, when it was.
    merged: Option<Arc<Merged>>,
    /// When it was compared, and when that was last known to still hold.
    compared: Instant,
    at: Instant,
}

/// What was found so far.
#[derive(Default)]
struct Found {
    judged: HashMap<Work, Judged>,
    merged: HashMap<PathBuf, (Instant, Arc<Merged>)>,
    /// Whether a proof is being looked for.
    looking: bool,
}

/// The proofs found, and the search for the next one.
///
/// Looking for a proof can take seconds (each merged pull request is read), so
/// it is never done while the agents are read: one search at a time runs on a
/// thread of its own, and a later reading finds its answer. The daemon does
/// not wait for that thread to stop: it only reads.
#[derive(Default)]
pub(crate) struct Landed(Arc<Mutex<Found>>);

impl Landed {
    /// The proof that `work` is in its base. `None` while it is not known, and
    /// it is then looked for. `stamps` says when the refs of the base last
    /// changed.
    pub(crate) fn proof(
        &self,
        work: &Work,
        stamps: Stamps,
        forge: Option<&Arc<dyn Forge>>,
    ) -> Option<String> {
        let mut found = lock(&self.0);
        if let Some(judged) = found.judged.get_mut(work) {
            let same = judged.stamps == stamps;
            if same && (judged.proof.is_some() || judged.at.elapsed() < ASK_AGAIN) {
                return judged.proof.clone();
            }
            // What is in a base stays in it while the base only goes forward,
            // even when git can no longer tell or the forge does not answer.
            if judged.proof.is_some() {
                let bases = bases_of(work);
                if went_forward(&work.repo, &judged.bases, &bases) {
                    (judged.bases, judged.stamps) = (bases, stamps);
                    return judged.proof.clone();
                }
                judged.proof = None;
            }
        }
        if std::mem::replace(&mut found.looking, true) {
            return None;
        }
        // Dropping a search takes the lock, and it is dropped at once when no
        // thread can start.
        drop(found);
        let search = Search {
            found: Arc::clone(&self.0),
            work: work.clone(),
            stamps,
            forge: forge.cloned(),
        };
        if let Err(error) = std::thread::Builder::new()
            .name("landed".to_owned())
            .spawn(move || search.run())
        {
            tracing::warn!(%error, "cannot look for a proof that work landed");
        }
        None
    }
}

fn lock(found: &Mutex<Found>) -> MutexGuard<'_, Found> {
    found.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The search for one proof. The next one may start once it is dropped,
/// however it ends.
struct Search {
    found: Arc<Mutex<Found>>,
    work: Work,
    stamps: Stamps,
    forge: Option<Arc<dyn Forge>>,
}

impl Drop for Search {
    fn drop(&mut self) {
        lock(&self.found).looking = false;
    }
}

impl Search {
    fn run(self) {
        let Work { repo, base, tip } = &self.work;
        // Read before the proof: a base that moves meanwhile is judged again.
        let bases = bases_of(&self.work);
        if self.says_the_same(&bases) {
            return;
        }
        let mut merged = None;
        let proof = acts::delivery_proof(repo, Some(base), tip, None).or_else(|| {
            let list = merged.insert(self.merged());
            if let Some(released) = released_alone(repo, tip, list) {
                return Some(released);
            }
            let within = Within {
                until: Instant::now() + SEARCH,
                replays: REPLAYS,
            };
            acts::held_by_merged_within(repo, Some(base), tip, list, Some(within))
                .map_err(|why| tracing::debug!(tip, %why, "nothing proves this work landed"))
                .ok()
        });
        let now = Instant::now();
        let judged = Judged {
            proof,
            bases,
            stamps: self.stamps.clone(),
            merged,
            compared: now,
            at: now,
        };
        lock(&self.found).judged.insert(self.work.clone(), judged);
    }

    /// Whether nothing changed since no proof was found. Then it is noted, and
    /// the pull requests are not compared again: that can take a minute.
    fn says_the_same(&self, bases: &[Option<String>; 2]) -> bool {
        let known = lock(&self.found).judged.get(&self.work).and_then(|judged| {
            let recent = judged.compared.elapsed() < SAME_ANSWER;
            let same = judged.proof.is_none() && recent && judged.bases == *bases;
            judged.merged.clone().filter(|list| same && list.is_ok())
        });
        // Asked without the lock: the forge is slow.
        if known.is_none_or(|known| known != self.merged()) {
            return false;
        }
        if let Some(judged) = lock(&self.found).judged.get_mut(&self.work) {
            judged.stamps.clone_from(&self.stamps);
            judged.at = Instant::now();
        }
        true
    }

    /// The merged pull requests of the repository. What was merged stays
    /// merged: the last list serves while the forge does not answer.
    fn merged(&self) -> Arc<Merged> {
        let repo = &self.work.repo;
        let known = lock(&self.found).merged.get(repo).cloned();
        if let Some((at, list)) = &known
            && at.elapsed() < ASK_AGAIN
        {
            return Arc::clone(list);
        }
        let read = acts::merged_pull_requests(self.forge.as_deref(), repo);
        let list = match known {
            Some((_, known)) if read.is_err() && known.is_ok() => known,
            _ => Arc::new(read),
        };
        let kept = (Instant::now(), Arc::clone(&list));
        lock(&self.found).merged.insert(repo.clone(), kept);
        list
    }
}

/// The proof that a pull request of exactly these commits was merged into the
/// default branch, whatever branch they started from. It says that they were
/// released, not that their base has them: enough to leave the list, never to
/// delete anything.
fn released_alone(repo: &Path, tip: &str, merged: &Merged) -> Option<String> {
    let mut own = merged.as_ref().ok()?.iter().filter(|pr| pr.head == tip);
    let first = own.next()?;
    let args = ["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"];
    let (code, head) = acts::ask_git(repo, &args)?;
    let default = head.strip_prefix("refs/remotes/origin/")?;
    let own = std::iter::once(first).chain(own).cloned().collect();
    acts::held_by_merged(repo, Some(default), tip, &Ok(own))
        .ok()
        .filter(|_| code == Some(0))
}

/// The commits the base points at now, here and on `origin`.
fn bases_of(work: &Work) -> [Option<String>; 2] {
    ["refs/heads", "refs/remotes/origin"].map(|place| {
        let commit = format!("{place}/{}^{{commit}}", work.base);
        acts::ask_git(&work.repo, &["rev-parse", "--verify", "--quiet", &commit])
            .filter(|(code, _)| *code == Some(0))
            .map(|(_, commit)| commit)
    })
}

/// Whether each base still has the commit it had.
fn went_forward(repo: &Path, before: &[Option<String>; 2], now: &[Option<String>; 2]) -> bool {
    before.iter().zip(now).all(|pair| match pair {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(before), Some(now)) => before == now || acts::part_of_base(repo, now, before),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comparing with every pull request is what costs: a work without a proof
    /// is compared again only when something it depends on changed.
    #[test]
    fn a_work_without_a_proof_is_not_compared_again_while_nothing_changed() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().to_owned();
        let git = |args: &[&str]| {
            let identity = ["-c", "user.name=t", "-c", "user.email=t@t"];
            let status = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(identity)
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .status();
            assert!(status.unwrap().success(), "git {args:?}");
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["commit", "-q", "--allow-empty", "-m", "root"]);
        git(&["switch", "-q", "-c", "work"]);
        std::fs::write(repo.join("a"), "a\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "work"]);
        git(&["switch", "-q", "main"]);
        let work = Work {
            repo: repo.clone(),
            base: "main".to_owned(),
            tip: "work".to_owned(),
        };
        let found = Arc::new(Mutex::new(Found::default()));
        let knows = |list: Merged| {
            let list = (Instant::now(), Arc::new(list));
            lock(&found).merged.insert(repo.clone(), list);
        };
        let compared = || {
            Search {
                found: Arc::clone(&found),
                work: work.clone(),
                stamps: Vec::new(),
                forge: None,
            }
            .run();
            let found = lock(&found);
            assert!(found.judged[&work].proof.is_none());
            found.judged[&work].compared
        };
        knows(Ok(Vec::new()));
        let first = compared();
        assert_eq!(compared(), first);
        // A pull request was merged since.
        knows(Ok(vec![volee_git::MergedPullRequest {
            number: 1,
            state: volee_core::delivery::PrState::Merged,
            head: "a".repeat(40),
            base: "main".to_owned(),
            merge_commit: "b".repeat(40),
        }]));
        let second = compared();
        assert!(second > first);
        assert_eq!(compared(), second);
        // The base moved.
        git(&["commit", "-q", "--allow-empty", "-m", "more"]);
        let third = compared();
        assert!(third > second);
        // The forge did not answer: nothing was compared with it.
        knows(Err("no network".to_owned()));
        let fourth = compared();
        assert!(fourth > third);
        assert!(compared() > fourth);
    }
}
