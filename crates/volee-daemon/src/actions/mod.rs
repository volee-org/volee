//! What the person does on a finished change: merge it or ask the agent for a
//! fix. Every action goes into a journal the interface shows. See ADR 0013.

pub(crate) mod editor;
pub(crate) mod fix;
pub(crate) mod merge;

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::watch;
use volee_core::state::AgentState;
use volee_git::{Forge, Git, MergeMethod};
use volee_proto::methods::AgentCard;
use volee_proto::records::LaunchRecord;
use volee_proto::reread::Held as HeldMerge;
use volee_store::{JournalEntry, NewJournalEntry, Store};

use crate::agents_view::{Agents, Now, Stand};
use crate::assess::Assessments;
use crate::by_repo::ByRepo;
use crate::follow::proof;
use crate::review::Target;

/// Where fix requests go and are confirmed, when it is not where Claude
/// Code puts it: for tests and unusual installations. The default (every
/// field `None`) is the real thing.
#[derive(Clone, Debug, Default)]
pub struct FixSources {
    /// The directory of the sessions' sockets (`/tmp/cc-socks`).
    pub socket_dir: Option<PathBuf>,
    /// Claude Code's `projects` directory, where transcripts are read to
    /// confirm a delivery.
    pub projects: Option<PathBuf>,
    /// How long a delivery waits to see the agent take the message.
    pub confirm_within: Option<Duration>,
}

/// What an action answers the interface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Done {
    pub(crate) ok: bool,
    pub(crate) message: String,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

/// Who a merge is for.
#[derive(Clone, Copy, Debug)]
pub(crate) enum By<'a> {
    /// The person, with a key.
    Person,
    /// volee by itself, for this reason of the rules.
    Rule(&'a str),
    /// volee, on the person's yes to its advice, for this reason: the checks
    /// are asked for as for a rule.
    Advice(&'a str),
    /// The lead of this name, as the person asked it (ADR 0036). Nobody reads
    /// a confirmation: what a person could still decide to pass is refused.
    Lead(&'a str),
}

/// A branch volee recorded that a launch made.
#[derive(Clone, Debug)]
pub(crate) struct Made {
    /// Where the launch ran.
    pub(crate) cwd: PathBuf,
    /// The worker, which names its worktree.
    pub(crate) worker: String,
    pub(crate) session: String,
    /// The session that launched it.
    pub(crate) asked_by: Option<String>,
    pub(crate) branch: String,
    /// When it was created, in seconds since the Unix epoch.
    pub(crate) within: std::ops::RangeInclusive<i64>,
}

/// A worker of an open mission, which names its worktree.
#[derive(Clone, Debug)]
pub(crate) struct MissionWorker {
    /// Where the launch ran.
    pub(crate) cwd: PathBuf,
    pub(crate) name: String,
    pub(crate) mission: String,
}

impl MissionWorker {
    /// The places the open launches name: the workers, whatever the repository
    /// and the branch, then the branches the missions have.
    pub(crate) fn all(launches: Vec<LaunchRecord>) -> Vec<Self> {
        let (mut workers, mut trees) = (Vec::new(), Vec::new());
        for record in launches {
            let of = |cwd, mission| Self {
                cwd,
                name: record.name.clone(),
                mission,
            };
            for tree in record.trees.unwrap_or_default() {
                trees.push(of(tree.repo, record.name.clone()));
            }
            if let (None, Some(mission)) = (record.left_by, record.mission) {
                workers.push(of(record.cwd, mission));
            }
        }
        workers.append(&mut trees);
        workers
    }
}

/// The actions, and the store of the journal they write to.
pub(crate) struct Actions {
    store: Mutex<Store>,
    git: Option<Arc<dyn Git>>,
    forge: Option<Arc<dyn Forge>>,
    /// The merge method the person set per repository (main checkout).
    methods: Vec<(PathBuf, MergeMethod)>,
    resumer: Arc<dyn fix::Resumer>,
    timing: fix::Timing,
    assessments: Arc<Assessments>,
    agents: Arc<Agents>,
    projects: Option<PathBuf>,
    /// The setting of good practice, once the daemon gave it (ADR 0079).
    practices: std::sync::OnceLock<Arc<crate::practice::Practices>>,
    /// What sees the runs of the declared checks (ADR 0079, 5.4).
    pub(crate) proofs: std::sync::OnceLock<Arc<crate::proof::Proofs>>,
    /// The merges that were proposed as an advice.
    proposed: Mutex<by_setting::Proposed>,
    /// One merge at a time in a repository: two would race. By its main checkout; a
    /// repository that does not answer holds back its own merges only.
    merging: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    /// The merges the rules allow and that do not go now, by session.
    waiting: Mutex<HashMap<String, Waiting>>,
    /// The sessions a text is being handed to: two resumes of one session at
    /// the same time would start a copy of it.
    handing: Handing,
    /// Since when the program of each of these sessions cannot be read.
    unread: Mutex<HashMap<String, i64>>,
    counter: AtomicU64,
    /// How often the rules were asked about a finished work: each time asks git.
    #[cfg(test)]
    looks: std::sync::atomic::AtomicUsize,
    /// The tips a rule would merge once their checks are over, by repository, and when
    /// it last looked.
    waits: Mutex<HashMap<(String, String), Instant>>,
    /// How long until it looks again.
    look_again: Duration,
}

/// A merge the rules allow that does not go ([`Actions::read_anew`]).
#[derive(Debug)]
struct Waiting {
    tip: String,
    why: HeldMerge,
    /// When it was last looked at.
    at: Instant,
}

/// How often a merge that is held is looked at again.
const LOOKS_AGAIN: Duration = Duration::from_secs(5);

/// One looked at since then is left for the next time. Less than [`LOOKS_AGAIN`]: what
/// was found is noted a moment after whoever watches began to wait.
const JUST_LOOKED: Duration = Duration::from_secs(4);

/// What was read again right before a merge by the rules.
enum Again {
    /// The work is what was read.
    Same,
    /// It is something else, or about to be: the next reading says what.
    Moved,
    Held(HeldMerge),
}

/// How long an automatic merge that waits for the checks lets pass between two looks.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

/// The kind of the Journal line that says that a merge is a look away.
const SOON: &str = "wait";

/// How long after an end that nobody asked for a session is not started again: that
/// of the terminal it left looks the same until Claude Code lists where it went.
pub(crate) const CUT_MS: i64 = 5_000;

/// Why a session that said its end `ago` is not started again yet.
fn just_ended(reason: Option<&str>, ago: i64, cut: i64) -> Option<&'static str> {
    if reason == Some("clear") {
        return (ago < FOLLOWED_MS)
            .then_some("its conversation was cleared a moment ago: try again");
    }
    (!crate::again::on_purpose(reason) && ago < cut)
        .then_some("its terminal ended a moment ago, and it may go on elsewhere: try again")
}

/// How long a session that may go on elsewhere is not started again, when nothing
/// else says it: Claude Code lists the new one well before.
const FOLLOWED_MS: i64 = 30_000;

/// Whether `session` may go on elsewhere, from what was `seen` of its program. When
/// the programs cannot be read it may, for a moment: a `ps` that is broken keeps no
/// session from starting for good. `unread` holds since when, for each session.
fn may_move(
    unread: &mut HashMap<String, i64>,
    session: &str,
    seen: Option<bool>,
    now: i64,
) -> bool {
    let Some(moving) = seen else {
        let since = *unread.entry(session.to_owned()).or_insert(now);
        return now - since < FOLLOWED_MS;
    };
    unread.remove(session);
    moving
}

/// One hand at a time on each session.
#[derive(Debug, Default)]
struct Handing {
    held: Mutex<InHand>,
    freed: Condvar,
}

#[derive(Debug, Default)]
struct InHand {
    /// The sessions the daemon hands something to.
    held: HashSet<String>,
    /// The sessions a client starts again (ADR 0052), or releases (ADR 0050).
    claimed: HashMap<String, Claimed>,
    /// Those it just started: Claude Code may not list them yet.
    started: HashMap<String, Instant>,
}

/// A session a client holds, or a change of settings.
#[derive(Clone, Copy, Debug)]
struct Claimed {
    /// When it ends by itself, unless its client speaks before.
    until: Instant,
    what: For,
}

/// What a session is held for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum For {
    /// A client starts it again.
    Start,
    /// A client releases it.
    End,
    /// Its settings are being changed (ADR 0067): it can be stopped for that.
    Change,
    /// What says whose settings are being changed cannot be read: it may be.
    Unread,
    /// The worktree it worked in is being removed.
    Folder,
    /// It is a lead that gets a fresh conversation (ADR 0080).
    Fresh,
}

