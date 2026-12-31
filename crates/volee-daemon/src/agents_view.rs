//! The agents the daemon sees: `claude agents --json` joined to
//! the hook events stored for each session and to what git says of each
//! session's branch.
//!
//! A poller keeps one reading in memory; a request that finds it too old
//! reads again first. Every source can fail or change shape without harm:
//! a failing listing keeps the previous cards and records why, a repository
//! git cannot read leaves its card with what git said last, marked as such, and a
//! store that cannot be opened leaves the hook facts empty. Nothing here panics or
//! stops the poller.

mod newest;
mod repos;
mod silence;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::{Notify, OwnedMutexGuard, watch};
use volee_core::delivery::PrState;
use volee_core::finished::{BranchWork, is_finished_work};
use volee_proto::work::waiting;
use volee_rules::FinishedFacts;

use self::newest::Newest;
use self::repos::{Answers, Cache, Call, Question, Repos, Said, Wanted, Worked};
use self::silence::{Failure, Last};
use crate::digest::{Digest, Digests};
use crate::error::DaemonError;
use crate::forge_ready::{ForgeReady, READING_WAIT};
use crate::landed::{Landed, Work};
use crate::rules::RulesService;
use crate::trees::Bases;
use volee_core::reconcile::{ListedSession, Listing};
use volee_core::state::{AgentState, InputRequest, StateCategory};
use volee_core::time::Timestamp;
use volee_git::{
    BaseSource, BranchHead, DeliveryQuery, Fingerprint, Forge, Git, GitError, base_and_comparison,
};
use volee_harness::Harness;
use volee_proto::methods::{
    AgentCard, AgentsView, GitFacts, HookFacts, PullRequestFacts, RepoFacts,
};
use volee_store::{CachedPullRequest, Store};

/// How long a nudged poller waits before reading, so that the burst of hook
/// events around a stop is read once.
const NUDGE_DELAY: Duration = Duration::from_millis(300);

/// The least time from the start of a listing to the start of the next one the
/// poller asks for: each starts a program, and hook events come all the time.
const LISTING_GAP: Duration = Duration::from_millis(600);

/// How long the poller rests after git was read, when more was listed meanwhile.
const READING_GAP: Duration = Duration::from_millis(400);

/// How the agents view is set up.
#[derive(Clone, Debug)]
pub struct AgentsViewConfig {
    /// How often the sessions are listed.
    pub poll_interval: Duration,
    /// The SQLite database the hook events are in.
    pub database: PathBuf,
}

/// How long the forge's answer that a branch has no merged pull request is
/// kept: a pull request can be opened and merged at any time. A merged one is
/// kept for good, and an error for [`ERROR_TTL`].
const PULL_REQUEST_TTL_MS: i64 = 5 * 60 * 1_000;

/// How long a failed question to the forge is not asked again.
const ERROR_TTL_MS: i64 = 60 * 1_000;

/// How long the git facts of a worktree are kept while nothing about it
/// moves. What can change without moving the worktree itself (the base
/// branch gaining commits, the remote) is picked up at the latest then.
const FACTS_TTL: Duration = Duration::from_secs(60);

/// What the poller keeps between two readings.
#[derive(Default)]
struct Memory {
    /// The sessions seen listed since the daemon started: once one is not
    /// listed any more, it ended.
    listed: HashSet<String>,
    /// The branches of the missions, read again at each reading.
    bases: Arc<Bases>,
    /// What git said last of each card, for when it says nothing.
    last: Last,
    /// What git said for this reading.
    answers: Answers,
    /// The sessions that moved since their numbers were read: git is still at it.
    behind: HashSet<String>,
    /// Those among them that did nothing since: what they left is there to be read.
    still: HashSet<String>,
}

/// The git facts of a directory, and what they were read under.
struct CachedFacts {
    key: FactsKey,
    /// When what the tree has checked out last changed, as read with the facts.
    head: Vec<Option<SystemTime>>,
    /// When the refs of the base branch last changed, as read with the
    /// facts: a merge into the base does not touch the agent's worktree.
    base_refs: Vec<Option<SystemTime>>,
    read_at: Instant,
    repo: RepoFacts,
    facts: Option<GitFacts>,
}

impl CachedFacts {
    /// Whether nothing git keeps of the tree at `top` moved since these facts were
    /// read: its index, what it has checked out, the refs of its base. No process is
    /// started to tell. A commit, a checkout, a file added or a merge into the base
    /// moves one of them; a file that is only edited moves none.
    fn still(&self, top: &Path) -> bool {
        self.key.index_modified == index_modified(top)
            && self.head == head_modified(top)
            && self.base_refs == base_refs_modified(top, self.repo.base.as_deref())
    }
}

/// What must stay the same for cached facts to be reused: the tree's branch,
/// commit and uncommitted state (one cheap `git status`) and when its index
/// last changed.
#[derive(PartialEq, Eq)]
struct FactsKey {
    fingerprint: Fingerprint,
    index_modified: Option<SystemTime>,
}

/// Where the readings of a card come from.
struct Sources {
    git: Option<Arc<dyn Git>>,
    /// The forge, for squash merges, which git cannot see.
    forge: Option<Arc<dyn Forge>>,
    store: Option<Arc<Mutex<Store>>>,
    /// What the hook events of each session say, for every reader.
    digests: Arc<Digests>,
    /// Whether the forge can be used.
    forge_ready: Arc<ForgeReady>,
    /// Which ended agents left work that landed.
    landed: Landed,
    /// The rules, which decide what finished work is. `None`: the built-in
    /// rule ([`is_finished_work`]).
    rules: Option<Arc<RulesService>>,
    /// The person's configuration, for the base they set per repository.
    settings: volee_config::Config,
    /// The projects the person asked volee to ignore: no card for them.
    ignored: Arc<crate::ignored::Ignored>,
}

impl Sources {
    /// What the hook events of a session say; `None` without a database.
    fn digest(&self, session: &str) -> Option<Arc<Digest>> {
        let store = self.store.as_deref()?;
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        Some(self.digests.of(&store, session))
    }
}

/// The poller and its last reading.
pub(crate) struct Agents {
    harness: Arc<dyn Harness>,
    sources: Arc<Sources>,
    /// What git says, one repository beside the other.
    repos: Arc<Repos>,
    inner: Arc<tokio::sync::Mutex<Inner>>,
    /// Held while the sessions are listed: never two listings at once. With when
    /// the last one started.
    listing: tokio::sync::Mutex<Option<Instant>>,
    /// What was listed last, readable at any time.
    newest: Mutex<Newest>,
    /// Counts the listings, those that failed too: git is read after each.
    listed: watch::Sender<u64>,
    /// Counts the listings in which something moved.
    states: watch::Sender<u64>,
    /// Counts the readings that changed what a person sees.
    revision: watch::Sender<u64>,
    /// Asks the poller to read now, because a hook event just arrived.
    nudge: Notify,
    /// Counts the hook events that arrived.
    hooked: watch::Sender<u64>,
    /// The last reading, readable at any time: a reading can take seconds
    /// (the listing and git), and whoever only wants the last one must not
    /// wait for it.
    published: Mutex<Option<Published>>,
    /// What volee last said of the proof of each finished work, by session
    /// (ADR 0079, 5.4): the actions write it, the interface reads it.
    pub(crate) proofs: crate::proof::Latest,
    /// See [`crate::EvidenceSources::git_patience`].
    patience: Duration,
}

/// Where an act is made: it waits for git there, and nowhere else.
#[derive(Clone, Debug)]
pub(crate) enum About {
    /// Where the work of this agent is, by its id, its name or the start of its id.
    Agent(String),
    Folder(PathBuf),
}

impl About {
    /// The folders git is asked about to know that work, where it is first.
    fn folders(&self, view: &AgentsView, bases: &Bases) -> Vec<PathBuf> {
        let who = match self {
            Self::Folder(folder) => {
                return vec![git_root(folder).unwrap_or_else(|| folder.clone())];
            }
            Self::Agent(who) => who.as_str(),
        };
        let mut cards = view.agents.iter();
        let named = |card: &&AgentCard| {
            card.name.as_deref() == Some(who) || !who.is_empty() && card.session_id.starts_with(who)
        };
        let one = view.agents.iter().find(|card| card.session_id == who);
        let Some(card) = one.or_else(|| cards.find(named)) else {
            return Vec::new();
        };
        let mut folders: Vec<PathBuf> = Vec::new();
        let mut add = |folder: &Path| {
            if !folders.iter().any(|known| known == folder) {
                folders.push(folder.to_owned());
            }
        };
        match &card.repo {
            // The work of a mission is shown on its coordinator, who may be elsewhere.
            Some(repo) => {
                let work = repo.worktree.as_ref().unwrap_or(&repo.root);
                add(work);
                if repos::root_of(work) == repos::root_of(&card.cwd) {
                    add(&card.cwd);
                }
                // Whether it is finished depends on what its workers left.
                let trees = bases.led_by(&card.session_id).into_iter();
                for tree in trees.filter(|tree| crate::acts::same(&tree.folder, work)) {
                    add(&tree.folder);
                    for (record, seat) in bases.on(tree).filter(|(_, seat)| seat.own) {
                        add(&seat.folder);
                        let its = view.agents.iter().filter(|card| is_of(card, record, seat));
                        its.for_each(|card| add(&card.cwd));
                    }
                }
            }
            None => add(&card.cwd),
        }
        // Where git was silent, whoever is there.
        let silent = card
            .git_silence
            .as_ref()
            .filter(|_| card.git_error.is_some());
        if let Some(folder) = silent.and_then(|silence| silence.folder.as_deref()) {
            add(folder);
        }
        folders
    }
}

/// What the agents of a work do since git was read ([`Agents::stand_now`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Stand {
    /// Nothing: what git said is all there is.
    Rests,
    /// Something: the next reading says what there is.
    Moved,
    /// The one of this name waits for the person.
    Asks(String),
    /// The one of this name works.
    Works(String),
    /// Nobody knows, and why.
    Unlisted(String),
}

/// What `card` does, when it `moved` since git was read, or not, and `did` this by its
/// hooks. They say a prompt before Claude Code lists the agent as working.
fn since(card: &AgentCard, moved: bool, did: volee_core::finished::Activity) -> Stand {
    let goes_on = moved && did.last_activity_at.is_some() && !did.stopped_last();
    if card.alive && matches!(card.state, AgentState::NeedsInput { .. }) {
        return Stand::Asks(called(card));
    }
    if card.alive && (busy(&card.state) || goes_on) {
        return Stand::Works(called(card));
    }
    if moved { Stand::Moved } else { Stand::Rests }
}

/// The name of an agent, or the start of its id.
pub(crate) fn called(card: &AgentCard) -> String {
    let short = || card.session_id.chars().take(8).collect();
    card.name.clone().unwrap_or_else(short)
}

/// What is known of the agents now ([`Agents::now`]).
pub(crate) struct Now {
    /// The last reading, with the states of the newest listing.
    pub(crate) view: AgentsView,
    /// The sessions the newest listing says are alive. One that ended keeps its card,
    /// over, until git is read.
    pub(crate) living: HashSet<String>,
    /// The sessions that moved since git was read: their numbers are of before.
    pub(crate) unread: HashSet<String>,
    /// Those among them that did nothing since git was read: most only ended.
    pub(crate) rested: HashSet<String>,
    /// Whether git was read once: before that, no work is known.
    pub(crate) whole: bool,
    /// The first reading that says what this one says.
    pub(crate) reading: u64,
}

/// A reading of git that is of the newest listing.
#[cfg(test)]
impl From<AgentsView> for Now {
    fn from(view: AgentsView) -> Self {
        let living = view.agents.iter().filter(|card| card.alive);
        Self {
            living: living.map(|card| card.session_id.clone()).collect(),
            unread: HashSet::new(),
            rested: HashSet::new(),
            whole: true,
            reading: 1,
            view,
        }
    }
}

/// The last reading, as whoever does not wait for the next one takes it.
#[derive(Clone)]
struct Published {
    view: AgentsView,
    /// Whether git was read for it, not only the sessions listed.
    whole: bool,
    /// The listing it is of.
    count: u64,
    /// The first reading that said the same.
    since: u64,
    /// The living agents with no card, because their project is ignored.
    unseen: Vec<AgentCard>,
    /// The sessions that moved since git was read in their repository.
    behind: HashSet<String>,
    /// Those among them that did nothing since.
    still: HashSet<String>,
    /// Why the reading after this one gave nothing: the marks of those that moved
    /// stay, and that is why.
    broken: Option<String>,
}

