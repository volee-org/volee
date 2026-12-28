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

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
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

    /// The folders `answers` say nothing of after the listing `count`, though git did not
    /// fail there: it is still at it.
    pub(super) fn late(&self, answers: &HashMap<Question, Answer>, count: u64) -> HashSet<PathBuf> {
        let questions = self.0.values().flatten().map(|(question, _)| question);
        let late = questions.filter(|question| {
            let answer = answers.get(question);
            answer.is_none_or(|it| it.said.is_ok() && it.of < count)
        });
        late.map(|question| question.folder().to_owned()).collect()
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
    Work {
        read: Option<Facts>,
        /// The numbers once it was looked for whether the work landed, when somebody
        /// who did it ended.
        landed: Option<GitFacts>,
    },
    Left(bool),
}

#[derive(Clone, Debug)]
pub(super) struct Answer {
    /// The listing it was asked after.
    of: u64,
    pub(super) said: Result<Said, Failure>,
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

    /// Whether something in the folder of `seat` is not on its branch. In doubt, yes.
    pub(super) fn left(&self, seat: &Seat) -> bool {
        let asked = Question::Left(seat.folder.clone(), seat.branch.clone());
        let answer = self.all.get(&asked).filter(|it| it.of == self.count);
        !matches!(answer.map(|it| &it.said), Some(Ok(Said::Left(false))))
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
    /// The one asked now, and since when.
    at: usize,
    asked: Asked,
    /// Whether a reading waits for it.
    awaited: bool,
}

/// When something that was silent is asked again.
#[derive(Clone, Debug)]
struct Retry {
    question: Question,
    at: Instant,
    wait: Duration,
    /// When the run that met the silence started.
    started: Instant,
    failure: Failure,
}

#[derive(Default)]
struct Repo {
    cache: Arc<Mutex<Cache>>,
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
    fn fails(&mut self, question: &Question, failure: &Failure, of: u64) -> Failure {
        let mut failure = failure.clone();
        let since = self.since.entry(question.clone());
        failure.silence.since = *since.or_insert(failure.silence.since);
        let answer = Answer {
            of,
            said: Err(failure.clone()),
        };
        self.answers.insert(question.clone(), answer);
        failure
    }

    /// The last answer; that of its repository when it was never asked there.
    fn answer(&self, question: &Question) -> Option<Answer> {
        let known = self.answers.get(question).cloned();
        known.or_else(|| {
            let said = Err(self.silent.as_ref()?.failure.clone());
            Some(Answer { of: 0, said })
        })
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
    /// What ends the commands that run when volee stops: these threads are nobody's.
    leash: Arc<Leash>,
}

impl Default for Repos {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            ended: Condvar::new(),
            late: watch::channel(0).0,
            gives_up: GIVES_UP,
            leash: Arc::default(),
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
                    open.extend(Some(left).filter(|_| run.awaited));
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
            let waited = self.ended.wait_timeout(state, soonest);
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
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

