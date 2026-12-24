//! Whether what an ended agent left is in its base, by the proofs of the
//! Worktrees view: its commits went in through a branch that is not its own,
//! which neither the history nor its own pull request says (ADR 0012).
//!
//! Only its commits are proven, never guessed from a mission that closed:
//! what is not known stays to read.
//!
//! The proofs are kept in one JSON file of the state directory: the forge
//! lists its last pull requests only, so an old one could not be found again.
//! A file that is missing or broken proves nothing.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use volee_git::{Forge, MergedPullRequest};

use crate::acts::{self, Merged};
use crate::agents_view::base_refs_modified;
use crate::forge_ready::ForgeReady;

/// The name of the file, in the state directory.
pub(crate) const FILE: &str = "landed.json";

/// More proofs than this are not kept: the oldest go.
const KEPT: usize = 1_000;

/// How long the lack of a proof, and the merged pull requests of a
/// repository, are kept before they are asked again.
const ASK_AGAIN: Duration = Duration::from_secs(5 * 60);

/// How long a work without a proof is left alone while neither its base nor
/// the merged pull requests changed. Reading them all again would say the same,
/// but for a git that failed or commits fetched since.
const SAME_ANSWER: Duration = Duration::from_secs(60 * 60);

/// How long one search compares pull requests, and how many at once: the next
/// search goes on where it stopped. And how many are searched for replayed
/// commits, the newest first. The daemon runs all day on the person's machine.
const SEARCH: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 5;
const REPLAYS: usize = 30;

/// How long a search waits for the forge client to say whether it works.
const FORGE_WAIT: Duration = Duration::from_secs(60);

/// When the refs of a branch last changed.
type Stamps = Vec<Option<SystemTime>>;

/// The commits of a branch: the local one, its copy on `origin`.
type Commits = [Option<String>; 2];

/// The commits of a branch, at its tip.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Work {
    /// The main checkout.
    pub(crate) repo: PathBuf,
    /// The base branch, known and not guessed.
    pub(crate) base: String,
    pub(crate) tip: String,
}

/// Why a work is known to have landed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Proof {
    /// In words, for the log and the file.
    why: String,
    /// The branch it landed in: its base, or the default branch.
    pub(crate) into: String,
    /// Where that branch was then.
    commits: Commits,
}

/// What was found of a work.
struct Judged {
    proof: Option<Proof>,
    /// When the refs of the branch of the proof last changed; without a proof,
    /// those of the base. `None` when they were not read yet.
    stamps: Option<Stamps>,
    /// Where the base was when it was compared.
    base: Commits,
    /// The merged pull requests it was compared with, when it was, and how
    /// many of them.
    merged: Option<Arc<Merged>>,
    done: usize,
    /// When it was compared, and when that was last known to still hold.
    compared: Instant,
    at: Instant,
}

impl Judged {
    /// Whether the search was cut before the last pull request.
    fn is_cut(&self) -> bool {
        let list = self
            .merged
            .as_ref()
            .and_then(|list| list.as_ref().as_ref().ok());
        self.proof.is_none() && list.is_some_and(|list| self.done < list.len())
    }
}

/// What was found so far.
#[derive(Default)]
struct Found {
    judged: HashMap<Work, Judged>,
    merged: HashMap<PathBuf, (Instant, Arc<Merged>)>,
    /// Whether a proof is being looked for.
    looking: bool,
}

/// A proof in the file.
#[derive(Serialize, Deserialize)]
struct Kept {
    repo: PathBuf,
    base: String,
    tip: String,
    #[serde(flatten)]
    proof: Proof,
}

/// The proofs found, and the search for the next one.
///
/// Looking for a proof can take seconds (each merged pull request is read), so
/// it is never done while the agents are read: one search at a time runs on a
/// thread of its own, and a later reading finds its answer. The daemon does
/// not wait for that thread to stop: it only reads, and writes the file whole.
#[derive(Default)]
pub(crate) struct Landed {
    found: Arc<Mutex<Found>>,
    file: Option<PathBuf>,
}

