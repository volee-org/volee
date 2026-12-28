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

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use volee_core::delivery::PrState;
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

/// Among how many pull requests, or branches, whoever took a work over is
/// looked for: the last ones.
const TAKERS: usize = 100;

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
    /// Where that branch was then, for each of the two that has the work.
    commits: Commits,
}

impl Proof {
    /// The proof in words.
    pub(crate) fn why(&self) -> &str {
        &self.why
    }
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
    /// What is said of it without a proof.
    hint: Hint,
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

/// What is known of a work without a proof that it landed (ADR 0058): it is
/// said to the person, and decides nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Hint {
    /// A branch that has every commit of it, or a copy of each.
    pub(crate) taken_by: Option<String>,
    /// How many of its lines the default branch, or else its base, has now, in
    /// percent.
    pub(crate) lines: Option<u8>,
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
                hint: Hint::default(),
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

    /// What the last search said of a work it did not prove.
    pub(crate) fn hint(&self, work: &Work) -> Hint {
        let found = lock(&self.found);
        let judged = found.judged.get(work);
        judged.map_or_else(Hint::default, |judged| judged.hint.clone())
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
                // forward, even when the forge does not answer. The local one
                // may be rebased while the one on `origin` still has the work.
                match went_forward(work, proof) {
                    Some(commits) if commits.iter().any(Option::is_some) => {
                        proof.commits = commits;
                        judged.stamps = Some(stamps);
                        return Some(proof.clone());
                    }
                    // Git did not answer: that takes nothing back.
                    None => return Some(proof.clone()),
                    Some(_) => judged.proof = None,
                }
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
        // It only reads too, and ends with volee as this thread does.
        let leash = volee_git::Leash::held();
        let look = move || match leash {
            Some(leash) => leash.hold(|| search.run()),
            None => search.run(),
        };
        if let Err(error) = std::thread::Builder::new()
            .name("landed".to_owned())
            .spawn(look)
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
        let Some(commits) = commits_of(repo, base) else {
            tracing::debug!(tip, "git does not say where its base is");
            return;
        };
        if self.says_the_same(&commits, &stamps) {
            return;
        }
        let mut merged = None;
        let mut done = 0;
        let mut proof = self.held(&commits);
        if proof.is_none() {
            let (list, from) = self.to_compare(&commits);
            (proof, done) = self.compare(&list, from, &commits);
            if let (None, Ok(pulls)) = (&proof, list.as_ref())
                && done >= pulls.len()
            {
                proof = taken_by_merged(repo, Some(base), tip, pulls);
            }
            merged = Some(list);
        }
        // These are the base's: another branch is looked at in the next reading.
        let elsewhere = proof.as_ref().is_some_and(|proof| &proof.into != base);
        let now = Instant::now();
        let proven = proof.is_some();
        let hint = if proven {
            Hint::default()
        } else {
            Hint {
                taken_by: taken_by_branch(repo, Some(base), tip),
                lines: self.lines(&commits),
            }
        };
        let judged = Judged {
            proof,
            stamps: (!elsewhere).then_some(stamps),
            base: commits,
            merged,
            done,
            hint,
            compared: now,
            at: now,
        };
        lock(&self.found).judged.insert(self.work.clone(), judged);
        if proven {
            self.keep();
        }
    }