impl std::fmt::Debug for Agents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Agents").finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Inner {
    view: AgentsView,
    read_at: Option<Instant>,
    memory: Memory,
    /// The living agents with no card, because their project is ignored.
    unseen: Vec<AgentCard>,
    /// How many readings succeeded, so that the first one always counts.
    read_count: u64,
    /// The listing `view` is of.
    count: u64,
    /// What git had found late before this reading ([`Repos::late`]).
    late: u64,
    /// The first reading that said the same.
    since: u64,
    behind: HashSet<String>,
    still: HashSet<String>,
    /// Why the last reading gave nothing, when the sessions were listed.
    broken: Option<String>,
}

impl Agents {
    pub(crate) fn new(
        harness: Arc<dyn Harness>,
        git: Option<Arc<dyn Git>>,
        forge: Option<Arc<dyn Forge>>,
        database: &Path,
        rules: Option<Arc<RulesService>>,
        settings: volee_config::Config,
        ignored: Arc<crate::ignored::Ignored>,
    ) -> Self {
        let store = match Store::open(database) {
            Ok(store) => Some(Arc::new(Mutex::new(store))),
            Err(error) => {
                tracing::warn!(%error, "the agents view cannot read hook events");
                None
            }
        };
        Self {
            harness,
            sources: Arc::new(Sources {
                git,
                forge,
                store,
                digests: Arc::default(),
                forge_ready: Arc::default(),
                landed: Landed::new(database.parent().map(|dir| dir.join(crate::landed::FILE))),
                rules,
                settings,
                ignored,
            }),
            repos: Arc::default(),
            inner: Arc::default(),
            listing: tokio::sync::Mutex::default(),
            newest: Mutex::default(),
            listed: watch::channel(0).0,
            states: watch::channel(0).0,
            revision: watch::channel(0).0,
            nudge: Notify::new(),
            hooked: watch::channel(0).0,
            published: Mutex::new(None),
            proofs: crate::proof::Latest::default(),
            patience: crate::EvidenceSources::default().git_patience,
        }
    }

    /// What the hook events of each session say.
    pub(crate) fn digests(&self) -> &Arc<Digests> {
        &self.sources.digests
    }

    /// What reads the sessions, for whoever cannot wait for the next reading.
    pub(crate) fn harness(&self) -> Arc<dyn Harness> {
        Arc::clone(&self.harness)
    }

    /// The projects ignored.
    pub(crate) fn ignored(&self) -> &Arc<crate::ignored::Ignored> {
        &self.sources.ignored
    }

    /// A receiver that wakes each time a reading changed the cards or the
    /// error. The value is a counter: only the change matters.
    pub(crate) fn subscribe(&self) -> watch::Receiver<u64> {
        self.revision.subscribe()
    }

    /// A receiver that wakes at each hook event: what a hook says (a
    /// subagent, the tool in progress) shows before the next reading.
    pub(crate) fn subscribe_hooks(&self) -> watch::Receiver<u64> {
        self.hooked.subscribe()
    }

    /// A receiver that wakes when a listing changed a state: [`Agents::now`] has it
    /// before git was read.
    pub(crate) fn subscribe_states(&self) -> watch::Receiver<u64> {
        self.states.subscribe()
    }

    /// Asks the poller for a reading as soon as it can (hook events often
    /// mean that a session just changed state).
    pub(crate) fn nudge(&self) {
        self.hooked.send_modify(|count| *count += 1);
        self.nudge.notify_one();
    }

    /// Has `folder` read as soon as it can: somebody delivered there.
    pub(crate) fn hasten(&self, folder: &Path) {
        self.repos.hasten(folder);
        self.nudge();
    }

    /// The last reading, if there is one, without waiting for a reading in
    /// progress.
    pub(crate) fn peek(&self) -> Option<AgentsView> {
        self.published().map(|last| last.view)
    }