impl For {
    /// Whether the daemon itself holds it: no clock ends that, and no client.
    fn is_the_daemons(self) -> bool {
        matches!(
            self,
            Self::Change | Self::Unread | Self::Folder | Self::Fresh
        )
    }
}

impl Claimed {
    fn stands(&self) -> bool {
        // The daemon makes a change itself, and takes it up again when it
        // starts: no clock ends that one, or two sessions could run at once.
        self.what.is_the_daemons() || Instant::now() < self.until
    }

    fn said(&self) -> String {
        match self.what {
            For::Start => return "it is being started right now".to_owned(),
            For::Change => {
                return "volee stopped it to change its settings, and brings it back".to_owned();
            }
            For::Unread => {
                return "volee cannot read which agents it stopped to change their settings, and \
                        this one may be: see the Journal"
                    .to_owned();
            }
            For::Folder => return "the worktree it worked in is being removed".to_owned(),
            For::Fresh => {
                return "volee gives it a fresh conversation: what is written to it waits"
                    .to_owned();
            }
            For::End => {}
        }
        let left = self
            .until
            .saturating_duration_since(Instant::now())
            .as_secs()
            + 1;
        format!(
            "a release of it is under way. If that one was cut, nothing holds it any more in \
             {left} s: try again then"
        )
    }
}

/// A client that said nothing for this long about the session it starts again
/// is gone.
const CLAIM: Duration = Duration::from_secs(150);
/// How long a session just started may be missing from the listing.
const STARTED: Duration = Duration::from_secs(60);

/// The session is this caller's until this is dropped.
struct Held<'a>(&'a Handing, String);

impl Handing {
    /// Waits until nobody hands anything to `session`. Blocking. `None` when its
    /// settings are being changed: nobody can say for how long.
    fn take(&self, session: &str) -> Option<Held<'_>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            held.claimed.retain(|_, claim| claim.stands());
            let claim = held.claimed.get(session);
            if claim.is_some_and(|claim| claim.what.is_the_daemons()) {
                return None;
            }
            if claim.is_none() && !held.held.contains(session) {
                break;
            }
            // A claim nobody ends is over by itself: look again.
            held = self
                .freed
                .wait_timeout(held, Duration::from_secs(1))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        held.held.insert(session.to_owned());
        Some(Held(self, session.to_owned()))
    }

    /// As [`Self::take`], but `None` when a client starts or ends the session:
    /// what was read of it will not hold any more.
    fn unless_claimed(&self, session: &str) -> Option<Held<'_>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            held.claimed.retain(|_, claim| claim.stands());
            if held.claimed.contains_key(session) {
                return None;
            }
            if held.held.insert(session.to_owned()) {
                return Some(Held(self, session.to_owned()));
            }
            held = self
                .freed
                .wait(held)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Keeps `session` for a client that starts it again, unless somebody
    /// already does or just did.
    fn claim(&self, session: &str, what: For) -> Result<(), String> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.claimed.retain(|_, claim| claim.stands());
        held.started.retain(|_, since| since.elapsed() < STARTED);
        // What was not known is: it is being changed.
        let known = |claim: &&Claimed| claim.what != For::Unread || what != For::Change;
        if let Some(claim) = held.claimed.get(session).filter(known) {
            return Err(claim.said());
        }
        if held.held.contains(session) {
            return Err("it is being started right now".to_owned());
        }
        if held.started.contains_key(session) {
            return Err("it was started a moment ago".to_owned());
        }
        let until = Instant::now() + CLAIM;
        let claim = Claimed { until, what };
        held.claimed.insert(session.to_owned(), claim);
        Ok(())
    }

    /// Whether a client starts or ends `session`.
    fn claimed(&self, session: &str) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.claimed.get(session).is_some_and(Claimed::stands)
    }

    /// Whether the settings of `session` are being changed.
    fn changes(&self, session: &str) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        (held.claimed.get(session)).is_some_and(|claim| claim.what == For::Change)
    }

    /// What `session` is held for by who starts it again, or may.
    fn comes_back(&self, session: &str) -> Option<For> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let claim = held.claimed.get(session).filter(|claim| claim.stands())?;
        (!matches!(claim.what, For::End | For::Folder)).then_some(claim.what)
    }

    /// Keeps `session` while its worktree is removed, over the claim of a client that
    /// ended it, which is given back. `None` when it comes back, or may.
    fn goes_with_its_folder(&self, session: &str) -> Option<Going<'_>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let claim = held.claimed.get(session).filter(|claim| claim.stands());
        let ended = claim.is_some_and(|claim| claim.what == For::End);
        if held.held.contains(session) || (claim.is_some() && !ended) {
            return None;
        }
        let claim = Claimed {
            until: Instant::now() + CLAIM,
            what: For::Folder,
        };
        held.claimed.insert(session.to_owned(), claim);
        Some(Going {
            handing: self,
            session: session.to_owned(),
            ended,
        })
    }

    /// Keeps `session` for the client that has it already, or claims it.
    fn keep(&self, session: &str) -> Result<(), String> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(claim) = held.claimed.get_mut(session) {
            if claim.what.is_the_daemons() {
                return Err(claim.said());
            }
            claim.until = Instant::now() + CLAIM;
            return Ok(());
        }
        drop(held);
        self.claim(session, For::End)
    }

    /// The client is done with `session`; whether it had it.
    fn release(&self, session: &str, started: bool) -> bool {
        self.end(session, started, |what| !what.is_the_daemons())
    }

    /// Ends the claim on `session` when it is one that `may` end.
    fn end(&self, session: &str, started: bool, may: impl Fn(For) -> bool) -> bool {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let its = held.claimed.get(session).is_some_and(|c| may(c.what));
        let had = its && held.claimed.remove(session).is_some();
        if had && started {
            held.started.insert(session.to_owned(), Instant::now());
        }
        self.freed.notify_all();
        had
    }
}

