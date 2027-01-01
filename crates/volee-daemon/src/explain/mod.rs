//! The explanation of a finished work (ADR 0092): asked of the read-only
//! session of the AI review, alone or in one pass with the review, checked
//! against git, kept per commit, and given with what it cost.
//!
//! It is an opinion and gates nothing. It is asked only when the person
//! asks, unless their setting says ahead of time ([`When`]); its default,
//! for everybody, is only on a key. One commit is explained once: asking
//! again for the same one costs nothing and gives the same answer, and one
//! more commit leaves what was written as the explanation "of" the older
//! one, never shown as current.

pub(crate) mod acts;
pub(crate) mod gitread;
pub(crate) mod kept;
pub(crate) mod read;
pub(crate) mod session;
pub(crate) mod tongue;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use volee_proto::explain::{Ask, Estimate, ExplainView, Explanation, MOST_DIFF_BYTES, State};

use crate::review::{Joined, Reviews, Target, now, read_review};
use kept::{Entry, Figure, Files};
use session::{Asked, Failure, Session, Subject};

/// When an explanation is written without being asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum When {
    /// Never: only when the person asks. The default, for everybody.
    #[default]
    OnAKey,
    /// When the work finishes, if it touches several parts.
    SeveralParts,
    /// When the work finishes.
    Always,
}

impl When {
    /// What `word` says; anything else is only on a key.
    pub(crate) fn of(word: &str) -> Self {
        match word {
            "several_parts" => Self::SeveralParts,
            "always" => Self::Always,
            _ => Self::OnAKey,
        }
    }

    /// Its word in the settings.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::OnAKey => "on_a_key",
            Self::SeveralParts => "several_parts",
            Self::Always => "always",
        }
    }
}

/// A fact of the moment, asked when it is needed.
pub(crate) type Said<T> = Box<dyn Fn() -> T + Send + Sync>;

/// A count read for a target at a commit.
pub(crate) type Counted = Box<dyn Fn(&Target, &str) -> u32 + Send + Sync>;

/// What the service asks of the rest of the daemon.
pub(crate) struct Facts {
    /// The language of the person, chosen or guessed; English when absent.
    /// It is data: it is bounded before it is written in a request.
    pub(crate) language: Said<Option<String>>,
    /// How many parts of the repository the change of a target touches at a
    /// commit, as `change.parts` counts them.
    pub(crate) parts: Counted,
    /// The setting, as it is now.
    pub(crate) when: Said<When>,
}

impl Default for Facts {
    fn default() -> Self {
        Self {
            language: Box::new(|| None),
            parts: Box::new(|_, _| 0),
            when: Box::new(When::default),
        }
    }
}

/// The facts as the daemon has them.
pub(crate) fn facts_of(shared: &Arc<crate::server::Shared>) -> Facts {
    let live = Arc::clone(&shared.live);
    let speaks = Arc::clone(&shared.live);
    Facts {
        // The language of the AI: the person's choice, else a guess, else
        // nothing, which is English here (ADR 0091).
        language: Box::new(move || speaks.language().told().map(str::to_owned)),
        // The count `change.parts` gives: one fact for the setting, the
        // drawing of the parts and the line of the flow.
        parts: Box::new(|target, tip| {
            let params = volee_proto::change::PartsParams {
                session_id: String::new(),
                from: None,
                to: Some(tip.to_owned()),
            };
            crate::work::change::read_parts(&volee_git::GitCli::new(), target, &params)
                .map_or(0, |parts| parts.touched)
        }),
        when: Box::new(move || When::of(&live.word(SETTING))),
    }
}

/// The setting that says when an explanation is written without being asked.
pub(crate) const SETTING: &str = volee_config::settings::EXPLAIN;

type Key = (String, String);

struct Writing {
    tip: String,
    ask: Ask,
    since: i64,
    stop: Arc<AtomicBool>,
}

#[derive(Default)]
struct Known {
    writing: HashMap<Key, Writing>,
    /// Why the last session of a branch gave nothing, and for which commit.
    failed: HashMap<Key, (String, String)>,
    /// The size of the diff of a commit against a base.
    sizes: HashMap<(String, String, String), u64>,
    /// The commits nothing more is decided for by itself: explained, being
    /// explained, failed, or left to the person.
    settled: HashSet<[String; 3]>,
    passed: Vec<[String; 3]>,
}