impl Landed {
    /// With the proofs of `file`.
    pub(crate) fn new(file: Option<PathBuf>) -> Self {
        let now = Instant::now();
        let mut found = Found::default();
        for kept in file.as_deref().map(read_file).unwrap_or_default() {
            let work = Work {
                repo: kept.repo,
                base: kept.base,
                tip: kept.tip,
            };
            let judged = Judged {
                proof: Some(kept.proof),
                stamps: None,
                base: Commits::default(),
                merged: None,
                done: 0,
                compared: now,
                at: now,
            };
            found.judged.insert(work, judged);
        }
        Self {
            found: Arc::new(Mutex::new(found)),
            file,
        }
    }

    /// The proof that `work` landed. `None` while it is not known, and it is
    /// then looked for.
    pub(crate) fn proof(
        &self,
        work: &Work,
        forge: Option<&Arc<dyn Forge>>,
        ready: &Arc<ForgeReady>,
    ) -> Option<Proof> {
        let mut found = lock(&self.found);
        if let Some(judged) = found.judged.get_mut(work) {
            if let Some(proof) = &mut judged.proof {
                let stamps = base_refs_modified(&work.repo, Some(&proof.into));
                if judged.stamps.as_ref() == Some(&stamps) {
                    return Some(proof.clone());
                }
                // What is in a branch stays in it while the branch only goes
                // forward, even when git can no longer tell or the forge does
                // not answer.
                let now = commits_of(&work.repo, &proof.into);
                if went_forward(&work.repo, &proof.commits, &now) {
                    proof.commits = now;
                    judged.stamps = Some(stamps);
                    return Some(proof.clone());
                }
                judged.proof = None;
            } else if !judged.is_cut()
                && judged.at.elapsed() < ASK_AGAIN
                && judged.stamps == Some(base_refs_modified(&work.repo, Some(&work.base)))
            {
                return None;
            }
        }
        if std::mem::replace(&mut found.looking, true) {
            return None;
        }
        // Dropping a search takes the lock, and it is dropped at once when no
        // thread can start.
        drop(found);
        let search = Search {
            found: Arc::clone(&self.found),
            file: self.file.clone(),
            work: work.clone(),
            forge: forge.cloned(),
            ready: Arc::clone(ready),
            time: SEARCH,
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

/// The proofs of the file: none when it is missing or broken.
fn read_file(path: &Path) -> Vec<Kept> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!(%error, path = %path.display(), "the proofs that work landed cannot be read: they are looked for again");
        Vec::new()
    })
}