    fn published(&self) -> Option<Published> {
        self.published
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn publish(&self, inner: &Inner, whole: bool) {
        *self
            .published
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(Published {
            view: inner.view.clone(),
            whole,
            count: inner.count,
            since: inner.since,
            unseen: inner.unseen.clone(),
            behind: inner.behind.clone(),
            still: inner.still.clone(),
            broken: inner.broken.clone(),
        });
    }

    fn newest(&self) -> std::sync::MutexGuard<'_, Newest> {
        self.newest.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is known of the agents now: the last reading of git, with the states
    /// listed since. `None` before the first listing.
    pub(crate) async fn now(self: &Arc<Self>) -> Option<Now> {
        let agents = Arc::clone(self);
        match tokio::task::spawn_blocking(move || agents.known()).await {
            Ok(now) => now,
            Err(error) => {
                tracing::warn!(%error, "cannot put the agents together");
                None
            }
        }
    }

    /// The same, for whoever may block.
    pub(crate) fn known(&self) -> Option<Now> {
        let last = self.published()?;
        // After it: a reading is never of a newer listing than this one.
        let newest = self.newest().clone();
        let mut now = newest::now(&last, &newest, &self.without_git());
        silence::mark(&mut now, &self.repos.long());
        Some(now)
    }

    /// Which reading the last one repeats: two that say the same have the same.
    pub(crate) fn reading(&self) -> u64 {
        self.published().map_or(0, |last| last.since)
    }

    /// What the commands that only read for volee are on: they end when it stops.
    pub(crate) fn leash(&self) -> Arc<volee_git::Leash> {
        self.repos.leash()
    }

    /// Whether the work git was read for may not be all there is, by a listing made at most
    /// `max_age` ago and the hooks: see [`Self::stand`]. A new listing has git read again
    /// for every agent. Blocks.
    pub(crate) fn stand_now(
        &self,
        handle: &tokio::runtime::Handle,
        max_age: Duration,
        sessions: &[String],
        folders: &[PathBuf],
    ) -> Stand {
        let now = Instant::now();
        handle.block_on(self.list_after(now.checked_sub(max_age).unwrap_or(now)));
        self.stand(sessions, folders)
    }

    /// The same, by the last listing: what one of `sessions`, or any session in the same
    /// worktree as one of `folders` (one goes on under another id after `/clear`), does
    /// since git was read. Blocks.
    fn stand(&self, sessions: &[String], folders: &[PathBuf]) -> Stand {
        let Some(now) = self.known() else {
            return Stand::Unlisted("no session was listed yet".to_owned());
        };
        if let Some(why) = now.view.error {
            return Stand::Unlisted(why);
        }
        // By the real path: a seat may be reached through a link.
        let tree = |at: &Path| git_root(at).map(|root| root.canonicalize().unwrap_or(root));
        let trees: HashSet<_> = folders.iter().filter_map(|at| tree(at)).collect();
        let unseen = self.unseen();
        let mut stands = Stand::Rests;
        for card in now.view.agents.iter().chain(&unseen) {
            let its = sessions.contains(&card.session_id)
                || tree(&card.cwd).is_some_and(|at| trees.contains(&at));
            if !its {
                continue;
            }
            let digest = self.sources.digest(&card.session_id);
            let did = digest.map_or(card.hooks.activity, |digest| digest.activity);
            let moved = now.unread.contains(&card.session_id) || did != card.hooks.activity;
            match since(card, moved, did) {
                Stand::Rests => {}
                Stand::Moved if stands != Stand::Rests => {}
                works @ Stand::Works(_) => return works,
                other => stands = other,
            }
        }
        stands
    }

    /// The state of a living session, listed at most `max_age` ago. Never waits for
    /// git.
    pub(crate) async fn state_of(&self, session: &str, max_age: Duration) -> Option<AgentState> {
        let now = Instant::now();
        self.list_after(now.checked_sub(max_age).unwrap_or(now))
            .await;
        let listing = self.newest().listing.clone()?;
        let mut sessions = listing.sessions.iter();
        let found = sessions.find(|listed| listed.alive && listed.key.id == session);
        found.map(|listed| listed.state.clone())
    }

    /// The last reading, without reading again nor waiting for one in progress, unless
    /// there is none yet.
    pub(crate) async fn latest(self: &Arc<Self>) -> AgentsView {
        match self.published().filter(|last| last.whole) {
            Some(last) => last.view,
            None => self.get(Duration::MAX).await,
        }
    }

    /// Nobody, and nothing to read them from.
    #[cfg(test)]
    pub(crate) fn none() -> Self {
        let claude = volee_harness::ClaudeCode::new(volee_harness::SystemRunner);
        let nowhere = Path::new("/nowhere");
        Self::new(
            Arc::new(claude.with_program("/nowhere/claude")),
            None,
            None,
            &nowhere.join("volee.db"),
            None,
            volee_config::Config::default(),
            Arc::new(crate::ignored::Ignored::load(nowhere.join("ignored"))),
        )
    }

    /// The same, that waits so long for git before it refuses an act.
    pub(crate) fn with_patience(mut self, patience: Duration) -> Self {
        self.patience = patience;
        self
    }

    /// How long an act waits for [`Agents::settled`].
    pub(crate) fn patience(&self) -> Duration {
        self.patience
    }

    /// What is said of an act that waited so long for nothing: the repository it is
    /// about. The forge is asked in the same reading, so it may be the one that is slow.
    pub(crate) fn no_answer(&self, about: &About) -> DaemonError {
        let view = self.peek().unwrap_or_default();
        let whose = about.folders(&view, &Bases::default()).into_iter().next();
        let whose = whose.map(|folder| repos::root_of(&folder));
        let seconds = self.patience.as_secs().max(1);
        DaemonError::Unavailable(match whose {
            Some(repo) => format!(
                "{} does not answer (git or GitHub): nothing in {seconds} seconds, try again",
                repo.display()
            ),
            None => format!("git or GitHub did not answer in {seconds} seconds, try again"),
        })
    }

    /// The last reading, once it knows every state listed before the call and what git
    /// says there, asked after the call: for an act judged on it. git may be at something
    /// else, there or elsewhere, and what was silent or slow there is asked again at once.
    /// Only waits: the reading goes on when whoever waits for it gives up.
    ///
    /// # Errors
    ///
    /// git did not answer in time, or the sessions cannot be listed: what is known
    /// may be over.
    pub(crate) async fn settled(
        self: &Arc<Self>,
        about: &About,
    ) -> Result<AgentsView, DaemonError> {
        let called = Instant::now();
        let _acting = self.repos.acting();
        let known = async {
            let unknown = |newest: &Newest| newest.error.is_some() || newest.listing.is_none();
            if unknown(&self.newest()) {
                self.list_after(Instant::now()).await;
            }
            let (wanted, error) = {
                let newest = self.newest();
                (newest.changed, newest.error.clone())
            };
            if let Some(why) = error {
                return Err(DaemonError::Unavailable(format!("{why}, try again")));
            }
            let call = Call {
                at: called,
                listed: wanted,
            };
            let mut ended = self.repos.subscribe();
            let mut again = false;
            loop {
                let late = *ended.borrow_and_update();
                let mut inner = self.lock().await;
                // An error it keeps may be of a listing that works again.
                let old = inner.count < wanted || inner.late < late;
                if old || again || inner.view.error.is_some() {
                    inner = self.read(inner, false).await;
                }
                if let Some(why) = &inner.view.error {
                    return Err(DaemonError::Unavailable(format!("{why}, try again")));
                }
                if inner.count < wanted {
                    return Err(self.no_answer(about));
                }
                let folders = about.folders(&inner.view, &inner.memory.bases);
                let said = &inner.memory.answers.all;
                if self.repos.is_settled(&folders, call, said) {
                    return Ok(inner.view.clone());
                }
                again = self.repos.urge(&folders, call, said);
                drop(inner);
                if again {
                    continue;
                }
                // Woken by a run that ends, or to see whether git hangs where it waits.
                let woken = tokio::time::timeout(self.repos.looks_again(), ended.changed());
                if matches!(woken.await, Ok(Err(_))) {
                    return Err(self.no_answer(about));
                }
            }
        };
        let known = tokio::time::timeout(self.patience, known).await;
        known.unwrap_or_else(|_| Err(self.no_answer(about)))
    }

    async fn lock(&self) -> OwnedMutexGuard<Inner> {
        Arc::clone(&self.inner).lock_owned().await
    }

    /// The living agents of the last reading that have no card, because their
    /// project is ignored: they work somewhere all the same.
    pub(crate) fn unseen(&self) -> Vec<AgentCard> {
        self.published().map(|last| last.unseen).unwrap_or_default()
    }

    /// The agents, read again first when the last reading is older than
    /// `max_age`.
    pub(crate) async fn get(self: &Arc<Self>, max_age: Duration) -> AgentsView {
        let mut inner = self.lock().await;
        if inner.read_at.is_none_or(|at| at.elapsed() > max_age) {
            self.list_after(Instant::now()).await;
            inner = self.read(inner, false).await;
        }
        inner.view.clone()
    }

    /// Lists the sessions, unless a listing that started after `wanted` is there by
    /// the time the one in progress is over.
    async fn list_after(&self, wanted: Instant) {
        let mut last = self.listing.lock().await;
        if last.is_some_and(|started| started >= wanted) {
            return;
        }
        let started = Instant::now();
        let harness = Arc::clone(&self.harness);
        // Before the listing takes its time: whoever asks something meanwhile may
        // be another life of a session it says ended.
        let asked_at = now();
        let listed = tokio::task::spawn_blocking(move || harness.list()).await;
        let listing = match listed {
            Ok(Ok(listing)) => Ok(listing),
            Ok(Err(error)) => Err(format!("cannot list sessions: {error}")),
            Err(error) => Err(format!("the listing task failed: {error}")),
        };
        let news = {
            let mut newest = self.newest();
            let failing = newest.error.is_some();
            match listing {
                Ok(listing) => {
                    if failing {
                        tracing::info!("listing Claude Code's sessions works again");
                    }
                    newest.take(listing, asked_at)
                }
                Err(why) => {
                    if failing {
                        tracing::debug!(%why, "listing Claude Code's sessions still fails");
                    } else {
                        tracing::warn!(%why, "listing Claude Code's sessions fails");
                    }
                    newest.fail(&why)
                }
            }
        };
        // That git is silent is news too, and nothing else would say it.
        let news = self.newest().hears(self.repos.long()) || news;
        if news {
            self.states.send_modify(|count| *count += 1);
        }
        // Only now: one whose caller went away listed nothing.
        *last = Some(started);
        self.listed.send_modify(|count| *count += 1);
    }

    /// Reads git for what was listed last, in a task of its own: whoever waits for
    /// it may go away, and neither what it found nor what it remembers is lost.
    /// `holds`: what git said a moment ago of a folder where nothing moved is not
    /// asked again (`repos::FRESH`). So reads the poller, after each listing; whoever
    /// asks for a reading now, a view or an act, has every folder asked.
    async fn read(
        self: &Arc<Self>,
        mut inner: OwnedMutexGuard<Inner>,
        holds: bool,
    ) -> OwnedMutexGuard<Inner> {
        let agents = Arc::clone(self);
        let reading = tokio::spawn(async move {
            agents.read_git(&mut inner, holds).await;
            inner
        });
        match reading.await {
            Ok(inner) => inner,
            Err(error) => {
                tracing::warn!(%error, "reading the agents failed");
                self.lock().await
            }
        }
    }

    async fn read_git(&self, inner: &mut Inner, holds: bool) {
        let newest = self.newest().clone();
        // Those that moved are waited for, though git says the same of them.
        let moved = newest.is_ahead_of(inner.count);
        if let Some(why) = newest.error {
            self.fail(inner, why);
            return;
        }
        let (Some(listing), Some(asked_at)) = (newest.listing, newest.asked_at) else {
            return;
        };
        let count = newest.count;
        // Before it: what ends from here on is for the next one.
        let late = self.repos.late();
        // git can take seconds over many sessions: the first reading shows
        // who is there at once, and what git says when it is read.
        if inner.read_count == 0 && self.sources.git.is_some() {
            self.show_listing(&listing, asked_at, count).await;
        }
        let (sources, repos) = (Arc::clone(&self.sources), Arc::clone(&self.repos));
        let last_moved = newest.moved;
        // Lent, not given: a reading that breaks does not lose it.
        let memory = Arc::new(Mutex::new(std::mem::take(&mut inner.memory)));
        let lent = Arc::clone(&memory);
        let built = tokio::task::spawn_blocking(move || -> Result<_, String> {
            let mut memory = lent.lock().unwrap_or_else(PoisonError::into_inner);
            let memory = &mut *memory;
            if let Some(store) = sources.store.as_deref() {
                let store = store.lock().unwrap_or_else(PoisonError::into_inner);
                memory.bases = Arc::new(Bases::read(&store));
            }
            memory.answers = Answers {
                count,
                moved: last_moved,
                ..Answers::default()
            };
            let cards = read_cards(&listing, &sources, memory, &repos, holds)?;
            let (mut unseen, cards): (Vec<_>, Vec<_>) = cards
                .into_iter()
                .partition(|card| sources.ignored.covers(&card.cwd));
            unseen.retain(|card| card.alive);
            Ok((cards, unseen))
        })
        .await;
        inner.memory = std::mem::take(&mut memory.lock().unwrap_or_else(PoisonError::into_inner));
        let built = built.unwrap_or_else(|error| Err(error.to_string()));
        match built {
            Ok((mut cards, unseen)) => {
                sort(&mut cards);
                inner.unseen = unseen;
                let behind = std::mem::take(&mut inner.memory.behind);
                let still = std::mem::take(&mut inner.memory.still);
                let changed = moved
                    || inner.view.agents != cards
                    || inner.view.error.is_some()
                    || (&inner.behind, &inner.still) != (&behind, &still);
                (inner.behind, inner.still) = (behind, still);
                inner.view = AgentsView {
                    updated_at: Some(asked_at),
                    error: None,
                    agents: cards,
                };
                inner.read_at = Some(Instant::now());
                inner.count = count;
                inner.late = late;
                inner.broken = None;
                inner.read_count += 1;
                let changed = changed || inner.read_count == 1;
                if changed {
                    inner.since = inner.read_count;
                }
                self.publish(inner, true);
                if changed {
                    self.revision.send_modify(|revision| *revision += 1);
                }
            }
            Err(error) => {
                let why = format!("reading the agents failed: {error}");
                if inner.broken.is_none() {
                    tracing::error!(%why, "the agents keep what was read before");
                }
                inner.broken = Some(why.clone());
                self.fail(inner, why);
            }
        }
    }

    /// What reads a card, but git and what rests on it.
    fn without_git(&self) -> Sources {
        Sources {
            git: None,
            forge: None,
            store: self.sources.store.clone(),
            digests: Arc::clone(&self.sources.digests),
            forge_ready: Arc::default(),
            landed: Landed::default(),
            rules: None,
            settings: volee_config::Config::default(),
            ignored: Arc::clone(&self.sources.ignored),
        }
    }

    /// Publishes the sessions as listed, with nothing read from git. Only
    /// for whoever takes the last reading: a request for the agents still
    /// waits for the whole one.
    async fn show_listing(&self, listing: &Arc<Listing>, asked_at: Timestamp, count: u64) {
        let listing = Arc::clone(listing);
        let without_git = self.without_git();
        let built = tokio::task::spawn_blocking(move || {
            let mut cards = cards(&listing, &without_git, &mut Memory::default());
            sort(&mut cards);
            cards
        })
        .await;
        if let Ok(agents) = built {
            let first = Inner {
                view: AgentsView {
                    updated_at: Some(asked_at),
                    error: None,
                    agents,
                },
                count,
                ..Inner::default()
            };
            self.publish(&first, false);
            self.revision.send_modify(|revision| *revision += 1);
        }
    }

    /// Records a failed reading: the previous cards stay, with the reason.
    fn fail(&self, inner: &mut Inner, why: String) {
        if inner.view.error.as_deref() != Some(why.as_str()) {
            self.revision.send_modify(|revision| *revision += 1);
        }
        inner.view.error = Some(why);
        self.publish(inner, inner.read_count > 0);
        // Try again at the next request or tick, not at every request.
        inner.read_at = Some(Instant::now());
    }
}

/// The agents view, when it is configured and Claude Code is available.
#[allow(clippy::too_many_arguments)] // What it reads, each from its own place.
pub(crate) fn build(
    config: Option<&AgentsViewConfig>,
    harness: Option<Arc<dyn Harness>>,
    git: Option<Arc<dyn Git>>,
    forge: Option<Arc<dyn Forge>>,
    rules: Option<Arc<RulesService>>,
    settings: volee_config::Config,
    ignored: Arc<crate::ignored::Ignored>,
    git_patience: Duration,
) -> Option<Arc<Agents>> {
    let (config, harness) = config.zip(harness)?;
    let agents = Agents::new(
        harness,
        git,
        forge,
        &config.database,
        rules,
        settings,
        ignored,
    );
    Some(Arc::new(agents.with_patience(git_patience)))
}

/// Starts the poller of `agents`, when there is a view to poll.
pub(crate) fn spawn_poll(
    config: Option<&AgentsViewConfig>,
    agents: Option<Arc<Agents>>,
    stop: &watch::Receiver<bool>,
) -> Option<tokio::task::JoinHandle<()>> {
    let (config, agents) = config.zip(agents)?;
    Some(tokio::spawn(poll(
        agents,
        config.poll_interval,
        stop.clone(),
    )))
}

/// Lists the agents at every `interval`, and reads git after each listing and once a
/// repository that took long has answered, until `stop` says so. Side by side: a state that changes shows while git is read.
pub(crate) async fn poll(agents: Arc<Agents>, interval: Duration, stop: watch::Receiver<bool>) {
    tokio::join!(
        list_often(&agents, interval, stop.clone()),
        read_after(&agents, stop)
    );
}

async fn list_often(agents: &Agents, interval: Duration, mut stop: watch::Receiver<bool>) {
    loop {
        let started = Instant::now();
        agents.list_after(started).await;
        tokio::select! {
            () = tokio::time::sleep(interval) => {}
            () = agents.nudge.notified() => {
                // A burst of hook events is read once.
                let gap = LISTING_GAP.saturating_sub(started.elapsed());
                tokio::time::sleep(NUDGE_DELAY.max(gap)).await;
            }
            _ = stop.changed() => return,
        }
    }
}

async fn read_after(agents: &Arc<Agents>, mut stop: watch::Receiver<bool>) {
    let mut listed = agents.listed.subscribe();
    let mut ended = agents.repos.subscribe();
    loop {
        tokio::select! {
            changed = listed.changed() => if changed.is_err() { return },
            changed = ended.changed() => if changed.is_err() { return },
            _ = stop.changed() => return,
        }
        listed.borrow_and_update();
        let late = *ended.borrow_and_update();
        let inner = agents.lock().await;
        let read = {
            let newest = agents.newest();
            newest.error.is_none() && newest.count <= inner.count && late <= inner.late
        };
        // Whoever could not wait for the poller may have read it already.
        if read {
            continue;
        }
        drop(agents.read(inner, true).await);
        tokio::select! {
            () = tokio::time::sleep(READING_GAP) => {}
            _ = stop.changed() => return,
        }
    }
}

fn now() -> Timestamp {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        });
    Timestamp::from_millis(millis)
}

/// The cards of every agent, once git was asked: the sessions first, whose folders say
/// what to ask.
fn read_cards(
    listing: &Listing,
    sources: &Arc<Sources>,
    memory: &mut Memory,
    repos: &Arc<Repos>,
    holds: bool,
) -> Result<Vec<AgentCard>, String> {
    memory.behind.clear();
    memory.still.clear();
    let bases = Arc::clone(&memory.bases);
    let count = memory.answers.count;
    let mut sessions = listed(listing, sources, &bases);
    sessions.extend(ended(listing, sources, memory));
    let mut wanted = wanted(&sessions, sources, &bases);
    wanted.rested(&rested(&sessions, &memory.answers.moved));
    if holds {
        wanted.moved(&memory.answers.moved);
        let resting = sessions.iter().filter(|session| !busy(&session.state));
        wanted.at_rest(&resting.map(|session| session.key.id.as_str()).collect());
    }
    memory.answers.all = repos.read(sources, &bases, &wanted, count)?;
    let mut cards: Vec<AgentCard> = sessions
        .iter()
        .map(|session| card(session, sources, memory))
        .collect();
    let now = crate::acts::now_ms();
    let left = undelivered(&cards, sources, memory, now);
    if !left.is_empty() {
        let said = repos.read(sources, &bases, &left, count)?;
        memory.answers.late = left.late(&said, &memory.answers);
        memory.answers.all.extend(said);
        wanted.extend(left);
    }
    missions(&mut cards, sources, memory, now);
    // A directory no session is in any more costs nothing to forget.
    repos.keep(&wanted);
    memory.last.forget(&cards);
    Ok(cards)
}

