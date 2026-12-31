//! git is read one repository beside the other: one that does not answer holds back its
//! own agents, and nobody else's.
//!
//! - A repository has one run at a time, which asks its questions one after the other.
//! - [`AT_ONCE`] runs at most hold a place. A run whose question has been open for
//!   [`GIVES_UP`] gives its place up: the reading goes on without it, and its answer
//!   comes later. So a reading waits at most [`GIVES_UP`] for each [`AT_ONCE`]
//!   repositories that fall silent together, which is 6 seconds for ten of them, and
//!   nothing for those that were silent already.
//! - The first silence of a run ends it: the other questions would only wait as long.
//!   The repository is asked again after [`FIRST_RETRY`], then after twice as long each
//!   time, [`LAST_RETRY`] at most, and at once when somebody acts there.
//! - A folder that is silent while the others answer is asked by itself, beside them. So
//!   a repository has two git commands at most, and one that hangs is never asked twice.
//! - Slow is not silent. A question is asked once for a listing, and a repository that took
//!   longer than [`GIVES_UP`] to read is left alone for as long as it took, [`LAST_RETRY`]
//!   at most: its numbers are older, and git does not run there all the time. Only what was
//!   just read rests: what was not is asked. An agent that comes to rest, or delivers, has
//!   its folder read at once.
//! - An act waits for one answer asked after it ([`Call`]), not for a moment when git does
//!   nothing: its questions are asked next, whatever the run or the rest of the repository.
//! - What was just answered is not asked again. While agents work, their hooks bring a
//!   listing more than once a second, and nothing a listing shows changed in most folders:
//!   a folder that answered less than [`FRESH`] ago is asked again only when one of those
//!   it is asked for moved in a listing since, came to rest, when what git keeps of it
//!   moved (a commit, a checkout, its index, its base: read without a process), or when
//!   somebody acts there. So only a file that is edited and not added shows later.
//!   Counted in 0.32.0 with 40 agents at work: one `git status` for each folder at each
//!   listing was 58 commands a second, twice what 0.31.0 ran.
//! - Where every agent rests, the answer holds longer ([`FRESH_AT_REST`]): the daemon's own
//!   round asks such a folder every ten seconds, not five. Counted in 0.33.0 with 40 agents
//!   at rest: one `git status` for each folder at each round was 7.7 commands a second,
//!   where 0.31.0, whose rounds were late, ran 5.9.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::watch;
use volee_git::{GitError, Leash};
use volee_proto::records::Seat;
use volee_proto::reread::GitSilence;

use super::silence::{Asked, Failure};
use super::{Bases, CachedFacts, Facts, GitFacts, Sources};

/// How many repositories are read at once.
const AT_ONCE: usize = 4;

/// How long a question keeps the place of its repository.
const GIVES_UP: Duration = Duration::from_secs(2);

/// How long the answer of a folder holds while nobody it is asked for moved and git keeps
/// nothing new of it: what an agent at work edits, and does not commit, shows that much
/// later at most.
const FRESH: Duration = Duration::from_secs(2);

/// How long it holds where every agent it is asked for rests, on the same conditions. The
/// daemon's own round comes every five seconds: an answer that is one round old holds, one
/// that is two rounds old does not, so such a folder is asked every ten seconds. What the
/// person edits by hand there, and does not add, shows that much later at most; an act and
/// a view asked now read again (ADR 0083).
const FRESH_AT_REST: Duration = Duration::from_secs(9);

/// How long a silent repository is left alone, the first time and at most.
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LAST_RETRY: Duration = Duration::from_secs(60);

/// What git is asked.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Question {
    /// What the work in this folder is.
    Work(PathBuf),
    /// Whether something in this folder is not on this branch.
    Left(PathBuf, String),
}

impl Question {
    fn folder(&self) -> &Path {
        match self {
            Self::Work(folder) | Self::Left(folder, _) => folder,
        }
    }
}

/// For whom it is asked.
#[derive(Clone, Debug, Default)]
struct For {
    /// One of them ended: whether its work landed is looked for too.
    ended: bool,
    sessions: Vec<String>,
    /// The listing the last of them came to rest in, 0 when none did.
    rested: u64,
    /// The listing the last of them moved in, 0 when none is known to have. `None` when
    /// the reading does not say: the question is asked at each listing.
    moved: Option<u64>,
    /// Every one of them rests, as far as the reading says: `false` when it does not.
    still: bool,
}

type Asks = Vec<(Question, For)>;

/// The questions of a reading, by repository.
#[derive(Clone, Debug, Default)]
pub(super) struct Wanted(HashMap<PathBuf, Asks>);

impl Wanted {
    pub(super) fn add(&mut self, question: Question, session: &str, ended: bool) {
        let asks = self.0.entry(root_of(question.folder())).or_default();
        let at = asks.iter().position(|(asked, _)| *asked == question);
        let at = at.unwrap_or_else(|| {
            asks.push((question, For::default()));
            asks.len() - 1
        });
        let whom = &mut asks[at].1;
        whom.ended |= ended;
        whom.sessions.push(session.to_owned());
    }

    /// Notes the listing in which each of these sessions came to rest: what they did is
    /// read at once.
    pub(super) fn rested(&mut self, sessions: &HashMap<&str, u64>) {
        for (_, whom) in self.0.values_mut().flatten() {
            let its = whom.sessions.iter();
            let its = its.filter_map(|session| sessions.get(session.as_str()));
            whom.rested = its.copied().max().unwrap_or_default();
        }
    }

    /// Notes the listing in which each of these sessions last moved: a folder nobody moved
    /// in since its answer is not asked again at once ([`FRESH`]).
    pub(super) fn moved(&mut self, sessions: &HashMap<String, u64>) {
        for (_, whom) in self.0.values_mut().flatten() {
            let its = whom.sessions.iter();
            let its = its.filter_map(|session| sessions.get(session));
            whom.moved = Some(its.copied().max().unwrap_or_default());
        }
    }

    /// Notes the folders that are asked only for sessions that are `resting`: their answer
    /// holds longer ([`FRESH_AT_REST`]).
    pub(super) fn at_rest(&mut self, resting: &HashSet<&str>) {
        for (_, whom) in self.0.values_mut().flatten() {
            let mut its = whom.sessions.iter();
            whom.still = its.all(|session| resting.contains(session.as_str()));
        }
    }

    /// The folders git has not `said` a thing of since those it is asked for moved, though
    /// it did not fail there: it is still at it.
    pub(super) fn late(
        &self,
        said: &HashMap<Question, Answer>,
        answers: &Answers,
    ) -> HashSet<PathBuf> {
        let late = self.0.values().flatten().filter(|(question, whom)| {
            let sessions = whom.sessions.iter().map(String::as_str);
            let behind = |it: &Answer| it.said.is_ok() && answers.is_behind(it, sessions);
            said.get(question).is_none_or(behind)
        });
        late.map(|(question, _)| question.folder().to_owned())
            .collect()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn extend(&mut self, other: Self) {
        for (root, asks) in other.0 {
            self.0.entry(root).or_default().extend(asks);
        }
    }
}

/// The repository a folder is in, the same through a link. No program runs.
pub(super) fn root_of(folder: &Path) -> PathBuf {
    let root = volee_git::main_checkout(folder).unwrap_or_else(|| folder.to_owned());
    root.canonicalize().unwrap_or(root)
}

/// What git said.
#[derive(Clone, Debug)]
pub(super) enum Said {
    Work(Box<Worked>),
    Left(bool),
}

/// What the work in a folder is.
#[derive(Clone, Debug, Default)]
pub(super) struct Worked {
    pub(super) read: Option<Facts>,
    /// The numbers once it was looked for whether the work landed, when somebody who did
    /// it ended.
    pub(super) landed: Option<GitFacts>,
}

#[derive(Clone, Debug)]
pub(super) struct Answer {
    /// The listing it was asked after.
    of: u64,
    /// When it was asked.
    asked: Instant,
    pub(super) said: Result<Said, Failure>,
}

/// An act that waits for git.
#[derive(Clone, Copy, Debug)]
pub(super) struct Call {
    pub(super) at: Instant,
    /// The last listing before it in which something moved.
    pub(super) listed: u64,
}

impl Answer {
    /// Whether an act may rest on it: it was asked after `call`, and knows what had moved
    /// then. That git failed is an answer too, which the act is refused for.
    fn is_for(&self, call: Call) -> bool {
        self.asked >= call.at && (self.of >= call.listed || self.said.is_err())
    }
}

/// What git said last, for the reading that puts the cards together.
#[derive(Debug, Default)]
pub(super) struct Answers {
    /// The listing of this reading.
    pub(super) count: u64,
    /// The listing each session last moved in.
    pub(super) moved: HashMap<String, u64>,
    pub(super) all: HashMap<Question, Answer>,
    /// The folders of workers where it is not known yet whether they delivered.
    pub(super) late: HashSet<PathBuf>,
}

impl Answers {
    pub(super) fn work(&self, folder: &Path) -> Option<&Answer> {
        self.all.get(&Question::Work(folder.to_owned()))
    }

    /// Whether one of `sessions` moved since `answer`: its repository is still being
    /// read, and these numbers are of before.
    pub(super) fn is_behind<'a>(
        &self,
        answer: &Answer,
        mut sessions: impl Iterator<Item = &'a str>,
    ) -> bool {
        let moved = |session: &str| self.moved.get(session).is_some_and(|at| *at > answer.of);
        answer.of < self.count && sessions.any(moved)
    }