/// A session whose worktree is being removed, until this is dropped: nothing starts
/// it there meanwhile, however long that takes.
pub(crate) struct Going<'a> {
    handing: &'a Handing,
    session: String,
    /// Whether a client had ended it, and has it again after.
    ended: bool,
}

impl Drop for Going<'_> {
    fn drop(&mut self) {
        let ended = self.ended.then(|| Claimed {
            until: Instant::now() + CLAIM,
            what: For::End,
        });
        let mut held = (self.handing.held.lock()).unwrap_or_else(PoisonError::into_inner);
        held.claimed.remove(&self.session);
        held.claimed
            .extend(ended.map(|claim| (self.session.clone(), claim)));
        self.handing.freed.notify_all();
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut held = self.0.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.held.remove(&self.1);
        self.0.freed.notify_all();
    }
}

impl std::fmt::Debug for Actions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Actions").finish_non_exhaustive()
    }
}

/// What `Actions::new` needs.
pub(crate) struct Parts {
    pub(crate) git: Option<Arc<dyn Git>>,
    pub(crate) forge: Option<Arc<dyn Forge>>,
    pub(crate) methods: Vec<(PathBuf, MergeMethod)>,
    pub(crate) resumer: Arc<dyn fix::Resumer>,
    pub(crate) timing: fix::Timing,
    pub(crate) assessments: Arc<Assessments>,
    pub(crate) agents: Arc<Agents>,
    pub(crate) projects: Option<PathBuf>,
}

/// The session of a card, to write to.
pub(crate) fn subject_of(agent: &AgentCard) -> fix::Subject {
    fix::Subject {
        session_id: agent.session_id.clone(),
        cwd: agent.cwd.clone(),
        pid: agent.pid,
        alive: agent.alive,
    }
}