/// The search for one proof. The next one may start once it is dropped,
/// however it ends.
struct Search {
    found: Arc<Mutex<Found>>,
    file: Option<PathBuf>,
    work: Work,
    forge: Option<Arc<dyn Forge>>,
    ready: Arc<ForgeReady>,
    /// How long it compares pull requests.
    time: Duration,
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
        let stamps = base_refs_modified(repo, Some(base));
        let commits = commits_of(repo, base);
        if self.says_the_same(&commits, &stamps) {
            return;
        }
        let mut merged = None;
        let mut done = 0;
        let known = acts::delivery_proof(repo, Some(base), tip, None);
        let mut proof = known.map(|why| Proof {
            why,
            into: base.clone(),
            commits: commits.clone(),
        });
        if proof.is_none() {
            let (list, from) = self.to_compare(&commits);
            (proof, done) = self.compare(&list, from, &commits);
            merged = Some(list);
        }
        // These are the base's: another branch is looked at in the next reading.
        let elsewhere = proof.as_ref().is_some_and(|proof| &proof.into != base);
        let now = Instant::now();
        let proven = proof.is_some();
        let judged = Judged {
            proof,
            stamps: (!elsewhere).then_some(stamps),
            base: commits,
            merged,
            done,
            compared: now,
            at: now,
        };
        lock(&self.found).judged.insert(self.work.clone(), judged);
        if proven {
            self.keep();
        }
    }

    /// Looks among the pull requests of `list` from the one at `from`, until
    /// one proves the work or the time is over. Returns how many were looked at.
    fn compare(&self, list: &Merged, from: usize, commits: &Commits) -> (Option<Proof>, usize) {
        let Work { repo, base, tip } = &self.work;
        let pulls = match list {
            Ok(pulls) => pulls,
            Err(why) => {
                tracing::debug!(tip, %why, "nothing says whether this work landed");
                return (None, 0);
            }
        };
        if from == 0
            && let Some(released) = released_alone(repo, tip, pulls)
        {
            return (Some(released), pulls.len());
        }
        let started = Instant::now();
        let mut done = from;
        for some in pulls[from.min(pulls.len())..].chunks(AT_ONCE) {
            if done > from && started.elapsed() >= self.time {
                break;
            }
            let searched = pulls[..done].iter().filter(|pr| &pr.base == base).count();
            let replays = REPLAYS.saturating_sub(searched);
            done += some.len();
            let some = Ok(some.to_vec());
            if let Ok(why) = acts::held_by_merged_within(repo, Some(base), tip, &some, replays) {
                let proof = Proof {
                    why,
                    into: base.clone(),
                    commits: commits.clone(),
                };
                return (Some(proof), done);
            }
        }
        tracing::debug!(
            tip,
            done,
            of = pulls.len(),
            "nothing proves this work landed"
        );
        (None, done)
    }

    /// The pull requests to compare, and from which on: where the last search
    /// was cut, when the base is still the same.
    fn to_compare(&self, commits: &Commits) -> (Arc<Merged>, usize) {
        let cut = lock(&self.found).judged.get(&self.work).and_then(|judged| {
            let same = judged.is_cut() && judged.base == *commits;
            judged
                .merged
                .clone()
                .filter(|_| same)
                .map(|list| (list, judged.done))
        });
        cut.unwrap_or_else(|| (self.merged(), 0))
    }

    /// Whether nothing changed since no proof was found. Then it is noted, and
    /// the pull requests are not compared again: that can take a minute.
    fn says_the_same(&self, commits: &Commits, stamps: &Stamps) -> bool {
        let known = lock(&self.found).judged.get(&self.work).and_then(|judged| {
            let recent = judged.compared.elapsed() < SAME_ANSWER;
            let same = judged.proof.is_none() && !judged.is_cut() && judged.base == *commits;
            judged
                .merged
                .clone()
                .filter(|list| same && recent && list.is_ok())
        });
        // Asked without the lock: the forge is slow.
        if known.is_none_or(|known| known != self.merged()) {
            return false;
        }
        if let Some(judged) = lock(&self.found).judged.get_mut(&self.work) {
            judged.stamps = Some(stamps.clone());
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
        let forge = self.forge.as_ref();
        let forge = forge.filter(|forge| self.ready.ready(forge, FORGE_WAIT));
        let read = acts::merged_pull_requests(forge.map(AsRef::as_ref), repo);
        let list = match known {
            Some((_, known)) if read.is_err() && known.is_ok() => known,
            _ => Arc::new(read),
        };
        let kept = (Instant::now(), Arc::clone(&list));
        lock(&self.found).merged.insert(repo.clone(), kept);
        list
    }

    /// Writes the proofs, this one last. Only one search runs at a time.
    fn keep(&self) {
        let Some(path) = &self.file else {
            return;
        };
        let found = lock(&self.found);
        let proof_of = |work: &Work| found.judged.get(work)?.proof.clone();
        let kept = |work: &Work| {
            Some(Kept {
                repo: work.repo.clone(),
                base: work.base.clone(),
                tip: work.tip.clone(),
                proof: proof_of(work)?,
            })
        };
        // In the order of the file, the oldest first.
        let mut order: Vec<Work> = read_file(path)
            .into_iter()
            .map(|kept| Work {
                repo: kept.repo,
                base: kept.base,
                tip: kept.tip,
            })
            .filter(|work| *work != self.work)
            .collect();
        order.push(self.work.clone());
        let proofs: Vec<Kept> = order.iter().filter_map(kept).collect();
        drop(found);
        let proofs = &proofs[proofs.len().saturating_sub(KEPT)..];
        let temporary = path.with_extension("json.tmp");
        let written = serde_json::to_string_pretty(proofs)
            .map_err(std::io::Error::other)
            .and_then(|text| std::fs::write(&temporary, text))
            .and_then(|()| std::fs::rename(&temporary, path));
        if let Err(error) = written {
            tracing::warn!(%error, "cannot keep the proof that work landed: it is looked for again at the next start");
        }
    }
}