/// What git is asked for these sessions: their folders, and those of the missions shown
/// on them.
fn wanted(sessions: &[ListedSession], sources: &Sources, bases: &Bases) -> Wanted {
    let mut wanted = Wanted::default();
    if sources.git.is_none() {
        return wanted;
    }
    for session in sessions {
        let (id, ended) = (&session.key.id, !session.alive);
        // Only a directory inside a git repository is worth a git command.
        if !worktree_is_gone(session, sources) && git_root(&session.cwd).is_some() {
            wanted.add(Question::Work(session.cwd.clone()), id, ended);
        }
        for tree in bases.led_by(id) {
            if tree.folder.is_dir() {
                wanted.add(Question::Work(tree.folder.clone()), id, ended);
            }
        }
    }
    wanted
}

/// The sessions that do nothing now, and the listing each last moved in.
fn rested<'a>(
    sessions: &'a [ListedSession],
    moved: &HashMap<String, u64>,
) -> HashMap<&'a str, u64> {
    let at_rest = sessions.iter().filter(|session| !busy(&session.state));
    let since = at_rest.filter_map(|session| {
        let id = session.key.id.as_str();
        Some((id, *moved.get(id)?))
    });
    since.collect()
}

/// The folders of the workers git says no number of, though it did not fail: whether
/// they delivered is to be asked ([`at_rest`]).
fn undelivered(cards: &[AgentCard], sources: &Sources, memory: &Memory, now: i64) -> Wanted {
    let mut wanted = Wanted::default();
    if sources.git.is_none() {
        return wanted;
    }
    for lead in cards {
        for tree in memory.bases.led_by(&lead.session_id) {
            for (record, seat) in memory.bases.on(tree) {
                let card = cards.iter().find(|card| is_of(card, record, seat));
                let unknown = match card {
                    Some(card) => {
                        let read = card.git.is_some() || card.git_error.is_some();
                        !read && !busy(&card.state) && !memory.behind.contains(&card.session_id)
                    }
                    None => now - seat.given_at >= STARTS_MS,
                };
                if unknown && seat.own && seat.folder.is_dir() {
                    let question = Question::Left(seat.folder.clone(), seat.branch.clone());
                    wanted.add(question, &lead.session_id, false);
                }
            }
        }
    }
    wanted
}

/// The cards of a listing, with what `memory` has of git.
fn cards(listing: &Listing, sources: &Sources, memory: &mut Memory) -> Vec<AgentCard> {
    let sessions = listed(listing, sources, &memory.bases);
    let card = |session: &ListedSession| card(session, sources, memory);
    sessions.iter().map(card).collect()
}

/// The sessions of a listing, each where it worked. The daemon's own review sessions
/// are not agents.
fn listed(listing: &Listing, sources: &Sources, bases: &Bases) -> Vec<ListedSession> {
    listing
        .sessions
        .iter()
        .filter(|session| {
            !crate::review::is_review_session(session.name.as_deref())
                && !crate::describe::is_description_session(session.name.as_deref())
        })
        .map(|session| where_it_worked(session, sources, bases).into_owned())
        .collect()
}

/// An ended session with the directory it worked in. Claude Code (2.1.357)
/// lists a background session that ended in the directory it was launched
/// from, the main checkout, even when it worked in a worktree: read there,
/// its branch is the base and its finished work cannot be seen or merged. The
/// worktree it was given or started in is the right one; without one, its last
/// hook names it, taken only while it exists and belongs to the same project.
fn where_it_worked<'a>(
    session: &'a ListedSession,
    sources: &Sources,
    bases: &Bases,
) -> std::borrow::Cow<'a, ListedSession> {
    use std::borrow::Cow;
    if session.alive {
        return Cow::Borrowed(session);
    }
    let worked = worked_in(session, sources).map(|worked| {
        // The directory it was in last may be gone, and not its worktree.
        let worktree = (!worked.is_dir()).then(|| worktree_of(&worked, &session.cwd));
        worktree.flatten().unwrap_or(worked)
    });
    match own_worktree(&session.key.id, sources, bases).or(worked) {
        Some(cwd)
            if cwd != session.cwd
                && cwd.is_dir()
                && crate::ignored::project_of(&cwd) == crate::ignored::project_of(&session.cwd) =>
        {
            let mut session = session.clone();
            session.cwd = cwd;
            Cow::Owned(session)
        }
        _ => Cow::Borrowed(session),
    }
}

/// Where a session works: the folder it was given, else the one it started in.
/// `last`, where its last hook was, may be any other folder. `false`: that is a
/// guess, and work may be elsewhere.
pub(crate) fn place(seat: Option<&Path>, digest: &Digest, last: &Path) -> (PathBuf, bool) {
    if let Some(seat) = seat {
        return (seat.to_owned(), true);
    }
    let Some(started) = digest.started_in.as_deref().map(PathBuf::from) else {
        return (last.to_owned(), false);
    };
    if started_elsewhere(digest) {
        return (started, false);
    }
    // A session may start in its repository and go into a worktree by itself.
    let went_in = last != started
        && last.starts_with(&started)
        && git_root(last).is_some_and(|now| git_root(&started) != Some(now));
    if went_in {
        (last.to_owned(), false)
    } else {
        (started, true)
    }
}

/// Whether the session was started again in another worktree than at first.
pub(crate) fn started_elsewhere(digest: &Digest) -> bool {
    let started = digest
        .first_started_in
        .as_ref()
        .zip(digest.started_in.as_ref());
    started.is_some_and(|(first, now)| {
        first != now && git_root(Path::new(first)) != git_root(Path::new(now))
    })
}

/// The worktree the session was given, or started in, when that is sure and it
/// is still there. Not the main checkout: work is seldom left there.
fn own_worktree(session: &str, sources: &Sources, bases: &Bases) -> Option<PathBuf> {
    let digest = sources.digest(session).unwrap_or_default();
    let seat = bases.seat_of(session).map(|seat| seat.folder.as_path());
    let last = digest.worked_in.clone().unwrap_or_default();
    let (folder, sure) = place(seat, &digest, Path::new(&last));
    let linked = || git_root(&folder).is_some_and(|top| top.join(".git").is_file());
    (sure && folder.is_dir() && linked()).then_some(folder)
}

/// Where the session worked, by its hooks.
fn worked_in(session: &ListedSession, sources: &Sources) -> Option<PathBuf> {
    let digest = sources.digest(&session.key.id)?;
    digest.worked_in.clone().map(PathBuf::from)
}

/// The worktree Claude Code made that holds `worked`, by its path alone: it
/// may be gone. `launched` is a directory of the same project.
fn worktree_of(worked: &Path, launched: &Path) -> Option<PathBuf> {
    let project = crate::ignored::project_of(launched);
    [git_root(launched), Some(project)]
        .into_iter()
        .flatten()
        .find_map(|root| {
            let worktrees = root.join(".claude/worktrees");
            let name = worked.strip_prefix(&worktrees).ok()?.components().next()?;
            Some(worktrees.join(name))
        })
}

/// Whether the worktree of an ended session is gone, and the session worked
/// nowhere else: git then says nothing of its work, and what it says of the
/// directory the session was launched from is about something else. One that
/// was elsewhere too, or may have been, can have left commits there.
fn worktree_is_gone(session: &ListedSession, sources: &Sources) -> bool {
    if session.alive {
        return false;
    }
    let digest = sources.digest(&session.key.id);
    let Some(places) = digest.as_ref().and_then(|digest| digest.worked_at.as_ref()) else {
        return false;
    };
    let mut worktrees = places
        .iter()
        .map(|place| worktree_of(Path::new(place), &session.cwd));
    worktrees.next().flatten().is_some_and(|worktree| {
        !worktree.is_dir() && worktrees.all(|other| other.as_ref() == Some(&worktree))
    })
}

/// How long a launched session that is not listed and said nothing has
/// ended: a new one is listed well before that.
const SILENT_MS: i64 = 60_000;

/// The sessions volee launched that ended and whose directory is still there, so that
/// what they left (commits nobody merged) is read like the work of one that runs. They are not alive and cannot be stopped.
fn ended(listing: &Listing, sources: &Sources, memory: &mut Memory) -> Vec<ListedSession> {
    for session in &listing.sessions {
        memory.listed.insert(session.key.id.clone());
    }
    let Some(store) = sources.store.as_deref() else {
        return Vec::new();
    };
    let records: Vec<volee_proto::records::LaunchRecord> = {
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        store
            .open_launches()
            .unwrap_or_default()
            .iter()
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect()
    };
    let now = now().as_millis();
    let mut found: Vec<ListedSession> = Vec::new();
    for record in records {
        let Some(id) = record.session_id.clone() else {
            continue;
        };
        if listing.sessions.iter().any(|s| s.key.id == id) || found.iter().any(|s| s.key.id == id) {
            continue;
        }
        let last = sources.digest(&id).and_then(|digest| digest.last.clone());
        let over = memory.listed.contains(&id)
            || last
                .as_ref()
                .is_some_and(|e| e.event == "SessionEnd" || now - e.at > SILENT_MS);
        if !over {
            continue;
        }
        let last = last.as_ref().and_then(|event| event.cwd.as_ref());
        let cwd = own_worktree(&id, sources, &memory.bases)
            .unwrap_or_else(|| last.map_or_else(|| record.cwd.clone(), PathBuf::from));
        // Without its directory there is nothing left to read.
        if !cwd.is_dir() {
            continue;
        }
        let mut session = ListedSession::new(
            volee_core::harness::SessionKey::claude(id),
            cwd,
            AgentState::Stopped,
        );
        session.name = Some(record.name.clone());
        found.push(session);
    }
    // Those that asked something are not over because a listing lacks them, and the
    // ones nobody launched are kept while the person has something to answer.
    let digest = |id: &str| sources.digest(id);
    let gone = &crate::waits::unlisted::gone;
    for session in crate::waits::unlisted::unlisted(&listing.sessions, store, &digest, gone) {
        let known = found.iter().position(|s| s.key.id == session.key.id);
        match known {
            Some(_) if !session.alive => {}
            Some(at) => found[at] = session,
            None => found.push(session),
        }
    }
    found
}