impl Actions {
    pub(crate) fn open(parts: Parts, database: &Path) -> Result<Self, String> {
        let store = Store::open(database).map_err(|error| error.to_string())?;
        Ok(Self {
            store: Mutex::new(store),
            git: parts.git,
            forge: parts.forge,
            methods: parts.methods,
            resumer: parts.resumer,
            timing: parts.timing,
            assessments: parts.assessments,
            agents: parts.agents,
            projects: parts.projects,
            practices: std::sync::OnceLock::new(),
            proofs: std::sync::OnceLock::new(),
            proposed: Mutex::default(),
            merging: Mutex::default(),
            waiting: Mutex::default(),
            handing: Handing::default(),
            unread: Mutex::default(),
            counter: AtomicU64::new(0),
            #[cfg(test)]
            looks: std::sync::atomic::AtomicUsize::new(0),
            waits: Mutex::default(),
            look_again: LOOK_AGAIN,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The workers whose work is shown on `session` (ADR 0050).
    pub(crate) fn crew(&self, session: &str) -> Vec<String> {
        crate::trees::Bases::read(&self.lock()).crew(session)
    }

    /// The branches the open launches made, each with the time it must have
    /// been created in: after volee saw that it did not exist, and before the
    /// first hook of the session, which already ran in its worktree.
    pub(crate) fn made_branches(&self) -> Vec<Made> {
        let store = self.lock();
        let bases = crate::trees::Bases::read(&store);
        let missions = bases.trees().map(|(record, tree)| Made {
            cwd: tree.repo.clone(),
            worker: record.name.clone(),
            session: bases.shown_on(record, tree).unwrap_or_default().to_owned(),
            asked_by: record.parent.clone(),
            branch: tree.branch.clone(),
            within: (tree.absent_at / 1000)..=(tree.made_at / 1000),
        });
        let missions: Vec<Made> = missions.collect();
        store
            .open_launches()
            .unwrap_or_default()
            .iter()
            .filter_map(|body| serde_json::from_str::<LaunchRecord>(body).ok())
            .filter_map(|record| {
                let session = record.session_id?;
                let first = self.agents.digests().of(&store, &session).first_at?;
                let branch = record.branch?;
                Some(Made {
                    cwd: record.cwd,
                    worker: record.name,
                    session,
                    asked_by: record.parent,
                    branch: branch.name,
                    within: (branch.absent_at / 1000)..=(first / 1000),
                })
            })
            .chain(missions)
            .collect()
    }

    /// The branches of the missions, and what each started from.
    pub(crate) fn bases(&self) -> crate::trees::Bases {
        crate::trees::Bases::read(&self.lock())
    }

    /// The workers of the missions that are open, as they were launched, and
    /// the worktree each has in a repository. One that a closed mission left
    /// is of no mission any more.
    pub(crate) fn mission_workers(&self) -> Vec<MissionWorker> {
        let launches = self.lock().open_launches().unwrap_or_default();
        let read = |body: &String| serde_json::from_str(body).ok();
        MissionWorker::all(launches.iter().filter_map(read).collect())
    }

    /// Reads the agents again after an action.
    fn changed(&self) {
        self.assessments.rules().notify();
        self.agents.nudge();
    }

    fn write(
        &self,
        target: &Target,
        tip: &str,
        kind: &str,
        ok: bool,
        automatic: bool,
        message: &str,
    ) {
        let entry = NewJournalEntry {
            at: now(),
            repo: &target.repo_key(),
            branch: &target.branch,
            tip,
            kind,
            ok,
            automatic,
            message,
        };
        if let Err(error) = self.lock().journal_add(&entry) {
            tracing::warn!(%error, "cannot write the journal");
        }
        self.changed();
    }

    /// Adds an entry the person's own decision or tidying made.
    pub(crate) fn note(&self, entry: &NewJournalEntry<'_>) {
        if let Err(error) = self.lock().journal_add(entry) {
            tracing::warn!(%error, "cannot write the journal");
        }
        self.changed();
    }

    /// The last thing the Journal says of each session, in the entries of `kind` that
    /// name one.
    pub(crate) fn last_noted(&self, kind: &str) -> Result<Vec<(String, String)>, String> {
        self.lock()
            .journal_last(kind)
            .map_err(|error| error.to_string())
    }

    /// Stores an event of volee's own beside the hooks, for `volee events`.
    pub(crate) fn event(&self, event: &volee_store::NewHookEvent) {
        if let Err(error) = self.lock().append_hook_event(event) {
            tracing::warn!(%error, "cannot store an event");
        }
    }

    /// The latest entries of the journal, newest first.
    pub(crate) fn journal(&self, limit: u32) -> Vec<JournalEntry> {
        self.lock().journal(limit).unwrap_or_default()
    }

    // ---- merge ----------------------------------------------------------

    fn method_of(&self, target: &Target) -> Option<MergeMethod> {
        self.methods
            .iter()
            .find(|(root, _)| *root == target.repo_root)
            .map(|(_, method)| *method)
    }

    /// Why its mission keeps `target` from being merged.
    pub(crate) fn held(&self, target: &Target) -> Option<String> {
        let bases = self.bases();
        let mission = bases.open_mission(&target.repo_root, &target.branch)?;
        crate::missions::not_merged(mission)
    }

    /// Whether something asked of the mission of `target` has no result.
    fn is_unsaid(&self, target: &Target) -> bool {
        let bases = self.bases();
        let mission = bases.open_mission(&target.repo_root, &target.branch);
        mission.is_some_and(|m| !volee_proto::work::undone(&m.actions, false).is_empty())
    }

    /// What the merges of a repository take turns with, the same through a link.
    fn turn_in(&self, repo: &Path) -> Arc<Mutex<()>> {
        let repo = repo.canonicalize().unwrap_or_else(|_| repo.to_owned());
        let mut merging = self.merging.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(merging.entry(repo).or_default())
    }

    /// Merges the agent's finished work at `tip`, what was read, or with `dry_run` only
    /// checks that it can be. What refuses it is said at once; only a merge waits for the
    /// other ones of its repository, and is judged again after. Blocking.
    pub(crate) fn merge(&self, agent: &AgentCard, by: By<'_>, tip: &str, dry_run: bool) -> Done {
        let Some(target) = Target::of(agent) else {
            return Done {
                ok: false,
                message: "this agent has no branch and base to merge".to_owned(),
            };
        };
        if let Some(message) = self.refuses(agent, &target, by, tip) {
            return Done { ok: false, message };
        }
        if dry_run {
            let (ok, message) = match self.ask_merge(&target, by, tip, true) {
                Ok(merged) => (true, merged.message),
                Err(why) => (false, why.to_string()),
            };
            return Done { ok, message };
        }
        let asked_at = now();
        let turn = self.turn_in(&target.repo_root);
        let _one_at_a_time = turn.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(message) = self.merged_since(&target, tip, asked_at) {
            return Done { ok: true, message };
        }
        self.merge_in_turn(agent, &target, by, tip)
    }

    /// What the Journal says of this branch at `tip`, when another merge took it since
    /// `asked_at`.
    fn merged_since(&self, target: &Target, tip: &str, asked_at: i64) -> Option<String> {
        let its = |entry: &JournalEntry| {
            let merged = entry.ok && entry.kind == "merge" && entry.at >= asked_at;
            let same = entry.tip == tip && entry.branch == target.branch;
            merged && same && entry.repo == target.repo_key()
        };
        let entry = self.journal(50).into_iter().find(its)?;
        Some(format!("Already merged meanwhile. {}", entry.message))
    }

    /// Why this work is not to be merged, before anything is asked of git or the forge.
    fn refuses(&self, agent: &AgentCard, target: &Target, by: By<'_>, tip: &str) -> Option<String> {
        if let Some(why) = self.held(target) {
            return Some(why);
        }
        if let Some(why) = &agent.git_error {
            return Some(crate::acts::unread(agent, why));
        }
        if !agent.finished_work {
            return Some(
                "this agent has no finished work to merge: it is working, or has nothing the base lacks"
                    .to_owned(),
            );
        }
        if matches!(by, By::Lead(_)) {
            if target.guessed {
                return Some(merge::guessed_base_refusal(&target.repo_name, &target.base));
            }
            let crew = self.crew(&agent.session_id);
            let work = crate::work::build(agent, &crew, self.projects.as_deref(), Some(tip));
            if work.tests.last == "failed" {
                return Some(
                    "the last test run of this agent, or of a worker of its mission, failed"
                        .to_owned(),
                );
            }
        }
        None
    }

    fn ask_merge(
        &self,
        target: &Target,
        by: By<'_>,
        tip: &str,
        dry_run: bool,
    ) -> Result<merge::Merged, merge::NotMerged> {
        let Some(git) = self.git.as_deref() else {
            let why = "git is not available to this daemon";
            return Err(merge::NotMerged::Refused(why.to_owned()));
        };
        merge::merge(
            git,
            self.forge.as_deref(),
            self.method_of(target),
            target,
            tip,
            merge::Ask {
                checks_passed: !matches!(by, By::Person),
                checks_twice: matches!(by, By::Rule(_) | By::Advice(_)),
                dry_run,
            },
        )
    }

    /// The same, for whoever has the turn of the repository.
    fn merge_in_turn(&self, agent: &AgentCard, target: &Target, by: By<'_>, tip: &str) -> Done {
        // What the Journal does not say the person did themselves.
        let automatic = !matches!(by, By::Person);
        let fail = |message: String| Done { ok: false, message };
        if let Some(why) = self.refuses(agent, target, by, tip) {
            return fail(why);
        }
        let outcome = self.ask_merge(target, by, tip, false);
        match outcome {
            Ok(merged) => {
                let message = by_setting::merged(&by, merged.message);
                self.write(target, tip, "merge", true, automatic, &message);
                Done { ok: true, message }
            }
            Err(why) => {
                let who = match by {
                    By::Lead(name) => format!(" (asked by agent {name})"),
                    _ => String::new(),
                };
                // Nothing was decided: a line here would be the one try of a rule.
                if let merge::NotMerged::Waits(words) | merge::NotMerged::Soon(words) = &why {
                    // Green checks and nothing that moves would look like a breakdown: said
                    // once for this tip, as another kind than the try.
                    // Asked in a statement of its own: `write` takes the same lock.
                    let said = self.lock().journal_has(&target.repo_key(), tip, SOON);
                    if matches!(why, merge::NotMerged::Soon(_)) && matches!(said, Ok(false)) {
                        self.write(target, tip, SOON, true, automatic, words);
                    }
                    if matches!(by, By::Rule(_)) {
                        self.waits()
                            .insert((target.repo_key(), tip.to_owned()), Instant::now());
                        // Whoever watches began to wait before this one was noted.
                        self.assessments.rules().notify();
                    }
                    return fail(format!("Not merged{who}, nothing changed: {words}"));
                }
                let message = match why {
                    merge::NotMerged::Refused(why)
                    | merge::NotMerged::Waits(why)
                    | merge::NotMerged::Soon(why) => {
                        format!("Not merged{who}, nothing changed: {why}")
                    }
                    merge::NotMerged::Unconfirmed(why) => {
                        format!("The merge is not confirmed{who}: {why}")
                    }
                };
                self.write(target, tip, "merge", false, automatic, &message);
                fail(message)
            }
        }
    }

    fn proposed(&self) -> std::sync::MutexGuard<'_, by_setting::Proposed> {
        self.proposed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the rules and the setting let volee merge by itself, or propose, of the work of
    /// `agent`: its target, its tip, and which of the two with the reason.
    fn allowed(&self, agent: &AgentCard) -> Option<(Target, String, by_setting::Try)> {
        #[cfg(test)]
        self.looks.fetch_add(1, Ordering::SeqCst);
        if matches!(agent.state, AgentState::Working) {
            return None;
        }
        // Its numbers are of before, or another repository of its mission is
        // silent: what goes by itself goes on nothing unknown.
        if agent.git_error.is_some() || agent.git_silence.is_some() {
            return None;
        }
        let target = Target::of(agent)?;
        // Nobody reads a confirmation here: never on a guessed base. Nor what its agent
        // did not say to be done: that is the person's to judge.
        if target.guessed || self.is_unsaid(&target) {
            return None;
        }
        let tip = target.tip()?;
        let view = self.assessments.assess(&target)?;
        // Never, propose or do it: the setting says, for this project (ADR 0079).
        let asked = by_setting::decide(self.practices(), &target, &view);
        if asked == by_setting::Try::No {
            return None;
        }
        (!self.was_tried(&target, &tip)).then_some((target, tip, asked))
    }

    /// Once per tip, whatever came of it: a failing merge is not retried in a loop, the
    /// person sees it in the journal.
    fn was_tried(&self, target: &Target, tip: &str) -> bool {
        let tried = self.lock().journal_has(&target.repo_key(), tip, "merge");
        tried.unwrap_or(true)
    }

    /// Reads again what a merge by the rules rests on (ADR 0083): whether anybody of this
    /// work is at it, and whether everything is committed, in the worktree of the branch
    /// and in that of each worker that has its own. Another repository of a mission has
    /// its own branch, and its own merge. Blocking.
    fn read_anew(
        &self,
        handle: &tokio::runtime::Handle,
        agent: &AgentCard,
        target: &Target,
        tip: &str,
    ) -> Again {
        let name = crate::agents_view::called(agent);
        let unread = |why: String| {
            Again::Held(HeldMerge::Unread {
                agent: name.clone(),
                why,
            })
        };
        let bases = self.bases();
        let mut trees = bases.led_by(&agent.session_id);
        let at = |folder: &Path| folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
        let its = at(&target.cwd);
        // In doubt, all of them.
        if trees.iter().any(|tree| at(&tree.folder) == its) {
            trees.retain(|tree| at(&tree.folder) == its);
        }
        let mut sessions = vec![agent.session_id.clone()];
        let mut folders = vec![agent.cwd.clone(), target.cwd.clone()];
        for tree in &trees {
            let (more, theirs) = bases.who_worked_on(tree);
            sessions.extend(more);
            folders.extend(theirs);
        }
        let stands = |max_age| match self.agents.stand_now(handle, max_age, &sessions, &folders) {
            Stand::Rests => None,
            Stand::Moved => Some(Again::Moved),
            Stand::Works(agent) => Some(Again::Held(HeldMerge::Works { agent })),
            Stand::Asks(agent) => Some(Again::Held(HeldMerge::Asks { agent })),
            Stand::Unlisted(why) => Some(unread(why)),
        };
        // Held for long, it is looked at again and again: the last listing will do.
        if let Some(again) = stands(LOOKS_AGAIN) {
            return again;
        }
        let Some(git) = self.git.as_deref() else {
            return Again::Moved;
        };
        let own = trees.iter().flat_map(|tree| bases.on(tree));
        let own = own.filter(|(_, seat)| seat.own && seat.folder.is_dir());
        let own = own.map(|(record, seat)| (record.name.as_str(), &seat.folder, Some(seat)));
        for (whose, folder, seat) in [(name.as_str(), &target.cwd, None)].into_iter().chain(own) {
            match git.uncommitted(folder) {
                Ok(files) if files.is_empty() => {}
                Ok(files) => {
                    return Again::Held(HeldMerge::Files {
                        agent: whose.to_owned(),
                        count: files.len(),
                    });
                }
                Err(error) => return unread(error.reason()),
            }
            let Some(seat) = seat else { continue };
            match git.undelivered(folder, &seat.branch) {
                Ok(files) if files.is_empty() => {}
                Ok(_) => return Again::Moved,
                Err(error) => return unread(error.reason()),
            }
        }
        // It goes, unless the sessions as they are now say otherwise.
        if let Some(again) = stands(Duration::ZERO) {
            return again;
        }
        if target.tip().as_deref() == Some(tip) {
            Again::Same
        } else {
            Again::Moved
        }
    }

    fn waiting(&self) -> std::sync::MutexGuard<'_, HashMap<String, Waiting>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Why the merge the rules allow of the work of `session`, at `tip`, does not go.
    pub(crate) fn why_not_merged(&self, session: &str, tip: &str) -> Option<HeldMerge> {
        let waiting = self.waiting();
        let its = waiting.get(session).filter(|its| its.tip == tip)?;
        Some(its.why.clone())
    }

    /// Notes that a merge does not go now, and says it in the Journal: once for each tip
    /// and kind of reason, and never as the attempt of that tip.
    fn hold(&self, agent: &AgentCard, target: &Target, tip: &str, why: HeldMerge) {
        let (kind, words) = (why.kind(), why.journal());
        let its = Waiting {
            tip: tip.to_owned(),
            why,
            at: Instant::now(),
        };
        let new = self.waiting().insert(agent.session_id.clone(), its);
        let new = new.is_none();
        let said = self.lock().journal_has(&target.repo_key(), tip, kind);
        if !said.unwrap_or(true) {
            tracing::info!(branch = %target.branch, kind, "an automatic merge is held");
            self.write(target, tip, kind, false, true, &words);
        } else if new {
            // Whoever watches knows then that there is one to look at again.
            self.assessments.rules().notify();
        }
    }

    /// Forgets the merges held for a work that is none of `finished`: its agent is at it
    /// again, or somebody merged it.
    fn forget_held(&self, finished: &[AgentCard]) {
        let there = |session: &String| finished.iter().any(|card| card.session_id == *session);
        self.waiting().retain(|session, _| there(session));
    }

    fn waits(&self) -> std::sync::MutexGuard<'_, HashMap<(String, String), Instant>> {
        self.waits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Lets the merges that waited long enough be looked at again, in a turn that looks at
    /// the `whole` of the finished work. One that looks at a single repository, or at the
    /// merges that are held, would forget the wait of a merge it does not look at, which
    /// nothing would wake any more: its time stays due, and the next turn is its own.
    fn look_again(&self, whole: bool) {
        if whole {
            self.waits()
                .retain(|_, looked| looked.elapsed() < self.look_again);
        }
    }

    /// In how long the first of the merges that wait is to be looked at again.
    fn next_look(&self) -> Option<Duration> {
        let waits = self.waits();
        let left = waits.values();
        left.map(|looked| self.look_again.saturating_sub(looked.elapsed()))
            .min()
    }

    /// Merges what the rules allow by themselves, once per tip. Blocking.
    pub(crate) fn merge_by_rules(
        self: &Arc<Self>,
        handle: &tokio::runtime::Handle,
        cards: &[AgentCard],
        stop: &watch::Receiver<bool>,
    ) {
        self.withdraw_merges(cards);
        self.look_at_proofs(cards);
        for agent in cards.iter().filter(|agent| agent.finished_work) {
            if *stop.borrow() {
                return;
            }
            let id = &agent.session_id;
            let Some((target, tip, asked)) = self.allowed(agent) else {
                self.waiting().remove(id);
                continue;
            };
            let lately = |its: &Waiting| its.tip == tip && its.at.elapsed() < JUST_LOOKED;
            if self.waiting().get(id).is_some_and(lately) {
                continue;
            }
            // Its checks were not over a moment ago.
            if self.waits().contains_key(&(target.repo_key(), tip.clone())) {
                continue;
            }
            // An advice is no act: it is proposed, and the person's yes merges as they do.
            if matches!(asked, by_setting::Try::Propose(_)) {
                if let by_setting::Try::Propose(reason) = self.proven(agent, &target, &tip, asked) {
                    self.propose_merge(agent, &target, &tip, &reason);
                }
                continue;
            }
            // Before anything is read again: a merge that waited for another one would go
            // on what was read before it.
            let turn = self.turn_in(&target.repo_root);
            let _one_at_a_time = turn.lock().unwrap_or_else(PoisonError::into_inner);
            if self.was_tried(&target, &tip) {
                continue;
            }
            let leash = self.agents.leash();
            let again = leash.hold(|| self.read_anew(handle, agent, &target, &tip));
            // What ends with volee says nothing of this work.
            if *stop.borrow() {
                return;
            }
            match again {
                Again::Same => {}
                Again::Moved => continue,
                Again::Held(why) => {
                    self.hold(agent, &target, &tip, why);
                    continue;
                }
            }
            // The proof of the declared check, on what is there now (ADR 0079, 5.4).
            let by_setting::Try::Merge(reason) = self.proven(agent, &target, &tip, asked) else {
                continue;
            };
            self.waiting().remove(id);
            let done = self.merge_in_turn(agent, &target, By::Rule(&reason), &tip);
            tracing::info!(branch = %target.branch, ok = done.ok, "automatic merge");
        }
    }

    // ---- fix ------------------------------------------------------------

    /// What says the agent took a message carrying `nonce`: the nonce in its
    /// transcript, or the agent turning to working.
    fn confirmation<'a>(
        &self,
        handle: &'a tokio::runtime::Handle,
        agent: &AgentCard,
        nonce: String,
    ) -> impl FnMut() -> bool + 'a {
        let was_working = matches!(agent.state, AgentState::Working);
        self.confirmation_of(handle, &agent.cwd, &agent.session_id, was_working, nonce)
    }

    /// [`Self::confirmation`] for the session `id` in `cwd`.
    fn confirmation_of<'a>(
        &self,
        handle: &'a tokio::runtime::Handle,
        cwd: &Path,
        id: &str,
        was_working: bool,
        nonce: String,
    ) -> impl FnMut() -> bool + 'a {
        let transcript = self
            .projects
            .as_deref()
            .and_then(|projects| crate::transcript::locate(projects, cwd, id));
        let before = transcript
            .as_ref()
            .and_then(|path| std::fs::metadata(path).ok())
            .map_or(0, |meta| meta.len());
        let (agents, id, marker) = (Arc::clone(&self.agents), id.to_owned(), nonce);
        let mut last_state_check = Instant::now();
        move || {
            if let Some(path) = &transcript
                && tail_has(path, before, &marker)
            {
                return true;
            }
            // The agent turning to working is the other sign, for an agent
            // that was not working when the message was sent.
            if !was_working && last_state_check.elapsed() >= Duration::from_secs(1) {
                last_state_check = Instant::now();
                let state = handle.block_on(agents.state_of(&id, Duration::from_millis(500)));
                return matches!(state, Some(AgentState::Working));
            }
            false
        }
    }

    /// Tells a session its role now, because the person asked: on its socket
    /// if it runs, never by resuming it. Blocking.
    pub(crate) fn tell_role(
        &self,
        handle: &tokio::runtime::Handle,
        agent: &AgentCard,
        text: &str,
    ) -> Done {
        let refuse = |message: &str| Done {
            ok: false,
            message: message.to_owned(),
        };
        let Some(pid) = agent.pid.filter(|_| agent.alive) else {
            return refuse(
                "the session is not running: volee does not wake it, the notice waits for its next turn",
            );
        };
        let Some(_held) = self.handing.take(&agent.session_id) else {
            return refuse("its settings are being changed; the notice waits for its next turn");
        };
        // The notice went with its work.
        if let Some(why) = self.went_on(&subject_of(agent)) {
            return refuse(&format!("{why}; the notice waits for its next turn"));
        }
        let nonce = self.nonce();
        let mut confirmed = self.confirmation(handle, agent, nonce.clone());
        let line = format!("{text}\n\n(volee message {nonce})");
        match fix::tell(pid, &line, &self.timing, &mut confirmed) {
            Ok(message) => Done { ok: true, message },
            Err(why) => Done {
                ok: false,
                message: format!("{why}; the notice waits for its next turn"),
            },
        }
    }

    /// A mark no other text carries.
    pub(crate) fn nonce(&self) -> String {
        format!(
            "{:x}{:x}",
            now() & 0xffff_ffff,
            self.counter.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// The session that has the work of `session` now, when it is another one.
    pub(crate) fn end_of(&self, session: &str) -> Option<String> {
        let ways = crate::follow::Ways::read(&self.lock());
        ways.left(session).then(|| ways.end(session).to_owned())
    }

    /// Why a session is not started again, nor told anything: its work goes on
    /// in another one (ADR 0063), or may in a moment. Asked once the session is
    /// held: it can go on elsewhere while another hand has it. Blocking.
    fn went_on(&self, subject: &fix::Subject) -> Option<String> {
        let session = subject.session_id.as_str();
        let store = self.lock();
        let ways = crate::follow::Ways::read(&store);
        if ways.left(session) {
            let end: String = ways.end(session).chars().take(8).collect();
            return Some(format!(
                "its conversation goes on in another session ({end})"
            ));
        }
        // The program that ran it runs another one already.
        let digest = self.agents.digests().of(&store, session);
        // Claude Code takes a moment to answer.
        drop(store);
        if let Some(left) = &digest.left {
            let ago = crate::acts::now_ms() - left.at;
            let cut = i64::try_from(self.timing.cut.as_millis()).unwrap_or(i64::MAX);
            let why = just_ended(left.reason.as_deref(), ago, cut);
            return why.map(str::to_owned);
        }
        // Moved to the background, it says nothing: started again, there would
        // be two of it.
        let follows = ways.follows(session);
        let seen = proof::may_be_moving(&digest, follows, proof::programs);
        let mut unread = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        let moving = may_move(&mut unread, session, seen, crate::acts::now_ms());
        drop(unread);
        (moving && !self.runs(subject)).then(|| {
            let what = if seen.is_none() {
                "whether its program still runs cannot be read"
            } else {
                "its program runs, and Claude Code does not list it"
            };
            format!("{what}: it may go on in another session. Try again in a moment")
        })
    }

    /// Hands `text` to a session, once (ADR 0051). `claim` is asked right
    /// before, when nobody else hands it anything: `false` hands nothing
    /// over. A stopped session is started again only `again`. Blocking.
    pub(crate) fn hand(
        &self,
        subject: &fix::Subject,
        (text, again): (&str, bool),
        claim: impl FnOnce() -> bool,
    ) -> Option<fix::Handed> {
        let _held = self.handing.unless_claimed(&subject.session_id)?;
        if self.went_on(subject).is_some() {
            return None;
        }
        claim().then(|| fix::hand(subject, (text, again), &self.timing, self.resumer.as_ref()))
    }

    /// Where the transcripts are.
    pub(crate) fn projects(&self) -> Option<&Path> {
        self.projects.as_deref()
    }

    /// Keeps `session` for a client that starts it again (ADR 0052).
    pub(crate) fn claim(&self, session: &str) -> Result<(), String> {
        self.handing.claim(session, For::Start)
    }

    /// Keeps `session` for a client that releases it (ADR 0050).
    pub(crate) fn claim_to_end(&self, session: &str) -> Result<(), String> {
        self.handing.claim(session, For::End)
    }

    /// Keeps `session` for a change of its settings, until [`Self::change_is_over`]
    /// (ADR 0067).
    pub(crate) fn claim_to_change(&self, session: &str) -> Result<(), String> {
        self.handing.claim(session, For::Change)
    }

    /// Keeps the copy an agent goes on in as well: from the moment volee knows
    /// that it is that agent, what waits is for it.
    pub(crate) fn claim_copy(&self, copy: &str) -> Result<(), String> {
        if self.handing.changes(copy) {
            return Ok(());
        }
        self.claim_to_change(copy)
    }

    /// Keeps `session` while nobody can read whether its settings are being changed,
    /// until [`Self::read_again`].
    pub(crate) fn claim_unread(&self, session: &str) -> Result<(), String> {
        self.handing.claim(session, For::Unread)
    }

    /// It is known again whether the settings of `session` are being changed, or it
    /// was seen running.
    pub(crate) fn read_again(&self, session: &str) {
        self.handing.end(session, false, |what| what == For::Unread);
    }

    /// The change of `session` is over.
    pub(crate) fn change_is_over(&self, session: &str) {
        self.handing.end(session, false, |what| what == For::Change);
    }

    /// Keeps the session of a lead while it gets a fresh conversation, until
    /// [`Self::fresh_is_over`] (ADR 0080).
    pub(crate) fn claim_for_fresh(&self, session: &str) -> Result<(), String> {
        self.handing.claim(session, For::Fresh)
    }

    /// The lead of `session` has its fresh conversation, or keeps the one it had.
    pub(crate) fn fresh_is_over(&self, session: &str) {
        self.handing.end(session, false, |what| what == For::Fresh);
    }

    /// Whether an agent runs, read again now: the view can be late.
    pub(crate) fn runs(&self, agent: &fix::Subject) -> bool {
        self.resumer.liveness(agent).0
    }

    /// Whether a client starts or ends `session`.
    pub(crate) fn claimed(&self, session: &str) -> bool {
        self.handing.claimed(session)
    }

    /// Why the agent `name` of `session` comes back though nothing of it runs, and
    /// where that is decided when it lasts.
    pub(crate) fn comes_back(&self, session: &str, name: &str) -> Option<String> {
        Some(match self.handing.comes_back(session)? {
            For::Start | For::End | For::Folder => {
                format!("{name} is being started again. Try again in a moment")
            }
            For::Change => format!(
                "volee stopped {name} to change its settings, and brings it back. Try again in a \
                 moment. If that lasts, `volee tune {}` says what holds it, and how to say that \
                 it is gone",
                volee_mux::shell::quote(name)
            ),
            For::Unread => format!(
                "volee cannot read which agents it stopped to change their settings, and {name} \
                 may be one: the Journal says which file, and what to do"
            ),
            For::Fresh => format!(
                "volee gives {name} a fresh conversation. Try again in a moment: what is written \
                 to it waits"
            ),
        })
    }

    /// Keeps `agents`, by session and name, while the worktree they worked in is
    /// removed: nothing starts one there until what this gives is dropped.
    ///
    /// # Errors
    ///
    /// Which of them comes back there, though it may not run now.
    pub(crate) fn go_with_their_folder(
        &self,
        agents: &[(String, String)],
    ) -> Result<Vec<Going<'_>>, String> {
        let going = |(session, name): &(String, String)| {
            self.handing.goes_with_its_folder(session).ok_or_else(|| {
                self.comes_back(session, name)
                    .unwrap_or_else(|| format!("{name} is being handed a message"))
            })
        };
        agents.iter().map(going).collect()
    }

    /// Keeps `session` for the client that ended it (ADR 0050).
    pub(crate) fn keep(&self, session: &str) -> Result<(), String> {
        self.handing.keep(session)
    }

    /// The client is done with `session`; whether it had it.
    pub(crate) fn release(&self, session: &str, started: bool) -> bool {
        self.handing.release(session, started)
    }

    /// Whether the transcript of `session` shows by now that the agent took
    /// the text that carries `nonce`.
    pub(crate) fn transcript_took(
        &self,
        search: &mut crate::transcript::Search,
        session: &str,
        nonce: &str,
    ) -> bool {
        self.projects
            .as_deref()
            .is_some_and(|projects| search.look(projects, session, nonce))
    }

    /// Gives `parent` a report on the agents under it, waking it: on its
    /// socket when its session runs, by resuming it when it stopped
    /// (ADR 0030). `text` makes the words from the nonce the transcript is
    /// searched for. Blocking. `Ok` says how it arrived, proven by the
    /// transcript or by the agent turning to working.
    pub(crate) fn deliver_report(
        &self,
        handle: &tokio::runtime::Handle,
        subject: &fix::Subject,
        working: bool,
        text: impl FnOnce(&str) -> String,
    ) -> Result<String, String> {
        let nonce = self.nonce();
        let words = text(&nonce);
        let Some(_held) = self.handing.take(&subject.session_id) else {
            return Err("its settings are being changed".to_owned());
        };
        if let Some(why) = self.went_on(subject) {
            return Err(why);
        }
        let mut confirmed =
            self.confirmation_of(handle, &subject.cwd, &subject.session_id, working, nonce);
        match fix::deliver_text(
            subject,
            &words,
            &self.timing,
            self.resumer.as_ref(),
            &mut confirmed,
        ) {
            fix::Outcome::Delivered(fix::Via::Socket, _) => Ok("socket".to_owned()),
            fix::Outcome::Delivered(fix::Via::Resume, said) => {
                // A resume that exits well started the session with the
                // text: its transcript shows it within seconds.
                let start = Instant::now();
                while start.elapsed() < self.timing.confirm_within * 3 {
                    if confirmed() {
                        return Ok("its stopped session resumed".to_owned());
                    }
                    std::thread::sleep(self.timing.poll);
                }
                // Not resumed again: that would say it twice.
                tracing::warn!(%said, "a resumed parent's transcript does not show the report");
                Ok("its stopped session resumed, NOT yet seen in its transcript".to_owned())
            }
            fix::Outcome::NotDelivered(why) => Err(why),
        }
    }

    /// Sends `request` to the agent and confirms it arrived. Blocking.
    pub(crate) fn ask_fix(
        &self,
        handle: &tokio::runtime::Handle,
        agent: &AgentCard,
        request: &str,
    ) -> Done {
        let target = Target::of(agent);
        let request = request.trim();
        if request.is_empty() {
            return Done {
                ok: false,
                message: "there is nothing to send".to_owned(),
            };
        }
        let nonce = self.nonce();
        let subject = subject_of(agent);
        let Some(_held) = self.handing.take(&agent.session_id) else {
            return Done {
                ok: false,
                message: "Fix request NOT delivered: its settings are being changed".to_owned(),
            };
        };
        if let Some(why) = self.went_on(&subject) {
            return Done {
                ok: false,
                message: format!("Fix request NOT delivered: {why}"),
            };
        }
        let mut confirmed = self.confirmation(handle, agent, nonce.clone());
        let outcome = fix::deliver(
            &subject,
            request,
            &nonce,
            &self.timing,
            self.resumer.as_ref(),
            &mut confirmed,
        );
        let ok = outcome.delivered();
        let said = match &outcome {
            fix::Outcome::Delivered(via, message) => {
                format!("Fix request delivered ({}). {message}", via.word())
            }
            fix::Outcome::NotDelivered(message) => format!("Fix request NOT delivered: {message}"),
        };
        if let Some(target) = &target {
            let tip = target.tip().unwrap_or_default();
            self.write(target, &tip, "fix", ok, false, &said);
        }
        Done { ok, message: said }
    }
}