    /// Forgets the repositories and the folders nobody is in any more.
    pub(super) fn forget(&self, wanted: &Wanted) {
        let mut state = lock(&self.state);
        state.retain(|root, repo| {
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

    /// Wakes when a run ended that no reading waited for: what it found is to be read.
    pub(super) fn subscribe(&self) -> watch::Receiver<u64> {
        self.late.subscribe()
    }

    /// How many ended so. A reading knows those that ended before it started.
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

    /// Asks again at once, at the next reading, where `folders` are silent. Says whether
    /// one was left alone for a while.
    pub(super) fn urge(&self, folders: &[PathBuf]) -> bool {
        let mut state = lock(&self.state);
        let now = Instant::now();
        let mut waited = false;
        for folder in folders {
            let Some(repo) = state.get_mut(&root_of(folder)) else {
                continue;
            };
            let apart = repo.apart.values_mut();
            let apart = apart.filter(|retry| retry.question.folder() == folder);
            for retry in repo.silent.iter_mut().chain(apart) {
                waited |= retry.at > now;
                retry.at = retry.at.min(now);
            }
        }
        waited
    }

    /// Whether git said all it had to say of `folders` for a call made at `called`, and
    /// a reading that knew of `late` runs has it: nothing is asked there now, and what is
    /// silent was asked again since the call.
    pub(super) fn is_settled(&self, folders: &[PathBuf], called: Instant, late: u64) -> bool {
        let state = lock(&self.state);
        // Changed under the same lock.
        if self.late() != late {
            return false;
        }
        folders.iter().all(|folder| {
            let Some(repo) = state.get(&root_of(folder)) else {
                return true;
            };
            let its = |question: &Question| question.folder() == folder;
            let beside = repo.beside.as_ref();
            let beside = beside.is_some_and(|run| run.asks.iter().any(|(one, _)| its(one)));
            let apart = repo.apart.values().filter(|retry| its(&retry.question));
            let mut silent = repo.silent.iter().chain(apart);
            repo.run.is_none() && !beside && silent.all(|retry| retry.started >= called)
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
    /// repository that answers and has no run.
    fn start_silent(&self, root: &Path, repo: &mut Repo, asks: &Asks) -> Option<Asks> {
        let now = Instant::now();
        let (apart, mut asks): (Asks, Asks) = asks
            .iter()
            .cloned()
            .partition(|(question, _)| repo.apart.contains_key(question));
        if repo.beside.is_none() {
            let due = |(question, _): &(Question, For)| {
                let at = repo.apart.get(question)?.at;
                (at <= now).then_some(at)
            };
            let next = apart.into_iter().filter(|one| due(one).is_some());
            let next = next.min_by_key(&due);
            if let Some(next) = next {
                self.start(root, repo, vec![next], Kind::Beside);
            }
        }
        if asks.is_empty() || repo.run.is_some() {
            return None;
        }
        let Some(retry) = &repo.silent else {
            return Some(asks);
        };
        if retry.at <= now {
            // Another one may answer.
            asks.sort_by_key(|(question, _)| *question == retry.question);
            self.start(root, repo, asks, Kind::Again);
        }
        None
    }

    fn start(&self, root: &Path, repo: &mut Repo, asks: Asks, kind: Kind) {
        let Some((first, _)) = asks.first() else {
            return;
        };
        let run = Run {
            asked: Asked::new(first.folder(), false),
            at: 0,
            asks: asks.clone(),
            awaited: kind == Kind::Awaited,
        };
        let job = Job {
            reading: self.clone(),
            root: root.to_owned(),
            asks,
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
            let leash = job.reading.repos.leash();
            let ran = catch_unwind(AssertUnwindSafe(|| leash.hold(|| job.run())));
            job.end(ran.err().map(|why| {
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
    reading: Reading,
    root: PathBuf,
    asks: Asks,
    kind: Kind,
    /// What was silent the last time.
    suspect: Option<Retry>,
    started: Instant,
    cache: Arc<Mutex<Cache>>,
}

impl Job {
    fn slot<'a>(&self, repo: &'a mut Repo) -> &'a mut Option<Run> {
        match self.kind {
            Kind::Beside => &mut repo.beside,
            Kind::Awaited | Kind::Again => &mut repo.run,
        }
    }

    fn run(&self) {
        let mut answered = false;
        for (at, (question, whom)) in self.asks.iter().enumerate() {
            if answered && self.goes_apart(question) {
                continue;
            }
            // Each question is timed by itself: many short answers are no silence.
            let ask = |forge: bool| {
                let mut state = lock(&self.reading.repos.state);
                let run = state.get_mut(&self.root).map(|repo| self.slot(repo));
                if let Some(run) = run.and_then(Option::as_mut) {
                    run.at = at;
                    run.asked = Asked::new(question.folder(), forge);
                }
            };
            ask(false);
            let Reading { sources, bases, .. } = &self.reading;
            let said = {
                let mut cache = lock(&self.cache);
                super::answer(sources, bases, &mut cache, question, whom.ended, &ask)
            };
            if self.note(at, said, answered) {
                return;
            }
            answered = true;
        }
    }

    /// Whether `question` is the one that was silent, now that another one was answered:
    /// it is silent by itself, and asked beside the others from now on.
    fn goes_apart(&self, question: &Question) -> bool {
        let suspect = self.suspect.as_ref();
        let Some(retry) = suspect.filter(|retry| retry.question == *question) else {
            return false;
        };
        let mut state = lock(&self.reading.repos.state);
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
    fn note(&self, at: usize, said: Result<Said, GitError>, answered: bool) -> bool {
        let question = &self.asks[at].0;
        let of = self.reading.count;
        let mut state = lock(&self.reading.repos.state);
        let Some(repo) = state.get_mut(&self.root) else {
            return true;
        };
        let silent = matches!(said, Err(GitError::TimedOut { .. }));
        if !silent {
            // It answers, be it with an error.
            match self.kind {
                Kind::Beside => drop(repo.apart.remove(question)),
                Kind::Awaited | Kind::Again => repo.silent = None,
            }
        }
        let error = match said {
            Ok(said) => {
                repo.since.remove(question);
                let answer = Answer { of, said: Ok(said) };
                repo.answers.insert(question.clone(), answer);
                return false;
            }
            Err(error) => error,
        };
        let Some(silence) = self
            .slot(repo)
            .as_ref()
            .map(|run| run.asked.silence(!silent))
        else {
            return true;
        };
        let why = error.to_string();
        let failure = repo.fails(question, &Failure { why, silence }, of);
        if !silent {
            return false;
        }
        let before = match self.kind {
            Kind::Beside => repo.apart.get(question),
            Kind::Awaited | Kind::Again => repo.silent.as_ref(),
        };
        let wait = before.map_or(FIRST_RETRY, |retry| (retry.wait * 2).min(LAST_RETRY));
        let retry = Retry {
            question: question.clone(),
            at: Instant::now() + wait,
            wait,
            started: self.started,
            failure: failure.clone(),
        };
        if answered || self.kind == Kind::Beside {
            repo.apart.insert(question.clone(), retry);
        } else {
            for (other, _) in &self.asks[at + 1..] {
                repo.fails(other, &failure, of);
            }
            repo.silent = Some(retry);
        }
        true
    }

    fn end(&self, broke: Option<String>) {
        let Repos {
            state, ended, late, ..
        } = &*self.reading.repos;
        let mut state = lock(state);
        let mut awaited = false;
        if let Some(repo) = state.get_mut(&self.root) {
            awaited = self.slot(repo).take().is_some_and(|run| run.awaited);
            if broke.is_some() {
                repo.broke = broke;
            }
        }
        if !awaited {
            late.send_modify(|count| *count += 1);
        }
        ended.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// Repositories, and a git that hangs in a folder while a file beside it is there.
    struct Bench {
        dir: tempfile::TempDir,
        repos: Arc<Repos>,
        sources: Arc<Sources>,
    }

    const A_MOMENT: Duration = Duration::from_millis(300);

    impl Bench {
        /// `stopped`: how long git is given.
        fn new(stopped: Duration) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let program = dir.path().join("git");
            let script = "#!/bin/sh\necho \"$2\" >> \"$(dirname \"$0\")/asked\"\n\
                          while [ -e \"$2.hold\" ]; do sleep 0.02; done\nexec git \"$@\"\n";
            std::fs::write(&program, script).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            let git = volee_git::GitCli::with_program(&program)
                .timeout(stopped)
                .env("GIT_CONFIG_GLOBAL", "/dev/null");
            Self {
                repos: Arc::new(Repos {
                    gives_up: A_MOMENT,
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

        /// How often git was asked something in `folder`.
        fn asked(&self, folder: &Path) -> usize {
            let asked = std::fs::read_to_string(self.path("asked")).unwrap_or_default();
            let folder = folder.to_str().unwrap();
            asked.lines().filter(|at| *at == folder).count()
        }

        fn read(&self, folders: &[PathBuf], count: u64) -> HashMap<Question, Answer> {
            let mut wanted = Wanted::default();
            for folder in folders {
                let whose = folder.file_name().unwrap().to_str().unwrap();
                wanted.add(Question::Work(folder.clone()), whose, false);
            }
            let bases = Arc::default();
            self.repos
                .read(&self.sources, &bases, &wanted, count)
                .unwrap()
        }

        /// Until `true`, or for ten seconds.
        fn until(what: &str, mut is: impl FnMut() -> bool) {
            for _ in 0..500 {
                if is() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("never: {what}");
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
        let bench = Bench::new(Duration::from_secs(60));
        let mut all = Vec::new();
        for at in 0..10 {
            all.push(bench.repo(&format!("silent-{at}")));
            bench.hold(&format!("silent-{at}"));
        }
        let shop = bench.repo("shop");
        all.push(shop.clone());

        let started = Instant::now();
        let found = bench.read(&all, 1);
        assert_eq!(of(&found, &shop), Some(Ok(1)));
        assert_eq!(found.len(), 1, "nothing is known of the others");
        // Three times four places, and what git takes on a busy machine.
        let took = started.elapsed();
        assert!(took < A_MOMENT * 3 + Duration::from_secs(4), "{took:?}");

        // They hang already: nobody waits for them again, nor asks them more.
        let started = Instant::now();
        let found = bench.read(&all, 2);
        assert_eq!(of(&found, &shop), Some(Ok(2)));
        assert!(started.elapsed() < Duration::from_secs(4));
        for silent in &all[..10] {
            assert_eq!(bench.asked(silent), 1, "one question each");
        }
        for at in 0..10 {
            bench.let_go(&format!("silent-{at}"));
        }
        Bench::until("they answer", || bench.repos.late() == 10);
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
        let called = Instant::now();
        let late = || bench.repos.late();
        assert!(!bench.repos.is_settled(&folders[1..], called, late()));
        assert!(bench.repos.urge(&folders[1..]));
        for name in ["shop", "cart"] {
            bench.let_go(name);
        }
        bench.read(&folders, 3);
        Bench::until("it answers", || late() == 2);
        // The one that was silent may be asked by itself.
        Bench::until("both answer", || {
            let found = bench.read(&folders, 4);
            folders
                .iter()
                .all(|folder| matches!(of(&found, folder), Some(Ok(_))))
        });
        Bench::until("nothing runs", || {
            bench.repos.is_settled(&folders, called, late())
        });
    }

    #[test]
    fn a_folder_that_is_silent_alone_leaves_the_others_of_its_repository() {
        let bench = Bench::new(Duration::from_secs(1));
        let shop = bench.repo("shop");
        let folders = [shop.clone(), bench.worktree(&shop, "cart")];
        bench.hold("cart");
        bench.read(&folders, 1);
        Bench::until("git is given up on", || bench.repos.late() == 1);
        for count in 2..5 {
            let found = bench.read(&folders, count);
            assert_eq!(of(&found, &shop), Some(Ok(count)));
            assert_eq!(of(&found, &folders[1]), Some(Err(false)));
        }
        assert_eq!(bench.asked(&folders[1]), 1);
        // An act on the other one waits for nothing.
        let (called, late) = (Instant::now(), bench.repos.late());
        assert!(bench.repos.is_settled(&folders[..1], called, late));
        assert!(!bench.repos.is_settled(&folders[1..], called, late));
        bench.let_go("cart");
        assert!(bench.repos.urge(&folders[1..]));
        Bench::until("it answers too", || {
            let found = bench.read(&folders, 5);
            of(&found, &folders[1]) == Some(Ok(5))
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
            let failure = repo.fails(&question, &Failure { why, silence }, 1);
            failure.silence.since
        };
        assert_eq!((since(7), since(9)), (7, 7));
    }

    /// git takes longer than a reading waits to say whether a worker without a card
    /// delivered: the work of its mission is still to be read, and no act rests on it.
    #[test]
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
        // After the listing `count`, in which nobody moved: whether the work is to be
        // read, and whether an act on it waits.
        let mut read = |count: u64| {
            memory.answers = Answers {
                count,
                moved: HashMap::from([("lead".to_owned(), 1)]),
                ..Answers::default()
            };
            let cards = super::super::read_cards(&listing, &sources, &mut memory, &bench.repos);
            let finished = cards.unwrap()[0].finished_work;
            let behind = memory.behind.contains("lead");
            assert_eq!(memory.still.contains("lead"), behind && finished);
            (finished, behind)
        };

        Bench::until("it is all delivered", || read(1) == (true, false));
        bench.hold("own");
        assert_eq!(read(2), (true, true), "git is still at it");
        assert_eq!(read(3), (true, true), "and is not asked twice");
        commit(&own, "more.rs");
        bench.let_go("own");
        Bench::until("one commit is not delivered", || read(4) == (false, false));
    }

    #[test]
    fn numbers_are_of_before_once_their_session_moved() {
        let answer = Answer {
            of: 3,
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