    /// The proof that `commits` of the base have the work. They are asked, not
    /// the branch: a merge made and undone meanwhile proves nothing.
    fn held(&self, commits: &Commits) -> Option<Proof> {
        let Work { repo, base, tip } = &self.work;
        let how = commits.each_ref().map(|at| {
            let at = at.as_deref()?;
            acts::held_at(repo, at, tip)
        });
        let [here, there] = &how;
        let why = match (here, there) {
            (Some(how), _) => format!("{how} {base}"),
            (None, Some(how)) => format!("{how} origin/{base}"),
            (None, None) => return None,
        };
        let [local, remote] = commits.clone();
        Some(Proof {
            why,
            into: base.clone(),
            commits: [
                local.filter(|_| here.is_some()),
                remote.filter(|_| there.is_some()),
            ],
        })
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
            && let Some(released) =
                released_alone(repo, tip, pulls).or_else(|| released_inside(repo, tip, pulls))
        {
            return (Some(released), pulls.len());
        }
        let [_, Some(at)] = commits else {
            return (None, pulls.len());
        };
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
            if let Ok(why) = acts::held_by_merged_within(repo, (base, at), tip, &some, replays) {
                let proof = Proof {
                    why,
                    into: base.clone(),
                    commits: [None, Some(at.clone())],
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
        // Another branch may have taken it over since.
        let Work { repo, base, tip } = &self.work;
        let taken_by = taken_by_branch(repo, Some(base), tip);
        if let Some(judged) = lock(&self.found).judged.get_mut(&self.work) {
            judged.stamps = Some(stamps.clone());
            judged.at = Instant::now();
            judged.hint.taken_by = taken_by;
        }
        true
    }

    fn lines(&self, commits: &Commits) -> Option<u8> {
        let Work { repo, tip, .. } = &self.work;
        let [here, there] = commits;
        let base = there.as_deref().or(here.as_deref())?;
        let default = acts::default_of_origin(repo)
            .and_then(|default| commits_of(repo, &default)?[1].clone());
        volee_git::lines_in(repo, base, tip, default.as_deref().unwrap_or(base))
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
        // In the order of the file, the oldest first, then what it lacks: it
        // may have been deleted, or not written the last time.
        let mut order: Vec<Work> = read_file(path)
            .into_iter()
            .map(|kept| Work {
                repo: kept.repo,
                base: kept.base,
                tip: kept.tip,
            })
            .filter(|work| *work != self.work)
            .collect();
        let written: HashSet<Work> = order.iter().cloned().collect();
        let lacks = |work: &&Work| **work != self.work && !written.contains(*work);
        order.extend(found.judged.keys().filter(lacks).cloned());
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
    let default = acts::default_of_origin(repo)?;
    let default = default.as_str();
    let [_, at] = commits_of(repo, default)?;
    let at = at?;
    let why = acts::held_by_merged_within(repo, (default, &at), tip, &Ok(own), usize::MAX).ok()?;
    Some(Proof {
        why,
        into: default.to_owned(),
        commits: [None, Some(at)],
    })
}

/// The proof that these commits are in the history of a pull request merged into
/// the default branch: a release that took the work of several agents. Files it
/// moved or removed since do not matter, as long as something of the work is
/// left in it. As [`released_alone`], enough to leave the list only: what goes
/// with a worktree is judged by `acts`, which asks for more.
fn released_inside(repo: &Path, tip: &str, merged: &[MergedPullRequest]) -> Option<Proof> {
    let default = acts::default_of_origin(repo)?;
    let released = |pr: &&MergedPullRequest| pr.state == PrState::Merged && pr.base == default;
    let pulls: Vec<_> = merged.iter().filter(released).collect();
    let heads: Vec<&str> = pulls.iter().map(|pr| pr.head.as_str()).collect();
    let have = acts::that_have(repo, &heads, tip);
    if have.is_empty() {
        return None;
    }
    let [_, at] = commits_of(repo, &default)?;
    let at = at?;
    let pr = pulls.into_iter().find(|pr| {
        // What the branch did is counted from the default branch before it.
        let before = format!("{}^1", pr.merge_commit);
        have.contains(&pr.head)
            && acts::part_of_base(repo, &at, &pr.merge_commit)
            && volee_git::all_taken_back(repo, &before, tip, &pr.head) == Some(false)
    })?;
    Some(Proof {
        why: format!("inside pull request #{}, merged into {default}", pr.number),
        into: default,
        commits: [None, Some(at)],
    })
}

/// The commits a work is counted from: those of its base when it is known, and
/// of the default branch of `origin`, last. With the name of that branch.
fn counted_from(repo: &Path, base: Option<&str>) -> Option<(Vec<String>, Option<String>)> {
    let default = acts::default_of_origin(repo);
    let mut from = Vec::new();
    if let Some(base) = base {
        from.extend(commits_of(repo, base)?.into_iter().flatten());
    }
    let mut known = None;
    if let Some(default) = default
        && let [_, Some(at)] = commits_of(repo, &default)?
    {
        from.push(at);
        known = Some(default);
    }
    Some((from, known))
}

fn carried(repo: &Path, from: &[String], tip: &str) -> Option<volee_git::Carried> {
    let from: Vec<&str> = from.iter().map(String::as_str).collect();
    volee_git::Carried::of(repo, &from, tip).filter(|_| !from.is_empty())
}

/// The proof that pull requests merged into the default branch took the work of
/// `tip` over, together, when none of them has it as it was: each commit is in
/// the history of one of them, or was carried there, and the default branch had
/// the content once the last of them was merged (ADR 0058). As
/// [`released_inside`], enough to leave the list and to ask the person, never
/// to delete a branch.
pub(crate) fn taken_by_merged(
    repo: &Path,
    base: Option<&str>,
    tip: &str,
    merged: &[MergedPullRequest],
) -> Option<Proof> {
    let (from, default) = counted_from(repo, base)?;
    let (at, default) = (from.last()?.clone(), default?);
    let carried = carried(repo, &from, tip)?;
    let pulls: Vec<_> = merged
        .iter()
        .filter(|pr| pr.state == PrState::Merged && pr.base == default)
        .take(TAKERS)
        .collect();
    let heads: Vec<&str> = pulls.iter().map(|pr| pr.head.as_str()).collect();
    let takers = carried.by(&heads)?;
    let landed = |n: &usize| acts::part_of_base(repo, &at, &pulls[*n].merge_commit);
    // One that has the work as it was is judged by its files, which say more:
    // it may have put them back.
    let as_it_was = |n: &usize| acts::part_of_base(repo, heads[*n], tip);
    if !takers.iter().all(landed) || takers.iter().any(as_it_was) {
        return None;
    }
    // The merge that has all the others: one may have undone another.
    let landings = || takers.iter().map(|&n| pulls[n].merge_commit.as_str());
    let has_all = |last: &&str| landings().all(|one| acts::part_of_base(repo, last, one));
    let last = landings().find(has_all)?;
    if !carried.content(tip)?.is_in(last) {
        return None;
    }
    let numbers: Vec<String> = takers
        .iter()
        .map(|&n| format!("#{}", pulls[n].number))
        .collect();
    let several = if numbers.len() == 1 { "" } else { "s" };
    Some(Proof {
        why: format!(
            "taken over by pull request{several} {}, merged into {default}",
            numbers.join(" and ")
        ),
        into: default,
        commits: [None, Some(at)],
    })
}

/// Whether `head`, which has the commit `tip` in its history, undid all of its
/// work since: whoever did that did not go on with it.
fn undid(repo: &Path, from: &[String], tip: &str, head: &str) -> bool {
    from.first()
        .is_none_or(|base| volee_git::all_taken_back(repo, base, tip, head) != Some(false))
}

/// The local branch, the last one worked on first, that has every commit of
/// `tip`, or a copy of each, and still has their content.
pub(crate) fn taken_by_branch(repo: &Path, base: Option<&str>, tip: &str) -> Option<String> {
    let (from, _) = counted_from(repo, base)?;
    let carried = carried(repo, &from, tip)?;
    let count = format!("--count={TAKERS}");
    let args = [
        "for-each-ref",
        "--sort=-committerdate",
        &count,
        "--format=%(objectname) %(refname:short)",
        "refs/heads",
    ];
    let (_, listed) = acts::ask_git(repo, &args).filter(|(code, _)| *code == Some(0))?;
    let branches = || listed.lines().filter_map(|line| line.split_once(' '));
    let of_mission = branches().any(|(at, name)| at == tip && name.starts_with("mission/"));
    let others: Vec<(&str, &str)> = branches()
        // Its own branch, or one that nobody worked on since.
        .filter(|(at, _)| *at != tip)
        // A worker of the mission starts from its branch: that takes nothing over.
        .filter(|(_, name)| !(of_mission && name.starts_with("worktree-")))
        .collect();
    let heads: Vec<&str> = others.iter().map(|(at, _)| *at).collect();
    let among = carried.among(&heads)?;
    // With the very commits in its history, git tells whether it undid them. A
    // copy only looks the same: its content is looked for.
    let mut content = None;
    let mut still = |at: &str| {
        if acts::part_of_base(repo, at, tip) {
            !undid(repo, &from, tip, at)
        } else {
            let content = content.get_or_insert_with(|| carried.content(tip));
            content.as_ref().is_some_and(|content| content.is_in(at))
        }
    };
    others
        .iter()
        .enumerate()
        .find(|(n, (at, _))| among.has_all(*n) && still(at))
        .map(|(_, (_, name))| (*name).to_owned())
}

/// The commits `branch` points at now, here and on `origin`. `None` when git
/// does not say, which is not that there is no such branch.
fn commits_of(repo: &Path, branch: &str) -> Option<Commits> {
    let at = |place: &str| {
        let commit = format!("{place}/{branch}^{{commit}}");
        match acts::ask_git(repo, &["rev-parse", "--verify", "--quiet", &commit])? {
            (Some(0), commit) => Some(Some(commit)),
            (Some(1), _) => Some(None),
            _ => None,
        }
    };
    Some([at("refs/heads")?, at("refs/remotes/origin")?])
}

/// Where the branch of `proof` is now, for each of the two that still has the
/// commits it had. `None` when git does not say.
fn went_forward(work: &Work, proof: &Proof) -> Option<Commits> {
    let now = commits_of(&work.repo, &proof.into)?;
    let mut still = Commits::default();
    for ((still, before), now) in still.iter_mut().zip(&proof.commits).zip(now) {
        if let (Some(before), Some(now)) = (before, now) {
            let args = ["merge-base", "--is-ancestor", before, &now];
            let kept = *before == now || acts::ask_git(&work.repo, &args)?.0 == Some(0);
            *still = kept.then_some(now);
        }
    }
    Some(still)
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

        /// What a daemon that starts now knows. Without a proof it looks for one on a
        /// thread, which writes the file: that one is over when this returns, so what
        /// a test writes there next stays.
        fn restarted(&self) -> Option<Proof> {
            let landed = Landed::new(Some(self.file()));
            let proof = landed.proof(&self.work, None, &Arc::default());
            let started = Instant::now();
            while lock(&landed.found).looking {
                assert!(started.elapsed() < SEARCH * 6, "the search never ends");
                std::thread::sleep(Duration::from_millis(5));
            }
            proof
        }
    }

    /// A merged pull request whose commits are not here.
    fn elsewhere(number: u64) -> MergedPullRequest {
        MergedPullRequest {
            number,
            state: PrState::Merged,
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

    impl Bench {
        /// `work` was squashed into `main` on the forge, as pull request 1.
        fn released(&self) {
            self.git(&["merge", "-q", "--squash", "work"]);
            self.git(&["commit", "-q", "-m", "Take it (#1)"]);
            let merge_commit = self.git(&["rev-parse", "HEAD"]);
            // Its file changed since: only the pull request proves it.
            std::fs::write(self.work.repo.join("a"), "b\n").unwrap();
            self.git(&["commit", "-q", "-a", "-m", "more"]);
            self.git(&["update-ref", "refs/remotes/origin/main", "main"]);
            self.knows(Ok(vec![MergedPullRequest {
                head: self.work.tip.clone(),
                merge_commit,
                ..elsewhere(1)
            }]));
        }
    }

    /// `git pull --rebase` writes the local base again; `origin` has the work.
    #[test]
    fn a_proof_holds_while_one_of_the_two_branches_still_has_the_work() {
        let bench = Bench::new();
        bench.released();
        assert!(bench.search().1.is_some());
        bench.git(&["update-ref", "refs/heads/main", "main~2"]);
        assert!(bench.restarted().is_some());
        // The local one, which never had it, says nothing for it.
        let behind = Bench::new();
        behind.released();
        behind.git(&["update-ref", "refs/heads/main", "main~2"]);
        assert!(behind.search().1.is_some());
        // Merged here and there, then written again here only.
        let both = Bench::new();
        both.git(&["merge", "-q", "--no-ff", "-m", "Take it", "work"]);
        both.git(&["update-ref", "refs/remotes/origin/main", "main"]);
        assert!(both.search().1.is_some());
        both.git(&["update-ref", "refs/heads/main", "main~1"]);
        assert!(both.restarted().is_some());
        for bench in [bench, behind, both] {
            bench.git(&["update-ref", "refs/remotes/origin/main", "main"]);
            assert_eq!(bench.restarted(), None);
        }
    }

    #[test]
    fn a_git_that_does_not_answer_takes_no_proof_back() {
        let bench = Bench::new();
        bench.released();
        assert!(bench.search().1.is_some());
        let away = bench.dir.path().join("away");
        std::fs::rename(&bench.work.repo, &away).unwrap();
        assert!(bench.restarted().is_some());
    }

    /// The base is judged where it was read, before anything else happened.
    #[test]
    fn a_merge_undone_while_it_was_looked_for_proves_nothing() {
        let bench = Bench::new();
        let commits = commits_of(&bench.work.repo, "main").unwrap();
        bench.released();
        bench.git(&[
            "merge", "-q", "--no-ff", "-X", "ours", "-m", "Take it", "work",
        ]);
        let search = Search {
            found: Arc::clone(&bench.found),
            file: None,
            work: bench.work.clone(),
            forge: None,
            ready: Arc::default(),
            time: SEARCH,
        };
        let pulls = search.merged();
        assert_eq!(search.held(&commits), None);
        assert_eq!(search.compare(&pulls, 0, &commits).0, None);
        let [local, _] = commits;
        assert_eq!(search.compare(&pulls, 0, &[None, local]).0, None);
        // Read now, it has it.
        let now = commits_of(&bench.work.repo, "main").unwrap();
        assert!(search.held(&now).is_some());
        assert!(search.compare(&pulls, 0, &now).0.is_some());
    }

    #[test]
    fn a_file_deleted_meanwhile_is_written_again_whole() {
        let mut bench = Bench::new();
        bench.git(&["merge", "-q", "--no-ff", "-m", "Take it", "work"]);
        bench.search();
        std::fs::remove_file(bench.file()).unwrap();
        bench.work.tip = bench.git(&["rev-parse", "main"]);
        bench.search();
        assert_eq!(read_file(&bench.file()).len(), 2);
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
            let mut bench = Bench::new();
            // Not the production deadline: only what is searched is judged here.
            bench.time = Duration::from_secs(600);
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

    /// A pull request of the branch `release`, made from `work` by `after` and
    /// squashed into `into`; `main` then changes the file of `work` again, so
    /// that only the pull request says anything. The base of `work` is an old
    /// branch.
    fn released_through(into: &str, after: &[&[&str]]) -> (Bench, MergedPullRequest) {
        let mut bench = Bench::new();
        bench.git(&["branch", "old-release"]);
        bench.work.base = "old-release".to_owned();
        bench.git(&["switch", "-q", "work"]);
        std::fs::write(bench.work.repo.join("b"), "b\n").unwrap();
        bench.git(&["add", "."]);
        bench.git(&["commit", "-q", "-m", "more work"]);
        bench.work.tip = bench.git(&["rev-parse", "HEAD"]);
        bench.git(&["switch", "-q", "-c", "release"]);
        std::fs::write(bench.work.repo.join("version"), "2\n").unwrap();
        bench.git(&["add", "."]);
        bench.git(&["commit", "-q", "-m", "version"]);
        for args in after {
            bench.git(args);
        }
        let head = bench.git(&["rev-parse", "HEAD"]);
        if into != "main" {
            bench.git(&["branch", into, "main"]);
        }
        bench.git(&["switch", "-q", into]);
        bench.git(&["merge", "-q", "--squash", "release"]);
        bench.git(&["commit", "-q", "-m", "Release (#1)"]);
        let merge_commit = bench.git(&["rev-parse", "HEAD"]);
        let remote = "refs/remotes/origin/main";
        bench.git(&["update-ref", remote, "main"]);
        bench.git(&["symbolic-ref", "refs/remotes/origin/HEAD", remote]);
        let pull = MergedPullRequest {
            head,
            merge_commit,
            base: into.to_owned(),
            ..elsewhere(1)
        };
        (bench, pull)
    }

    #[test]
    fn a_work_inside_a_release_leaves_the_list_whatever_its_base() {
        let moved: &[&[&str]] = &[&["mv", "a", "c"], &["commit", "-q", "-m", "move"]];
        let removed: &[&[&str]] = &[&["rm", "-q", "a"], &["commit", "-q", "-m", "remove"]];
        for after in [&[][..], moved, removed] {
            let (bench, pull) = released_through("main", after);
            bench.knows(Ok(vec![elsewhere(2), pull.clone()]));
            let proof = bench.search().1.unwrap();
            assert_eq!(proof.into, "main", "{after:?}");
            assert_eq!(
                proof.why, "inside pull request #1, merged into main",
                "{after:?}"
            );
            // Nothing becomes removable: that asks for more.
            if !after.is_empty() {
                let pulls = Ok(vec![pull]);
                let (repo, tip) = (&bench.work.repo, &bench.work.tip);
                assert!(acts::held_anyway(repo, Some("old-release"), tip, &pulls).is_err());
                assert!(acts::held_by_merged(repo, Some("main"), tip, &pulls).is_err());
            }
        }
    }

    /// Its commits were carried into two releases, and changed on the way: no
    /// diff says so any more.
    #[test]
    fn a_work_carried_into_merged_pull_requests_leaves_the_list() {
        let (bench, first) = released_through("main", &[]);
        let second = |bench: &Bench| {
            bench.git(&["switch", "-q", "work"]);
            std::fs::write(bench.work.repo.join("late"), "a late line\nanother\n").unwrap();
            bench.git(&["add", "."]);
            bench.git(&["commit", "-q", "-m", "late"]);
            bench.git(&["switch", "-q", "-c", "next", "main"]);
            bench.git(&["cherry-pick", "work"]);
            std::fs::write(bench.work.repo.join("late"), "a late line\nwritten again\n").unwrap();
            bench.git(&["commit", "-q", "-a", "--amend", "--no-edit"]);
            bench.git(&["rev-parse", "HEAD"])
        };
        let mut bench = bench;
        let head = second(&bench);
        bench.work.tip = bench.git(&["rev-parse", "work"]);
        bench.knows(Ok(vec![first.clone()]));
        // One commit is still nobody's but the branch `next`'s, which lacks
        // the others.
        assert_eq!(bench.search().1, None);
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["merge", "-q", "--squash", "next"]);
        bench.git(&["commit", "-q", "-m", "Release (#2)"]);
        let merge_commit = bench.git(&["rev-parse", "HEAD"]);
        bench.git(&["update-ref", "refs/remotes/origin/main", "main"]);
        let pulls = vec![
            MergedPullRequest {
                head,
                merge_commit,
                ..elsewhere(2)
            },
            first,
        ];
        bench.knows(Ok(pulls.clone()));
        let proof = bench.search().1.unwrap();
        assert_eq!(
            proof.why(),
            "taken over by pull requests #2 and #1, merged into main"
        );
        // No branch is deleted on it.
        let (repo, tip) = (&bench.work.repo, &bench.work.tip);
        assert!(acts::held_by_merged(repo, Some("main"), tip, &Ok(pulls)).is_err());
    }

    /// Carried into a merged pull request that took it back before its merge,
    /// or named like commits that are something else: it is nowhere.
    #[test]
    fn a_work_a_merged_pull_request_undid_or_only_looks_like_stays() {
        for undone in [true, false] {
            let mut bench = Bench::new();
            bench.git(&["switch", "-q", "work"]);
            std::fs::write(bench.work.repo.join("late"), "a late line\n").unwrap();
            bench.git(&["add", "."]);
            bench.git(&["commit", "-q", "-m", "late"]);
            bench.work.tip = bench.git(&["rev-parse", "HEAD"]);
            let own = bench.git(&["rev-list", "--reverse", "main..work"]);
            bench.git(&["switch", "-q", "-c", "release", "main"]);
            for commit in own.lines() {
                bench.git(&["cherry-pick", commit]);
                if !undone {
                    // The same author, date and subject, on another file.
                    let files = bench.git(&["diff", "--name-only", "HEAD^", "HEAD"]);
                    for file in files.lines() {
                        std::fs::remove_file(bench.work.repo.join(file)).unwrap();
                        let other = bench.work.repo.join(format!("other-{file}"));
                        std::fs::write(other, "something else\n").unwrap();
                    }
                    bench.git(&["add", "-A"]);
                    bench.git(&["commit", "-q", "--amend", "--no-edit"]);
                }
            }
            if undone {
                let range = "main..release";
                bench.git(&["revert", "--no-edit", range]);
                std::fs::write(bench.work.repo.join("rest"), "the rest\n").unwrap();
                bench.git(&["add", "."]);
                bench.git(&["commit", "-q", "-m", "the rest"]);
            }
            let head = bench.git(&["rev-parse", "HEAD"]);
            bench.git(&["switch", "-q", "main"]);
            bench.git(&["merge", "-q", "--squash", "release"]);
            bench.git(&["commit", "-q", "-m", "Release (#1)"]);
            let merge_commit = bench.git(&["rev-parse", "HEAD"]);
            let remote = "refs/remotes/origin/main";
            bench.git(&["update-ref", remote, "main"]);
            bench.git(&["symbolic-ref", "refs/remotes/origin/HEAD", remote]);
            let pull = MergedPullRequest {
                head,
                merge_commit,
                ..elsewhere(1)
            };
            let (repo, tip) = (&bench.work.repo, &bench.work.tip);
            let carried = carried(repo, &["main~1".to_owned()], tip).unwrap();
            assert!(carried.by(&[&pull.head]).is_some(), "it looks carried");
            assert_eq!(taken_by_merged(repo, Some("main"), tip, &[pull]), None);
            assert_eq!(taken_by_branch(repo, Some("main"), tip), None, "{undone}");
        }
    }

    /// `main` took the release the work started from as one commit, and the next
    /// release wrote one of its files again.
    #[test]
    fn a_work_started_from_a_release_leaves_the_list_with_the_next_one() {
        let mut bench = Bench::new();
        let commit = |bench: &Bench, files: &[(&str, &str)], message: &str| {
            for (file, text) in files {
                std::fs::write(bench.work.repo.join(file), text).unwrap();
            }
            bench.git(&["add", "-A"]);
            bench.git(&["commit", "-q", "-m", message]);
        };
        bench.git(&["switch", "-q", "-c", "old-release", "main"]);
        let theirs = [("theirs", "a line\n"), ("version", "version one\n")];
        commit(&bench, &theirs, "theirs");
        bench.git(&["switch", "-q", "-C", "work"]);
        let mine = [
            ("mine", "a line of work\nand another\n"),
            ("version", "version two\n"),
        ];
        commit(&bench, &mine, "mine");
        bench.work.tip = bench.git(&["rev-parse", "HEAD"]);
        bench.work.base = "old-release".to_owned();
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["merge", "-q", "--squash", "old-release"]);
        bench.git(&["commit", "-q", "-m", "Release (#1)"]);
        bench.git(&["switch", "-q", "-c", "release"]);
        bench.git(&["cherry-pick", "work"]);
        let next = [
            ("theirs", "written again\n"),
            ("version", "version three\n"),
        ];
        commit(&bench, &next, "version");
        let head = bench.git(&["rev-parse", "HEAD"]);
        bench.git(&["switch", "-q", "main"]);
        bench.git(&["merge", "-q", "--squash", "release"]);
        bench.git(&["commit", "-q", "-m", "Release (#2)"]);
        let merge_commit = bench.git(&["rev-parse", "HEAD"]);
        let remote = "refs/remotes/origin/main";
        bench.git(&["update-ref", remote, "main"]);
        bench.git(&["symbolic-ref", "refs/remotes/origin/HEAD", remote]);
        let pull = MergedPullRequest {
            head,
            merge_commit,
            ..elsewhere(2)
        };
        bench.knows(Ok(vec![pull.clone()]));
        assert_eq!(
            bench.search().1.unwrap().why(),
            "taken over by pull request #2, merged into main"
        );
        // No branch is deleted on it.
        let (repo, tip) = (&bench.work.repo, &bench.work.tip);
        assert!(acts::held_by_merged(repo, Some("old-release"), tip, &Ok(vec![pull])).is_err());
    }

    /// Nothing says that it landed: who went on with it, and how much of it is
    /// in the default branch, are said, and no proof is made of them.
    #[test]
    fn a_branch_that_went_on_with_a_work_is_named_and_proves_nothing() {
        let bench = Bench::new();
        std::fs::write(bench.work.repo.join("else"), "a line of main\n").unwrap();
        bench.git(&["switch", "-q", "work"]);
        std::fs::write(bench.work.repo.join("b"), "a line of work\nand one more\n").unwrap();
        bench.git(&["add", "b"]);
        bench.git(&["commit", "-q", "-m", "more work"]);
        let mut bench = bench;
        bench.work.tip = bench.git(&["rev-parse", "HEAD"]);
        bench.knows(Ok(Vec::new()));
        bench.git(&["branch", "same", "work"]);
        let landed = Landed {
            found: Arc::clone(&bench.found),
            file: None,
        };
        let hint = |bench: &Bench| {
            assert_eq!(bench.search().1, None);
            landed.hint(&bench.work)
        };
        assert_eq!(
            hint(&bench),
            Hint {
                taken_by: None,
                lines: Some(0)
            }
        );
        // Seen though neither the base nor the pull requests changed.
        bench.git(&["switch", "-q", "-c", "next"]);
        bench.git(&["commit", "-q", "--allow-empty", "-m", "go on"]);
        assert_eq!(hint(&bench).taken_by.as_deref(), Some("next"));
        // With the very commits, it went on though it wrote most of it again.
        std::fs::write(bench.work.repo.join("a"), "another\n").unwrap();
        std::fs::write(bench.work.repo.join("b"), "a line of work\n").unwrap();
        bench.git(&["commit", "-q", "-a", "-m", "write it again"]);
        assert_eq!(hint(&bench).taken_by.as_deref(), Some("next"));
        // On the branch of a mission, a worker that started from it is no taker.
        bench.git(&["branch", "mission/m", "work"]);
        bench.git(&["branch", "-m", "next", "worktree-next"]);
        assert_eq!(hint(&bench).taken_by, None);
        bench.git(&["branch", "-D", "mission/m"]);
        bench.git(&["branch", "-m", "worktree-next", "next"]);
        // One that undid it did not take it over.
        bench.git(&["rm", "-q", "a", "b"]);
        bench.git(&["commit", "-q", "-m", "undo the work"]);
        assert_eq!(hint(&bench).taken_by, None);
        bench.git(&["switch", "-q", "main"]);
        std::fs::write(bench.work.repo.join("moved"), "a line of work\n").unwrap();
        bench.git(&["add", "moved"]);
        bench.git(&["commit", "-q", "-m", "write it again"]);
        assert_eq!(hint(&bench).lines, Some(50));
    }

    #[test]
    fn a_work_put_back_whole_or_merged_elsewhere_stays_to_read() {
        let undone: &[&[&str]] = &[
            &["rm", "-q", "a", "b"],
            &["commit", "-q", "-m", "undo the work"],
        ];
        for (into, after) in [("main", undone), ("next", &[][..])] {
            let (bench, pull) = released_through(into, after);
            bench.knows(Ok(vec![pull]));
            assert_eq!(bench.search().1, None, "{into} {after:?}");
        }
        // Merged on the forge, not fetched here yet.
        let (bench, pull) = released_through("main", &[]);
        bench.git(&["update-ref", "refs/remotes/origin/main", "main~1"]);
        bench.knows(Ok(vec![pull]));
        assert_eq!(bench.search().1, None);
    }
}