/// Whether the transcript, past byte `from`, has `needle`.
fn tail_has(path: &Path, from: u64, needle: &str) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    if file.seek(SeekFrom::Start(from)).is_err() {
        return false;
    }
    let mut bytes = Vec::new();
    if file.read_to_end(&mut bytes).is_err() {
        return false;
    }
    String::from_utf8_lossy(&bytes).contains(needle)
}

/// Merges, by the rules, what they allow, each time the agents change. One repository
/// beside the other: git may be silent in one of them.
pub(crate) async fn watch_auto_merge(
    actions: Arc<Actions>,
    agents: Arc<Agents>,
    mut stop: watch::Receiver<bool>,
) {
    let mut revisions = agents.subscribe();
    // The rules changing (auto_merge turned on) is a reason to look again.
    let mut rules = actions.assessments.rules().subscribe();
    let mut merging = ByRepo::default();
    let mut over: Option<PathBuf> = None;
    let mut held_only = false;
    let handle = tokio::runtime::Handle::current();
    loop {
        let (only, held) = (over.take(), std::mem::take(&mut held_only));
        actions.look_again(only.is_none() && !held);
        // Work that moved since git was read is not finished in it.
        if let Some(Now {
            mut view, unread, ..
        }) = agents.now().await
        {
            view.agents.retain(|agent| agent.finished_work);
            actions.forget_held(&view.agents);
            view.agents
                .retain(|agent| !unread.contains(&agent.session_id));
            if held {
                // Nothing changed for the others: asking git about them is for nothing.
                let waiting = actions.waiting();
                view.agents
                    .retain(|agent| waiting.contains_key(&agent.session_id));
            }
            let (actions, stopping) = (Arc::clone(&actions), stop.clone());
            let handle = handle.clone();
            merging.each(view.agents, only.as_deref(), move |cards| {
                actions.merge_by_rules(&handle, cards, &stopping);
            });
        }
        let waits = !actions.waiting().is_empty();
        let next = actions.next_look();
        tokio::select! {
            root = merging.over() => over = Some(root),
            // Nothing says that a file is gone, nor that git answers again.
            () = tokio::time::sleep(LOOKS_AGAIN), if waits => held_only = true,
            moved = revisions.changed() => if moved.is_err() { return },
            // The checks of a pull request say nothing here when they are over.
            () = tokio::time::sleep(next.unwrap_or_default()), if next.is_some() => {}
            moved = rules.changed() => if moved.is_err() { return },
            _ = stop.changed() => return,
        }
    }
}

mod by_setting;
#[cfg(test)]
mod checks_tests;
#[cfg(test)]
pub(crate) mod tests;