/// Puts the work of each mission that has one branch per repository on its
/// coordinator (ADR 0050): the workers' cards never say finished work. It is
/// there to be read once the coordinator and all its workers rest and nothing
/// is left to deliver. With several repositories, the first that has some.
fn missions(cards: &mut [AgentCard], sources: &Sources, memory: &mut Memory, now: i64) {
    let bases = Arc::clone(&memory.bases);
    for at in 0..cards.len() {
        let lead = cards[at].session_id.clone();
        if bases.has_seat(&lead) {
            cards[at].finished_work = false;
        }
        if sources.git.is_none() {
            continue;
        }
        let mut read: Option<AgentCard> = None;
        let mut silent: Vec<AgentCard> = Vec::new();
        // Whether git is still at it for one of its trees, and nobody did anything there.
        let (mut waits, mut unmoved) = (false, true);
        for tree in bases.led_by(&lead) {
            if !tree.folder.is_dir() {
                continue;
            }
            let Some(answer) = memory.answers.work(&tree.folder).cloned() else {
                // git is still at it, and never said a thing of it.
                memory.behind.insert(lead.clone());
                (waits, unmoved) = (true, false);
                cards[at].finished_work = false;
                continue;
            };
            let crew = bases
                .on(tree)
                .filter_map(|(of, _)| of.session_id.as_deref());
            let crew = crew.chain([lead.as_str()]);
            let its = |(record, seat): (_, &volee_proto::records::Seat)| {
                let mut its = cards.iter().filter(|card| is_of(card, record, seat));
                memory.answers.late.contains(&seat.folder)
                    || its.any(|card| memory.behind.contains(&card.session_id))
            };
            let behind = memory.answers.is_behind(&answer, crew) || bases.on(tree).any(its);
            let mut card = cards[at].clone();
            // The card speaks of this folder now, never of the coordinator's own:
            // neither its numbers, nor why git could not read it.
            (card.git_error, card.git_silence) = (None, None);
            let mut failure = None;
            match answer.said {
                Ok(Said::Work(work)) => {
                    let Some((repo, facts)) = work.read else {
                        continue;
                    };
                    let landed = work.landed;
                    card.repo = Some(repo);
                    card.git = landed.filter(|_| !card.alive).or(facts);
                }
                Ok(Said::Left(_)) => continue,
                Err(error) => {
                    (card.repo, card.git) = (None, None);
                    failure = Some(error);
                }
            }
            // Nor is it known whether one of its workers has delivered.
            let mut on = bases.on(tree).filter(|(_, seat)| seat.own);
            let failure = failure.or_else(|| {
                on.find_map(|(record, seat)| {
                    let card = cards.iter().find(|card| is_of(card, record, seat))?;
                    let there = seat.folder.is_dir();
                    let why = card.git_error.clone().filter(|_| there)?;
                    let silence = card.git_silence.clone()?;
                    Some(Failure { why, silence })
                })
            });
            let open = bases.open_mission(&tree.repo, &tree.branch);
            // One its agent did not get waits for somebody, maybe for ever: it holds
            // the merge, and hides nothing that is committed.
            let starts = |of: &volee_proto::records::LaunchRecord| {
                waiting(&of.actions).iter().any(|a| a.missed.is_none())
            };
            let starts = open.is_some_and(starts);
            let crew = silence::crew(cards, &bases, tree);
            let work = silence::Work::Mission(crew.as_ref());
            if let Some(failure) = failure {
                memory.last.put(&mut card, &tree.folder, failure, work);
                card.finished_work &= !starts;
                silent.push(card);
                continue;
            }
            let left = |seat: &volee_proto::records::Seat| memory.answers.left(seat);
            if behind {
                memory.behind.insert(lead.clone());
                // To be read, as long as nobody did more: no act rests on it.
                let was = memory.last.unmoved(&card, &tree.folder, work);
                (waits, unmoved) = (true, unmoved && was.is_some());
                card.finished_work = was == Some(true) && finished(&card, sources) && !starts;
            } else {
                card.finished_work =
                    finished(&card, sources) && at_rest(cards, &bases, tree, now, &left) && !starts;
                memory.last.keep(&card, &tree.folder, work);
            }
            // The others are read too: a silent one holds what volee does by itself.
            if read
                .as_ref()
                .is_none_or(|read| !has_work(read) && has_work(&card))
            {
                read = Some(card);
            }
        }
        if waits && unmoved {
            memory.still.insert(lead);
        } else if waits {
            memory.still.remove(&lead);
        }
        if let Some(card) = shown(read, silent) {
            cards[at] = card;
        }
    }
}

/// The card of the tree that stands for a mission: what git says now is shown before what
/// it said last of the `silent` ones.
fn shown(read: Option<AgentCard>, mut silent: Vec<AgentCard>) -> Option<AgentCard> {
    let was = silent.iter().position(has_work).unwrap_or(0);
    let said = silent.iter().find_map(|card| card.git_silence.clone());
    match read {
        Some(read) if has_work(&read) || !silent.iter().any(has_work) => Some(AgentCard {
            git_silence: said,
            ..read
        }),
        _ if silent.is_empty() => None,
        _ => Some(silent.swap_remove(was)),
    }
}

/// Whether git said that `card` has commits its base lacks.
fn has_work(card: &AgentCard) -> bool {
    let git = card.git.as_ref();
    git.is_some_and(|git| git.ahead > 0 && !git.merged)
}

/// Whether `card` is the worker of `record`. One whose session was not noted is known
/// by its name and its folder.
fn is_of(
    card: &AgentCard,
    record: &volee_proto::records::LaunchRecord,
    seat: &volee_proto::records::Seat,
) -> bool {
    match &record.session_id {
        Some(session) => *session == card.session_id,
        None => {
            card.name.as_ref() == Some(&record.name) && crate::acts::same(&card.cwd, &seat.folder)
        }
    }
}

/// A worker given its place this long ago and still not listed did not start,
/// or is gone.
const STARTS_MS: i64 = 5 * 60_000;

/// Whether every worker on the branch of `tree` rests and delivered. One that is
/// not there any more may go on in a session volee does not know as its own yet
/// (ADR 0063): nothing rests while a session works in its folder. `left` says whether
/// something a worker did is not on the branch of the mission.
fn at_rest(
    cards: &[AgentCard],
    bases: &Bases,
    tree: &volee_proto::records::MissionTree,
    now: i64,
    left: &dyn Fn(&volee_proto::records::Seat) -> bool,
) -> bool {
    bases.on(tree).all(|(record, seat)| {
        let card = cards.iter().find(|card| is_of(card, record, seat));
        let goes_on = || {
            let mut there = cards.iter().filter(|other| busy(&other.state));
            there.any(|other| crate::acts::inside_dir(&other.cwd, &seat.folder))
        };
        if card.is_none_or(|card| !card.alive) && goes_on() {
            return false;
        }
        // Nothing is left in a folder that is gone.
        let left = || seat.own && seat.folder.is_dir() && left(seat);
        let Some(card) = card else {
            // It is starting, or it is no more: only what it left counts.
            return now - seat.given_at >= STARTS_MS && !left();
        };
        if busy(&card.state) {
            return false;
        }
        match (&card.git_error, &card.git) {
            _ if !seat.own => true,
            // git just failed for it: the numbers are of before, and asked again it
            // could take as long to say no more.
            (Some(_), _) => !seat.folder.is_dir(),
            (None, Some(git)) => git.ahead == 0,
            (None, None) => !left(),
        }
    })
}

fn busy(state: &AgentState) -> bool {
    matches!(
        state,
        AgentState::Working | AgentState::NeedsInput { .. } | AgentState::Launching
    )
}

/// Whether the work of `card` is finished and there to be read.
fn finished(card: &AgentCard, sources: &Sources) -> bool {
    let Some(facts) = &card.git else {
        return false;
    };
    let work = BranchWork {
        commits: facts.ahead,
        unique_commits: facts.unique,
        merged: facts.merged,
    };
    match (&sources.rules, &card.repo) {
        (Some(rules), repo) => rules.finished(
            repo.as_ref().map(|repo| repo.root.as_path()),
            &FinishedFacts {
                stopped_last: card.hooks.activity.stopped_last(),
                busy: busy(&card.state),
                commits: work.commits,
                unique_commits: work.unique_commits,
                merged: work.merged,
            },
        ),
        (None, _) => is_finished_work(&card.hooks.activity, &card.state, &work),
    }
}

/// The card of one session.
fn card(session: &ListedSession, sources: &Sources, memory: &mut Memory) -> AgentCard {
    let session_id = session.key.id.clone();
    let hooks = sources
        .digest(&session_id)
        .map_or_else(HookFacts::default, |digest| digest.facts());
    let mut card = AgentCard {
        waiting_for: waiting_for(&session.state),
        session_id,
        name: session.name.clone(),
        background: session.background,
        handle: session.handle.clone(),
        alive: session.alive,
        pid: session.pid,
        cwd: session.cwd.clone(),
        started_at: session.started_at,
        state: session.state.clone(),
        repo: None,
        git: None,
        git_error: None,
        git_silence: None,
        hooks,
        waits_for_person: None,
        asks_above: None,
        interrupted: None,
        finished_work: false,
    };
    if worktree_is_gone(session, sources) {
        let root = crate::ignored::project_of(&session.cwd);
        card.repo = Some(RepoFacts {
            name: root
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
            root,
            worktree: None,
            branch: None,
            base: None,
            base_source: None,
        });
    } else if sources.git.is_some() && git_root(&session.cwd).is_some() {
        let Some(answer) = memory.answers.work(&session.cwd).cloned() else {
            // git is still at it, and never said a thing of it.
            memory.behind.insert(card.session_id.clone());
            return card;
        };
        let id = card.session_id.as_str();
        let behind = memory.answers.is_behind(&answer, [id].into_iter());
        match answer.said {
            Ok(Said::Work(work)) => {
                let Worked { read, landed } = *work;
                let (repo, facts) = read.unzip();
                card.repo = repo;
                card.git = landed.filter(|_| !card.alive).or(facts.flatten());
            }
            Ok(Said::Left(_)) => {}
            Err(failure) => {
                let own = silence::Work::Own;
                memory.last.put(&mut card, &session.cwd, failure, own);
                return card;
            }
        }
        if behind {
            memory.behind.insert(card.session_id.clone());
            // It is still there to be read when it did nothing more. No act rests on it.
            let own = silence::Work::Own;
            if let Some(was) = memory.last.unmoved(&card, &session.cwd, own) {
                memory.still.insert(card.session_id.clone());
                card.finished_work = was && finished(&card, sources);
            }
            return card;
        }
    }
    let dir = card.cwd.clone();
    card.finished_work = finished(&card, sources);
    memory.last.keep(&card, &dir, silence::Work::Own);
    card
}

/// Says that the work an ended agent left is merged when a proof says so. With
/// uncommitted changes there is still something to look at, and a guessed base
/// proves nothing.
/// `dir` is where its facts were read.
fn note_landed(
    repo: &RepoFacts,
    facts: &mut GitFacts,
    dir: &Path,
    sources: &Sources,
    cache: &Cache,
    ask: &dyn Fn(bool),
) {
    if facts.merged || facts.dirty || facts.ahead == 0 {
        return;
    }
    let guessed = repo.base_source.as_deref() == Some(BaseSource::Guess.label());
    let Some(base) = repo.base.as_deref().filter(|_| !guessed) else {
        return;
    };
    let Some(tip) = cache
        .facts
        .get(dir)
        .and_then(|cached| cached.key.fingerprint.head.clone())
    else {
        return;
    };
    let work = Work {
        repo: repo.root.clone(),
        base: base.to_owned(),
        tip: tip.clone(),
    };
    // git too is asked, whether the proof still holds.
    ask(false);
    let (forge, ready) = (sources.forge.as_ref(), &sources.forge_ready);
    if let Some(proof) = sources.landed.proof(&work, forge, ready) {
        facts.merged = true;
        facts.merged_commit = Some(tip.chars().take(7).collect());
        facts.merge_source = Some("proof".to_owned());
        facts.merged_into = Some(proof.into).filter(|into| into != base);
        facts.merge_unknown = None;
    } else {
        let hint = sources.landed.hint(&work);
        facts.taken_by = hint.taken_by;
        facts.lines_landed = hint.lines;
    }
}

/// What a session waits for, in words.
fn waiting_for(state: &AgentState) -> Option<String> {
    let AgentState::NeedsInput { request } = state else {
        return None;
    };
    Some(match request {
        InputRequest::Permission { tool: Some(tool) } => format!("permission for {tool}"),
        InputRequest::Permission { tool: None } => "a permission".to_owned(),
        InputRequest::Question => "an answer to a question".to_owned(),
        InputRequest::Dialog => "a dialog".to_owned(),
        InputRequest::Other { detail } => detail.clone(),
    })
}

/// The top of the git working tree that holds `dir`, found by looking for a
/// `.git` entry upwards: no process is started to tell a directory outside
/// any repository.
pub(crate) fn git_root(dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .find(|ancestor| ancestor.join(".git").exists())
        .map(Path::to_path_buf)
}

/// The git directory of the working tree at `top`, and the directory it
/// shares with the repository's other worktrees. A linked worktree's `.git`
/// is a file that points to its own git directory, which names the common
/// one in `commondir`.
pub(crate) fn git_dirs(top: &Path) -> Option<(PathBuf, PathBuf)> {
    let dot_git = top.join(".git");
    if dot_git.is_dir() {
        return Some((dot_git.clone(), dot_git));
    }
    let pointer = std::fs::read_to_string(&dot_git).ok()?;
    let git_dir = top.join(pointer.trim().strip_prefix("gitdir:")?.trim());
    let common = std::fs::read_to_string(git_dir.join("commondir"))
        .map_or_else(|_| git_dir.clone(), |text| git_dir.join(text.trim()));
    Some((git_dir, common))
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
}