/// The service.
pub(crate) struct Explains {
    files: Files,
    session: Arc<dyn Session>,
    reviews: Arc<Reviews>,
    facts: Facts,
    known: Mutex<Known>,
}

impl std::fmt::Debug for Explains {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Explains").finish_non_exhaustive()
    }
}

/// The three sizes of the estimate: a diff under 5 KB, under 40 KB, larger.
const SIZES: [u64; 2] = [5 * 1024, 40 * 1024];

/// What one session of each kind cost on 2027-01-01, through this code, on
/// the three made-up changes of the trial (2 KB, 19 KB and 125 KB of diff,
/// the small model, Claude Code 2.1.358): seconds, tokens read and tokens
/// written, for each ask of [`Ask::ALL`] and each size. One session each:
/// the figures of this machine replace them as soon as it has some.
const TRIAL: [[(u32, u64, u64); 3]; 3] = [
    [(19, 53_000, 3800), (35, 73_000, 7900), (33, 138_000, 7000)],
    [(21, 38_000, 4600), (29, 69_000, 6700), (40, 279_000, 8800)],
    [(9, 22_000, 1700), (21, 42_000, 4400), (24, 140_000, 5200)],
];

fn size_of(diff_bytes: u64) -> usize {
    SIZES.iter().filter(|most| diff_bytes >= **most).count()
}

fn median<T: Copy + Ord>(mut values: Vec<T>) -> Option<T> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

/// What each ask is expected to cost for a diff of `diff_bytes`: what the
/// sessions of this machine cost for a change of that size, when it has
/// some, and the figures of the trial otherwise.
pub(crate) fn estimates(diff_bytes: u64, figures: &[Figure]) -> Vec<Estimate> {
    let size = size_of(diff_bytes);
    Ask::ALL
        .iter()
        .zip(TRIAL)
        .map(|(ask, trial)| {
            let own: Vec<&Figure> = figures
                .iter()
                .filter(|figure| figure.ask == *ask && size_of(figure.diff_bytes) == size)
                .collect();
            let (seconds, read_tokens, written_tokens) = trial[size];
            let seconds = median(own.iter().map(|f| f.seconds).collect()).unwrap_or(seconds);
            let read = median(own.iter().map(|f| f.read_tokens).collect());
            let written = median(own.iter().map(|f| f.written_tokens).collect());
            Estimate {
                ask: *ask,
                seconds,
                read_tokens: read.unwrap_or(read_tokens),
                written_tokens: written.unwrap_or(written_tokens),
                sessions: u32::try_from(own.len()).unwrap_or(u32::MAX),
            }
        })
        .collect()
}

/// The diff of `tip` against the base of `target`.
pub(crate) fn diff_of(target: &Target, tip: &str) -> Option<String> {
    gitread::diff(&target.cwd, &target.base, tip)
}

fn too_large(diff_bytes: u64) -> String {
    let least = if diff_bytes >= crate::review::MOST_PRINTED {
        "at least "
    } else {
        ""
    };
    format!(
        "the diff is {least}{} KB, more than the {} KB one session is asked to explain: nothing \
         is asked. The parts touched stay.",
        diff_bytes / 1024,
        MOST_DIFF_BYTES / 1024
    )
}