/// The proof that a pull request of exactly these commits was merged into the
/// default branch, whatever branch they started from. It says that they were
/// released, not that their base has them: enough to leave the list, never to
/// delete anything.
fn released_alone(repo: &Path, tip: &str, merged: &[MergedPullRequest]) -> Option<Proof> {
    let own: Vec<_> = merged.iter().filter(|pr| pr.head == tip).cloned().collect();
    if own.is_empty() {
        return None;
    }
    let args = ["symbolic-ref", "--quiet", "refs/remotes/origin/HEAD"];
    let (_, head) = acts::ask_git(repo, &args).filter(|(code, _)| *code == Some(0))?;
    let default = head.strip_prefix("refs/remotes/origin/")?;
    let commits = commits_of(repo, default);
    let why = acts::held_by_merged(repo, Some(default), tip, &Ok(own)).ok()?;
    Some(Proof {
        why,
        into: default.to_owned(),
        commits,
    })
}

/// The commits `branch` points at now, here and on `origin`.
fn commits_of(repo: &Path, branch: &str) -> Commits {
    ["refs/heads", "refs/remotes/origin"].map(|place| {
        let commit = format!("{place}/{branch}^{{commit}}");
        acts::ask_git(repo, &["rev-parse", "--verify", "--quiet", &commit])
            .filter(|(code, _)| *code == Some(0))
            .map(|(_, commit)| commit)
    })
}