/// When the index of the working tree at `top` last changed.
fn index_modified(top: &Path) -> Option<SystemTime> {
    git_dirs(top).and_then(|(git_dir, _)| modified(&git_dir.join("index")))
}

/// When what the working tree at `top` has checked out last changed: its `HEAD`,
/// and the log of it, which every commit, checkout and reset writes to.
fn head_modified(top: &Path) -> Vec<Option<SystemTime>> {
    let Some((git_dir, _)) = git_dirs(top) else {
        return Vec::new();
    };
    vec![
        modified(&git_dir.join("HEAD")),
        modified(&git_dir.join("logs/HEAD")),
    ]
}

/// When the refs of the base branch last changed: the local branch, its copy
/// on `origin` and the packed refs. Moves when work is merged into the base
/// or the base is fetched, which leaves the agent's worktree untouched.
pub(crate) fn base_refs_modified(top: &Path, base: Option<&str>) -> Vec<Option<SystemTime>> {
    let Some((_, common)) = git_dirs(top) else {
        return Vec::new();
    };
    // `HEAD` here is the main checkout's: the base follows its branch.
    let mut stamps = vec![
        modified(&common.join("packed-refs")),
        modified(&common.join("HEAD")),
    ];
    if let Some(base) = base {
        stamps.push(modified(&common.join("refs/heads").join(base)));
        stamps.push(modified(&common.join("refs/remotes/origin").join(base)));
    }
    stamps
}

/// Where a folder is, and what git says of its branch when it has one.
type Facts = (RepoFacts, Option<GitFacts>);

/// Asks git one question. `ask` is told before each thing that is asked, with whether
/// it is asked of the forge.
fn answer(
    sources: &Sources,
    bases: &Bases,
    cache: &mut Cache,
    question: &Question,
    ended: bool,
    ask: &dyn Fn(bool),
) -> Result<Said, GitError> {
    let cwd = match question {
        Question::Work(cwd) => cwd,
        Question::Left(folder, branch) => {
            // In doubt, something is left.
            let Some(git) = sources.git.as_deref() else {
                return Ok(Said::Left(true));
            };
            return Ok(Said::Left(!git.undelivered(folder, branch)?.is_empty()));
        }
    };
    let nothing = Said::Work(Box::default());
    let (Some(git), Some(top)) = (sources.git.as_deref(), git_root(cwd)) else {
        return Ok(nothing);
    };
    let read = read_or_cached(sources, git, (&top, cwd), cache, bases, ask)?;
    let landed = match &read {
        Some((repo, Some(facts))) if ended => {
            let mut facts = facts.clone();
            note_landed(repo, &mut facts, cwd, sources, cache, ask);
            Some(facts)
        }
        _ => None,
    };
    Ok(Said::Work(Box::new(Worked { read, landed })))
}

/// The git facts of `cwd`, in the tree at `top`, read again only when the tree moved
/// since they were read (or a minute passed): one `git status` is all an idle agent
/// costs.
fn read_or_cached(
    sources: &Sources,
    git: &dyn Git,
    (top, cwd): (&Path, &Path),
    cache: &mut Cache,
    bases: &Bases,
    ask: &dyn Fn(bool),
) -> Result<Option<Facts>, GitError> {
    let Some(fingerprint) = git.fingerprint(top)? else {
        return Ok(None);
    };
    let key = FactsKey {
        fingerprint,
        index_modified: index_modified(top),
    };
    let head = head_modified(top);
    if let Some(cached) = cache.facts.get(cwd)
        && cached.key == key
        && cached.read_at.elapsed() < FACTS_TTL
        && cached.base_refs == base_refs_modified(top, cached.repo.base.as_deref())
    {
        return Ok(Some((cached.repo.clone(), cached.facts.clone())));
    }
    let read = git_facts(sources, git, cwd, &mut cache.tips, bases, ask)?;
    match &read {
        Some((repo, facts)) => {
            cache.facts.insert(
                cwd.to_path_buf(),
                CachedFacts {
                    key,
                    head,
                    base_refs: base_refs_modified(top, repo.base.as_deref()),
                    read_at: Instant::now(),
                    repo: repo.clone(),
                    facts: facts.clone(),
                },
            );
        }
        None => {
            cache.facts.remove(cwd);
        }
    }
    Ok(read)
}

/// Where `cwd` sits and what git says of its branch. `Ok(None)` outside a
/// repository.
fn git_facts(
    sources: &Sources,
    git: &dyn Git,
    cwd: &Path,
    memory: &mut HashMap<(PathBuf, String), String>,
    bases: &Bases,
    ask: &dyn Fn(bool),
) -> Result<Option<Facts>, GitError> {
    ask(false);
    let Some(info) = git.repo_info(cwd)? else {
        return Ok(None);
    };
    ask(false);
    let configured = bases
        .still_there(&info.main_checkout, info.branch.as_deref())
        .base
        .or_else(|| sources.settings.base_at(&info.main_checkout));
    let found = base_and_comparison(git, &info.main_checkout, info.branch.as_deref(), configured);
    let (guess, compare) = match found {
        // No answer is not "no base": the numbers would go without a word.
        Err(error @ GitError::TimedOut { .. }) => return Err(error),
        found => found.unwrap_or_default(),
    };
    let base = guess.as_ref().map(|guess| guess.branch.clone());
    let repo = RepoFacts {
        name: info.name.clone(),
        root: info.main_checkout.clone(),
        worktree: info.is_linked_worktree.then(|| info.top_level.clone()),
        branch: info.branch.clone(),
        base: base.clone(),
        base_source: guess.map(|guess| guess.source.label().to_owned()),
    };
    let (Some(branch), Some(base)) = (&info.branch, &compare) else {
        return Ok(Some((repo, None)));
    };
    let key = (info.main_checkout.clone(), branch.clone());
    let remembered = remembered_tip(sources, memory, &key);
    let query = DeliveryQuery {
        branch,
        base,
        unmerged_tip: remembered.as_deref(),
    };
    ask(false);
    let report = git.delivery(&info.top_level, &query)?;
    let delivery = &report.delivery;
    remember_tip(
        sources,
        memory,
        &key,
        remembered.as_deref(),
        delivery.unmerged_tip.as_deref(),
    );
    let mut facts = GitFacts {
        ahead: delivery.commits,
        unique: report.unique_commits,
        behind: report.behind,
        dirty: delivery.dirty,
        merged: delivery.merged_into_base,
        merged_commit: None,
        merged_into: None,
        diff: delivery.diff,
        push: delivery.push,
        merge_source: delivery.merged_into_base.then(|| "history".to_owned()),
        merge_unknown: None,
        pull_request: None,
        taken_by: None,
        lines_landed: None,
    };
    // A squash leaves nothing in the history: ask the forge, when there is
    // work whose merge is in doubt.
    if !facts.merged
        && facts.ahead > 0
        && facts.unique > 0
        && let Some(tip) = &delivery.tip
    {
        let of = (branch.as_str(), base.as_str(), tip.as_str());
        match pull_request_state(sources, git, &info.main_checkout, of, ask) {
            PrAnswer::Merged(pull_request) => {
                facts.merged = true;
                facts.merge_source = Some("pull-request".to_owned());
                facts.pull_request = Some(pull_request);
            }
            PrAnswer::NotMerged(pull_request) => facts.pull_request = pull_request,
            PrAnswer::Unknown(why) => facts.merge_unknown = Some(why),
        }
    }
    // Not the tip of a branch made again under the name of a merged one:
    // that one is merged as far as git can tell, and nothing of it was.
    if facts.merged && delivery.tip == delivery.unmerged_tip {
        facts.merged_commit = delivery
            .tip
            .as_ref()
            .map(|tip| tip.chars().take(7).collect());
    }
    Ok(Some((repo, Some(facts))))
}

/// The tip remembered for a branch: from this run's memory, else from the
/// database, where a previous run left it.
fn remembered_tip(
    sources: &Sources,
    memory: &HashMap<(PathBuf, String), String>,
    key: &(PathBuf, String),
) -> Option<String> {
    if let Some(tip) = memory.get(key) {
        return Some(tip.clone());
    }
    let store = sources.store.as_deref()?;
    let store = store.lock().unwrap_or_else(PoisonError::into_inner);
    store
        .unmerged_tip(&key.0.to_string_lossy(), &key.1)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read what was remembered of a branch");
            None
        })
}

/// Keeps the new tip in memory and, when it changed, in the database.
fn remember_tip(
    sources: &Sources,
    memory: &mut HashMap<(PathBuf, String), String>,
    key: &(PathBuf, String),
    before: Option<&str>,
    after: Option<&str>,
) {
    match after {
        Some(tip) => memory.insert(key.clone(), tip.to_owned()),
        None => memory.remove(key),
    };
    if before == after {
        return;
    }
    let Some(store) = sources.store.as_deref() else {
        return;
    };
    let store = store.lock().unwrap_or_else(PoisonError::into_inner);
    if let Err(error) =
        store.set_unmerged_tip(&key.0.to_string_lossy(), &key.1, after, now().as_millis())
    {
        tracing::warn!(%error, "cannot remember the tip of a branch");
    }
}

/// What the forge says of a branch's pull request.
enum PrAnswer {
    /// Merged: the branch's work is in its base, as a squash or any merge.
    Merged(PullRequestFacts),
    /// Not merged: open, closed, or none was found.
    NotMerged(Option<PullRequestFacts>),
    /// It could not be asked, and why.
    Unknown(String),
}

/// Asks the forge about the pull request of `branch` at `tip`, through the
/// database's cache: a merged answer for good, others for a few minutes.
fn pull_request_state(
    sources: &Sources,
    git: &dyn Git,
    repo: &Path,
    (branch, base, tip): (&str, &str, &str),
    ask: &dyn Fn(bool),
) -> PrAnswer {
    let Some(forge) = &sources.forge else {
        return PrAnswer::Unknown("no forge client (gh) is configured".to_owned());
    };
    let slug = match git.origin(repo) {
        Ok(Some(slug)) => slug,
        Ok(None) => return PrAnswer::Unknown("the repository has no GitHub remote".to_owned()),
        Err(error) => return PrAnswer::Unknown(error.to_string()),
    };
    ask(true);
    let key = repo.to_string_lossy();
    let at = now().as_millis();
    let cached = sources.store.as_deref().and_then(|store| {
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        store.cached_pull_request(&key, branch, tip).ok().flatten()
    });
    if let Some(cached) = cached.filter(|cached| fresh(cached, at)) {
        return answer_of(&cached);
    }
    // After the stored answer, which a slow or missing gh does not change.
    if !sources.forge_ready.ready(forge, READING_WAIT) {
        return PrAnswer::Unknown("gh is missing, not signed in or not answering".to_owned());
    }
    let asked = forge.pull_request(
        repo,
        &BranchHead {
            branch,
            origin: Some(&slug),
            tip,
        },
    );
    // Merged into another branch, the base still lacks the work.
    let asked = asked.map(|found| {
        found.filter(|pr| pr.state != PrState::Merged || pr.base.as_deref() == Some(base))
    });
    // Asked again by the next daemon: that says nothing of the forge.
    let cut = matches!(asked, Err(GitError::Ended { .. }));
    let cached = match asked {
        Ok(Some(pull_request)) => CachedPullRequest {
            state: pr_state_name(pull_request.state).to_owned(),
            number: i64::try_from(pull_request.number).ok(),
            url: Some(pull_request.url),
            checked_at: at,
        },
        Ok(None) => CachedPullRequest {
            state: "none".to_owned(),
            number: None,
            url: None,
            checked_at: at,
        },
        Err(error) => {
            tracing::debug!(%error, branch, "cannot ask the forge about a pull request");
            CachedPullRequest {
                state: "error".to_owned(),
                number: None,
                url: Some(error.to_string()),
                checked_at: at,
            }
        }
    };
    if let Some(store) = sources.store.as_deref().filter(|_| !cut) {
        let store = store.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = store.cache_pull_request(&key, branch, tip, &cached) {
            tracing::warn!(%error, "cannot cache the forge's answer");
        }
    }
    answer_of(&cached)
}