impl Explains {
    /// The service that keeps its files in `state`, the folder of volee's
    /// database.
    pub(crate) fn open(
        state: &Path,
        session: Arc<dyn Session>,
        reviews: Arc<Reviews>,
        facts: Facts,
    ) -> Self {
        let files = Files::in_state(state);
        let known = Known {
            passed: files.passed(),
            ..Known::default()
        };
        Self {
            files,
            session,
            reviews,
            facts,
            known: Mutex::new(known),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn key(target: &Target) -> Key {
        (target.repo_key(), target.branch.clone())
    }

    /// The size of the diff of `tip`, in bytes. Git is asked once per commit.
    fn diff_bytes(&self, target: &Target, tip: &str) -> u64 {
        let key = (target.repo_key(), target.base.clone(), tip.to_owned());
        if let Some(size) = self.known().sizes.get(&key) {
            return *size;
        }
        let size = match diff_of(target, tip) {
            Some(diff) => diff.len() as u64,
            // Git reads the two commits and gives no diff: it is more than
            // volee keeps of one answer, so it is at least that large.
            None if gitread::count(&target.cwd, &target.base, tip).is_some() => {
                crate::review::MOST_PRINTED
            }
            None => return 0,
        };
        let mut known = self.known();
        if known.sizes.len() > 400 {
            known.sizes.clear();
        }
        known.sizes.insert(key, size);
        size
    }

    /// The explanation of the branch of `target`, as it is now. Nothing is
    /// asked. Blocking (git, a file).
    pub(crate) fn view(&self, target: &Target, message: Option<String>) -> ExplainView {
        let Some(tip) = target.tip() else {
            return ExplainView {
                message: Some("the branch has no tip".to_owned()),
                ..ExplainView::default()
            };
        };
        let key = Self::key(target);
        let diff_bytes = self.diff_bytes(target, &tip);
        let entries = self.files.of(&key.0, &key.1);
        let newest = entries.last().cloned();
        let of_tip = entries.into_iter().find(|entry| entry.tip == tip);
        let mut view = ExplainView {
            tip: Some(tip.clone()),
            diff_bytes,
            estimates: if diff_bytes > MOST_DIFF_BYTES {
                Vec::new()
            } else {
                estimates(diff_bytes, &self.files.figures())
            },
            message,
            language: tongue::bounded((self.facts.language)().as_deref()),
            when: (self.facts.when)().word().to_owned(),
            ..ExplainView::default()
        };
        let known = self.known();
        let writing = known.writing.get(&key).filter(|writing| writing.tip == tip);
        let failed = known.failed.get(&key).filter(|failed| failed.0 == tip);
        let shown = of_tip.or(newest);
        if let Some(entry) = &shown {
            view.current = entry.tip == tip;
            view.of = Some(entry.tip.clone());
            view.explanation = Some(entry.explanation.clone());
        }
        if let Some(writing) = writing {
            view.state = State::Writing;
            view.since = Some(writing.since);
            view.asked = Some(writing.ask);
        } else if view.current {
            view.state = State::Written;
        } else if let Some((_, why)) = failed {
            view.state = State::Failed;
            view.message = view.message.or_else(|| Some(why.clone()));
        } else if diff_bytes > MOST_DIFF_BYTES {
            view.state = State::TooLarge;
            view.message = view.message.or_else(|| Some(too_large(diff_bytes)));
        } else if shown.is_some() {
            view.state = State::Written;
        }
        view
    }

    /// Asks for the explanation of the branch at its tip, alone or with the
    /// review in one pass. Nothing is asked when that commit has one, unless
    /// `again`. Blocking (git, the rules); the session runs on `handle`.
    pub(crate) fn request(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        target: &Target,
        ask: Ask,
        again: bool,
    ) -> ExplainView {
        let said = self.start(handle, target, ask, again, true);
        self.view(target, said.err())
    }

    /// Starts a session when one is due, or says why none was started.
    fn start(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        target: &Target,
        ask: Ask,
        again: bool,
        asked: bool,
    ) -> Result<Option<i64>, String> {
        if ask == Ask::Review {
            return Err("the review alone is asked with `review.request`".to_owned());
        }
        if !self.reviews.enabled() {
            return Err("reviews are switched off (review.enabled in config.lua)".to_owned());
        }
        let tip = target.tip().ok_or("the branch has no tip")?;
        let key = Self::key(target);
        let diff_bytes = self.diff_bytes(target, &tip);
        if diff_bytes > MOST_DIFF_BYTES {
            return Err(too_large(diff_bytes));
        }
        let has_one = self.files.of(&key.0, &key.1).iter().any(|e| e.tip == tip);
        if has_one && !again {
            return Err("this commit has its explanation already: nothing was asked".to_owned());
        }
        if self.known().writing.contains_key(&key) {
            return Err("an explanation of this branch is being written".to_owned());
        }
        let plan = self.reviews.plan(target, &tip);
        // The one pass carries the review only when this commit has none.
        let (joined, said) = match ask {
            Ask::Both if plan.reviewers == 0 => (
                None,
                Some("the rules skip the review of this change: the explanation is asked alone"),
            ),
            Ask::Both => match self.reviews.join(target, &tip, &plan, asked) {
                Joined::Began(id) => (Some(id), None),
                Joined::Exists => (
                    None,
                    Some("this commit has a review already: the explanation is asked alone"),
                ),
            },
            _ => (None, None),
        };
        let writing = Writing {
            tip: tip.clone(),
            ask: if joined.is_some() {
                Ask::Both
            } else {
                Ask::Explain
            },
            since: now(),
            stop: Arc::new(AtomicBool::new(false)),
        };
        let stop = Arc::clone(&writing.stop);
        let ask = writing.ask;
        {
            let mut known = self.known();
            if known.writing.contains_key(&key) {
                drop(known);
                if let Some(id) = joined {
                    self.reviews
                        .joined(id, Err("another session took it".to_owned()));
                }
                return Err("an explanation of this branch is being written".to_owned());
            }
            known.failed.remove(&key);
            known
                .settled
                .insert([key.0.clone(), key.1.clone(), tip.clone()]);
            known.writing.insert(key.clone(), writing);
        }
        let service = Arc::clone(self);
        let target = target.clone();
        let model = plan.model;
        handle.spawn(async move {
            let slots = service.reviews.slots();
            let Ok(_slot) = slots.acquire_owned().await else {
                return;
            };
            let run = Arc::clone(&service);
            let work = Work {
                target,
                tip,
                ask,
                model,
                joined,
                diff_bytes,
            };
            let ended = tokio::task::spawn_blocking(move || run.write(&work, &stop)).await;
            if let Err(error) = ended {
                tracing::warn!(%error, "the task of an explanation failed");
                service.known().writing.remove(&key);
            }
        });
        said.map_or(Ok(joined), |said| Err(said.to_owned()))
    }

    /// Runs the session of `work` to its end and keeps what came of it.
    fn write(&self, work: &Work, stop: &AtomicBool) {
        let key = Self::key(&work.target);
        let outcome = if stop.load(Ordering::Relaxed) {
            Err(Failure::Stopped)
        } else {
            self.ask(work, stop)
        };
        let failed = match outcome {
            Ok(()) => None,
            Err(Failure::Stopped) => Some("stopped by the person".to_owned()),
            Err(Failure::Failed(why)) => Some(why),
        };
        if let (Some(id), Some(why)) = (work.joined, &failed) {
            self.reviews.joined(id, Err(why.clone()));
        }
        let mut known = self.known();
        known.writing.remove(&key);
        if let Some(why) = failed {
            tracing::info!(%why, "an explanation was not written");
            known.failed.insert(key, (work.tip.clone(), why));
        }
    }

    fn ask(&self, work: &Work, stop: &AtomicBool) -> Result<(), Failure> {
        let target = &work.target;
        let language = tongue::bounded((self.facts.language)().as_deref());
        let subject = Subject {
            base: &target.base,
            tip: &work.tip,
            language: &language,
            model: &work.model,
        };
        let commits = gitread::commits(&target.cwd, &target.base, &work.tip);
        let (Some(commits), Some(diff)) = (commits, diff_of(target, &work.tip)) else {
            return Err(Failure::Failed("git could not read the change".to_owned()));
        };
        let asked = Asked {
            cwd: target.cwd.clone(),
            args: session::args_of(
                &subject,
                work.ask,
                &gitread::instructions(&target.cwd, &target.base).text,
            ),
            input: Some(session::prompt(
                &subject,
                work.ask,
                session::Depth::Quick,
                &commits,
                &diff,
            )),
        };
        let answered = self.session.run(&asked, stop)?;
        let (findings, answer) = if work.ask == Ask::Both {
            read::cut(&answered.text)
        } else {
            ("", Some(answered.text.as_str()))
        };
        if let Some(id) = work.joined {
            // The findings are the review's: they are kept whatever comes of
            // the explanation.
            let mut file_at = |file: &str| gitread::blob(&target.cwd, &work.tip, file);
            let found = read_review(findings, &target.cwd, &mut file_at);
            let raw = format!("## low\n{}", findings.trim());
            self.reviews.joined(id, Ok((raw, answered.cost.usd, found)));
        }
        let figure = Figure {
            ask: work.ask,
            diff_bytes: work.diff_bytes,
            seconds: answered.cost.seconds,
            read_tokens: answered.cost.read_tokens,
            written_tokens: answered.cost.written_tokens,
        };
        if let Err(error) = self.files.measured(figure) {
            tracing::warn!(%error, "cannot remember what a session cost");
        }
        let Some(answer) = answer.filter(|answer| !answer.trim().is_empty()) else {
            // The review is kept, so the joined id is not failed by the caller.
            self.known().failed.insert(
                Self::key(target),
                (
                    work.tip.clone(),
                    "the session wrote the review and no explanation".to_owned(),
                ),
            );
            return Ok(());
        };
        let mut lines = |file: &str| {
            gitread::blob(&target.cwd, &work.tip, file)
                .map(|text| text.lines().map(str::to_owned).collect())
        };
        let parts = (self.facts.parts)(target, &work.tip);
        let mut explanation: Explanation = read::read(answer, &mut lines, parts, &language);
        explanation.with_review = work.joined.is_some();
        explanation.cost = answered.cost;
        explanation.at = now();
        let entry = Entry {
            tip: work.tip.clone(),
            base: target.base.clone(),
            ask: work.ask,
            explanation,
        };
        let key = Self::key(target);
        let kept = self
            .files
            .keep(&key.0, &key.1, entry)
            .map_err(Failure::Failed);
        // One more file may be one too many: the branches that are over go.
        self.files.sweep_when_due();
        kept
    }

    /// Stops the writing of the branch of `target`: the session volee
    /// started for it is told to end, by its own pid. Blocking.
    pub(crate) fn stop(&self, target: &Target) -> ExplainView {
        let said = match self.known().writing.get(&Self::key(target)) {
            Some(writing) => {
                writing.stop.store(true, Ordering::Relaxed);
                "the writing is being stopped"
            }
            None => "nothing is being written for this branch",
        };
        self.view(target, Some(said.to_owned()))
    }

    /// What is done by itself for a work that just finished: nothing unless
    /// the setting says ahead of time. `review` says the automatic review is
    /// due for it too: it is then asked in the same session, and this
    /// returns true when the review is taken care of here. A work that is
    /// left to the person stays so when the setting changes. Blocking.
    pub(crate) fn finished(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        target: &Target,
        review: bool,
    ) -> bool {
        let Some(tip) = target.tip() else {
            return false;
        };
        let work = [target.repo_key(), target.branch.clone(), tip.clone()];
        {
            let known = self.known();
            if known.settled.contains(&work) || known.passed.contains(&work) {
                return false;
            }
        }
        let ahead = match (self.facts.when)() {
            When::OnAKey => false,
            When::Always => true,
            When::SeveralParts => (self.facts.parts)(target, &tip) > 1,
        };
        let has_one = || {
            let entries = self.files.of(&work[0], &work[1]);
            entries.iter().any(|entry| entry.tip == tip)
        };
        if !ahead || has_one() {
            let mut known = self.known();
            known.settled.insert(work.clone());
            if !ahead {
                known.passed.push(work);
                let mut passed = std::mem::take(&mut known.passed);
                if let Err(error) = self.files.keep_passed(&mut passed) {
                    tracing::warn!(%error, "cannot remember a work that is not explained");
                }
                known.passed = passed;
            }
            return false;
        }
        let ask = if review { Ask::Both } else { Ask::Explain };
        let started = self.start(handle, target, ask, false, false);
        self.known().settled.insert(work);
        matches!(started, Ok(Some(_)))
    }
}

struct Work {
    target: Target,
    tip: String,
    ask: Ask,
    model: String,
    joined: Option<i64>,
    diff_bytes: u64,
}

#[cfg(test)]
mod tests;