    /// Whether something in the folder of `seat` is not on its branch, by what git said
    /// last. In doubt, yes.
    pub(super) fn left(&self, seat: &Seat) -> bool {
        let asked = Question::Left(seat.folder.clone(), seat.branch.clone());
        let answer = self.all.get(&asked).map(|it| &it.said);
        !matches!(answer, Some(Ok(Said::Left(false))))
    }
}

/// What is remembered of a repository, so that git is asked less.
#[derive(Default)]
pub(super) struct Cache {
    /// For each branch, the last tip seen with commits of its own: the
    /// memory that proves a merge once that commit is part of the base
    /// branch (also kept in `SQLite`, which outlives the daemon).
    pub(super) tips: HashMap<(PathBuf, String), String>,
    /// The git facts of each session's directory, while its fingerprint
    /// holds.
    pub(super) facts: HashMap<PathBuf, CachedFacts>,
}

/// The questions being asked in one repository.
struct Run {
    asks: Asks,
    /// The one asked now, and since when git is at it.
    at: usize,
    asked: Asked,
    /// When that question was asked, and after which listing.
    from: Instant,
    of: u64,
    /// Whether an act waits for its answer, or somebody who came to rest.
    urged: bool,
    /// Whether one was asked that nobody waited for.
    routine: bool,
    /// What the last reading knew, for the questions to come.
    bases: Arc<Bases>,
    count: u64,
    /// Whether a reading waits for it.
    awaited: bool,
    /// What ends the question asked now, and the run with it: an act waits behind it.
    leash: Arc<Leash>,
}

impl Run {
    fn has(&self, question: &Question) -> bool {
        self.asks.iter().any(|(one, _)| one == question)
    }

    /// Has `question` asked next, unless what is asked now is it, for `call` already. Says
    /// whether it is still to be asked.
    fn hurry(&mut self, question: &Question, call: Call) -> bool {
        let its = |(one, _): &(Question, For)| one == question;
        if self.asks.get(self.at).is_some_and(its) && self.from >= call.at && self.of >= call.listed
        {
            self.urged = true;
            return false;
        }
        let Some(at) = self.asks.iter().rposition(its) else {
            return true;
        };
        let ask = if at > self.at {
            self.asks.remove(at)
        } else {
            self.asks[at].clone()
        };
        self.asks.insert(self.at + 1, ask);
        true
    }
}

/// When something that was silent is asked again.
#[derive(Clone, Debug)]
struct Retry {
    question: Question,
    at: Instant,
    wait: Duration,
    /// When the question that met the silence was asked.
    asked: Instant,
    failure: Failure,
}

/// A slow repository is left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rest {
    /// What was asked since then rests.
    since: Instant,
    until: Instant,
}

impl Rest {
    /// The rest after a run that `started` and is over `now`, as long as it took. One that
    /// asked what did not rest goes on with the rest `before` it: all of it rests together.
    fn after(started: Instant, now: Instant, before: Option<Self>) -> Self {
        let before = before.filter(|rest| rest.until > now);
        let since = before.map_or(started, |rest| rest.since);
        let until = now + (now - since).min(LAST_RETRY);
        Self { since, until }
    }
}

#[derive(Default)]
struct Repo {
    cache: Arc<Mutex<Cache>>,
    /// What the last reading asked here.
    asks: Vec<Question>,
    /// What an act waits for, or somebody who came to rest: asked first, and even while the
    /// repository rests.
    urged: HashSet<Question>,
    rests: Option<Rest>,
    answers: HashMap<Question, Answer>,
    /// Since when each question gets no answer.
    since: HashMap<Question, i64>,
    run: Option<Run>,
    /// The run of a folder that is silent by itself.
    beside: Option<Run>,
    /// Nothing answers here.
    silent: Option<Retry>,
    /// The questions that are silent while the others are answered.
    apart: HashMap<Question, Retry>,
    /// A defect of volee, for the next reading to say.
    broke: Option<String>,
}

impl Repo {
    fn fails(
        &mut self,
        question: &Question,
        failure: &Failure,
        (of, asked): (u64, Instant),
    ) -> Failure {
        let mut failure = failure.clone();
        let since = self.since.entry(question.clone());
        failure.silence.since = *since.or_insert(failure.silence.since);
        let answer = Answer {
            of,
            asked,
            said: Err(failure.clone()),
        };
        self.answers.insert(question.clone(), answer);
        failure
    }

    /// The last answer; that of its repository when it was never asked there.
    fn answer(&self, question: &Question) -> Option<Answer> {
        let known = self.answers.get(question).cloned();
        known.or_else(|| {
            let retry = self.silent.as_ref()?;
            Some(Answer {
                of: 0,
                asked: retry.asked,
                said: Err(retry.failure.clone()),
            })
        })
    }

    /// Whether `question` is to be asked after the listing `count`, for `whom`. `fresh`
    /// is how long an answer holds while none of them moved, and `at_rest` while all of
    /// them rest.
    fn is_due(
        &self,
        (question, whom): &(Question, For),
        count: u64,
        now: Instant,
        (fresh, at_rest): (Duration, Duration),
    ) -> bool {
        let fresh = if whom.still { at_rest } else { fresh };
        let Some(answer) = self.answers.get(question) else {
            return true;
        };
        let rest = self.rests.filter(|rest| rest.until > now);
        let rests = rest.is_some_and(|rest| answer.asked >= rest.since);
        // git answered a moment ago, and neither a listing nor what git keeps of the
        // folder shows a thing since.
        let holds = answer.said.is_ok()
            && whom.moved.is_some_and(|moved| moved <= answer.of)
            && now.saturating_duration_since(answer.asked) < fresh
            && self.is_still(question);
        self.urged.contains(question) || answer.of < count && !rests && !holds
    }

    /// Whether nothing git keeps of the folder of `question` moved since its facts were
    /// read ([`CachedFacts::still`]). In doubt it did: no facts are kept, or a run reads
    /// there now.
    fn is_still(&self, question: &Question) -> bool {
        let Question::Work(folder) = question else {
            return false;
        };
        let (Some(top), Ok(cache)) = (super::git_root(folder), self.cache.try_lock()) else {
            return false;
        };
        cache
            .facts
            .get(folder)
            .is_some_and(|facts| facts.still(&top))
    }

    /// Has the folder of whoever came to rest since it was read asked first.
    fn hurry_for(&mut self, asks: &Asks) {
        for (question, whom) in asks {
            let Some(answer) = self.answers.get(question) else {
                continue;
            };
            let call = Call {
                at: answer.asked,
                listed: whom.rested,
            };
            if answer.of < whom.rested
                && (self.run.as_mut()).is_none_or(|run| run.hurry(question, call))
            {
                self.urged.insert(question.clone());
            }
        }
    }

    /// The questions about `folder`. Where nobody works, any one of the repository tells
    /// that git answers there: `false`.
    fn about(&self, folder: &Path) -> (Vec<&Question>, bool) {
        let its = self.asks.iter().filter(|one| one.folder() == folder);
        let its: Vec<&Question> = its.collect();
        if its.is_empty() {
            (self.asks.iter().collect(), false)
        } else {
            (its, true)
        }
    }
}

/// Repositories where a question has been open for long.
#[derive(Clone, Debug)]
pub(super) struct Long {
    pub(super) root: PathBuf,
    /// Whose numbers wait for it.
    pub(super) sessions: HashSet<String>,
    pub(super) silence: GitSilence,
}

/// See the module.
pub(super) struct Repos {
    state: Mutex<HashMap<PathBuf, Repo>>,
    /// A run ended.
    ended: Condvar,
    /// Counts the runs that ended after the reading that started them.
    late: watch::Sender<u64>,
    gives_up: Duration,
    /// How long an answer holds while nobody it is asked for moved ([`FRESH`]).
    fresh: Duration,
    /// And where all of them rest ([`FRESH_AT_REST`]).
    fresh_at_rest: Duration,
    /// What ends the commands that run when volee stops: these threads are nobody's.
    leash: Arc<Leash>,
    /// How many acts wait for a reading now.
    acts: AtomicUsize,
}

/// An act that waits for a reading, until it is dropped.
pub(super) struct Acting(Arc<Repos>);

impl Drop for Acting {
    fn drop(&mut self) {
        self.0.acts.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Default for Repos {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            ended: Condvar::new(),
            late: watch::channel(0).0,
            gives_up: GIVES_UP,
            fresh: FRESH,
            fresh_at_rest: FRESH_AT_REST,
            leash: Arc::default(),
            acts: AtomicUsize::new(0),
        }
    }
}