/// Whether the branch still has the commits it had.
fn went_forward(repo: &Path, before: &Commits, now: &Commits) -> bool {
    before.iter().any(Option::is_some)
        && before.iter().zip(now).all(|pair| match pair {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(before), Some(now)) => before == now || acts::part_of_base(repo, now, before),
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A repository whose branch `work` has one commit that `main` lacks.
    struct Bench {
        dir: tempfile::TempDir,
        work: Work,
        found: Arc<Mutex<Found>>,
        time: Duration,
    }

    impl Bench {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let mut bench = Self {
                work: Work {
                    repo: dir.path().join("repo"),
                    base: "main".to_owned(),
                    tip: String::new(),
                },
                dir,
                found: Arc::default(),
                time: SEARCH,
            };
            std::fs::create_dir(&bench.work.repo).unwrap();
            bench.git(&["init", "-q", "-b", "main"]);
            bench.git(&["commit", "-q", "--allow-empty", "-m", "root"]);
            bench.git(&["switch", "-q", "-c", "work"]);
            std::fs::write(bench.work.repo.join("a"), "a\n").unwrap();
            bench.git(&["add", "."]);
            bench.git(&["commit", "-q", "-m", "work"]);
            bench.work.tip = bench.git(&["rev-parse", "HEAD"]);
            bench.git(&["switch", "-q", "main"]);
            bench
        }

        fn git(&self, args: &[&str]) -> String {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&self.work.repo)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}");
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        }

        /// The forge answers `list`.
        fn knows(&self, list: Merged) {
            let list = (Instant::now(), Arc::new(list));
            lock(&self.found)
                .merged
                .insert(self.work.repo.clone(), list);
        }

        fn file(&self) -> PathBuf {
            self.dir.path().join(FILE)
        }

        /// Searches once: when it was compared, and the proof.
        fn search(&self) -> (Instant, Option<Proof>) {
            Search {
                found: Arc::clone(&self.found),
                file: Some(self.file()),
                work: self.work.clone(),
                forge: None,
                ready: Arc::default(),
                time: self.time,
            }
            .run();
            let found = lock(&self.found);
            let judged = &found.judged[&self.work];
            (judged.compared, judged.proof.clone())
        }

        /// What a daemon that starts now knows.
        fn restarted(&self) -> Option<Proof> {
            Landed::new(Some(self.file())).proof(&self.work, None, &Arc::default())
        }
    }

    /// A merged pull request whose commits are not here.
    fn elsewhere(number: u64) -> MergedPullRequest {
        MergedPullRequest {
            number,
            state: volee_core::delivery::PrState::Merged,
            head: "a".repeat(40),
            base: "main".to_owned(),
            merge_commit: "b".repeat(40),
        }
    }

    /// Comparing with every pull request is what costs: a work without a proof
    /// is compared again only when something it depends on changed.
    #[test]
    fn a_work_without_a_proof_is_not_compared_again_while_nothing_changed() {
        let bench = Bench::new();
        let compared = || {
            let (at, proof) = bench.search();
            assert_eq!(proof, None);
            at
        };
        bench.knows(Ok(Vec::new()));
        let first = compared();
        assert_eq!(compared(), first);
        // A pull request was merged since.
        bench.knows(Ok(vec![elsewhere(1)]));
        let second = compared();
        assert!(second > first);
        assert_eq!(compared(), second);
        // The base moved.
        bench.git(&["commit", "-q", "--allow-empty", "-m", "more"]);
        let third = compared();
        assert!(third > second);
        // The forge did not answer: nothing was compared with it.
        bench.knows(Err("no network".to_owned()));
        let fourth = compared();
        assert!(fourth > third);
        assert!(compared() > fourth);
    }

    /// The forge lists its last pull requests only: what was proven long ago
    /// could not be proven again.
    #[test]
    fn a_proof_outlives_the_daemon_but_not_a_branch_written_again() {
        let bench = Bench::new();
        assert_eq!(bench.restarted(), None);
        bench.git(&["merge", "-q", "--no-ff", "-m", "Take it", "work"]);
        let (_, proof) = bench.search();
        assert_eq!(proof.as_ref().unwrap().into, "main");
        assert_eq!(bench.restarted(), proof);
        // The branch went on while no daemon ran.
        bench.git(&["commit", "-q", "--allow-empty", "-m", "more"]);
        assert!(bench.restarted().is_some());
        // Broken, the file proves nothing.
        let text = std::fs::read_to_string(bench.file()).unwrap();
        std::fs::write(bench.file(), &text[1..]).unwrap();
        assert_eq!(bench.restarted(), None);
        // Nor does a proof that does not say where its branch was.
        let mut kept: serde_json::Value = serde_json::from_str(&text).unwrap();
        kept[0]["commits"] = serde_json::json!([null, null]);
        std::fs::write(bench.file(), kept.to_string()).unwrap();
        assert_eq!(bench.restarted(), None);
        std::fs::write(bench.file(), text).unwrap();
        bench.git(&["update-ref", "refs/heads/main", "main~2"]);
        assert_eq!(bench.restarted(), None);
    }

    #[test]
    fn the_file_keeps_the_proofs_of_the_other_works() {
        let mut bench = Bench::new();
        bench.git(&["merge", "-q", "--no-ff", "-m", "Take it", "work"]);
        bench.search();
        let first = bench.work.clone();
        // Another daemon run, another work.
        bench.found = Landed::new(Some(bench.file())).found;
        bench.work.tip = bench.git(&["rev-parse", "main"]);
        bench.search();
        bench.search();
        let tips: Vec<_> = read_file(&bench.file())
            .into_iter()
            .map(|kept| kept.tip)
            .collect();
        assert_eq!(tips, [first.tip, bench.work.tip]);
    }

    /// Released into `main` from an old release branch, which never moves.
    #[test]
    fn a_release_holds_while_the_branch_it_went_into_goes_on() {
        let mut bench = Bench::new();
        bench.git(&["branch", "old-release"]);
        bench.work.base = "old-release".to_owned();
        bench.git(&["merge", "-q", "--squash", "work"]);
        bench.git(&["commit", "-q", "-m", "Take it (#1)"]);
        let merge_commit = bench.git(&["rev-parse", "HEAD"]);
        let remote = "refs/remotes/origin/main";
        bench.git(&["update-ref", remote, "main"]);
        bench.git(&["symbolic-ref", "refs/remotes/origin/HEAD", remote]);
        bench.knows(Ok(vec![MergedPullRequest {
            head: bench.work.tip.clone(),
            merge_commit,
            ..elsewhere(1)
        }]));
        assert_eq!(bench.search().1.unwrap().into, "main");
        // No forge is there to say it again.
        bench.git(&["commit", "-q", "--allow-empty", "-m", "more"]);
        assert!(bench.restarted().is_some());
    }

    #[test]
    fn a_search_cut_by_its_time_goes_on_where_it_stopped() {
        let mut bench = Bench::new();
        bench.git(&["merge", "-q", "--squash", "work"]);
        // Its file changed since: only the last pull request proves it.
        bench.git(&["commit", "-q", "-m", "Take it (#1)"]);
        let merge_commit = bench.git(&["rev-parse", "HEAD"]);
        std::fs::write(bench.work.repo.join("a"), "b\n").unwrap();
        bench.git(&["commit", "-q", "-a", "-m", "more"]);
        bench.git(&["update-ref", "refs/remotes/origin/main", "main"]);
        let mut pulls: Vec<_> = (2..=13).rev().map(elsewhere).collect();
        pulls.push(MergedPullRequest {
            head: bench.work.tip.clone(),
            merge_commit,
            ..elsewhere(1)
        });
        bench.knows(Ok(pulls));
        bench.time = Duration::ZERO;
        let landed = Landed {
            found: Arc::clone(&bench.found),
            file: None,
        };
        for done in [5, 10] {
            assert_eq!(bench.search().1, None);
            let found = lock(&bench.found);
            assert_eq!(found.judged[&bench.work].done, done);
            assert!(found.judged[&bench.work].is_cut());
        }
        // A reading does not wait five minutes for the rest of it.
        assert_eq!(landed.proof(&bench.work, None, &Arc::default()), None);
        for _ in 0..500 {
            if !lock(&bench.found).looking {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let found = lock(&bench.found);
        assert!(found.judged[&bench.work].proof.is_some());
    }

    /// Reading the commits of a pull request is slow: only the newest are.
    #[test]
    fn replayed_commits_are_searched_in_the_newest_pull_requests_only() {
        for (newer, proven) in [(29, true), (30, false)] {
            let bench = Bench::new();
            bench.git(&["switch", "-q", "-c", "release", "main"]);
            std::fs::write(bench.work.repo.join("b"), "b\n").unwrap();
            bench.git(&["add", "."]);
            bench.git(&["commit", "-q", "-m", "version"]);
            bench.git(&["cherry-pick", "work"]);
            let head = bench.git(&["rev-parse", "HEAD"]);
            bench.git(&["switch", "-q", "main"]);
            bench.git(&["merge", "-q", "--squash", "release"]);
            bench.git(&["commit", "-q", "-m", "Release (#1)"]);
            let merge_commit = bench.git(&["rev-parse", "HEAD"]);
            std::fs::write(bench.work.repo.join("a"), "c\n").unwrap();
            bench.git(&["commit", "-q", "-a", "-m", "more"]);
            bench.git(&["update-ref", "refs/remotes/origin/main", "main"]);
            let mut pulls: Vec<_> = (0..newer).map(elsewhere).collect();
            pulls.push(MergedPullRequest {
                head,
                merge_commit,
                ..elsewhere(99)
            });
            bench.knows(Ok(pulls));
            assert_eq!(bench.search().1.is_some(), proven, "{newer} newer");
        }
    }
}