/// Whether a cached answer can still be used at `at`.
fn fresh(cached: &CachedPullRequest, at: i64) -> bool {
    let ttl = match cached.state.as_str() {
        "merged" => return true,
        "error" => ERROR_TTL_MS,
        _ => PULL_REQUEST_TTL_MS,
    };
    at.saturating_sub(cached.checked_at) < ttl
}

fn answer_of(cached: &CachedPullRequest) -> PrAnswer {
    let facts = |state| {
        Some(PullRequestFacts {
            number: cached
                .number
                .and_then(|n| u64::try_from(n).ok())
                .unwrap_or(0),
            url: cached.url.clone().unwrap_or_default(),
            state,
        })
    };
    match cached.state.as_str() {
        "merged" => {
            facts(PrState::Merged).map_or_else(|| PrAnswer::NotMerged(None), PrAnswer::Merged)
        }
        "open" => PrAnswer::NotMerged(facts(PrState::Open)),
        "draft" => PrAnswer::NotMerged(facts(PrState::Draft)),
        "closed" => PrAnswer::NotMerged(facts(PrState::Closed)),
        "error" => PrAnswer::Unknown(format!(
            "the forge could not be asked: {}",
            cached.url.as_deref().unwrap_or("unknown error")
        )),
        _ => PrAnswer::NotMerged(None),
    }
}

fn pr_state_name(state: PrState) -> &'static str {
    match state {
        PrState::Draft => "draft",
        PrState::Open => "open",
        PrState::Merged => "merged",
        PrState::Closed => "closed",
    }
}