/// What every run of a reading needs.
#[derive(Clone)]
struct Reading {
    repos: Arc<Repos>,
    sources: Arc<Sources>,
    bases: Arc<Bases>,
    count: u64,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Repos {
    /// Asks git what is `wanted` after the listing `count`, and gives what is known then:
    /// the module says for how long it waits, and for whom. Blocks. One at a time.
    ///
    /// # Errors
    ///
    /// Something in volee broke while it read.
    pub(super) fn read(
        self: &Arc<Self>,
        sources: &Arc<Sources>,
        bases: &Arc<Bases>,
        wanted: &Wanted,
        count: u64,
    ) -> Result<HashMap<Question, Answer>, String> {
        let reading = Reading {
            repos: Arc::clone(self),
            sources: Arc::clone(sources),
            bases: Arc::clone(bases),
            count,
        };
        let mut state = lock(&self.state);
        let mut queue = Vec::new();
        for (root, asks) in &wanted.0 {
            let repo = state.entry(root.clone()).or_default();
            if let Some(asks) = reading.start_silent(root, repo, asks) {
                queue.push((root, asks));
            }
        }
        let mut mine: Vec<&PathBuf> = Vec::new();
        loop {
            let mut open: Vec<Duration> = Vec::new();
            for root in &mine {
                let run = state.get_mut(*root).and_then(|repo| repo.run.as_mut());
                if let Some(run) = run.filter(|run| run.awaited) {
                    let left = self.gives_up.saturating_sub(run.asked.age());
                    run.awaited = !left.is_zero();
                    open.extend(run.awaited.then_some(left));
                }
            }
            while open.len() < AT_ONCE
                && let Some((root, asks)) = queue.pop()
            {
                let repo = state.entry(root.clone()).or_default();
                reading.start(root, repo, asks, Kind::Awaited);
                mine.push(root);
                open.push(self.gives_up);
            }
            let Some(soonest) = open.into_iter().min() else {
                break;
            };
            let woken = self.ended.wait_timeout(state, soonest);
            state = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
        let mut found = HashMap::new();
        let mut broke = None;
        for (root, asks) in &wanted.0 {
            let Some(repo) = state.get_mut(root) else {
                continue;
            };
            broke = broke.or(repo.broke.take());
            for (question, _) in asks {
                found.extend(repo.answer(question).map(|it| (question.clone(), it)));
            }
        }
        broke.map_or(Ok(found), Err)
    }

    /// Keeps to what a whole reading `wanted`: forgets the repositories and the folders
    /// nobody is in any more.
    pub(super) fn keep(&self, wanted: &Wanted) {
        let mut state = lock(&self.state);
        state.retain(|root, repo| {
            let asks = wanted.0.get(root).into_iter().flatten();
            repo.asks = asks.map(|(question, _)| question.clone()).collect();
            let Repo { asks, urged, .. } = repo;
            urged.retain(|question| asks.contains(question));
            if repo.run.is_some() || repo.beside.is_some() {
                return true;
            }
            let Some(asks) = wanted.0.get(root) else {
                return false;
            };
            let still = |question: &Question| asks.iter().any(|(asked, _)| asked == question);
            repo.answers.retain(|question, _| still(question));
            repo.since.retain(|question, _| still(question));
            repo.apart.retain(|question, _| still(question));
            let there = |folder: &PathBuf| still(&Question::Work(folder.clone()));
            lock(&repo.cache).facts.retain(|folder, _| there(folder));
            true
        });
    }

    /// What every command that only reads for volee is on.
    pub(super) fn leash(&self) -> Arc<Leash> {
        Arc::clone(&self.leash)
    }

    /// Wakes when a run ended that no reading waited for, or answered what an act waits
    /// for: what it found is to be read.
    pub(super) fn subscribe(&self) -> watch::Receiver<u64> {
        self.late.subscribe()
    }

    /// How often it did. A reading knows what was found before it started.
    pub(super) fn late(&self) -> u64 {
        *self.late.borrow()
    }

    /// Where a question has been open long enough to say so.
    pub(super) fn long(&self) -> Vec<Long> {
        let state = lock(&self.state);
        let runs = state.iter().flat_map(|(root, repo)| {
            let runs = repo.run.iter().chain(&repo.beside);
            runs.map(move |run| (root, run))
        });
        let long = runs.filter(|(_, run)| run.asked.is_long());
        let mut long: Vec<Long> = long
            .map(|(root, run)| Long {
                root: root.clone(),
                sessions: run.asks[run.at..]
                    .iter()
                    .flat_map(|(_, whom)| whom.sessions.iter().cloned())
                    .collect(),
                silence: run.asked.silence(false),
            })
            .collect();
        long.sort_by(|a, b| a.root.cmp(&b.root));
        long
    }

    /// How long an act waits before it asks again whether git hangs where it waits.
    pub(super) fn looks_again(&self) -> Duration {
        self.gives_up
    }

    /// An act waits for a reading from now on, until what this gives is dropped.
    pub(super) fn acting(self: &Arc<Self>) -> Acting {
        self.acts.fetch_add(1, Ordering::SeqCst);
        Acting(Arc::clone(self))
    }

    /// Has git asked after `call` what an act on `folders` waits for and a reading has not
    /// `said`. Says whether another reading has more now: it finds the answer, or asks.
    /// Otherwise git is at something there, and [`Self::subscribe`] wakes.
    ///
    /// The question git is at there was asked before the act: its answer is of no use to
    /// it, and it may hang for as long as git is given. Once it has kept the place of its
    /// repository for as long as a question may, it is ended, alone, and the run with it,
    /// so that what the act waits for is asked at once (ADR 0083). One that answers in
    /// time is waited for, as ever: ending it would cost more than its answer. And when
    /// another act waits too, maybe for that very answer, this one waits behind it.
    pub(super) fn urge(
        &self,
        folders: &[PathBuf],
        call: Call,
        said: &HashMap<Question, Answer>,
    ) -> bool {
        let alone = self.acts.load(Ordering::SeqCst) <= 1;
        self.urge_and(folders, call, said, alone)
    }

    /// The same; `cuts`: whether the question git is at may be ended for it.
    fn urge_and(
        &self,
        folders: &[PathBuf],
        call: Call,
        said: &HashMap<Question, Answer>,
        cuts: bool,
    ) -> bool {
        let mut state = lock(&self.state);
        let now = Instant::now();
        let mut more = false;
        for folder in folders {
            let Some(repo) = state.get_mut(&root_of(folder)) else {
                continue;
            };
            let (mut its, own) = repo.about(folder);
            let heard = |it: &&Question| said.get(*it).is_some_and(|said| said.is_for(call));
            let known = |it: &&Question| repo.answer(it).is_some_and(|said| said.is_for(call));
            if own {
                its.retain(|it| !heard(it));
            } else if its.iter().any(heard) {
                continue;
            }
            let before = its.len();
            its.retain(|it| !known(it));
            if its.len() < before {
                more = true;
                if !own {
                    continue;
                }
            }
            if !own {
                // One that is silent by itself says nothing of the others.
                its.sort_by_key(|it| repo.apart.contains_key(*it));
                its.truncate(1);
            }
            let its: Vec<Question> = its.into_iter().cloned().collect();
            for question in its {
                let (retry, run, alone) = match repo.apart.get_mut(&question) {
                    Some(retry) => (Some(retry), &mut repo.beside, true),
                    None => (repo.silent.as_mut(), &mut repo.run, false),
                };
                if let Some(retry) = retry {
                    retry.at = retry.at.min(now);
                }
                // The next reading has it asked by the run under way.
                more |= run.as_ref().is_none_or(|run| !alone && !run.has(&question));
                if run.as_mut().is_none_or(|run| run.hurry(&question, call)) {
                    let hangs = |run: &&Run| {
                        cuts && run.from < call.at && run.from.elapsed() >= self.gives_up
                    };
                    if let Some(run) = run.as_ref().filter(hangs) {
                        run.leash.cut();
                    }
                    repo.urged.insert(question);
                }
            }
        }
        more
    }

    /// Has `folder` read at once by the next reading: its work moved.
    pub(super) fn hasten(&self, folder: &Path) {
        let call = Call {
            at: Instant::now(),
            listed: 0,
        };
        self.urge_and(&[folder.to_owned()], call, &HashMap::new(), false);
    }

    /// Whether a reading that has `said` this knows of `folders` what an act made at `call`
    /// waits for: one answer to each question there, asked after it. Whatever git does now.
    pub(super) fn is_settled(
        &self,
        folders: &[PathBuf],
        call: Call,
        said: &HashMap<Question, Answer>,
    ) -> bool {
        let state = lock(&self.state);
        folders.iter().all(|folder| {
            let Some(repo) = state.get(&root_of(folder)) else {
                return true;
            };
            let heard = |it: &&Question| said.get(*it).is_some_and(|said| said.is_for(call));
            let (its, own) = repo.about(folder);
            if own {
                its.iter().all(heard)
            } else {
                its.is_empty() || its.iter().any(heard)
            }
        })
    }
}

/// How a run is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The reading waits for it, while it keeps its place.
    Awaited,
    /// Its repository was silent: nobody waits.
    Again,
    /// One folder was silent: beside the run of the others.
    Beside,
}

impl Reading {
    /// Starts what was silent and may be asked again. Gives back what there is to ask a
    /// repository that answers and has no run: what has no answer for this listing, unless
    /// it rests, and what somebody waits for. A run under way takes what it does not have.
    fn start_silent(&self, root: &Path, repo: &mut Repo, asks: &Asks) -> Option<Asks> {
        let now = Instant::now();
        for run in repo.run.iter_mut().chain(&mut repo.beside) {
            run.bases = Arc::clone(&self.bases);
            run.count = self.count;
        }
        let (apart, mut asks): (Asks, Asks) = asks
            .iter()
            .cloned()
            .partition(|(question, _)| repo.apart.contains_key(question));
        if repo.beside.is_none() {
            let due = |(question, _): &(Question, For)| {
                let at = repo.apart.get(question)?.at;
                (at <= now).then_some((!repo.urged.contains(question), at))
            };
            let next = apart.into_iter().filter(|one| due(one).is_some());
            let next = next.min_by_key(&due);
            if let Some(next) = next {
                self.start(root, repo, vec![next], Kind::Beside);
            }
        }
        repo.hurry_for(&asks);
        if repo.run.is_none()
            && let Some(retry) = &repo.silent
        {
            if retry.at <= now && !asks.is_empty() {
                // Another one may answer.
                let urged = |question: &Question| repo.urged.contains(question);
                asks.sort_by_key(|(question, _)| (*question == retry.question, !urged(question)));
                self.start(root, repo, asks, Kind::Again);
            }
            return None;
        }
        let fresh = (self.repos.fresh, self.repos.fresh_at_rest);
        asks.retain(|ask| repo.is_due(ask, self.count, now, fresh));
        asks.sort_by_key(|(question, _)| !repo.urged.contains(question));
        if let Some(run) = &mut repo.run {
            for ask in asks {
                if run.has(&ask.0) {
                    continue;
                }
                let at = if repo.urged.contains(&ask.0) {
                    run.at + 1
                } else {
                    run.asks.len()
                };
                run.asks.insert(at, ask);
            }
            return None;
        }
        (!asks.is_empty()).then_some(asks)
    }