/// The ones that need a person first: waiting, then finished work, then
/// working, then idle, then the rest; running before ended.
fn sort(cards: &mut [AgentCard]) {
    let rank = |card: &AgentCard| -> u8 {
        if !card.alive {
            return 9;
        }
        if card.state.category() == StateCategory::NeedsInput {
            return 0;
        }
        if card.finished_work {
            return 1;
        }
        match card.state.category() {
            StateCategory::Working => 2,
            StateCategory::Launching => 3,
            StateCategory::Idle => 4,
            _ => 5,
        }
    };
    cards.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.session_id.cmp(&b.session_id))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use volee_core::harness::SessionKey;

    pub(super) fn no_sources(git: Option<Arc<dyn Git>>) -> Sources {
        Sources {
            git,
            forge: None,
            store: None,
            digests: Arc::default(),
            forge_ready: Arc::default(),
            landed: Landed::default(),
            rules: None,
            settings: volee_config::Config::default(),
            ignored: Arc::new(crate::ignored::Ignored::in_memory()),
        }
    }

    #[test]
    fn a_cached_pull_request_answer_lives_as_long_as_its_kind_allows() {
        let answer = |state: &str, checked_at| CachedPullRequest {
            state: state.to_owned(),
            number: Some(7),
            url: Some("https://example.com/pull/7".into()),
            checked_at,
        };
        let now = 10_000_000;
        assert!(fresh(&answer("merged", 0), now), "a merged one is for good");
        assert!(fresh(&answer("open", now - 1_000), now));
        assert!(!fresh(&answer("open", now - PULL_REQUEST_TTL_MS - 1), now));
        assert!(fresh(&answer("error", now - 1_000), now));
        assert!(!fresh(&answer("error", now - ERROR_TTL_MS - 1), now));
        match answer_of(&answer("merged", 0)) {
            PrAnswer::Merged(facts) => {
                assert_eq!((facts.number, facts.state), (7, PrState::Merged));
            }
            _ => panic!("merged"),
        }
        assert!(matches!(
            answer_of(&answer("none", 0)),
            PrAnswer::NotMerged(None)
        ));
        assert!(matches!(
            answer_of(&answer("error", 0)),
            PrAnswer::Unknown(_)
        ));
    }

    fn session(id: &str, state: AgentState, alive: bool) -> ListedSession {
        ListedSession {
            alive,
            ..ListedSession::new(SessionKey::claude(id), "/nowhere/at/all", state)
        }
    }

    #[test]
    fn a_worker_that_never_came_does_not_hold_the_work_of_its_mission() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        let tree = volee_proto::records::MissionTree {
            folder: dir.path().join("refunds"),
            ..Default::default()
        };
        let ghost = volee_proto::records::LaunchRecord {
            id: "ghost".to_owned(),
            session_id: Some("s-ghost".to_owned()),
            seat: Some(volee_proto::records::Seat {
                mission_folder: tree.folder.clone(),
                folder: dir.path().join("ghost"),
                own: true,
                given_at: 1_000,
                ..Default::default()
            }),
            ..Default::default()
        };
        let body = serde_json::to_string(&ghost).unwrap();
        store.put_launch("ghost", &body, 1).unwrap();
        let bases = Bases::read(&store);
        let rests = |cards: &[AgentCard], bases: &Bases, now: i64| {
            at_rest(cards, bases, &tree, now, &is_left)
        };
        assert!(!rests(&[], &bases, 1_000 + STARTS_MS - 1));
        assert!(rests(&[], &bases, 1_000 + STARTS_MS));
        // It came, and its session was never noted.
        let unnamed = volee_proto::records::LaunchRecord {
            name: "ghost".to_owned(),
            session_id: None,
            ..ghost
        };
        let body = serde_json::to_string(&unnamed).unwrap();
        store.put_launch("ghost", &body, 1).unwrap();
        let bases = Bases::read(&store);
        let mut works = session("s-new", AgentState::Working, true);
        works.name = Some("ghost".to_owned());
        works.cwd = dir.path().join("ghost");
        let works = card(&works, &no_sources(None), &mut Memory::default());
        assert!(!rests(&[works], &bases, 1_000 + STARTS_MS));
        // What it left, and git cannot say is delivered, is looked at first.
        std::fs::create_dir(dir.path().join("ghost")).unwrap();
        assert!(!rests(&[], &bases, 1_000 + STARTS_MS));
    }

    /// The left arrow, or a copy made by hand: its work is not to read yet.
    #[test]
    fn work_is_not_finished_while_another_session_goes_on_in_the_folder_of_its_worker() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        let folder = dir.path().join("refunds");
        let tree = volee_proto::records::MissionTree {
            folder: folder.clone(),
            ..Default::default()
        };
        let worker = volee_proto::records::LaunchRecord {
            id: "w".to_owned(),
            session_id: Some("a".to_owned()),
            seat: Some(volee_proto::records::Seat {
                mission_folder: folder.clone(),
                folder: folder.clone(),
                given_at: 1_000,
                ..Default::default()
            }),
            ..Default::default()
        };
        let body = serde_json::to_string(&worker).unwrap();
        store.put_launch("w", &body, 1).unwrap();
        let bases = Bases::read(&store);
        let at = |id: &str, state: AgentState, alive: bool, cwd: &Path| {
            let mut one = session(id, state, alive);
            one.cwd = cwd.to_owned();
            card(&one, &no_sources(None), &mut Memory::default())
        };
        let now = 1_000 + STARTS_MS;
        let rests = |cards: &[AgentCard]| at_rest(cards, &bases, &tree, now, &is_left);
        let gone = || at("a", AgentState::Stopped, false, &folder);
        let works = |cwd: &Path| at("b", AgentState::Working, true, cwd);
        assert!(rests(&[gone()]));
        assert!(!rests(&[gone(), works(&folder)]));
        assert!(!rests(&[gone(), works(&folder.join("src"))]));
        assert!(!rests(&[works(&folder)]), "its worker is in no list");
        assert!(rests(&[gone(), works(&dir.path().join("elsewhere"))]));
        assert!(rests(&[gone(), at("b", AgentState::Idle, true, &folder)]));
        // Its worker is there, and rests: the other one is somebody else.
        let there = at("a", AgentState::Idle, true, &folder);
        assert!(rests(&[there, works(&folder)]));
    }

    /// What git says of the folder of a worker, in doubt that something is left.
    fn is_left(seat: &volee_proto::records::Seat) -> bool {
        let question = Question::Left(seat.folder.clone(), seat.branch.clone());
        let git = volee_git::GitCli::new();
        let (sources, mut cache) = (no_sources(Some(Arc::new(git))), Cache::default());
        let bases = Bases::default();
        let said = answer(&sources, &bases, &mut cache, &question, false, &|_| {});
        !matches!(said, Ok(Said::Left(false)))
    }

    pub(super) fn git(at: &Path, args: &[&str]) {
        let mut git = std::process::Command::new("git");
        git.arg("-C").arg(at);
        git.args(["-c", "user.name=t", "-c", "user.email=t@t"]);
        git.args(["-c", "commit.gpgsign=false"]).args(args);
        let out = git.output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }

    /// A repository on the branch `mission/refunds`, with one commit `main` lacks.
    fn on_its_branch(repo: &Path) {
        std::fs::create_dir(repo).unwrap();
        git(repo, &["init", "-q", "-b", "main"]);
        git(repo, &["commit", "-q", "--allow-empty", "-m", "root"]);
        git(repo, &["switch", "-q", "-c", "mission/refunds"]);
        std::fs::write(repo.join("refund.rs"), "pub fn refund() {}\n").unwrap();
        git(repo, &["add", "refund.rs"]);
        git(repo, &["commit", "-q", "-m", "refund"]);
    }

    /// git is still at it after a state moved: what is there to be read stays, and goes as
    /// soon as somebody did more.
    #[test]
    fn work_to_read_stays_while_git_is_still_at_it_unless_somebody_did_more() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let shop = root.join("shop");
        on_its_branch(&shop);
        let store = Store::open(&root.join("v.db")).unwrap();
        let mission = volee_proto::records::LaunchRecord {
            id: "m".to_owned(),
            kind: volee_proto::ui::Place::Mission,
            session_id: Some("lead".to_owned()),
            mission: Some("refunds".to_owned()),
            trees: Some(vec![volee_proto::records::MissionTree {
                repo: shop.clone(),
                branch: "mission/refunds".to_owned(),
                folder: shop.clone(),
                base: "main".to_owned(),
                made_at: 1_000,
                ..Default::default()
            }]),
            ..Default::default()
        };
        let worker = volee_proto::records::LaunchRecord {
            id: "w".to_owned(),
            session_id: Some("worker".to_owned()),
            mission: Some("refunds".to_owned()),
            seat: Some(volee_proto::records::Seat {
                branch: "worktree-w".to_owned(),
                mission_folder: shop.clone(),
                folder: root.join("own"),
                own: true,
                given_at: 1_000,
            }),
            ..Default::default()
        };
        for record in [&mission, &worker] {
            let body = serde_json::to_string(record).unwrap();
            store.put_launch(&record.id, &body, 1).unwrap();
        }
        let git = volee_git::GitCli::new().env("GIT_CONFIG_GLOBAL", "/dev/null");
        let sources = Arc::new(no_sources(Some(Arc::new(git))));
        let bases = Arc::new(Bases::read(&store));
        let sessions = ["lead", "worker"].map(|id| session(id, AgentState::Idle, true));
        let asked = wanted(&sessions, &sources, &bases);
        let said = Arc::new(Repos::default()).read(&sources, &bases, &asked, 1);
        let mut memory = Memory {
            bases,
            ..Memory::default()
        };
        let all = said.unwrap();
        // The cards of the listing `count`, the worker having moved in it and last
        // stopped at `stopped`: whether the mission is to be read, and nobody did more.
        let mut read = |count: u64, stopped: i64| {
            memory.answers = Answers {
                count,
                moved: HashMap::from([("worker".to_owned(), count)]),
                all: all.clone(),
                ..Answers::default()
            };
            memory.behind.clear();
            memory.still.clear();
            let mut cards = Vec::new();
            for (one, at) in sessions.iter().zip([1, stopped]) {
                let mut card = card(one, &sources, &mut memory);
                card.hooks.activity.last_stop_at = Some(at);
                cards.push(card);
            }
            missions(&mut cards, &sources, &mut memory, 1_000 + STARTS_MS);
            assert_eq!(memory.behind.contains("lead"), count > 1);
            (cards[0].finished_work, memory.still.contains("lead"))
        };
        assert_eq!(read(1, 1), (true, false), "read, and finished");
        assert_eq!(read(2, 1), (true, true), "it moved, and did nothing");
        assert_eq!(read(3, 1), (true, true), "git is still at it");
        assert_eq!(read(4, 2), (false, false), "it did more");
    }

    #[test]
    fn only_who_does_nothing_came_to_rest() {
        let sessions = [
            session("idle", AgentState::Idle, true),
            session("works", AgentState::Working, true),
            session("unknown", AgentState::Idle, true),
        ];
        let moved = HashMap::from([("idle".to_owned(), 3), ("works".to_owned(), 4)]);
        assert_eq!(rested(&sessions, &moved), HashMap::from([("idle", 3)]));
    }

    /// An act on the work of a mission waits for git where its workers are too, and says
    /// where git was silent.
    #[test]
    fn an_act_on_a_mission_is_about_the_folders_of_its_workers() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let (shop, refunds, own) = (path("shop"), path("refunds"), path("own"));
        let store = Store::open(&path("v.db")).unwrap();
        let mission = volee_proto::records::LaunchRecord {
            id: "m".to_owned(),
            kind: volee_proto::ui::Place::Mission,
            session_id: Some("lead".to_owned()),
            mission: Some("refunds".to_owned()),
            trees: Some(vec![volee_proto::records::MissionTree {
                repo: shop.clone(),
                branch: "mission/refunds".to_owned(),
                folder: refunds.clone(),
                ..Default::default()
            }]),
            ..Default::default()
        };
        let worker = volee_proto::records::LaunchRecord {
            id: "w".to_owned(),
            session_id: Some("worker".to_owned()),
            mission: Some("refunds".to_owned()),
            seat: Some(volee_proto::records::Seat {
                branch: "worktree-w".to_owned(),
                mission_folder: refunds.clone(),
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
        let sources = no_sources(None);
        let of = |id: &str| {
            let one = session(id, AgentState::Idle, true);
            card(&one, &sources, &mut Memory::default())
        };
        let mut lead = of("lead");
        lead.repo = Some(RepoFacts {
            name: "shop".to_owned(),
            root: shop,
            worktree: Some(refunds.clone()),
            branch: Some("mission/refunds".to_owned()),
            base: Some("main".to_owned()),
            base_source: None,
        });
        let mut view = AgentsView {
            agents: vec![lead],
            ..AgentsView::default()
        };
        let about = About::Agent("lead".to_owned());
        assert_eq!(
            about.folders(&view, &Bases::read(&store)),
            [refunds.clone(), own.clone()]
        );
        // Whatever volee knows of the workers.
        let lead = &mut view.agents[0];
        lead.git_error = Some("git did not finish".to_owned());
        lead.git_silence = Some(volee_proto::reread::GitSilence {
            folder: Some(own.clone()),
            ..Default::default()
        });
        let said = crate::acts::unread(lead, "git did not finish");
        assert!(said.contains(own.to_str().unwrap()), "{said}");
        assert_eq!(about.folders(&view, &Bases::default()), [refunds, own]);
    }

    /// What git says of one repository of a mission says nothing of another one, nor
    /// of the folder its coordinator is in.
    #[test]
    fn the_work_of_a_mission_is_judged_on_the_folder_of_its_branch_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (docs, shop) = (root.join("docs"), root.join("shop"));
        for repo in [&docs, &shop] {
            on_its_branch(repo);
        }
        // git fails in this one.
        std::fs::write(docs.join(".git/index"), "not an index").unwrap();

        let tree = |repo: &Path| volee_proto::records::MissionTree {
            repo: repo.to_owned(),
            branch: "mission/refunds".to_owned(),
            folder: repo.to_owned(),
            base: "main".to_owned(),
            made_at: 1_000,
            ..Default::default()
        };
        let worker = volee_proto::records::LaunchRecord {
            id: "w".to_owned(),
            session_id: Some("worker".to_owned()),
            mission: Some("refunds".to_owned()),
            seat: Some(volee_proto::records::Seat {
                branch: "mission/refunds".to_owned(),
                mission_folder: shop.clone(),
                folder: root.join("own"),
                own: true,
                given_at: 1_000,
            }),
            ..Default::default()
        };
        // The card of the coordinator, whose own folder is `cwd`, once the mission on
        // `trees` was read; its worker in `shop` has so many commits to deliver.
        let read = |name: &str, trees: &[&Path], cwd: &Path, undelivered: u32| {
            let store = Store::open(&root.join(name)).unwrap();
            let mission = volee_proto::records::LaunchRecord {
                id: "m".to_owned(),
                kind: volee_proto::ui::Place::Mission,
                session_id: Some("lead".to_owned()),
                mission: Some("refunds".to_owned()),
                trees: Some(trees.iter().map(|repo| tree(repo)).collect()),
                ..Default::default()
            };
            for record in [&mission, &worker] {
                let body = serde_json::to_string(record).unwrap();
                store.put_launch(&record.id, &body, 1).unwrap();
            }
            let git = volee_git::GitCli::new().env("GIT_CONFIG_GLOBAL", "/dev/null");
            let sources = Arc::new(no_sources(Some(Arc::new(git))));
            let mut one = session("lead", AgentState::Idle, true);
            one.cwd = cwd.to_owned();
            let bases = Arc::new(Bases::read(&store));
            let asked = wanted(std::slice::from_ref(&one), &sources, &bases);
            let said = Arc::new(Repos::default()).read(&sources, &bases, &asked, 1);
            let mut memory = Memory {
                answers: Answers {
                    count: 1,
                    all: said.unwrap(),
                    ..Answers::default()
                },
                bases,
                ..Memory::default()
            };
            let mut lead = card(&one, &sources, &mut memory);
            lead.hooks.activity.last_stop_at = Some(1);
            let own = session("worker", AgentState::Idle, true);
            let mut worker = card(&own, &no_sources(None), &mut Memory::default());
            worker.git = Some(ahead_by(undelivered));
            let mut cards = [lead, worker];
            missions(&mut cards, &sources, &mut memory, 1_000 + STARTS_MS);
            let [lead, _] = cards;
            lead
        };

        // Its coordinator is where git answers, and has a commit there.
        let silent = read("1.db", &[&docs], &shop, 0);
        assert!(silent.git_error.is_some() && silent.git.is_none());
        assert!(!silent.finished_work, "nobody knows what the mission did");
        // The other way round.
        let known = read("2.db", &[&shop], &docs, 0);
        assert!(known.finished_work && known.git_error.is_none());
        // Two repositories, and git fails in the first.
        let holds = read("3.db", &[&docs, &shop], &shop, 1);
        assert!(!holds.finished_work, "its worker did not deliver");
        // Whatever the order, and the silent one is said: the rules wait for it.
        for (name, trees) in [("4.db", [&*docs, &*shop]), ("5.db", [&*shop, &*docs])] {
            let done = read(name, &trees, &shop, 0);
            assert!(done.finished_work && done.git_error.is_none());
            assert_eq!(
                done.git_silence.map(|silence| silence.repo).as_deref(),
                Some("docs")
            );
        }
        let done = read("6.db", &[&docs, &shop], &shop, 0);
        assert_eq!(done.repo.unwrap().root, shop);
    }

    /// No number is not zero: the work of its mission would be merged without it.
    #[test]
    fn a_worker_git_says_nothing_of_has_delivered_only_once_that_is_known() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        let (shop, refunds, own) = (path("shop"), path("refunds"), path("own"));
        std::fs::create_dir(&shop).unwrap();
        git(&shop, &["init", "-q", "-b", "main"]);
        git(&shop, &["commit", "-q", "--allow-empty", "-m", "root"]);
        let add = |folder: &Path, branch: &str, from: &str| {
            let folder = folder.to_str().unwrap();
            git(
                &shop,
                &["worktree", "add", "-q", "-b", branch, folder, from],
            );
        };
        add(&refunds, "mission/refunds", "main");
        add(&own, "worktree-w", "mission/refunds");

        let store = Store::open(&path("v.db")).unwrap();
        let tree = volee_proto::records::MissionTree {
            folder: refunds.clone(),
            ..Default::default()
        };
        let worker = volee_proto::records::LaunchRecord {
            id: "w".to_owned(),
            session_id: Some("a".to_owned()),
            seat: Some(volee_proto::records::Seat {
                branch: "mission/refunds".to_owned(),
                mission_folder: refunds,
                folder: own.clone(),
                own: true,
                given_at: 1_000,
            }),
            ..Default::default()
        };
        let body = serde_json::to_string(&worker).unwrap();
        store.put_launch("w", &body, 1).unwrap();
        let bases = Bases::read(&store);
        // Its last numbers may be kept beside the error: they are of before.
        let rests = |git: Option<u32>, error: Option<&str>| {
            let mut one = session("a", AgentState::Idle, true);
            one.cwd.clone_from(&own);
            let mut card = card(&one, &no_sources(None), &mut Memory::default());
            card.git = git.map(ahead_by);
            card.git_error = error.map(str::to_owned);
            at_rest(&[card], &bases, &tree, 1_000 + STARTS_MS, &is_left)
        };
        let silent = Some("git did not finish");

        assert!(rests(Some(0), None), "read, and all delivered");
        assert!(!rests(Some(1), None), "read, and one commit is not");
        assert!(!rests(None, silent), "it could not be read");
        assert!(!rests(Some(0), silent), "nor can it now");
        // Not read, and nothing failed: git is asked.
        assert!(rests(None, None), "all delivered");
        std::fs::write(own.join("refund.rs"), "pub fn refund() {}\n").unwrap();
        git(&own, &["add", "refund.rs"]);
        git(&own, &["commit", "-q", "-m", "refund"]);
        assert!(!rests(None, None), "one commit is not");
        // Released, and its worktree went: that holds no mission for ever.
        std::fs::remove_dir_all(&own).unwrap();
        assert!(rests(None, silent) && rests(None, None), "nothing is left");
    }

    pub(super) fn ahead_by(ahead: u32) -> GitFacts {
        GitFacts {
            ahead,
            unique: ahead,
            behind: 0,
            dirty: false,
            merged: false,
            merged_commit: None,
            merged_into: None,
            diff: volee_core::delivery::DiffStat::default(),
            push: volee_core::delivery::PushState::NoRemote,
            merge_source: None,
            merge_unknown: None,
            pull_request: None,
            taken_by: None,
            lines_landed: None,
        }
    }

    #[test]
    fn what_a_session_waits_for_is_said_in_words() {
        assert_eq!(waiting_for(&AgentState::Idle), None);
        assert_eq!(
            waiting_for(&AgentState::NeedsInput {
                request: InputRequest::Permission { tool: None }
            })
            .as_deref(),
            Some("a permission")
        );
        assert_eq!(
            waiting_for(&AgentState::NeedsInput {
                request: InputRequest::Other {
                    detail: "sandbox request".into()
                }
            })
            .as_deref(),
            Some("sandbox request")
        );
    }

    #[test]
    fn a_session_whose_directory_is_gone_still_gets_a_card_without_git_facts() {
        let mut memory = Memory::default();
        let sources = no_sources(Some(Arc::new(volee_git::GitCli::new())));
        let card = card(
            &session("s1", AgentState::Idle, true),
            &sources,
            &mut memory,
        );
        assert_eq!(card.session_id, "s1");
        assert!(card.repo.is_none() && card.git.is_none() && card.git_error.is_none());
        assert_eq!(card.hooks, HookFacts::default());
        assert!(!card.finished_work);
    }

    #[test]
    fn the_ones_that_need_a_person_come_first_and_the_ended_last() {
        let mut cards: Vec<AgentCard> = [
            ("idle", AgentState::Idle, true),
            ("ended", AgentState::Stopped, false),
            ("working", AgentState::Working, true),
            (
                "waiting",
                AgentState::NeedsInput {
                    request: InputRequest::Question,
                },
                true,
            ),
        ]
        .into_iter()
        .map(|(id, state, alive)| {
            let mut card = card(
                &session(id, state, alive),
                &no_sources(None),
                &mut Memory::default(),
            );
            card.name = Some(id.to_owned());
            card
        })
        .collect();
        sort(&mut cards);
        let order: Vec<&str> = cards.iter().map(|c| c.session_id.as_str()).collect();
        assert_eq!(order, ["waiting", "working", "idle", "ended"]);
    }
}