    fn start(&self, root: &Path, repo: &mut Repo, asks: Asks, kind: Kind) {
        let Some((first, _)) = asks.first() else {
            return;
        };
        let run = Run {
            asked: Asked::new(first.folder(), false),
            from: Instant::now(),
            of: self.count,
            at: 0,
            urged: false,
            routine: false,
            bases: Arc::clone(&self.bases),
            count: self.count,
            awaited: kind == Kind::Awaited,
            leash: Leash::under(&self.repos.leash),
            asks,
        };
        let job = Job {
            leash: Arc::clone(&run.leash),
            repos: Arc::clone(&self.repos),
            sources: Arc::clone(&self.sources),
            root: root.to_owned(),
            kind,
            suspect: repo.silent.clone().filter(|_| kind == Kind::Again),
            started: Instant::now(),
            // One that hangs would keep the others from theirs.
            cache: match kind {
                Kind::Beside => Arc::default(),
                Kind::Awaited | Kind::Again => Arc::clone(&repo.cache),
            },
        };
        let slot = match kind {
            Kind::Beside => &mut repo.beside,
            Kind::Awaited | Kind::Again => &mut repo.run,
        };
        *slot = Some(run);
        let thread = std::thread::Builder::new().name("git-reading".to_owned());
        let started = thread.spawn(move || {
            let leash = Arc::clone(&job.leash);
            let ran = catch_unwind(AssertUnwindSafe(|| leash.hold(|| job.run())));
            job.end(ran.map_err(|why| {
                let text = why.downcast_ref::<&str>().map(|text| (*text).to_owned());
                let text = text.or_else(|| why.downcast_ref::<String>().cloned());
                text.unwrap_or_else(|| "it panicked".to_owned())
            }));
        });
        if let Err(error) = started {
            *slot = None;
            repo.broke = Some(format!("no thread can start: {error}"));
        }
    }
}

/// One run, on a thread of its own.
struct Job {
    repos: Arc<Repos>,
    sources: Arc<Sources>,
    root: PathBuf,
    kind: Kind,
    /// What was silent the last time.
    suspect: Option<Retry>,
    started: Instant,
    cache: Arc<Mutex<Cache>>,
    /// Of this run alone, under the one of volee.
    leash: Arc<Leash>,
}

impl Job {
    fn slot<'a>(&self, repo: &'a mut Repo) -> &'a mut Option<Run> {
        match self.kind {
            Kind::Beside => &mut repo.beside,
            Kind::Awaited | Kind::Again => &mut repo.run,
        }
    }

    /// Asks them all, or up to the first silence. Says whether there was none.
    fn run(&self) -> bool {
        let mut answered = false;
        for at in 0.. {
            let Some((question, whom, bases)) = self.next(at) else {
                break;
            };
            if answered && self.goes_apart(&question) {
                continue;
            }
            let ask = |forge: bool| {
                let mut state = lock(&self.repos.state);
                let run = state.get_mut(&self.root).map(|repo| self.slot(repo));
                if let Some(run) = run.and_then(Option::as_mut) {
                    run.asked = Asked::new(question.folder(), forge);
                }
            };
            let said = {
                let mut cache = lock(&self.cache);
                super::answer(
                    &self.sources,
                    &bases,
                    &mut cache,
                    &question,
                    whom.ended,
                    &ask,
                )
            };
            // An act had it ended: whatever it said is of before, and the others are asked
            // by the run that comes now.
            if self.leash.is_over() {
                return false;
            }
            if self.note(&question, said, answered) {
                return false;
            }
            answered = true;
        }
        true
    }

    /// The question at `at`, which is asked from now on. Each is timed by itself: many
    /// short answers are no silence. An act may have put one before the others meanwhile.
    fn next(&self, at: usize) -> Option<(Question, For, Arc<Bases>)> {
        let mut state = lock(&self.repos.state);
        let repo = state.get_mut(&self.root)?;
        let (question, whom) = self.slot(repo).as_ref()?.asks.get(at)?.clone();
        let urged = repo.urged.remove(&question);
        let run = self.slot(repo).as_mut()?;
        // An act may have come before the first one was asked.
        let urged = urged || run.at == at && run.urged;
        run.at = at;
        run.routine |= !urged;
        run.asked = Asked::new(question.folder(), false);
        (run.from, run.of, run.urged) = (Instant::now(), run.count, urged);
        Some((question, whom, Arc::clone(&run.bases)))
    }

    /// Whether `question` is the one that was silent, now that another one was answered:
    /// it is silent by itself, and asked beside the others from now on.
    fn goes_apart(&self, question: &Question) -> bool {
        let suspect = self.suspect.as_ref();
        let Some(retry) = suspect.filter(|retry| retry.question == *question) else {
            return false;
        };
        let mut state = lock(&self.repos.state);
        if let Some(repo) = state.get_mut(&self.root) {
            let now = Retry {
                at: Instant::now(),
                ..retry.clone()
            };
            repo.apart.insert(question.clone(), now);
        }
        true
    }

    /// Keeps what git said. Says whether the run is over: git was silent.
    fn note(&self, question: &Question, said: Result<Said, GitError>, answered: bool) -> bool {
        let mut state = lock(&self.repos.state);
        let Some(repo) = state.get_mut(&self.root) else {
            return true;
        };
        let silent = matches!(said, Err(GitError::TimedOut { .. }));
        let Some(run) = self.slot(repo) else {
            return true;
        };
        let (of, asked, open) = (run.of, run.from, run.asked.clone());
        let others = run.asks.iter().skip(run.at + 1).filter(|_| silent);
        let others: Vec<Question> = others.map(|(other, _)| other.clone()).collect();
        // Whoever waits for it does not wait for the others.
        let waited_for = run.urged && !run.awaited;
        if !silent {
            // It answers, be it with an error.
            match self.kind {
                Kind::Beside => drop(repo.apart.remove(question)),
                Kind::Awaited | Kind::Again => repo.silent = None,
            }
            if waited_for {
                self.repos.late.send_modify(|count| *count += 1);
            }
        }
        let error = match said {
            Ok(said) => {
                repo.since.remove(question);
                let said = Ok(said);
                let answer = Answer { of, asked, said };
                repo.answers.insert(question.clone(), answer);
                return false;
            }
            Err(error) => error,
        };
        let (why, silence) = (error.to_string(), open.silence(!silent));
        let failure = repo.fails(question, &Failure { why, silence }, (of, asked));
        if !silent {
            return false;
        }
        let before = match self.kind {
            Kind::Beside => repo.apart.get(question),
            Kind::Awaited | Kind::Again => repo.silent.as_ref(),
        };
        let wait = before.map_or(FIRST_RETRY, |retry| (retry.wait * 2).min(LAST_RETRY));
        // At least as long as it took, here too.
        let wait = wait.max(self.started.elapsed().min(LAST_RETRY));
        let retry = Retry {
            question: question.clone(),
            at: Instant::now() + wait,
            wait,
            asked,
            failure: failure.clone(),
        };
        if answered || self.kind == Kind::Beside {
            repo.apart.insert(question.clone(), retry);
        } else {
            for other in &others {
                repo.fails(other, &failure, (of, asked));
            }
            repo.silent = Some(retry);
        }
        true
    }

    /// `ran`: whether git answered them all, or what broke.
    fn end(&self, ran: Result<bool, String>) {
        let Repos {
            state, ended, late, ..
        } = &*self.repos;
        let mut state = lock(state);
        let mut awaited = false;
        if let Some(repo) = state.get_mut(&self.root) {
            let run = self.slot(repo).take();
            awaited = run.as_ref().is_some_and(|run| run.awaited);
            // After a silence, only what was silent is left alone. What somebody waited for
            // holds back nobody else.
            if ran == Ok(true)
                && self.kind != Kind::Beside
                && self.started.elapsed() > self.repos.gives_up
                && run.is_some_and(|run| run.routine)
            {
                repo.rests = Some(Rest::after(self.started, Instant::now(), repo.rests));
            }
            if let Err(why) = ran {
                repo.broke = Some(why);
            }
        }
        // What had it ended waits for the next run, whoever else waited for this one.
        if !awaited || self.leash.is_over() {
            late.send_modify(|count| *count += 1);
        }
        ended.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// Repositories, and a git that hangs in a folder while a file beside it is there, and
    /// takes the time another one says to look at what changed.
    struct Bench {
        dir: tempfile::TempDir,
        repos: Arc<Repos>,
        sources: Arc<Sources>,
    }

    /// No git outlives its bench, be it one that was given minutes and a test that failed.
    impl Drop for Bench {
        fn drop(&mut self) {
            self.repos.leash().pull();
        }
    }

    const A_MOMENT: Duration = Duration::from_millis(300);

    type Settled = HashMap<Question, Answer>;

    impl Bench {
        /// `stopped`: how long git is given.
        fn new(stopped: Duration) -> Self {
            Self::waiting(stopped, A_MOMENT)
        }

        /// A bench where an answer holds for `fresh` while nobody moved. A reading waits
        /// for git as long as it takes: no repository rests for having been slow, which
        /// would hold its questions back too.
        fn holding(fresh: Duration) -> Self {
            let mut bench = Self::new(Duration::from_secs(60));
            bench.repos = Arc::new(Repos {
                gives_up: Duration::from_secs(60),
                fresh,
                ..Repos::default()
            });
            bench
        }

        /// The same; a reading waits `gives_up` for each question.
        fn waiting(stopped: Duration, gives_up: Duration) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let program = dir.path().join("git");
            // What it takes is read before it says that it sleeps: once that is said,
            // nothing a test does to the file changes how long it does.
            let script = "#!/bin/sh\nhere=\"$(dirname \"$0\")\"\n\
                          echo \"$2\" >> \"$here/asked\"\n\
                          while [ -e \"$2.hold\" ]; do sleep 0.02; done\n\
                          case \" $* \" in *' status '*)\n\
                          takes=\"$(cat \"$2.slow\" 2>/dev/null)\"\n\
                          [ -n \"$takes\" ] && echo \"$2\" >> \"$here/slept\" && sleep \"$takes\";; esac\n\
                          exec git \"$@\"\n";
            std::fs::write(&program, script).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            let git = volee_git::GitCli::with_program(&program)
                .timeout(stopped)
                .env("GIT_CONFIG_GLOBAL", "/dev/null");
            Self {
                repos: Arc::new(Repos {
                    gives_up,
                    ..Repos::default()
                }),
                sources: Arc::new(super::super::tests::no_sources(Some(Arc::new(git)))),
                dir,
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().canonicalize().unwrap().join(name)
        }

        fn repo(&self, name: &str) -> PathBuf {
            let repo = self.path(name);
            std::fs::create_dir(&repo).unwrap();
            super::super::tests::git(&repo, &["init", "-q", "-b", "main"]);
            super::super::tests::git(&repo, &["commit", "-q", "--allow-empty", "-m", "root"]);
            repo
        }

        fn worktree(&self, repo: &Path, name: &str) -> PathBuf {
            let folder = self.path(name);
            let at = folder.to_str().unwrap();
            super::super::tests::git(repo, &["worktree", "add", "-q", "-b", name, at]);
            folder
        }

        fn hold(&self, name: &str) {
            std::fs::write(self.path(&format!("{name}.hold")), "").unwrap();
        }

        fn let_go(&self, name: &str) {
            std::fs::remove_file(self.path(&format!("{name}.hold"))).unwrap();
        }

        fn slow(&self, name: &str, seconds: &str) {
            std::fs::write(self.path(&format!("{name}.slow")), seconds).unwrap();
        }

        fn runs(&self, repo: &Path) -> bool {
            lock(&self.repos.state)[&root_of(repo)].run.is_some()
        }

        /// How often git was asked something in `folder`.
        fn asked(&self, folder: &Path) -> usize {
            self.noted("asked", folder)
        }

        /// How often git began to take its time in `folder`: from then on it does, whatever
        /// becomes of the file that says how long.
        fn slept(&self, folder: &Path) -> usize {
            self.noted("slept", folder)
        }

        fn noted(&self, file: &str, folder: &Path) -> usize {
            let noted = std::fs::read_to_string(self.path(file)).unwrap_or_default();
            let folder = folder.to_str().unwrap();
            noted.lines().filter(|at| *at == folder).count()
        }

        /// What ends the question git is asked now in `repo`.
        fn leash_of(&self, repo: &Path) -> Arc<Leash> {
            let state = lock(&self.repos.state);
            Arc::clone(&state[&root_of(repo)].run.as_ref().unwrap().leash)
        }

        /// The rest of `repo`, which a test may hold open or end: what it proves then does
        /// not depend on how fast the machine reads.
        fn rests(&self, repo: &Path, rest: Option<Rest>) -> Option<Rest> {
            let mut state = lock(&self.repos.state);
            let repo = state.get_mut(&root_of(repo)).unwrap();
            let before = repo.rests;
            repo.rests = rest.or(before);
            before
        }

        fn read(&self, folders: &[PathBuf], count: u64) -> HashMap<Question, Answer> {
            self.read_for(folders, count, &HashMap::new())
        }

        /// The same, these sessions having come to rest in these listings.
        fn read_for(
            &self,
            folders: &[PathBuf],
            count: u64,
            rested: &HashMap<&str, u64>,
        ) -> HashMap<Question, Answer> {
            self.read_as(folders, count, rested, None)
        }

        /// The same, as the daemon reads: each session is known to have `moved` last in
        /// that listing, or in none.
        fn read_moved(
            &self,
            folders: &[PathBuf],
            count: u64,
            moved: &[(&str, u64)],
        ) -> HashMap<Question, Answer> {
            let moved = moved.iter().map(|(name, at)| ((*name).to_owned(), *at));
            self.read_as(folders, count, &HashMap::new(), Some(&moved.collect()))
        }

        /// The same, each of `resting` being at rest.
        fn read_resting(
            &self,
            folders: &[PathBuf],
            count: u64,
            moved: &[(&str, u64)],
            resting: &[&str],
        ) -> HashMap<Question, Answer> {
            let moved = moved.iter().map(|(name, at)| ((*name).to_owned(), *at));
            let moved: HashMap<String, u64> = moved.collect();
            let mut wanted = Wanted::default();
            for folder in folders {
                let whose = folder.file_name().unwrap().to_str().unwrap();
                wanted.add(Question::Work(folder.clone()), whose, false);
            }
            wanted.moved(&moved);
            wanted.at_rest(&resting.iter().copied().collect());
            let bases = Arc::default();
            let found = self.repos.read(&self.sources, &bases, &wanted, count);
            self.repos.keep(&wanted);
            found.unwrap()
        }

        fn read_as(
            &self,
            folders: &[PathBuf],
            count: u64,
            rested: &HashMap<&str, u64>,
            moved: Option<&HashMap<String, u64>>,
        ) -> HashMap<Question, Answer> {
            let mut wanted = Wanted::default();
            for folder in folders {
                let whose = folder.file_name().unwrap().to_str().unwrap();
                wanted.add(Question::Work(folder.clone()), whose, false);
            }
            wanted.rested(rested);
            if let Some(moved) = moved {
                wanted.moved(moved);
            }
            let bases = Arc::default();
            let found = self.repos.read(&self.sources, &bases, &wanted, count);
            self.repos.keep(&wanted);
            found.unwrap()
        }

        /// Reads as an act on `about` does, until it is settled.
        fn settle(&self, folders: &[PathBuf], about: &[PathBuf], count: u64) -> Settled {
            let at = Instant::now();
            let call = Call { at, listed: count };
            let _acting = self.repos.acting();
            let mut said = HashMap::new();
            Self::until("it is settled", || {
                if self.repos.urge(about, call, &said) {
                    said = self.read(folders, count);
                }
                self.repos.is_settled(about, call, &said)
            });
            said
        }

        /// Until `true`, or for a minute: the machine may be busy.
        fn until(what: &str, mut is: impl FnMut() -> bool) {
            let started = Instant::now();
            while !is() {
                assert!(started.elapsed() < Duration::from_secs(60), "never: {what}");
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn of(found: &HashMap<Question, Answer>, folder: &Path) -> Option<Result<u64, bool>> {
        let answer = found.get(&Question::Work(folder.to_owned()))?;
        Some(match &answer.said {
            Ok(_) => Ok(answer.of),
            Err(failure) => Err(failure.silence.fails),
        })
    }

    #[test]
    fn ten_silent_repositories_hold_back_no_other_one() {
        // As long as one that hangs keeps its place among the commands.
        let bench = Bench::waiting(Duration::from_secs(60), GIVES_UP);
        let mut all = Vec::new();
        for at in 0..10 {
            all.push(bench.repo(&format!("silent-{at}")));
            bench.hold(&format!("silent-{at}"));
        }
        let shop = bench.repo("shop");
        all.push(shop.clone());

        // They hang all along: that the other one is read is what says that nobody waits.
        for count in 1..3 {
            let mut found = HashMap::new();
            Bench::until("the one that answers is read", || {
                found = bench.read(&all, count);
                of(&found, &shop) == Some(Ok(count))
            });
            assert_eq!(found.len(), 1, "nothing is known of the others");
        }
        for silent in &all[..10] {
            assert_eq!(bench.asked(silent), 1, "one question each");
        }
        for at in 0..10 {
            bench.let_go(&format!("silent-{at}"));
        }
        // Not a count of the runs that ended late: on a slow machine the one that answers
        // is late too.
        Bench::until("they answer", || {
            all[..10].iter().all(|silent| !bench.runs(silent))
        });
        assert_eq!(bench.read(&all, 3).len(), 11);
    }

    #[test]
    fn the_first_silence_ends_the_questions_of_its_repository() {
        let bench = Bench::new(Duration::from_secs(1));
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "cart")];
        for name in ["shop", "cart"] {
            bench.hold(name);
        }
        assert!(bench.read(&folders, 1).is_empty());
        Bench::until("git is given up on", || bench.repos.late() == 1);
        let found = bench.read(&folders, 2);
        for folder in &folders {
            assert_eq!(of(&found, folder), Some(Err(false)), "both are silent");
        }
        let asked = || bench.asked(&folders[0]) + bench.asked(&folders[1]);
        assert_eq!(asked(), 1, "asked once, and left alone");

        // Somebody acts there: at once.
        let call = Call {
            at: Instant::now(),
            listed: 2,
        };
        assert!(!bench.repos.is_settled(&folders[1..], call, &found));
        assert!(bench.repos.urge(&folders[1..], call, &found));
        for name in ["shop", "cart"] {
            bench.let_go(name);
        }
        let found = bench.settle(&folders, &folders, 3);
        for folder in &folders {
            assert_eq!(of(&found, folder), Some(Ok(3)));
        }
    }

    #[test]
    fn a_folder_that_is_silent_alone_leaves_the_others_of_its_repository() {
        let bench = Bench::new(Duration::from_secs(1));
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "cart")];
        bench.hold("cart");
        let first = Instant::now();
        bench.read(&folders, 1);
        Bench::until("git is given up on", || bench.repos.late() == 1);
        for count in 2..5 {
            // A reading waits a moment for git: a slow machine answers the next one.
            let mut found = HashMap::new();
            Bench::until("the one that answers is read", || {
                found = bench.read(&folders, count);
                of(&found, &shop) == Some(Ok(count))
            });
            assert_eq!(of(&found, &folders[1]), Some(Err(false)));
        }
        // Not once for each reading: once, and again each time it was left alone for as
        // long as a silent one is, which a slow machine may reach here.
        let again = first.elapsed().as_secs() / FIRST_RETRY.as_secs();
        let asked = u64::try_from(bench.asked(&folders[1])).unwrap();
        assert!(
            asked <= 1 + again,
            "asked {asked} times in {:?}",
            first.elapsed()
        );
        // An act on the other one does not wait for it.
        let found = bench.settle(&folders, &folders[..1], 5);
        assert_eq!(of(&found, &shop), Some(Ok(5)));
        assert_eq!(of(&found, &folders[1]), Some(Err(false)));
        bench.let_go("cart");
        let found = bench.settle(&folders, &folders[1..], 5);
        assert_eq!(of(&found, &folders[1]), Some(Ok(5)));
    }

    /// Counted in 0.32.0: while agents work a listing comes more than once a second,
    /// and each one had every folder asked again.
    #[test]
    fn what_was_just_answered_is_not_asked_again_while_nobody_moved_there() {
        let bench = Bench::holding(Duration::from_secs(3600));
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "cart")];
        let read = |count, rested: &[(&str, u64)], moved: &[(&str, u64)]| {
            let rested: HashMap<&str, u64> = rested.iter().copied().collect();
            let moved = moved.iter().map(|(name, at)| ((*name).to_owned(), *at));
            let moved: HashMap<String, u64> = moved.collect();
            let once = || bench.read_as(&folders, count, &rested, Some(&moved));
            Bench::until("git answered", || {
                once();
                !bench.runs(&shop)
            });
            let found = once();
            // The listing each answer was asked after.
            (of(&found, &shop), of(&found, &folders[1]))
        };
        assert_eq!(read(1, &[], &[]), (Some(Ok(1)), Some(Ok(1))));
        let asked = (bench.asked(&shop), bench.asked(&folders[1]));
        // Other listings, in which neither did a thing: what git said is still given,
        // and git is asked nothing.
        assert_eq!(read(2, &[], &[]), (Some(Ok(1)), Some(Ok(1))));
        let still = [("shop", 1), ("cart", 1)];
        assert_eq!(read(3, &[], &still), (Some(Ok(1)), Some(Ok(1))));
        assert_eq!((bench.asked(&shop), bench.asked(&folders[1])), asked);
        // One of them moved in a listing since its answer: its folder is asked, alone.
        let moved = [("shop", 1), ("cart", 4)];
        assert_eq!(read(4, &[], &moved), (Some(Ok(1)), Some(Ok(4))));
        // The other came to rest: asked at once, as ever.
        let rests = [("shop", 5), ("cart", 4)];
        assert_eq!(read(5, &[("shop", 5)], &rests), (Some(Ok(5)), Some(Ok(4))));
        // A commit, with nobody moving in any listing: git keeps something new of that
        // folder, which is asked at once. The other one still holds.
        let commit = ["commit", "-q", "--allow-empty", "-m", "more"];
        super::super::tests::git(&folders[1], &commit);
        assert_eq!(read(6, &[], &rests), (Some(Ok(5)), Some(Ok(6))));
    }

    /// ADR 0083: an act rests on an answer asked after it. What holds an answer for the
    /// listings holds nothing for an act.
    #[test]
    fn an_act_reads_again_what_was_just_answered() {
        let bench = Bench::holding(Duration::from_secs(3600));
        let shop = [bench.repo("shop")];
        let still = [("shop", 1)];
        Bench::until("git answered", || {
            let found = bench.read_moved(&shop, 1, &still);
            of(&found, &shop[0]) == Some(Ok(1))
        });
        let once = bench.asked(&shop[0]);
        // The next listings ask nothing: the answer holds.
        let found = bench.read_moved(&shop, 2, &still);
        assert_eq!(of(&found, &shop[0]), Some(Ok(1)));
        assert_eq!(bench.asked(&shop[0]), once);
        // An act comes: git is asked again, and the act rests on that answer only.
        let call = Call {
            at: Instant::now(),
            listed: 2,
        };
        let _acting = bench.repos.acting();
        let mut said = HashMap::new();
        Bench::until("the act has its answer", || {
            if bench.repos.urge(&shop, call, &said) {
                said = bench.read_moved(&shop, 2, &still);
            }
            bench.repos.is_settled(&shop, call, &said)
        });
        let answer = &said[&Question::Work(shop[0].clone())];
        assert!(answer.asked >= call.at, "asked after the act came");
        assert!(bench.asked(&shop[0]) > once, "git was asked again");
    }

    /// Counted in 0.33.0 with 40 agents at rest: each folder had its `git status` at each
    /// round of the daemon. Where everybody rests, a round in two asks nothing.
    #[test]
    fn where_everyone_rests_what_git_said_holds_longer_and_an_act_still_reads_again() {
        // Nothing holds for who works, and an hour for who rests.
        let mut bench = Bench::holding(Duration::ZERO);
        bench.repos = Arc::new(Repos {
            gives_up: Duration::from_secs(60),
            fresh: Duration::ZERO,
            fresh_at_rest: Duration::from_secs(3600),
            ..Repos::default()
        });
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "cart")];
        let still = [("shop", 1), ("cart", 1)];
        let read = |count, resting: &[&str]| {
            let once = || bench.read_resting(&folders, count, &still, resting);
            Bench::until("git answered", || {
                once();
                !bench.runs(&shop)
            });
            let found = once();
            (of(&found, &shop), of(&found, &folders[1]))
        };
        assert_eq!(read(1, &[]), (Some(Ok(1)), Some(Ok(1))));
        // The next round: the one that rests is not asked, the one that works is.
        let asked = bench.asked(&folders[1]);
        assert_eq!(read(2, &["cart"]), (Some(Ok(2)), Some(Ok(1))));
        assert_eq!(bench.asked(&folders[1]), asked);
        // It works again: asked at the next round, as ever.
        assert_eq!(read(3, &[]), (Some(Ok(3)), Some(Ok(3))));
        // Both rest, and a commit is made by hand in one: git keeps something new of that
        // folder, which is asked. The other still holds.
        assert_eq!(read(4, &["shop", "cart"]), (Some(Ok(3)), Some(Ok(3))));
        let commit = ["commit", "-q", "--allow-empty", "-m", "by hand"];
        super::super::tests::git(&folders[1], &commit);
        assert_eq!(read(5, &["shop", "cart"]), (Some(Ok(3)), Some(Ok(5))));
        // ADR 0083: an act there rests on an answer asked after it, whoever rests.
        let once = bench.asked(&shop);
        let call = Call {
            at: Instant::now(),
            listed: 5,
        };
        let _acting = bench.repos.acting();
        let mut said = HashMap::new();
        Bench::until("the act has its answer", || {
            if bench.repos.urge(&folders[..1], call, &said) {
                said = bench.read_resting(&folders, 5, &still, &["shop", "cart"]);
            }
            bench.repos.is_settled(&folders[..1], call, &said)
        });
        assert!(said[&Question::Work(shop.clone())].asked >= call.at);
        assert!(bench.asked(&shop) > once, "git was asked again");
    }

    #[test]
    fn an_answer_that_is_old_is_asked_again_though_nobody_moved() {
        let bench = Bench::holding(Duration::ZERO);
        let shop = [bench.repo("shop")];
        for count in 1..4 {
            Bench::until("git answered", || {
                let found = bench.read_moved(&shop, count, &[("shop", 1)]);
                of(&found, &shop[0]) == Some(Ok(count))
            });
        }
    }

    #[test]
    fn a_question_is_asked_once_for_a_listing_and_again_for_an_act() {
        let bench = Bench::new(Duration::from_secs(60));
        let shop = [bench.repo("shop")];
        bench.read(&shop, 1);
        Bench::until("it is read", || !bench.runs(&shop[0]));
        let once = bench.asked(&shop[0]);
        let found = bench.read(&shop, 1);
        assert_eq!(of(&found, &shop[0]), Some(Ok(1)));
        assert_eq!(bench.asked(&shop[0]), once);
        bench.settle(&shop, &shop, 1);
        assert!(bench.asked(&shop[0]) > once);
    }

    /// Each answer takes longer than a reading waits, and git is always at something: an
    /// act waits for its own answer, and not for the others.
    #[test]
    fn an_act_is_answered_before_the_others_where_git_is_slow() {
        let bench = Bench::new(Duration::from_secs(60));
        let shop = bench.repo("shop");
        let mut folders = vec![shop.clone()];
        for name in ["a", "b", "c", "d"] {
            folders.push(bench.worktree(&shop, name));
        }
        for name in ["shop", "a", "b", "c", "d"] {
            bench.slow(name, "0.5");
        }
        // The first one is asked by now, for no act.
        bench.read(&folders, 1);
        assert!(bench.runs(&shop));
        let found = bench.settle(&folders, &folders[..1], 1);
        assert_eq!(of(&found, &shop), Some(Ok(1)));
        assert_eq!(bench.asked(&folders[4]), 0, "the last one waits");
        // One that comes later in the run is put first too.
        bench.settle(&folders, &folders[3..4], 1);
        assert_eq!(bench.asked(&folders[4]), 0);
    }

    /// git hangs in a repository, then answers again: the question that was asked while it
    /// hung goes on hanging, until git is given up. An act that comes then waits for the end
    /// of that question, which is of no use to it (it was asked before the act), and only
    /// then has its own asked. With the thirty seconds git is given, that is the merge that
    /// waits up to thirty seconds after a git that says nothing, seen at 27 s in a measure.
    /// It does not wait: the question that hangs is ended, and its own is asked at once.
    #[test]
    fn an_act_does_not_wait_for_a_question_that_hangs_since_before_it() {
        // Longer than this test waits for anything: an act that waited for the question
        // that hangs would never be settled here. No clock says that it did not wait.
        const GIVEN: Duration = Duration::from_secs(600);
        let bench = Bench::new(GIVEN);
        let shop = [bench.repo("shop")];
        bench.slow("shop", "600");
        // Nobody waits for long: the question hangs on, by itself.
        assert_eq!(of(&bench.read(&shop, 1), &shop[0]), None);
        Bench::until("git hangs", || bench.slept(&shop[0]) == 1);
        let hung = bench.leash_of(&shop[0]);
        // git answers again, to whoever asks now.
        std::fs::remove_file(bench.path("shop.slow")).unwrap();
        let found = bench.settle(&shop, &shop, 1);
        assert_eq!(of(&found, &shop[0]), Some(Ok(1)));
        assert!(hung.is_over(), "the question that hung was ended");
    }

    /// Two acts wait: the second one does not end what the first one may be waiting for.
    /// git is given up on, as ever, and only then is its own asked.
    #[test]
    fn an_act_ends_nothing_while_another_one_waits() {
        const GIVEN: Duration = Duration::from_secs(4);
        let bench = Bench::new(GIVEN);
        let shop = [bench.repo("shop")];
        bench.slow("shop", "600");
        assert_eq!(of(&bench.read(&shop, 1), &shop[0]), None);
        Bench::until("git hangs", || bench.slept(&shop[0]) == 1);
        let hung = bench.leash_of(&shop[0]);
        std::fs::remove_file(bench.path("shop.slow")).unwrap();
        let _another = bench.repos.acting();
        let found = bench.settle(&shop, &shop, 1);
        assert_eq!(of(&found, &shop[0]), Some(Ok(1)));
        assert!(!hung.is_over(), "nobody ended the question that hung");
    }

    /// A question that has not kept its place for long is waited for: ending it would cost
    /// more than its answer.
    #[test]
    fn an_act_ends_no_question_that_answers_in_time() {
        let bench = Bench::waiting(Duration::from_secs(60), Duration::from_secs(30));
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "a")];
        bench.slow("shop", "1");
        let reading = std::thread::scope(|scope| {
            let reading = scope.spawn(|| bench.read(&folders, 1));
            Bench::until("git is at it", || bench.asked(&shop) > 0);
            // The one that is asked now, and another one: neither ends it.
            bench.settle(&folders, &folders, 1);
            reading.join().unwrap()
        });
        assert_eq!(of(&reading, &shop), Some(Ok(1)), "it answered, to the end");
    }

    #[test]
    fn a_slow_repository_rests_as_long_as_it_took() {
        const SLOW: Duration = Duration::from_millis(600);
        let bench = Bench::new(Duration::from_secs(60));
        let shop = [bench.repo("shop")];
        bench.slow("shop", "0.6");
        bench.read(&shop, 1);
        Bench::until("it is read", || !bench.runs(&shop[0]));
        let rest = bench.rests(&shop[0], None).expect("it is slow: it rests");
        // As long as it took, from when it was asked: twice that in all.
        assert!(rest.until - rest.since >= SLOW * 2, "{rest:?}");
        let found = bench.read(&shop, 1);
        assert_eq!(of(&found, &shop[0]), Some(Ok(1)));

        // The rest is held open: a slow machine reads inside it too. git is left alone.
        let open = Rest {
            until: Instant::now() + Duration::from_secs(3600),
            ..rest
        };
        bench.rests(&shop[0], Some(open));
        let once = bench.asked(&shop[0]);
        for count in 2..5 {
            let found = bench.read(&shop, count);
            assert_eq!(of(&found, &shop[0]), Some(Ok(1)), "the numbers of before");
            assert!(!bench.runs(&shop[0]), "git runs while its repository rests");
        }
        assert_eq!(bench.asked(&shop[0]), once);
        // An act does not wait for the end of the rest.
        let found = bench.settle(&shop, &shop, 4);
        assert_eq!(of(&found, &shop[0]), Some(Ok(4)));
        Bench::until("the run of the act is over", || !bench.runs(&shop[0]));
        let twice = bench.asked(&shop[0]);
        assert!(twice > once);
        assert_eq!(bench.read(&shop, 5).len(), 1);
        assert_eq!(bench.asked(&shop[0]), twice, "it rests on, after the act");

        // The rest is over: git is asked again.
        let over = Rest {
            until: Instant::now(),
            ..rest
        };
        bench.rests(&shop[0], Some(over));
        Bench::until("it is read again", || {
            of(&bench.read(&shop, 5), &shop[0]) == Some(Ok(5))
        });
        assert!(bench.asked(&shop[0]) > twice);
    }

    #[test]
    fn a_rest_has_an_end_and_goes_on_for_all() {
        let started = Instant::now();
        let after = |seconds: u64| started + Duration::from_secs(seconds);
        let first = Rest::after(started, after(3), None);
        assert_eq!((first.since, first.until), (started, after(6)));
        let next = Rest::after(after(4), after(5), Some(first));
        assert_eq!((next.since, next.until), (started, after(10)));
        let later = Rest::after(after(20), after(24), Some(next));
        assert_eq!((later.since, later.until), (after(20), after(28)));
        let long = Rest::after(started, after(600), None);
        assert_eq!(long.until, after(660));
    }

    /// The repository rests: whoever ends their turn or delivers does not wait for it.
    #[test]
    fn the_folder_of_one_who_comes_to_rest_is_read_at_once() {
        let bench = Bench::new(Duration::from_secs(60));
        let shop = [bench.repo("shop")];
        bench.slow("shop", "1.5");
        bench.read(&shop, 1);
        Bench::until("it rests", || !bench.runs(&shop[0]));
        // Held open: a slow machine reads inside it too.
        let rest = bench.rests(&shop[0], None).expect("it is slow: it rests");
        let open = Rest {
            until: Instant::now() + Duration::from_secs(3600),
            ..rest
        };
        bench.rests(&shop[0], Some(open));
        bench.read(&shop, 2);
        assert!(!bench.runs(&shop[0]), "nobody did anything");
        let rested = HashMap::from([("shop", 3)]);
        bench.read_for(&shop, 3, &rested);
        assert!(bench.runs(&shop[0]));
        Bench::until("it is read", || !bench.runs(&shop[0]));
        let found = bench.read_for(&shop, 3, &rested);
        assert_eq!(of(&found, &shop[0]), Some(Ok(3)));
        assert!(!bench.runs(&shop[0]), "once");

        bench.repos.hasten(&shop[0]);
        bench.read_for(&shop, 4, &rested);
        assert!(bench.runs(&shop[0]), "somebody delivered there");
    }

    #[test]
    fn an_act_prolongs_the_rest_of_nobody() {
        let bench = Bench::new(Duration::from_secs(60));
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "own")];
        for name in ["shop", "own"] {
            bench.slow(name, "0.5");
        }
        bench.read(&folders, 1);
        Bench::until("it rests", || !bench.runs(&shop));
        let rests = || lock(&bench.repos.state)[&root_of(&shop)].rests;
        let before = rests();
        assert!(before.is_some());
        bench.settle(&folders, &folders[1..], 1);
        Bench::until("the run is over", || !bench.runs(&shop));
        assert_eq!(rests(), before);
    }

    /// Fifteen folders, none of them slow: together they take longer than a reading waits.
    /// What a worker without a card left is asked after them, in a call of its own.
    #[test]
    fn what_a_worker_left_is_asked_where_a_repository_rests() {
        // A reading waits a millisecond here: forty-five commands take longer on any
        // machine, a fast one too, where a moment was enough for them all.
        let bench = Bench::waiting(Duration::from_secs(60), Duration::from_millis(1));
        let shop = bench.repo("shop");
        let mut folders = Vec::new();
        for at in 0..15 {
            let name = format!("w{at}");
            folders.push(bench.worktree(&shop, &name));
        }
        let own = bench.worktree(&shop, "own");
        let question = Question::Left(own.clone(), "main".to_owned());
        let read = |count: u64| {
            let mut wanted = Wanted::default();
            for folder in &folders {
                // Three short commands each.
                let question = Question::Left(folder.clone(), "main".to_owned());
                wanted.add(question, "one", false);
            }
            let bases = Arc::default();
            let read = |wanted: &Wanted| {
                let found = bench.repos.read(&bench.sources, &bases, wanted, count);
                found.unwrap()
            };
            read(&wanted);
            let mut left = Wanted::default();
            left.add(question.clone(), "lead", false);
            let said = read(&left).remove(&question);
            wanted.extend(left);
            bench.repos.keep(&wanted);
            match said?.said {
                Ok(Said::Left(left)) => Some(left),
                other => panic!("{other:?}"),
            }
        };
        let mut count = 0;
        Bench::until("nothing is left", || {
            count += 1;
            read(count) == Some(false)
        });
        let rests = lock(&bench.repos.state)[&root_of(&shop)].rests;
        assert!(rests.is_some(), "it is slow as a whole");
        std::fs::write(own.join("more.rs"), "pub fn more() {}\n").unwrap();
        super::super::tests::git(&own, &["add", "more.rs"]);
        super::super::tests::git(&own, &["commit", "-q", "-m", "more"]);
        Bench::until("a commit is left", || {
            count += 1;
            read(count) == Some(true)
        });
    }

    #[test]
    fn git_does_not_outlive_volee_where_it_hangs() {
        let bench = Bench::new(Duration::from_secs(60));
        let shop = bench.repo("shop");
        bench.hold("shop");
        assert!(bench.read(std::slice::from_ref(&shop), 1).is_empty());
        let stops = Instant::now();
        assert!(bench.repos.leash().pull(), "nothing runs any more");
        Bench::until("the run is over", || bench.repos.late() == 1);
        assert!(stops.elapsed() < Duration::from_secs(30));
        assert_eq!(bench.asked(&shop), 1, "and nothing more is asked");
    }

    #[test]
    fn a_silence_that_lasts_has_one_start() {
        let mut repo = Repo::default();
        let question = Question::Work("/nowhere/shop".into());
        let mut since = |at: i64| {
            let silence = GitSilence {
                since: at,
                ..GitSilence::default()
            };
            let why = "git did not finish".to_owned();
            let failure = repo.fails(&question, &Failure { why, silence }, (1, Instant::now()));
            failure.silence.since
        };
        assert_eq!((since(7), since(9)), (7, 7));
    }

    /// git takes longer than a reading waits to say whether a worker without a card
    /// delivered: the work of its mission is still to be read by what git said last, and
    /// an act on it waits for the answer.
    #[test]
    #[allow(clippy::too_many_lines)] // One mission, from its first reading to its last.
    fn work_to_read_stays_while_git_looks_for_what_a_worker_left() {
        use volee_core::harness::{HarnessKind, SessionKey};
        use volee_core::reconcile::{ListedSession, Listing};
        use volee_core::state::AgentState;
        use volee_proto::records::{LaunchRecord, MissionTree};

        let bench = Bench::new(Duration::from_secs(20));
        let shop = bench.repo("shop");
        super::super::tests::git(&shop, &["switch", "-q", "-c", "mission/refunds"]);
        let commit = |at: &Path, file: &str| {
            std::fs::write(at.join(file), "pub fn refund() {}\n").unwrap();
            super::super::tests::git(at, &["add", file]);
            super::super::tests::git(at, &["commit", "-q", "-m", file]);
        };
        commit(&shop, "refund.rs");
        let own = bench.worktree(&shop, "own");

        let store = volee_store::Store::open(&bench.path("v.db")).unwrap();
        let mission = LaunchRecord {
            id: "m".to_owned(),
            kind: volee_proto::ui::Place::Mission,
            session_id: Some("lead".to_owned()),
            mission: Some("refunds".to_owned()),
            trees: Some(vec![MissionTree {
                repo: shop.clone(),
                branch: "mission/refunds".to_owned(),
                folder: shop.clone(),
                base: "main".to_owned(),
                made_at: 1_000,
                ..Default::default()
            }]),
            ..Default::default()
        };
        // Its session was never noted: it has no card.
        let worker = LaunchRecord {
            id: "w".to_owned(),
            name: "w".to_owned(),
            mission: Some("refunds".to_owned()),
            seat: Some(Seat {
                branch: "mission/refunds".to_owned(),
                mission_folder: shop.clone(),
                folder: own.clone(),
                own: true,
                given_at: 1_000,
            }),
            ..Default::default()
        };
        for record in [&mission, &worker] {
            let body = serde_json::to_string(record).unwrap();
            store.put_launch(&record.id, &body, 1).unwrap();
        }
        for (event, at) in [("UserPromptSubmit", 1), ("Stop", 2)] {
            let event = volee_store::NewHookEvent {
                received_at: at,
                event: event.to_owned(),
                session_id: Some("lead".to_owned()),
                cwd: None,
                payload: "{}".to_owned(),
            };
            store.append_hook_event(&event).unwrap();
        }
        let mut memory = super::super::Memory {
            bases: Arc::new(Bases::read(&store)),
            ..Default::default()
        };
        let mut sources = super::super::tests::no_sources(bench.sources.git.clone());
        sources.store = Some(Arc::new(Mutex::new(store)));
        let sources = Arc::new(sources);
        let listing = Listing {
            harness: HarnessKind::ClaudeCode,
            sessions: vec![ListedSession {
                alive: true,
                ..ListedSession::new(SessionKey::claude("lead"), &shop, AgentState::Idle)
            }],
            complete: true,
        };
        let (call, settled) = (std::cell::Cell::new(None), std::cell::Cell::new(false));
        // After the listing `count`, in which nobody moved: whether the work is to be
        // read, and whether its numbers are known.
        let mut read = |count: u64| {
            memory.answers = Answers {
                count,
                moved: HashMap::from([("lead".to_owned(), 1)]),
                ..Answers::default()
            };
            let cards =
                super::super::read_cards(&listing, &sources, &mut memory, &bench.repos, false);
            let finished = cards.unwrap()[0].finished_work;
            let behind = memory.behind.contains("lead");
            assert_eq!(memory.still.contains("lead"), behind && finished);
            if let Some(call) = call.get() {
                let (own, said) = (std::slice::from_ref(&own), &memory.answers.all);
                bench.repos.urge(own, call, said);
                settled.set(bench.repos.is_settled(own, call, said));
            }
            (finished, behind)
        };

        bench.hold("own");
        Bench::until("git never said it", || read(1) == (false, true));
        bench.let_go("own");
        Bench::until("it is all delivered", || read(1) == (true, false));
        bench.hold("own");
        commit(&own, "more.rs");
        call.set(Some(Call {
            at: Instant::now(),
            listed: 2,
        }));
        for count in 2..5 {
            assert_eq!(read(count), (true, false), "what git said last");
            assert!(!settled.get(), "no act rests on it");
        }
        bench.let_go("own");
        Bench::until("one commit is not delivered", || {
            read(5) == (false, false) && settled.get()
        });
    }

    #[test]
    fn numbers_are_of_before_once_their_session_moved() {
        let answer = Answer {
            of: 3,
            asked: Instant::now(),
            said: Ok(Said::Left(false)),
        };
        let answers = |count: u64| Answers {
            count,
            moved: HashMap::from([("a".to_owned(), 2), ("b".to_owned(), 4)]),
            ..Answers::default()
        };
        let behind = |count: u64, who: &str| answers(count).is_behind(&answer, [who].into_iter());
        assert!(!behind(5, "a"), "it did not move since");
        assert!(behind(5, "b"));
        assert!(!behind(3, "b"), "this reading asked");
    }
}
