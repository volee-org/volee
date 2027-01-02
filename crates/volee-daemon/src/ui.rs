//! The snapshot the terminal interface draws: the agents view joined to the
//! held requests, to what hooks say of subagents, to the transcripts' model
//! and context, and to the external agent registry for who works for whom.
//!
//! One task keeps the last snapshot and publishes a new one only when it
//! differs, so that an interface has nothing to redraw while nothing changes.

mod born;
pub(crate) mod conversation;
mod launched;
#[cfg(test)]
mod one_line;
mod plumage;
pub(crate) mod programs;
mod real;
mod records;
mod registry;
pub(crate) mod roles;
mod shown;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use tokio::sync::{Notify, watch};
use volee_core::state::AgentState;
use volee_proto::act::Acted;
use volee_proto::again::Start;
use volee_proto::methods::{AgentCard, Empty, Method};
use volee_proto::records::{
    Came, CameParams, CloseMissionParams, CloseParams, EndingParams, LaunchRecord, SaidSession,
};
use volee_proto::roles::{LinkParams, Linked, Role, RoleRecord, RoleSource};
use volee_proto::rpc::{Notification, RpcError, Version2};
use volee_proto::ui::{
    AgentPanes, Changes, DecisionCard, DescribedBy, Description, Drone, MissionCard, PaneInfo,
    PaneParams, Place, Snapshot, TakenOver, UI_SNAPSHOT, UiAgent, UiSubscribe,
};
use volee_proto::waits::Focus;
use volee_store::{ClosedMission, LetterState, Store};

use crate::agents_view::{About, Agents, Now};
use crate::chime::{Chime, GitRead, Heard, Moment, Rung};
use crate::decisions::Decisions;
use crate::digest::{Digest, Digests};
use crate::error::DaemonError;
use crate::notify::{Notifier, Told};
use volee_proto::prepare::Preparation;

use crate::prepare::Preparations;
use crate::server::{Shared, response, send};
use crate::support::blocking;
use crate::transcript::{self, Meta};

/// How often the programs of the agents are looked at while an interface is
/// open.
const PROGRAMS_EVERY: Duration = Duration::from_secs(5);
/// How long after a change the snapshot is built, so that a burst of hook
/// events is told once.
const SETTLE: Duration = Duration::from_millis(100);

/// How many closed missions an interface is told of.
const CLOSED: u32 = 50;
/// The longest summary kept of a closed mission.
const SUMMARY: usize = 200;
/// What was last read of a session that was listed.
#[derive(Default)]
struct Seen {
    repo: Option<String>,
    branch: Option<String>,
}

/// How long what the settings files said of a window is taken as it is.
const SETTINGS_EVERY: Duration = Duration::from_secs(30);

/// A launched session that is not listed and said nothing for this long has
/// ended: a new one is listed well before that.
const SILENT_MS: i64 = 60_000;

/// The files beside the daemon's own that the snapshot reads, both read only.
#[derive(Clone, Debug, Default)]
pub struct UiFiles {
    /// Claude Code's `projects` directory, for the model and context of each
    /// session.
    pub projects: Option<PathBuf>,
    /// The external agent registry, for the lead and mission links of what
    /// volee did not launch. None unless the person names one.
    pub external_registry: Option<PathBuf>,
    /// `roles.json`, where the roles the person linked are kept. None: the
    /// daemon cannot link.
    pub roles_file: Option<PathBuf>,
    /// The port the daemon receives hooks on; set by the daemon itself.
    pub hook_port: Option<u16>,
}

/// The interfaces that are open. Counted by hand: parts of the daemon read
/// the snapshots too, and nobody looks at those.
#[derive(Clone, Default)]
struct Open(Arc<Mutex<Windows>>);

/// The open interfaces, by a number of their own.
#[derive(Debug, Default)]
struct Windows {
    last: u64,
    open: HashMap<u64, Option<u32>>,
    /// The processes whose terminal said that it lost the focus.
    unfocused: HashSet<u32>,
}

impl Open {
    fn windows(&self) -> std::sync::MutexGuard<'_, Windows> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One more, of the process `pid`, until what this returns is dropped.
    fn enter(&self, pid: Option<u32>) -> OpenGuard {
        let mut windows = self.windows();
        windows.last += 1;
        let id = windows.last;
        windows.open.insert(id, pid);
        OpenGuard(self.clone(), id)
    }

    fn any(&self) -> bool {
        !self.windows().open.is_empty()
    }

    /// Whether one is open in the process `pid`.
    fn is_in(&self, pid: u32) -> bool {
        self.windows().open.values().any(|open| *open == Some(pid))
    }

    /// What the terminal of `pid` says of its focus.
    fn focus(&self, pid: u32, focused: bool) {
        let mut windows = self.windows();
        if focused {
            windows.unfocused.remove(&pid);
        } else if windows.open.values().any(|open| *open == Some(pid)) {
            windows.unfocused.insert(pid);
        }
    }

    /// Whether one may be looked at: one that never spoke of its focus is.
    fn looked_at(&self) -> bool {
        let windows = self.windows();
        let mut open = windows.open.values();
        open.any(|pid| pid.is_none_or(|pid| !windows.unfocused.contains(&pid)))
    }
}

struct OpenGuard(Open, u64);

impl Drop for OpenGuard {
    fn drop(&mut self) {
        let mut windows = self.0.windows();
        if let Some(Some(pid)) = windows.open.remove(&self.1)
            && !windows.open.values().any(|open| *open == Some(pid))
        {
            windows.unfocused.remove(&pid);
        }
    }
}

/// What the connections read.
pub(crate) struct Ui {
    latest: watch::Receiver<Option<Arc<Snapshot>>>,
    /// The reading of git the last snapshot was built from.
    built: watch::Receiver<u64>,
    agents: Arc<Agents>,
    sources: Arc<Sources>,
    /// Grows when a launch record changes.
    launched: watch::Sender<u64>,
    /// Told when an interface opens: only then are the programs looked at.
    opened: Arc<Notify>,
    /// The interfaces open now.
    open: Open,
}

impl Ui {
    /// A receiver that wakes when a launch record changes: the task an agent
    /// was given is among them.
    pub(crate) fn launches(&self) -> watch::Receiver<u64> {
        self.launched.subscribe()
    }

    /// Whether the process `peer` has an open interface: what the daemon sees, not
    /// what the process says of itself.
    pub(crate) fn is_open_in(&self, peer: Option<u32>) -> bool {
        peer.is_some_and(|pid| self.open.is_in(pid))
    }

    /// Whether an interface is open at all: the daemon starts nobody without one.
    pub(crate) fn is_open_somewhere(&self) -> bool {
        self.open.any()
    }
}

/// Where a snapshot comes from, besides the view and the held requests.
struct Sources {
    files: UiFiles,
    store: Option<Mutex<Store>>,
    digests: Arc<Digests>,
    /// Where each session's transcript is, and what it said when last read.
    transcripts: Mutex<HashMap<String, CachedMeta>>,
    /// What the settings in force said of the auto-compact window of each session,
    /// and when they were read.
    windows: Mutex<HashMap<String, (std::time::Instant, crate::weight::Said)>>,
    /// The launched sessions this daemon saw listed: once one is not, it
    /// ended, and keeps the repository and the branch it was last seen on.
    listed: Mutex<HashMap<String, Seen>>,
    /// The listed sessions that nothing proves to be of their launch.
    doubts: Mutex<born::Doubts>,
    /// The programs that ran the hooks of a launch with no session yet.
    hooks: Mutex<born::Hooks>,
    /// The process table and when it was last read.
    processes: Mutex<(Option<std::time::Instant>, programs::Table)>,
    /// The programs each session's agent launched, running and ended.
    programs: Mutex<HashMap<String, Vec<Drone>>>,
    /// The commands each session's agent waits for, as last seen in the process table.
    in_front: Mutex<HashMap<String, Vec<Drone>>>,
    /// When this machine and the daemon started and stopped (ADR 0052).
    life: crate::again::Lifetime,
    /// Who goes on in another session (ADR 0063).
    followed: Mutex<crate::follow::proof::Memory>,
    /// The deliveries the journal had when it was last read, and the id of its
    /// last entry then.
    delivered: Mutex<(i64, Vec<volee_store::Delivery>)>,
    /// Where the folders reached through a link really are.
    real: real::Folders,
}

#[derive(Clone)]
struct CachedMeta {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    meta: Option<Meta>,
    /// When its last turn was cut.
    cut: Option<i64>,
}

impl Ui {
    /// Whether somebody ended `session` since `at`.
    pub(crate) fn was_ended(&self, session: &str, at: i64) -> bool {
        self.sources
            .reports()
            .is_some_and(|reports| reports.was_ended(session, at))
    }

    /// Something the snapshot shows moved outside the hooks: a message
    /// (ADR 0051), an agent resumed or left ended (ADR 0052).
    pub(crate) fn look_again(&self) {
        self.launched.send_modify(|count| *count += 1);
    }

    /// One whose snapshot stays as given, whatever is recorded after it.
    #[cfg(test)]
    pub(crate) fn late(snapshot: Snapshot, files: UiFiles, store: Store) -> Self {
        Self {
            latest: watch::channel(Some(Arc::new(snapshot))).1,
            built: watch::channel(0).1,
            agents: Arc::new(Agents::none()),
            sources: Arc::new(Sources {
                files,
                store: Some(Mutex::new(store)),
                digests: Arc::default(),
                transcripts: Mutex::default(),
                windows: Mutex::default(),
                doubts: Mutex::default(),
                hooks: Mutex::default(),
                listed: Mutex::default(),
                processes: Mutex::default(),
                programs: Mutex::default(),
                in_front: Mutex::default(),
                life: crate::again::Lifetime::default(),
                followed: Mutex::default(),
                delivered: Mutex::default(),
                real: real::Folders::default(),
            }),
            launched: watch::channel(0).0,
            opened: Arc::default(),
            open: Open::default(),
        }
    }

    /// The launches, as they are written now.
    pub(crate) fn launch_store(&self) -> LaunchStore {
        LaunchStore(Arc::clone(&self.sources))
    }

    /// The roles that were linked, as the files say them now.
    pub(crate) fn roles(&self) -> volee_proto::roles::RolesFile {
        self.sources.roles()
    }

    /// The newest snapshot: what the screen shows. Its states are of the newest
    /// listing and its numbers of the last reading of git. An act judged on those
    /// waits for [`Self::caught_up`] first, and what acts by itself looks at
    /// [`UiAgent::unread`].
    pub(crate) fn newest(&self) -> Option<Arc<Snapshot>> {
        self.latest.borrow().clone()
    }

    /// The newest snapshot, with the roles as they are recorded now: a role
    /// just linked, or taken back, counts before the next snapshot shows it.
    pub(crate) fn with_roles(&self) -> Option<Arc<Snapshot>> {
        let mut snapshot = self.newest()?;
        if self.sources.files.roles_file.is_some() {
            let now = Arc::make_mut(&mut snapshot);
            if let Some(store) = self.sources.store() {
                crate::follow::Ways::read(&store).on(now);
            }
            roles::apply(&self.sources.roles(), &mut now.agents, &mut now.missions);
            self.sources.mark_ended(&mut now.agents);
        }
        self.sources
            .mark_names(&mut Arc::make_mut(&mut snapshot).missions);
        Some(snapshot)
    }

    /// Waits until git was read for every state listed before the call, where the act is
    /// made, and the snapshot says so: the person acts on what they see, so an act is not refused
    /// for a state that is over, nor made on an agent that went back to work.
    ///
    /// # Errors
    ///
    /// git did not answer in time, or the sessions cannot be listed: nothing is
    /// judged on what may be over.
    pub(crate) async fn caught_up(&self, about: &About) -> Result<(), DaemonError> {
        self.agents.settled(about).await?;
        let reading = self.agents.reading();
        let mut built = self.built.clone();
        let built = built.wait_for(|last| *last >= reading);
        match tokio::time::timeout(self.agents.patience(), built).await {
            Ok(Ok(_)) => Ok(()),
            // The other end goes only when the daemon stops.
            _ => Err(self.agents.no_answer(about)),
        }
    }

    /// The snapshots, as they are published.
    pub(crate) fn snapshots(&self) -> watch::Receiver<Option<Arc<Snapshot>>> {
        self.latest.clone()
    }
}

/// The one session `who` names, by name, id or the start of its id.
pub(crate) fn session_named(who: &str, snapshot: &Snapshot) -> Result<String, String> {
    roles::session_of(who, &snapshot.agents)
}

/// Starts the task that keeps the snapshot, when there is an agents view.
#[allow(clippy::too_many_arguments)]
pub(crate) fn start(
    shared: &Arc<Shared>,
    agents: Option<Arc<Agents>>,
    decisions: Option<Arc<Decisions>>,
    database: Option<&Path>,
    files: UiFiles,
    notifier: Option<Notifier>,
    described: Option<watch::Receiver<u64>>,
    chime: Option<Chime>,
    stop: &watch::Receiver<bool>,
) -> Option<(Arc<Ui>, tokio::task::JoinHandle<()>)> {
    let agents = agents?;
    let store = database.and_then(|database| match Store::open(database) {
        Ok(store) => Some(Mutex::new(store)),
        Err(error) => {
            tracing::warn!(%error, "the interface cannot read hook events");
            None
        }
    });
    let state = files.roles_file.as_deref().and_then(Path::parent);
    let life = state.map_or_else(Default::default, crate::again::Lifetime::start);
    if let Some(dir) = state.map(Path::to_path_buf) {
        let mut stop = stop.clone();
        tokio::spawn(async move {
            while tokio::time::timeout(crate::again::BEAT, stop.changed())
                .await
                .is_err()
            {
                life.beat(&dir);
            }
            life.beat(&dir);
        });
    }
    let (launched, seen_launches) = watch::channel(0);
    let sources = Arc::new(Sources {
        real: real::Folders::waking(launched.clone()),
        life,
        files,
        store,
        digests: Arc::clone(agents.digests()),
        transcripts: Mutex::default(),
        windows: Mutex::default(),
        doubts: Mutex::default(),
        hooks: Mutex::default(),
        listed: Mutex::default(),
        processes: Mutex::default(),
        programs: Mutex::default(),
        in_front: Mutex::default(),
        followed: Mutex::default(),
        delivered: Mutex::default(),
    });
    let (sender, latest) = watch::channel(None);
    let (built, last_built) = watch::channel(0);
    let opened = Arc::new(Notify::new());
    let open = Open::default();
    let task = tokio::spawn(feed(
        Arc::clone(shared),
        Arc::clone(&agents),
        decisions,
        Arc::clone(&sources),
        (sender, built),
        seen_launches,
        described,
        notifier,
        chime,
        Arc::clone(&opened),
        open.clone(),
        stop.clone(),
    ));
    Some((
        Arc::new(Ui {
            latest,
            built: last_built,
            agents,
            sources,
            launched,
            opened,
            open,
        }),
        task,
    ))
}

/// Waits for the next tick of an optional counter.
async fn changed(receiver: &mut Option<watch::Receiver<u64>>) {
    match receiver {
        Some(receiver) => {
            if receiver.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
        None => std::future::pending().await,
    }
}

/// What is known of the agents. Before the first reading is over, the listing is
/// published before git is read, and that is worth showing.
async fn current(agents: &Arc<Agents>, readings: &mut Option<watch::Receiver<u64>>) -> Now {
    loop {
        if let Some(now) = agents.now().await {
            return now;
        }
        tokio::select! {
            () = changed(readings) => {}
            _ = agents.latest() => {}
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // One loop.
async fn feed(
    shared: Arc<Shared>,
    agents: Arc<Agents>,
    decisions: Option<Arc<Decisions>>,
    sources: Arc<Sources>,
    (sender, built_from): (watch::Sender<Option<Arc<Snapshot>>>, watch::Sender<u64>),
    records: watch::Receiver<u64>,
    described: Option<watch::Receiver<u64>>,
    notifier: Option<Notifier>,
    chime: Option<Chime>,
    opened: Arc<Notify>,
    open: Open,
    mut stop: watch::Receiver<bool>,
) {
    let mut readings = Some(agents.subscribe());
    let mut hooks = Some(agents.subscribe_hooks());
    let mut states = Some(agents.subscribe_states());
    let mut held = decisions.as_ref().map(|decisions| decisions.subscribe());
    let preparations = shared.preparations.get().cloned();
    let mut preparing = preparations.as_ref().map(|all| all.subscribe());
    let mut launched = Some(records);
    let mut asked = Some(shared.questions.subscribe());
    let mut described = described;
    let mut revision = 0;
    let mut published = Snapshot::default();
    let started = shared.started_at.as_millis();
    let mut told = Told::new(started);
    let quiet_ended = sources.store().map(|store| crate::chime::read_end(&store));
    let mut heard = Heard::new(started).since(quiet_ended.unwrap_or_default());
    // When a question left to its lead starts to call the person, or one that
    // nobody answered calls again, or the quiet hours end.
    let mut rings_at = None::<i64>;
    loop {
        // Seen now: what changes while building wakes the loop again.
        for receiver in [
            &mut readings,
            &mut hooks,
            &mut states,
            &mut held,
            &mut launched,
            &mut preparing,
            &mut asked,
            &mut described,
        ]
        .into_iter()
        .flatten()
        {
            receiver.borrow_and_update();
        }
        let settings_read = shared.live.stamps();
        let now = current(&agents, &mut readings).await;
        let failed = now.view.agents.iter();
        let failed = failed.filter(|card| card.git_error.is_some());
        let failed = failed.map(|card| &card.session_id);
        let git = GitRead {
            whole: now.whole,
            failed: failed.chain(&now.unread).cloned().collect(),
        };
        let reading = now.reading;
        // A question it held is one whose hold ended by now.
        if let Some(decisions) = &decisions {
            decisions.let_go(|card| crate::waits::left_behind(card, &now.view));
        }
        let mut cards = decisions
            .as_ref()
            .map(|decisions| decisions.cards())
            .unwrap_or_default();
        cards.extend(shared.questions.cards());
        let opinions = shared.questions.opinions();
        let settled = decisions
            .as_ref()
            .map(|decisions| decisions.settled())
            .unwrap_or_default();
        let reader = Arc::clone(&sources);
        let watched = open.any();
        let all = preparations.clone();
        let settings = Arc::clone(&shared);
        let built = tokio::task::spawn_blocking(move || {
            let mut built = reader.snapshot(&now, cards, settled, watched, all.as_deref());
            built.opinions = opinions;
            crate::proof::said(&settings, &now.view.agents, &mut built.agents);
            crate::work::approval::said(&settings, &now.view.agents, &mut built.agents);
            let roots = now.view.agents.iter();
            let roots = roots.filter_map(|card| card.repo.as_ref());
            built.disk_low = crate::disk::low(&settings, roots.map(|repo| repo.root.clone()));
            built.machine = settings.share.look(&built, settings.now());
            built.limit = settings.limit.look(&built, settings.now());
            let settled = settings.live.read_now();
            built.unreadable = settled.trouble();
            built.lead_answers = settled.on(crate::settings::ANSWERS);
            built.settings = settled.rows().to_vec();
            built.language = Some(Box::new(settings.live.language()));
            built.practice = settings.practice.view(&built);
            (built, settled)
        })
        .await;
        match built {
            Ok((mut snapshot, settings)) => {
                let handed = crate::delegation::hand_over(
                    &mut snapshot,
                    settings.reports(),
                    (
                        crate::acts::now_ms(),
                        crate::by_itself::guessed_wait_old_ms(),
                    ),
                );
                snapshot.lead_first = crate::delegation::lead_first(&snapshot, settings.reports());
                if revision == 0 || !shown::same(&snapshot, &published) {
                    revision += 1;
                    snapshot.revision = revision;
                    published = snapshot.clone();
                    sender.send_replace(Some(Arc::new(snapshot)));
                }
                built_from.send_replace(reading);
                read_who_came(&shared, &sources);
                // Both remember what they already said, and a question its
                // lead has first (ADR 0031) becomes new to them when it is due.
                let (calls, next) = crate::delegation::calls_the_person(
                    &published,
                    settings.reports(),
                    crate::acts::now_ms(),
                );
                let mut rung = Rung::default();
                if let Some(chime) = &chime {
                    let before = heard.ended();
                    rung = heard.hear(chime, &calls, &git, Moment::now());
                    if heard.ended() != before
                        && let Some(store) = sources.store()
                    {
                        crate::chime::keep_end(&store, heard.ended());
                    }
                }
                rings_at = next.into_iter().chain(handed).chain(rung.next).min();
                if let Some(notifier) = &notifier {
                    let anywhere = settings.on(crate::settings::UNFOCUSED);
                    let watching = open.any() && (open.looked_at() || !anywhere);
                    let silent = watching || !settings.on("notifications.enabled");
                    told.tell(notifier, &calls, silent, rung.quiet);
                }
            }
            Err(error) => tracing::warn!(%error, "cannot build the interface's snapshot"),
        }
        tokio::select! {
            () = changed(&mut readings) => {}
            () = changed(&mut hooks) => {}
            () = changed(&mut states) => {}
            () = changed(&mut held) => {}
            () = changed(&mut launched) => {}
            () = changed(&mut preparing) => {}
            () = changed(&mut asked) => {}
            () = changed(&mut described) => {}
            () = until(rings_at) => {}
            () = shared.live.edited(&settings_read) => {}
            () = opened.notified() => {}
            // Nothing tells that a program started or ended: while someone
            // looks, the process table is read again now and then.
            () = tokio::time::sleep(PROGRAMS_EVERY), if watched => {}
            _ = stop.changed() => return,
        }
        tokio::time::sleep(SETTLE).await;
    }
}

/// Waits for the time `at`, in milliseconds; for ever without one.
async fn until(at: Option<i64>) {
    let Some(at) = at else {
        return std::future::pending().await;
    };
    // By the minute: the timer stops while the computer sleeps, the time does not.
    loop {
        let left = u64::try_from(at - crate::acts::now_ms()).unwrap_or(0);
        if left == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(left).min(Duration::from_secs(60))).await;
    }
}

/// `ui.subscribe`: the current snapshot, then each new one.
pub(crate) async fn subscribe(
    ui: Option<Arc<Ui>>,
    request: volee_proto::rpc::Request,
    peer: Option<u32>,
    outgoing: crate::server::Outgoing,
) {
    let answer = |snapshot: &Snapshot| {
        serde_json::to_value(snapshot)
            .map_err(|error| RpcError::new(volee_proto::rpc::INTERNAL_ERROR, error.to_string()))
    };
    let Some(ui) = ui else {
        let none = Snapshot {
            error: Some(format!(
                "this daemon found no Claude Code to list, see `{} daemon status`",
                volee_proto::command_name()
            )),
            ..Snapshot::default()
        };
        tracing::debug!(method = UiSubscribe::NAME, "no agents view");
        send(&outgoing, &response(request.id, answer(&none)));
        return;
    };
    let mut latest = ui.latest.clone();
    let _open = ui.open.enter(peer);
    ui.opened.notify_one();
    let Ok(first) = latest.wait_for(Option::is_some).await.map(|v| v.clone()) else {
        return;
    };
    let Some(first) = first else {
        return;
    };
    send(&outgoing, &response(request.id, answer(&first)));
    let mut last = first;
    while latest.changed().await.is_ok() {
        let next = latest.borrow_and_update().clone();
        let Some(snapshot) = next.filter(|next| !shown::looks_the_same(next, &last)) else {
            continue;
        };
        let notification = Notification {
            jsonrpc: Version2,
            method: UI_SNAPSHOT.to_owned(),
            params: serde_json::to_value(&*snapshot).unwrap_or(Value::Null),
        };
        if !send(&outgoing, &notification) {
            return;
        }
        last = snapshot;
    }
}

/// `ui.focus`: whether the terminal of an interface has the focus. The process
/// that is connected goes before what it says of itself.
pub(crate) fn focus(shared: &Shared, peer: Option<u32>, said: Focus) -> Acted {
    if let Some(ui) = shared.ui.get() {
        ui.open.focus(peer.unwrap_or(said.pid), said.focused);
    }
    Acted {
        ok: true,
        message: String::new(),
    }
}

/// `agents.panes`: where one agent's terminal is.
pub(crate) async fn panes(
    shared: &Arc<Shared>,
    params: PaneParams,
) -> Result<PaneInfo, DaemonError> {
    let (Some(agents), Some(ui)) = (&shared.agents, shared.ui.get()) else {
        return Err(DaemonError::Unavailable(format!(
            "`{}` needs the agents view, and this daemon found no Claude Code to list",
            AgentPanes::NAME
        )));
    };
    let agent = crate::acts::one_shown(agents, &params.session_id).await?;
    let (pid, cwd, background) = (agent.pid, agent.cwd.clone(), agent.background);
    let handle = agent.handle.clone();
    let sources = Arc::clone(&ui.sources);
    let mut env = tokio::task::spawn_blocking(move || sources.pane_variables(&params.session_id))
        .await
        .unwrap_or_default();
    let parent_pid = env.remove("PPID").and_then(|pid| pid.parse().ok());
    Ok(PaneInfo {
        pid,
        parent_pid,
        cwd,
        env,
        background,
        handle,
    })
}

/// `records.put`: remembers a launch and tells the interfaces. An agent may
/// launch, not give a role to a session that is there.
pub(crate) async fn put_record(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    record: LaunchRecord,
) -> Result<Empty, DaemonError> {
    may_put_record(shared, peer, &record).await?;
    match crate::missions::told(shared, peer, record, None).await? {
        crate::missions::Told::Open(_) => {}
        crate::missions::Told::Closed => {
            return Err(DaemonError::InvalidParams(
                "this launch was closed meanwhile".to_owned(),
            ));
        }
        crate::missions::Told::Stopped(stopped) => {
            return Err(DaemonError::InvalidParams(stopped.in_words()));
        }
    }
    launches_changed(shared);
    Ok(Empty {})
}

/// `launch.came`: a hook of the launch `params` names runs, under the program of its
/// agent. What cannot be read proves nothing, and is no error: the next hook says it.
/// With the first words of that agent, says first whether they are still to be done: that
/// waits for no program to be read.
pub(crate) async fn came(shared: &Arc<Shared>, peer: Option<u32>, params: CameParams) -> Came {
    if let Some(words) = params.words {
        let tell = crate::missions::first_words(shared, params.id.clone(), words).await;
        if tell.is_some() {
            return Came { tell };
        }
    }
    let (Some(ui), Some(peer)) = (shared.ui.get(), peer) else {
        return Came::default();
    };
    let (sources, read) = (Arc::clone(&ui.sources), shared.agent_at);
    let shared = Arc::clone(shared);
    // A hook does not wait for long. What it said is read to its end once it is gone, and
    // shown at once, not at the next reading.
    let noted = tokio::spawn(async move {
        let came = blocking(move || sources.hook_came(&params.id, peer, params.parent, read));
        if came.await.unwrap_or_default() {
            launches_changed(&shared);
        }
    });
    if let Err(error) = noted.await {
        tracing::warn!(%error, "cannot note that a hook came");
    }
    Came::default()
}

/// Reads again, beside the snapshots, the programs that would prove a session.
fn read_who_came(shared: &Arc<Shared>, sources: &Arc<Sources>) {
    if !sources.asks_to_read() {
        return;
    }
    let (shared, sources) = (Arc::clone(shared), Arc::clone(sources));
    tokio::spawn(async move {
        let read = shared.agent_at;
        let done = blocking(move || sources.read_again(read)).await;
        let read = done.unwrap_or_default();
        if read.known {
            launches_changed(&shared);
        }
        if read.unread {
            tokio::time::sleep(born::AGAIN).await;
            launches_changed(&shared);
        }
    });
}

/// Refuses the launch `record` to whoever may not make it.
pub(crate) async fn may_put_record(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    record: &LaunchRecord,
) -> Result<(), DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    let known = known_launch(shared, &record.id).await;
    crate::tune::may_launch_with(&caller, record, known.as_ref())
        .map_err(DaemonError::InvalidParams)?;
    let past = past_of(shared, record, known.as_ref()).await?;
    crate::delegation::may_put(&snapshot, &caller, record, known.as_ref(), past)
        .map_err(DaemonError::InvalidParams)
}

/// What volee heard of the sessions `record` names. What cannot be read is not
/// taken for nothing.
async fn past_of(
    shared: &Arc<Shared>,
    record: &LaunchRecord,
    known: Option<&LaunchRecord>,
) -> Result<crate::delegation::Past, DaemonError> {
    let ui = shared.ui.get();
    let sources = ui
        .map(|ui| Arc::clone(&ui.sources))
        .ok_or_else(|| DaemonError::Unavailable(NO_RECORDS.to_owned()))?;
    let before = known.and_then(|known| known.as_said().session_id);
    let record = record.clone();
    tokio::task::spawn_blocking(move || sources.past(&record, before.as_deref()))
        .await
        .map_err(|error| DaemonError::Unavailable(error.to_string()))?
        .map_err(DaemonError::Unavailable)
}

/// The launches in the database, for work that must not hold it meanwhile.
pub(crate) struct LaunchStore(Arc<Sources>);

impl LaunchStore {
    pub(crate) fn with<T>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, volee_store::StoreError>,
    ) -> Result<T, String> {
        let store = self.0.store().ok_or(NO_RECORDS)?;
        work(&store).map_err(|error| error.to_string())
    }

    /// The open launches, the oldest first.
    pub(crate) fn open(&self) -> Result<Vec<LaunchRecord>, String> {
        self.with(crate::launches::open)
    }

    /// The launch `id`, when it was closed.
    pub(crate) fn closed(&self, id: &str) -> Result<Option<LaunchRecord>, String> {
        let body = self.with(|store| store.closed_launch(id))?;
        // One taken back before it was written is no launch.
        Ok(body.and_then(|body| serde_json::from_str(&body).ok()))
    }

    /// Every launch, the closed ones too, the oldest first.
    pub(crate) fn all(&self) -> Result<Vec<LaunchRecord>, String> {
        let all = self.with(Store::all_launches)?;
        let read = |body: &String| serde_json::from_str(body).ok();
        Ok(all.iter().filter_map(read).collect())
    }

    /// Writes a launch whose agent came after all, with what `back` notes on its
    /// `mission`; `false` when that one is closed.
    pub(crate) fn came_back(
        &self,
        launch: &LaunchRecord,
        mission: &str,
        back: impl FnOnce(&mut LaunchRecord),
        now: i64,
    ) -> Result<bool, String> {
        self.with(|store| crate::launches::came_back(store, launch, mission, back, now))
    }

    /// The summary of the hooks of `session`.
    pub(crate) fn digest(&self, session: &str) -> Arc<Digest> {
        self.0.digest(session)
    }

    /// The first prompt `session` was given after `at`, whole.
    pub(crate) fn prompt_after(&self, session: &str, at: i64) -> Result<Option<String>, String> {
        let mut found = None;
        self.with(|store| {
            store.each_hook_event(session, 0, |event| {
                if found.is_none() && event.received_at > at && event.event == "UserPromptSubmit" {
                    let payload = serde_json::from_str::<Value>(&event.payload).ok();
                    let prompt = payload.as_ref().and_then(|p| p.get("prompt")?.as_str());
                    found = prompt.map(str::to_owned);
                }
            })
        })?;
        Ok(found)
    }

    /// When `session` read `task`, when that is the first prompt it was given.
    pub(crate) fn task_read_at(&self, session: &str, task: &str) -> Option<i64> {
        let mut first = None;
        let read = self.with(|store| {
            store.each_hook_event(session, 0, |event| {
                if first.is_none() && event.event == "UserPromptSubmit" {
                    let payload = serde_json::from_str::<Value>(&event.payload).ok();
                    let prompt = payload.as_ref().and_then(|p| p.get("prompt")?.as_str());
                    first = Some((event.received_at, prompt.map(|words| words.trim() == task)));
                }
            })
        });
        read.ok()?;
        first
            .filter(|(_, is_task)| *is_task == Some(true))
            .map(|(at, _)| at)
    }

    /// Whether a hook of `session` was ever received.
    pub(crate) fn was_heard(&self, session: &str) -> bool {
        self.0.digest(session).last.is_some()
    }

    /// Whether `session` said that it ended, and did not start again.
    pub(crate) fn has_left(&self, session: &str) -> bool {
        self.0.digest(session).left.is_some()
    }

    /// Whether the person, or a lead, said what `session` is.
    pub(crate) fn is_linked_session(&self, session: &str) -> bool {
        (self.0.roles().roles.iter()).any(|role| role.session_id == session)
    }

    /// Whether links alone make a mission of this name.
    pub(crate) fn is_linked(&self, mission: &str) -> bool {
        let named =
            |role: &Role| matches!(role, Role::Coordinator { mission: m, .. } if m == mission);
        self.0.roles().roles.iter().any(|r| named(&r.role))
    }

    /// The names missions are shown with.
    pub(crate) fn names(&self) -> Result<crate::missions::Names, String> {
        let store = self.0.store().ok_or(NO_RECORDS)?;
        crate::missions::Names::read(&store)
    }

    /// Every mission, as it is now: the open ones of `seen`, a snapshot, and all
    /// that were closed, with their names.
    pub(crate) fn missions(&self, seen: &[MissionCard]) -> Result<Vec<MissionCard>, String> {
        let mut all = records::open_missions(&self.open()?);
        for card in seen.iter().filter(|card| card.closed_on.is_none()) {
            // One that links alone make has no launch.
            if self.is_linked(&card.name) && !all.iter().any(|m| m.name == card.name) {
                all.push(card.clone());
            }
        }
        let closed = self.with(|store| store.closed_missions(u32::MAX))?;
        all.extend(closed.into_iter().map(closed_card));
        self.names()?.mark(&mut all);
        Ok(all)
    }

    /// Who asked for the mission `name`, the newest closed one.
    pub(crate) fn closed_parent(&self, name: &str) -> Option<String> {
        let all = self.with(Store::all_launches).ok()?;
        let all = all.iter().rev();
        all.filter_map(|body| serde_json::from_str::<LaunchRecord>(body).ok())
            .find(|l| l.kind == Place::Mission && l.mission.as_deref() == Some(name))?
            .parent
    }

    /// Calls the mission opened as `mission` by another name from now on, or since
    /// it was closed.
    pub(crate) fn name(
        &self,
        mission: &str,
        shown: &str,
        closed_at: Option<i64>,
    ) -> Result<(), String> {
        let store = self.0.store().ok_or(NO_RECORDS)?;
        let at = closed_at.unwrap_or_else(crate::acts::now_ms);
        crate::missions::give(&store, mission, shown, at)
    }

    /// Says on `agents` what the person called each lead since, as it is written
    /// now (ADR 0087).
    pub(crate) fn mark_leads(&self, agents: &mut [UiAgent]) -> Result<(), String> {
        let store = self.0.store().ok_or(NO_RECORDS)?;
        let names = crate::lead_names::Names::read(&store)?;
        if !names.is_empty() {
            names.mark(&crate::follow::Ways::read(&store), agents);
        }
        Ok(())
    }

    /// Calls the lead that has `session` by another name from now on.
    pub(crate) fn name_lead(&self, session: &str, shown: &str) -> Result<(), String> {
        let store = self.0.store().ok_or(NO_RECORDS)?;
        crate::lead_names::Names::give(&store, session, shown, crate::acts::now_ms())
    }

    /// The message left with `key`.
    pub(crate) fn letter_of(&self, key: &str) -> Result<Option<volee_store::StoredLetter>, String> {
        self.with(|store| store.letter_of(key))
    }

    /// Takes back the message left with `key`, when it was not handed over yet.
    pub(crate) fn take_letter_back(&self, key: &str) -> Result<bool, String> {
        self.with(|store| match store.letter_of(key)? {
            Some(letter) => store.take_letter_back(letter.id),
            None => Ok(true),
        })
    }

    /// When the open launch `id` was first written.
    pub(crate) fn opened_at(&self, id: &str) -> Result<Option<i64>, String> {
        self.with(|store| store.launch_opened_at(id))
    }

    /// The question of `session` that nothing answered.
    pub(crate) fn asked(&self, session: &str) -> Option<crate::waits::Asked> {
        self.0.digest(session).asked.clone()
    }

    /// Whether a message written to `session` did not reach it yet.
    pub(crate) fn has_unread(&self, session: &str) -> Result<bool, String> {
        use volee_store::LetterState::{Sent, Waiting};
        let open = self.with(|store| store.open_letters(crate::acts::now_ms()))?;
        Ok(open
            .iter()
            .filter(|l| {
                l.sender
                    .as_ref()
                    .is_none_or(|(id, _)| id != crate::letters::REMINDER)
            })
            .any(|l| l.session_id == session && matches!(l.state, Waiting | Sent)))
    }

    /// Whether `mission` is being closed: nothing new goes in it.
    pub(crate) fn is_closing(&self, mission: &str) -> bool {
        let reports = self.0.reports();
        reports.is_some_and(|file| file.is_closing(mission, crate::acts::now_ms()))
    }

    /// Changes an open launch as it is now; `false` when it was closed.
    pub(crate) fn rewrite(
        &self,
        id: &str,
        change: impl FnOnce(&mut LaunchRecord),
    ) -> Result<bool, String> {
        self.with(|store| crate::launches::rewrite(store, id, change))
    }

    /// Changes the open launches `ids` as one fact, with `new` when there is one;
    /// `false`, and nothing written, when one of them was closed.
    pub(crate) fn change_together(
        &self,
        new: Option<&LaunchRecord>,
        ids: &[&str],
        change: impl Fn(&mut LaunchRecord),
    ) -> Result<bool, String> {
        let now = crate::acts::now_ms();
        self.with(|store| crate::launches::change_together(store, new, ids, change, now))
    }

    /// Whether there is, or was, a launch `id`, for the process `from`.
    pub(crate) fn is_written(&self, id: &str, from: Option<u32>) -> Result<bool, String> {
        self.with(|store| crate::launches::is_written(store, id, from))
    }

    /// Writes what a client says of a launch; `false` when it was closed.
    pub(crate) fn told(
        &self,
        record: LaunchRecord,
        from: Option<u32>,
        who: crate::launches::Who,
    ) -> Result<bool, String> {
        self.with(|store| crate::launches::told_by(store, record, from, who, crate::acts::now_ms()))
    }

    /// Whether the launch `id` has a row, open or not, read or not.
    pub(crate) fn was_written(&self, id: &str) -> Result<bool, String> {
        self.with(|store| crate::launches::was_written(store, id))
    }

    /// Opens the launch of a worker, unless `coordinator` was closed: what it is
    /// started for is noted there by `begin`, in the same write.
    pub(crate) fn join(
        &self,
        record: &LaunchRecord,
        coordinator: Option<&str>,
        begin: impl FnOnce(&mut LaunchRecord),
        from: Option<u32>,
    ) -> Result<bool, String> {
        let now = crate::acts::now_ms();
        self.with(|store| crate::launches::join(store, record, coordinator, begin, from, now))
    }
}

const NO_RECORDS: &str = "this daemon keeps no record of launches";

pub(crate) fn launch_store(shared: &Shared) -> Result<LaunchStore, DaemonError> {
    let ui = shared.ui.get();
    ui.map(|ui| ui.launch_store())
        .ok_or_else(|| DaemonError::Unavailable(NO_RECORDS.to_owned()))
}

/// The interfaces read the launches again.
pub(crate) fn launches_changed(shared: &Shared) {
    if let Some(ui) = shared.ui.get() {
        ui.launched.send_modify(|count| *count += 1);
    }
}

/// The agent of the session `from` goes on in the session `into`, which the
/// caller knows to be the same agent (ADR 0063): everything kept for it goes
/// with it, before anything is handed to it. Whether something moved: `false`
/// with [`crate::follow::Via::Settings`] says that it is there already.
pub(crate) async fn go_on(
    shared: &Arc<Shared>,
    from: String,
    into: String,
    via: crate::follow::Via,
) -> Result<bool, DaemonError> {
    let none = || DaemonError::Unavailable(NO_RECORDS.to_owned());
    let sources = shared.ui.get().map(|ui| Arc::clone(&ui.sources));
    let sources = sources.ok_or_else(none)?;
    let roles_file = sources.files.roles_file.clone().ok_or_else(none)?;
    let moved = tokio::task::spawn_blocking(move || {
        let dir = roles_file.parent().ok_or(NO_RECORDS)?;
        let store = sources.store().ok_or(NO_RECORDS)?;
        crate::follow::go_on(&store, dir, &from, &into, via, crate::acts::now_ms())
    })
    .await
    .map_err(|error| DaemonError::Unavailable(error.to_string()))?
    .map_err(DaemonError::Unavailable)?;
    launches_changed(shared);
    Ok(moved.is_some())
}

/// Whether `role` can be the one of `session`, asked by `caller`; the reason when not.
fn fits(
    snapshot: &Snapshot,
    caller: &crate::delegation::Caller,
    session: &str,
    role: &Role,
) -> Result<(), String> {
    let (agents, missions) = (&snapshot.agents, &snapshot.missions);
    if let Role::Coordinator { mission, .. } = role {
        if *caller == crate::delegation::Caller::Agent(session.to_owned()) {
            return Err(
                "refused: an agent does not make itself the coordinator of a mission: the person, \
                 or the lead above, links it"
                    .to_owned(),
            );
        }
        let mut there = crate::missions::coordinators(agents, mission);
        if let Some(first) = there.find(|a| a.session_id != session) {
            return Err(format!(
                "{} coordinates the mission {mission} already. To take that back: {}. Then link \
                 this one",
                volee_proto::mission::display_name(first),
                crate::missions::unlink(first, agents)
            ));
        }
    }
    match role {
        Role::Coordinator {
            lead: Some(lead), ..
        }
        | Role::Worker {
            lead: Some(lead), ..
        } => {
            let found =
                roles::lead_of(lead, agents).ok_or_else(|| format!("{lead} is not a lead"))?;
            if volee_proto::roles::circles(session, &found, agents) {
                return Err(format!(
                    "{lead} works under this session: linked to it, neither would lead"
                ));
            }
        }
        _ => {}
    }
    if let Role::Worker {
        mission: Some(mission),
        ..
    } = role
        && !missions.iter().any(|m| &m.name == mission)
    {
        return Err(format!("there is no mission named {mission}"));
    }
    if let Role::Worker {
        mission: Some(mission),
        ..
    } = role
        && agents.iter().any(|a| {
            a.place == Place::Mission
                && a.mission.as_ref() == Some(mission)
                // Linked to lead it, it goes back to work for it: the link is replaced.
                && !(a.session_id == session && crate::trees::is_linked(a))
                && volee_proto::roles::circles(session, &a.session_id, agents)
        })
    {
        return Err(format!(
            "the mission {mission} is led by this session: it cannot work for it"
        ));
    }
    Ok(())
}

/// `roles.link`: records the role of a session in `roles.json` and tells the
/// interfaces. Nothing is typed into the session and it is not moved.
pub(crate) async fn link_role(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: LinkParams,
) -> Result<Linked, DaemonError> {
    let unavailable = || DaemonError::Unavailable("this daemon cannot keep roles".to_owned());
    let ui = shared.ui.get().ok_or_else(unavailable)?;
    let path = ui
        .sources
        .files
        .roles_file
        .clone()
        .ok_or_else(unavailable)?;
    let snapshot = ui.with_roles().ok_or_else(unavailable)?;
    let agents = &snapshot.agents;
    let bad = |why: String| DaemonError::InvalidParams(why);
    let session = roles::session_of(&params.session, agents).map_err(bad)?;
    let (caller, now) = crate::acts::caller_of(shared, peer, params.by.clone()).await;
    crate::delegation::may_link(&now, &caller, &session).map_err(bad)?;
    fits(&snapshot, &caller, &session, &params.role).map_err(bad)?;
    let linked = agents.iter().find(|a| a.session_id == session);
    let name = linked.and_then(|a| a.name.clone());
    // The person says that it is the agent of a launch nothing was heard of.
    let by_person = caller == crate::delegation::Caller::Person;
    let may_be = linked.and_then(|a| a.may_be.as_ref());
    let mut may_be = may_be.into_iter().flat_map(volee_proto::ui::MayBe::all);
    let launch = may_be
        .find(|launch| by_person && is_as(launch, &params.role))
        .map(|launch| launch.launch.clone());
    let at = crate::acts::now_ms();
    let record = RoleRecord {
        session_id: session.clone(),
        name: name.clone(),
        role: params.role.clone(),
        source: params.source,
        at,
    };
    let write = path.clone();
    tokio::task::spawn_blocking(move || {
        roles::change(&write, |file| {
            file.set(record);
            true
        })
    })
    .await
    .map_err(|error| DaemonError::Unavailable(error.to_string()))?
    .map_err(|error| DaemonError::Unavailable(format!("cannot write roles.json: {error}")))?;
    if let Some(launch) = launch {
        is_it(shared, launch, session.clone()).await?;
    }
    ui.launched.send_modify(|count| *count += 1);
    let (told, notice) = notify_role(
        shared,
        &path,
        agents,
        &session,
        name.as_deref(),
        &params.role,
        at,
    );
    Ok(Linked {
        session_id: session,
        name,
        said: params.role.words(),
        told,
        notice,
    })
}

/// Writes down that `session` is the one `launch` started.
async fn is_it(shared: &Shared, launch: String, session: String) -> Result<(), DaemonError> {
    let store = launch_store(shared)?;
    tokio::task::spawn_blocking(move || {
        store.with(|store| crate::launches::is_it(store, &launch, &session))
    })
    .await
    .map_err(|error| DaemonError::Unavailable(error.to_string()))?
    .map_err(DaemonError::Unavailable)?;
    Ok(())
}

/// Whether `role` is what `launch` started.
fn is_as(launch: &volee_proto::ui::MayBe, role: &Role) -> bool {
    match role {
        Role::Lead => launch.place == Place::Lead,
        Role::Coordinator { mission, .. } => {
            launch.place == Place::Mission && launch.mission.as_ref() == Some(mission)
        }
        Role::Worker { mission, .. } => launch.place == Place::Worker && launch.mission == *mission,
        Role::Alone => false,
    }
}

/// The file of the notices, beside `roles.json`.
fn notices_path(roles_file: &Path) -> PathBuf {
    roles_file.with_file_name(crate::notices::FILE)
}

/// Makes the notice of a new role: it waits for the next turn of the
/// session, unless its project is ignored. Returns what to say of it, and its
/// words (for an AI that has no hook).
fn notify_role(
    shared: &Arc<Shared>,
    roles_file: &Path,
    agents: &[UiAgent],
    session: &str,
    name: Option<&str>,
    role: &Role,
    at: i64,
) -> (String, Option<String>) {
    let path = notices_path(roles_file);
    if matches!(role, Role::Alone) {
        let _ = crate::notices::cancel(&path, session);
        return ("nothing to tell it".to_owned(), None);
    }
    let cwd = agents
        .iter()
        .find(|a| a.session_id == session)
        .map(|a| a.cwd.clone());
    let ignored = cwd.as_deref().is_some_and(|cwd| {
        shared
            .agents
            .as_ref()
            .is_some_and(|agents| agents.ignored().covers(cwd))
    });
    if ignored {
        return (
            "not told: its project is ignored, volee says nothing there".to_owned(),
            None,
        );
    }
    let lead = match role {
        Role::Worker {
            lead: Some(lead), ..
        }
        | Role::Coordinator {
            lead: Some(lead), ..
        } => roles::lead_of(lead, agents).and_then(|id| {
            agents
                .iter()
                .find(|a| a.session_id == id)
                .and_then(|a| a.name.clone())
        }),
        _ => None,
    };
    let now = shared.ui.get().and_then(|ui| ui.newest());
    let role = crate::missions::as_called(role, |mission| {
        let missions = &now.as_ref()?.missions;
        Some(volee_proto::mission::called(missions, mission).to_owned())
    });
    let text = crate::notices::text(&role, lead.as_deref());
    let notice = crate::notices::Notice {
        session_id: session.to_owned(),
        name: name.map(str::to_owned),
        text: text.clone(),
        created_at: at,
        state: volee_proto::notice::NoticeState::Waiting,
        hook: None,
    };
    if crate::notices::put(&path, notice).is_err() {
        return (
            "not told: the notice could not be written".to_owned(),
            Some(text),
        );
    }
    if let Some(actions) = shared
        .services
        .get()
        .and_then(|services| services.actions.as_ref())
    {
        actions.note(&volee_store::NewJournalEntry {
            at,
            repo: "",
            branch: name.unwrap_or(session),
            tip: "",
            kind: "role",
            ok: true,
            automatic: true,
            message: "role told: waiting for the session's next turn",
        });
    }
    (
        "waiting: it goes with the session's next turn, nothing is typed".to_owned(),
        Some(text),
    )
}

/// The open launch of that id.
pub(crate) async fn known_launch(shared: &Arc<Shared>, id: &str) -> Option<LaunchRecord> {
    let sources = Arc::clone(&shared.ui.get()?.sources);
    let bodies = tokio::task::spawn_blocking(move || sources.store()?.open_launches().ok())
        .await
        .ok()??;
    crate::between::launches(&bodies)
        .into_iter()
        .find(|launch| launch.id == id)
}

/// `records.close`: the session of that launch is on its own again. By the
/// rule of a mission, or by who launched what never started.
pub(crate) async fn close_record(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: CloseParams,
) -> Result<Empty, DaemonError> {
    let mut known = known_launch(shared, &params.id).await;
    if let (None, Some(from)) = (&known, peer) {
        let (store, id) = (launch_store(shared)?, params.id.clone());
        let now = crate::acts::now_ms();
        let work = move || store.with(|store| crate::launches::never(store, &id, from, now));
        let done = tokio::task::spawn_blocking(work)
            .await
            .map_err(|error| DaemonError::Unavailable(error.to_string()))?
            .map_err(DaemonError::Unavailable)?;
        if done {
            return Ok(Empty {});
        }
        // Written since it was looked for.
        known = known_launch(shared, &params.id).await;
    }
    let Some(launch) = known else {
        return Ok(Empty {});
    };
    may_close(shared, peer, &launch).await?;
    write_records(shared, move |store, now| {
        store.close_launch(&params.id, now).map(|_| ())
    })
    .await
}

/// Refuses when who calls from `peer` may not close `launch`: the rule of
/// [`close_record`], for what closes a launch together with something else.
pub(crate) async fn may_close(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    launch: &LaunchRecord,
) -> Result<(), DaemonError> {
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, None).await;
    crate::delegation::may_forget(&snapshot, &caller, launch).map_err(DaemonError::InvalidParams)
}

/// `records.close_mission`: the person says a mission is over. The same rule
/// as the interface's refuses it while an agent of it works or waits
/// (`volee_proto::mission`). Its launches are taken back, but the workers the
/// client kept move under the lead; no session, branch or worktree is
/// touched here. The journal says who closed it. Only the person closes one,
/// or a lead when it is under no other.
#[allow(clippy::too_many_lines)] // One story, told in order.
pub(crate) async fn close_mission(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: CloseMissionParams,
) -> Result<Empty, DaemonError> {
    let unknown = format!("no open mission is called {}", params.name);
    let (caller, snapshot) = crate::acts::caller_of(shared, peer, params.by.clone()).await;
    crate::delegation::may_close(&snapshot, &caller, &params.name)
        .map_err(DaemonError::InvalidParams)?;
    if let Some(lines) = volee_proto::mission::refusal(&snapshot, &params.name, params.frozen) {
        return Err(DaemonError::InvalidParams(lines.join("\n")));
    }
    may_drop(
        shared,
        &snapshot,
        &params.name,
        Known {
            undone: params.undone.clone(),
            knows: params.leaves.clone(),
            stopped: true,
        },
    )
    .await?;
    // Whoever asks, for the journal and for what stays.
    let by = match caller {
        crate::delegation::Caller::Agent(session) => Some(session),
        _ => None,
    };
    let who = by.as_ref().map(|session| {
        snapshot
            .agents
            .iter()
            .find(|a| &a.session_id == session)
            .map_or_else(
                || session.chars().take(8).collect::<String>(),
                volee_proto::mission::display_name,
            )
    });
    // What names a worker to keep: its session, its name, or the name the
    // snapshot gives its session.
    let keep: Vec<String> = params
        .keep
        .iter()
        .flat_map(|session| {
            let known = snapshot.agents.iter().find(|a| &a.session_id == session);
            [Some(session.clone()), known.and_then(|a| a.name.clone())]
        })
        .flatten()
        .collect();
    let (name, summary_line, report) = (
        params.name.clone(),
        Arc::new(Mutex::new(String::new())),
        params.report.clone(),
    );
    let said = Arc::clone(&summary_line);
    // The sessions the person linked to it are part of it like the others.
    let roles_file = shared
        .ui
        .get()
        .and_then(|ui| ui.sources.files.roles_file.clone());
    let linked = shared.ui.get().map_or_else(Vec::new, |ui| {
        roles::as_launches(&ui.sources.roles(), &params.name, &snapshot.agents)
    });
    // Those of its agents that do not stay: what they would like an opinion on ends
    // with it (ADR 0072).
    let mut gone: Vec<String> = (snapshot.agents.iter())
        .filter(|a| a.mission.as_deref() == Some(&params.name) && a.place != Place::Lead)
        .filter(|a| !keep.contains(&a.session_id))
        .map(|a| a.session_id.clone())
        .collect();
    // What it was, for the page History: read before anything is written.
    let detail = {
        let (snapshot, name) = (Arc::clone(&snapshot), params.name.clone());
        let (who, report, keep) = (who.clone(), params.report.clone(), keep.clone());
        blocking(move || {
            let said = crate::missions::past::Said {
                by: who.as_deref(),
                report: &report,
                keep: &keep,
            };
            let web = crate::missions::past::web_of;
            let closed = crate::missions::past::kept(&snapshot, &name, &said, &web);
            crate::missions::past::written(&closed)
        })
        .await
        .unwrap_or_default()
    };
    // What the store held: an open mission, or what a closed one left.
    let found = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&found);
    write_records(shared, move |store, now| {
        let launches: Vec<LaunchRecord> = store
            .open_launches()?
            .iter()
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect();
        let left: Vec<&LaunchRecord> = launches
            .iter()
            .filter(|record| record.left_by.as_deref() == Some(&params.name))
            .collect();
        let mut launches: Vec<&LaunchRecord> = launches
            .iter()
            .filter(|record| record.mission.as_deref() == Some(&params.name))
            .collect();
        for record in &linked {
            if !launches.iter().any(|l| l.session_id == record.session_id) {
                launches.push(record);
            }
        }
        if launches.is_empty() {
            if left.is_empty() {
                return Ok(());
            }
            *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(true);
            // Closed already: what is tidied now is taken back, the rest
            // stays as the first close left it.
            for record in left.iter().filter(|record| !names(&keep, record)) {
                store.close_launch(&record.id, now)?;
            }
            return Ok(());
        }
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(false);
        let objective = launches.iter().rev().find_map(|r| r.objective.clone());
        let (taken, moved) = split_records(&launches, &keep);
        let mission = ClosedMission {
            summary: summary(&params.summary, objective.as_deref()),
            name: params.name,
            objective,
            closed_at: now,
            closed_on: String::new(),
            detail,
        };
        said.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone_from(&mission.summary);
        // One that was only linked has no record yet: what is left of it is
        // found again by a second close, like the rest.
        for (id, body) in moved.iter().filter(|(id, _)| id.starts_with("linked-")) {
            store.put_launch(id, body, now)?;
        }
        store.close_mission(&mission, &taken, &moved)?;
        let closed = launches.iter().filter(|record| taken.contains(&record.id));
        gone.extend(closed.filter_map(|record| record.session_id.clone()));
        store.close_feedback_of(&gone, now)?;
        if let Some(path) = &roles_file
            && let Err(error) = roles::forget(path, &mission.name)
        {
            tracing::warn!(%error, "cannot take back the roles of a closed mission");
        }
        Ok(())
    })
    .await?;
    let resumed = *found.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(resumed) = resumed else {
        return Err(DaemonError::NotFound(unknown));
    };
    let line = summary_line
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let message = if resumed {
        resume_message(who.as_deref(), &report)
    } else {
        close_message(who.as_deref(), &line, &report)
    };
    journal_close(
        shared,
        volee_proto::mission::called(&snapshot.missions, &name),
        who.is_some(),
        &message,
    );
    shown_closed(shared, &name).await;
    // Once the view no longer shows its agents, so that nothing says it anew.
    if let Some(path) = reports_file(shared) {
        crate::reports::mission_closed(path, name).await;
    }
    Ok(Empty {})
}

/// What starts `session` again, read now, or why nothing does: its row and the reason are
/// of one reading ([`crate::again::at_the_act`]).
pub(crate) async fn startable(
    shared: &Arc<Shared>,
    session: String,
) -> Result<Start, &'static str> {
    let read = || {
        let ui = Arc::clone(shared.ui.get()?);
        let snapshot = ui.with_roles()?;
        snapshot.updated_at?;
        Some((ui, snapshot))
    };
    let Some((ui, snapshot)) = read() else {
        return Err(crate::again::nothing_read());
    };
    let found = tokio::task::spawn_blocking(move || {
        let asked = crate::waits::asked_by(&snapshot.decisions, &snapshot.lapsed);
        let whole = !snapshot.unread;
        let rows = ui
            .sources
            .again((&snapshot.agents, whole), &snapshot.missions, &asked);
        crate::again::at_the_act(rows, &snapshot.agents, &session)
    });
    found
        .await
        .unwrap_or_else(|_| Err(crate::again::nothing_read()))
}

pub(crate) fn reports_file(shared: &Arc<Shared>) -> Option<PathBuf> {
    shared.services.get()?.reports_file.clone()
}

/// What whoever closes a mission says of it.
struct Known {
    /// The actions they know are not done.
    undone: Vec<u32>,
    /// The living agents they know of: those they stop, and those they leave.
    /// `None`: an earlier volee, which does not say it.
    knows: Option<Vec<String>>,
    /// Whether those to stop were stopped.
    stopped: bool,
}

/// How long an agent that was just stopped may take to be gone.
const GONE: Duration = Duration::from_secs(5);

/// Refuses to close `mission` when something asked is not done, or an agent
/// lives there, that whoever closes it does not know of. The one rule of every
/// close, asked before anything is stopped and again before it is written.
async fn may_drop(
    shared: &Arc<Shared>,
    snapshot: &Arc<Snapshot>,
    mission: &str,
    told: Known,
) -> Result<(), DaemonError> {
    let Ok(store) = launch_store(shared) else {
        return Ok(());
    };
    let (snapshot, mission) = (Arc::clone(snapshot), mission.to_owned());
    let preparations = crate::missions::preparations(shared);
    let harness = crate::missions::harness(shared);
    let actions = shared.services.get().and_then(|s| s.actions.clone());
    blocking(move || {
        let all = crate::missions::Launches {
            store: &store,
            snapshot: &snapshot,
            preparations: &preparations,
        };
        crate::missions::may_close(&all, &mission, &told.undone)?;
        // One taken for ended, that may go on in a session nobody knows of.
        let mut parts = volee_proto::mission::parts(&snapshot, &mission).into_iter();
        if let Some(why) = parts.find_map(volee_proto::mission::doubt_of) {
            let not_closed = volee_proto::mission::NOT_CLOSED;
            return Err(format!("{not_closed}\n{why}."));
        }
        let not_closed = |why: String| format!("{}\n{why}", volee_proto::mission::NOT_CLOSED);
        // volee was asked to start it again, and it runs in a moment.
        let comes_back = || {
            let mut there = volee_proto::mission::parts(&snapshot, &mission).into_iter();
            there.find_map(|agent| {
                let name = volee_proto::mission::display_name(agent);
                let why = actions.as_ref()?.comes_back(&agent.session_id, &name);
                why.map(|why| format!("{why}."))
            })
        };
        // An earlier volee, which does not say whom it knows of, is told that too.
        if let Some(why) = comes_back() {
            return Err(not_closed(why));
        }
        let Some(knows) = told.knows else {
            return Ok(());
        };
        let lives = || {
            crate::missions::Alive::read(harness.as_deref())
                .and_then(|alive| crate::missions::another_lives(&all, &mission, &knows, &alive))
        };
        let patience = if told.stopped { GONE } else { Duration::ZERO };
        nobody_left(&lives, &comes_back, patience).map_err(not_closed)
    })
    .await?
    .map_err(DaemonError::InvalidParams)
}

/// Waits for `patience` until nobody `lives` in a mission. One that was stopped for
/// its settings meanwhile is not gone: who `comes_back` is asked once more then.
fn nobody_left(
    lives: &dyn Fn() -> Result<Option<String>, String>,
    comes_back: &dyn Fn() -> Option<String>,
    patience: Duration,
) -> Result<(), String> {
    let until = std::time::Instant::now() + patience;
    loop {
        let why = match lives() {
            Ok(None) => return comes_back().map_or(Ok(()), Err),
            Ok(Some(why)) | Err(why) => why,
        };
        if std::time::Instant::now() >= until {
            return Err(why);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// How long the daemon takes at most to say whether a mission may end.
const ENDING_SAID: Duration = Duration::from_secs(8);

/// Whether nothing in `now` holds the mission open. What the person agreed to is said
/// already. The error is the refusal.
fn still_ends(now: &Snapshot, mission: &str) -> Result<(), String> {
    match volee_proto::mission::refusal(now, mission, true) {
        Some(lines) => Err(lines.join("\n")),
        None => Ok(()),
    }
}

/// `records.ending`: what is ended on purpose is not started again for a
/// report. Only the person says so, or a lead of what is under it: it holds
/// the reports of a mission, and marks a session as ended by the person.
pub(crate) async fn ending(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: EndingParams,
) -> Result<Empty, DaemonError> {
    let Some(path) = reports_file(shared) else {
        return Ok(Empty {});
    };
    let (caller, seen) = crate::acts::caller_of(shared, peer, params.by.clone()).await;
    crate::delegation::may_end(&seen, &caller, &params).map_err(DaemonError::InvalidParams)?;
    let snapshot = shared
        .ui
        .get()
        .and_then(|ui| ui.with_roles())
        .unwrap_or_default();
    // Before the first agent is stopped: once it is, it is late to refuse.
    if let Some(mission) = params.mission.as_ref().filter(|_| params.ends) {
        let known = Known {
            undone: params.undone.clone(),
            knows: params
                .leaves
                .clone()
                .map(|leaves| [leaves, params.sessions.clone()].concat()),
            stopped: false,
        };
        // Said before anybody gives up waiting: an earlier interface takes silence for
        // a yes, and a yes said to nobody would hold the mission as closing.
        let patience = shared.agents.as_ref().map(|agents| agents.patience());
        let within = ENDING_SAID.min(patience.unwrap_or(ENDING_SAID));
        let judged = may_drop(shared, &snapshot, mission, known);
        tokio::time::timeout(within, judged).await.map_err(|_| {
            DaemonError::Unavailable(format!(
                "Claude Code did not say in {} seconds which sessions run, try again",
                within.as_secs().max(1)
            ))
        })??;
        // Looked at last: one may have gone back to work since the person was asked.
        let now = shared.ui.get().and_then(|ui| ui.with_roles());
        still_ends(&now.unwrap_or_default(), mission).map_err(DaemonError::InvalidParams)?;
    }
    let by = crate::reports::Ender {
        client: match peer {
            Some(pid) if params.ends => blocking(move || crate::reports::Client::of(pid)).await?,
            _ => None,
        },
        agent: crate::release::agent_of(&seen, &caller),
    };
    crate::reports::ending(path, params, snapshot, by)
        .await
        .map_err(|error| DaemonError::Unavailable(format!("cannot note it: {error}")))?;
    // What the person leaves ended is no longer to resume.
    if let Some(ui) = shared.ui.get() {
        ui.look_again();
    }
    Ok(Empty {})
}

/// Waits until what the interfaces and `mission ls` read says that the mission
/// is closed, so that whoever closed it does not see it open right after. It
/// is closed all the same when the view is late.
async fn shown_closed(shared: &Arc<Shared>, mission: &str) {
    let Some(ui) = shared.ui.get() else {
        return;
    };
    let mut latest = ui.latest.clone();
    let shown = latest.wait_for(|snapshot| {
        snapshot.as_ref().is_some_and(|snapshot| {
            !snapshot
                .missions
                .iter()
                .any(|m| m.name == mission && m.closed_on.is_none())
        })
    });
    if tokio::time::timeout(Duration::from_secs(10), shown)
        .await
        .is_err()
    {
        tracing::warn!(mission, "the view is late to show a closed mission");
    }
}

/// Whether `keep` names the launch, by its session id or its name.
fn names(keep: &[String], record: &LaunchRecord) -> bool {
    keep.iter()
        .any(|key| record.session_id.as_ref() == Some(key) || *key == record.name)
}

/// Which launches of a mission are taken back, and which stay, as `(id,
/// body)`: the workers named by `keep` (a session id or a name) move under
/// the lead, the one that asked for the mission, with no mission any more
/// but the name of the one that left them, so that a second close finds them.
/// A coordinator stays only when its session is named: it could not be
/// stopped, and it is then one more agent of the lead.
fn split_records(
    launches: &[&LaunchRecord],
    keep: &[String],
) -> (Vec<String>, Vec<(String, String)>) {
    // The lead is the one that asked for the mission: its coordinator's
    // parent, else the first parent any record names.
    let lead = launches
        .iter()
        .find(|r| r.kind == Place::Mission)
        .and_then(|r| r.parent.clone())
        .or_else(|| launches.iter().find_map(|r| r.parent.clone()));
    let kept = |record: &LaunchRecord| match record.kind {
        Place::Worker => names(keep, record),
        Place::Mission => record.session_id.as_ref().is_some_and(|s| keep.contains(s)),
        _ => false,
    };
    let (mut taken, mut moved) = (Vec::new(), Vec::new());
    for record in launches {
        let body = kept(record)
            .then(|| LaunchRecord {
                kind: Place::Worker,
                mission: None,
                objective: None,
                left_by: record.mission.clone(),
                parent: lead.clone().or_else(|| record.parent.clone()),
                ..(**record).clone()
            })
            .and_then(|body| serde_json::to_string(&body).ok());
        match body {
            Some(body) => moved.push((record.id.clone(), body)),
            None => taken.push(record.id.clone()),
        }
    }
    (taken, moved)
}

fn closed_card(mission: ClosedMission) -> MissionCard {
    MissionCard {
        name: mission.name,
        objective: mission.objective,
        closed_on: Some(mission.closed_on),
        closed_at: Some(mission.closed_at),
        summary: Some(mission.summary),
        // One line of it: the rest is read when the person opens it.
        history: crate::missions::past::read(mission.detail.as_deref()).map(|closed| closed.line()),
        ..MissionCard::default()
    }
}

/// `missions.past`: all that was kept of one closed mission.
pub(crate) async fn mission_past(
    shared: &Arc<Shared>,
    params: volee_proto::history::PastParams,
) -> Result<volee_proto::history::Closed, DaemonError> {
    let unknown = format!("no closed mission is called {}", params.name);
    let store = launch_store(shared)?;
    let found = blocking(move || {
        let closed = store.0.store()?.closed_missions(u32::MAX).ok()?;
        let one = |m: &ClosedMission| m.name == params.name && m.closed_at == params.closed_at;
        let mission = closed.into_iter().find(one)?;
        Some(crate::missions::past::read(mission.detail.as_deref()).unwrap_or_default())
    })
    .await?;
    found.ok_or(DaemonError::NotFound(unknown))
}

/// What the journal says of a closed mission: who, the line, what was done.
fn close_message(by: Option<&str>, line: &str, report: &str) -> String {
    let who = by.map_or_else(|| "you".to_owned(), |name| format!("agent {name}"));
    let mut message = format!("closed by {who}: {line}");
    if !report.is_empty() {
        message.push_str(". ");
        message.push_str(report);
    }
    message
}

/// What the journal says when a close that left something is taken up again.
fn resume_message(by: Option<&str>, report: &str) -> String {
    let who = by.map_or_else(|| "you".to_owned(), |name| format!("agent {name}"));
    let done = if report.is_empty() {
        "nothing was left"
    } else {
        report
    };
    format!("taken up again by {who}: {done}")
}

/// The journal says that a mission was closed, and by whom: the person, or
/// the agent that closed it for them.
fn journal_close(shared: &Arc<Shared>, mission: &str, by_agent: bool, message: &str) {
    let Some(actions) = shared
        .services
        .get()
        .and_then(|services| services.actions.as_ref())
    else {
        return;
    };
    let at = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    actions.note(&volee_store::NewJournalEntry {
        at,
        repo: "",
        branch: mission,
        tip: "",
        kind: "close",
        ok: true,
        // Not the person's own hand: an agent did it, when they asked.
        automatic: by_agent,
        message,
    });
}

/// One line: what was written, else the first line of the objective.
fn summary(written: &str, objective: Option<&str>) -> String {
    let line = |text: &str| -> String {
        let words: Vec<&str> = text.split_whitespace().collect();
        words.join(" ").chars().take(SUMMARY).collect()
    };
    let written = line(written);
    if !written.is_empty() {
        return written;
    }
    objective
        .and_then(|o| o.lines().map(line).find(|l| !l.is_empty()))
        .unwrap_or_else(|| "closed".to_owned())
}

async fn write_records(
    shared: &Arc<Shared>,
    write: impl FnOnce(&Store, i64) -> Result<(), volee_store::StoreError> + Send + 'static,
) -> Result<Empty, DaemonError> {
    let unavailable = || DaemonError::Unavailable(NO_RECORDS.to_owned());
    let ui = shared.ui.get().ok_or_else(unavailable)?;
    let sources = Arc::clone(&ui.sources);
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    tokio::task::spawn_blocking(move || {
        let store = sources.store().ok_or_else(unavailable)?;
        write(&store, now).map_err(|error| DaemonError::Unavailable(error.to_string()))
    })
    .await
    .map_err(|error| DaemonError::Unavailable(error.to_string()))??;
    ui.launched.send_modify(|count| *count += 1);
    Ok(Empty {})
}

/// Adds the agents that did not start yet, and gives what they ask the person.
/// The preparations of the launches that are over, or whose agent runs, are
/// forgotten. `views` were read before `launches`: one that began since is in
/// neither, and stays.
fn prepared(
    all: &Preparations,
    views: &[Preparation],
    launches: &[LaunchRecord],
    agents: &mut Vec<UiAgent>,
    said: &dyn Fn(&str) -> bool,
) -> Vec<DecisionCard> {
    let (cards, started) = crate::prepare::cards::agents(views, launches, agents, said);
    let over = |launch: &String| {
        started.contains(launch) || !launches.iter().any(|record| record.id == *launch)
    };
    if views.iter().any(|view| over(&view.launch)) {
        // Seen when this was read: what started since is kept.
        all.forget(|view| views.contains(view) && over(&view.launch));
    }
    let asks = crate::prepare::cards::requests(&cards);
    agents.extend(cards);
    asks
}

impl Sources {
    fn store(&self) -> Option<std::sync::MutexGuard<'_, Store>> {
        self.store
            .as_ref()
            .map(|store| store.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The pane variables of the session's last start.
    fn pane_variables(&self, session: &str) -> BTreeMap<String, String> {
        self.digest(session).pane.clone()
    }

    /// The roles the person, or a lead, linked, without those older than the
    /// mission they name.
    fn roles(&self) -> volee_proto::roles::RolesFile {
        let path = self.files.roles_file.as_deref();
        let mut file = path.map(roles::read).unwrap_or_default();
        if file.roles.is_empty() {
            return file;
        }
        let store = self.store();
        let store = store.as_deref();
        let open = store.and_then(|store| crate::launches::open(store).ok());
        let open = open.unwrap_or_default();
        let closed = store.and_then(|store| store.closed_missions(u32::MAX).ok());
        let closed = closed.unwrap_or_default();
        roles::of_now(&mut file, &|name| {
            if let Some(mission) = crate::missions::record_of(&open, name) {
                return store?.launch_opened_at(&mission.id).ok()?;
            }
            let named = closed.iter().filter(|mission| mission.name == name);
            named.map(|mission| mission.closed_at).max()
        });
        file
    }

    /// What the reports know of the sessions the person ended, and of the
    /// missions being closed.
    fn reports(&self) -> Option<crate::reports::File> {
        let roles = self.files.roles_file.as_deref()?;
        let path = roles.with_file_name(crate::reports::FILE);
        Some(crate::reports::read(&path))
    }

    /// Says what each mission is called now (ADR 0068).
    fn mark_names(&self, missions: &mut [MissionCard]) {
        let Some(names) = self
            .store()
            .map(|store| crate::missions::Names::read(&store))
        else {
            return;
        };
        match names {
            Ok(names) => names.mark(missions),
            Err(why) => tracing::warn!(why, "the missions show the name they were opened with"),
        }
    }

    /// Says what the person called each lead since (ADR 0087).
    fn mark_leads(&self, agents: &mut [UiAgent]) {
        let Some(store) = self.store() else {
            return;
        };
        match crate::lead_names::Names::read(&store) {
            Ok(names) if names.is_empty() => {}
            Ok(names) => names.mark(&crate::follow::Ways::read(&store), agents),
            Err(why) => tracing::warn!(why, "the leads show the name they were launched with"),
        }
    }

    /// Says which agents are left ended.
    fn mark_ended(&self, agents: &mut [UiAgent]) {
        if let Some(reports) = self.reports() {
            let facts = |session: &str| crate::reports::stop_facts(&self.digest(session));
            reports.mark_ended(agents, facts, crate::acts::now_ms());
        }
        // The person went on elsewhere, and only they know where.
        let followed = self.followed();
        for agent in agents.iter_mut() {
            agent.doubt = followed.doubt(&agent.session_id).filter(|_| !agent.alive);
            if agent.doubt.is_some() && agent.ended.is_none() {
                agent.ended = Some(volee_proto::ui::Ended::ByThePerson);
            }
        }
    }

    fn followed(&self) -> std::sync::MutexGuard<'_, crate::follow::proof::Memory> {
        self.followed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives their work to the agents that go on in another session, as far as
    /// the newest listing proves it, and to those a write came too late for.
    fn follow(&self, now: &Now) {
        let Some(roles_file) = self.files.roles_file.as_deref() else {
            return;
        };
        let (Some(dir), Some(store)) = (roles_file.parent(), self.store()) else {
            return;
        };
        let warn = |error: String| tracing::warn!(error, "cannot follow an agent");
        let launches = crate::launches::open(&store).unwrap_or_default();
        let roles = roles::read(roles_file);
        if crate::follow::Ways::read(&store).names_the_past(&launches, &roles) {
            crate::follow::carry(&store, dir).map_err(warn).ok();
        } else {
            crate::follow::carry_late(&store).map_err(warn).ok();
        }
        // What was listed before may be over.
        let (Some(at), None) = (now.view.updated_at, &now.view.error) else {
            return;
        };
        let cards = now.view.agents.iter();
        // One that ended keeps its card for a while, and proves nothing by it.
        let listed: Vec<_> = cards
            .filter(|card| card.alive && now.living.contains(&card.session_id))
            .filter_map(|card| {
                Some(crate::follow::proof::Listed {
                    session: card.session_id.clone(),
                    pid: card.pid?,
                    cwd: card.cwd.clone(),
                })
            })
            .collect();
        let known = crate::follow::proof::Known {
            launches: &launches,
            roles: &roles,
        };
        let eyes = crate::follow::proof::Machine {
            projects: self.files.projects.as_deref(),
        };
        self.followed()
            .look(
                &store,
                &self.digests,
                dir,
                &listed,
                known,
                &eyes,
                at.as_millis(),
                crate::acts::now_ms(),
            )
            .map_err(warn)
            .ok();
    }

    /// Says which sessions each agent had before (ADR 0063). One the person
    /// opened again beside it is an agent of its own meanwhile.
    fn say_earlier(&self, agents: &mut [UiAgent]) {
        let Some(store) = self.store() else {
            return;
        };
        let ways = crate::follow::Ways::read(&store);
        drop(store);
        if ways.is_empty() {
            return;
        }
        let eyes = crate::follow::proof::Machine {
            projects: self.files.projects.as_deref(),
        };
        let living = agents.iter().filter(|a| a.alive);
        let living: HashSet<String> = living.map(|a| a.session_id.clone()).collect();
        for agent in agents {
            let before = ways.before(&agent.session_id);
            let before = before.filter(|session| !living.contains(*session));
            let mut earlier: Vec<_> = before
                .map(|session| volee_proto::ui::Earlier {
                    session: session.to_owned(),
                    pid: self
                        .followed()
                        .program_of(&eyes, session, &self.digest(session)),
                })
                .collect();
            earlier.sort_by(|a, b| a.session.cmp(&b.session));
            agent.earlier = earlier;
        }
    }

    /// What the hook events of `session` say.
    fn digest(&self, session: &str) -> Arc<Digest> {
        self.store()
            .map(|store| self.digests.of(&store, session))
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_lines)] // Each fact is added in turn.
    fn snapshot(
        &self,
        now: &Now,
        decisions: Vec<DecisionCard>,
        settled: Vec<volee_proto::ui::Settled>,
        watched: bool,
        preparations: Option<&Preparations>,
    ) -> Snapshot {
        self.follow(now);
        let view = &now.view;
        let store = self.store();
        let ways = store.as_deref().map(crate::follow::Ways::read);
        drop(store);
        // Claude Code may list the session before for a while: it is one agent.
        let past = |card: &&AgentCard| {
            let left = |ways: &crate::follow::Ways| ways.left(&card.session_id);
            let lives = card.alive && now.living.contains(&card.session_id);
            !lives && ways.as_ref().is_some_and(left)
        };
        let cards = view.agents.iter().filter(|card| !past(card));
        let mut agents: Vec<UiAgent> = cards.map(|card| self.agent(card)).collect();
        for agent in &mut agents {
            agent.unread = now.unread.contains(&agent.session_id);
        }
        if let Some(registry) = self.files.external_registry.as_deref()
            && let Ok(text) = std::fs::read_to_string(registry)
            && let Ok(value) = serde_json::from_str::<Value>(&text)
        {
            registry::link(&value, &mut agents, &|session| {
                self.pane_variables(session).remove("REX_BLOCK")
            });
            for agent in &mut agents {
                if agent.place != Place::Own {
                    agent.role_source = Some(RoleSource::Registry);
                }
            }
        }
        // Before the launches: each preparation has its launch then.
        let views = preparations.map_or_else(Vec::new, Preparations::views);
        let started = |session: &str| {
            let card = view.agents.iter().find(|card| card.session_id == session)?;
            Some(card.started_at?.as_millis())
        };
        let linked = self.roles();
        let launches = self.launches_of(&agents, &linked, &started);
        // Who stays once its session ended: the links of the person count too.
        let known = roles::over(&linked, &launches);
        // One that ended while no daemon ran has its numbers with the first reading.
        let ended = self.ended(&known, &agents).into_iter();
        agents.extend(ended.map(|agent| UiAgent {
            unread: !now.whole || now.unread.contains(&agent.session_id),
            ..agent
        }));
        let said = |session: &str| linked.roles.iter().any(|r| r.session_id == session);
        let mut decisions = decisions;
        if let Some(all) = preparations {
            decisions.extend(prepared(all, &views, &launches, &mut agents, &said));
        }
        for session in records::link(&launches, &mut agents) {
            if let Some(agent) = agents.iter_mut().find(|a| a.session_id == session) {
                agent.role_source = Some(RoleSource::Launched);
            }
        }
        let opened = self.store().map(|store| crate::launches::opened(&store));
        records::since(
            &opened.and_then(Result::ok).unwrap_or_default(),
            &mut agents,
        );
        records::doubt(&launches, &mut agents, &said, crate::acts::now_ms());
        records::may_go_on(&mut agents, &said, &|session| {
            self.followed().doubt(session)?.session
        });
        for agent in &mut agents {
            let (folder, sure) = self.place_of(&launches, agent);
            agent.worked_in = (folder != agent.cwd).then_some(folder);
            agent.place_guessed = !sure;
        }
        let folders: Vec<PathBuf> = agents.iter().map(|a| a.folder().to_owned()).collect();
        let links = self.real.of(&folders);
        for (agent, folder) in agents.iter_mut().zip(&folders) {
            agent.real_folder = links.get(folder).cloned();
        }
        // The sessions could not be listed, so git was asked nothing.
        let failed = !now.whole && now.view.error.is_some();
        records::keep(&known, &mut agents, failed, &|agent| {
            // A linked worktree has a `.git` file, the main checkout a folder.
            crate::agents_view::git_root(agent.folder())
                .is_some_and(|top| top.join(".git").is_file())
        });
        self.describe(&mut agents);
        self.say_earlier(&mut agents);
        launched::follow(&mut agents, &|session| self.digest(session));
        self.add_programs(&mut agents, watched);
        launched::bound(&mut agents);
        let mut missions = records::open_missions(&launches);
        missions.extend(self.closed_missions());
        if let Some(path) = self.files.roles_file.as_deref() {
            roles::apply(&self.roles(), &mut agents, &mut missions);
            // Linked elsewhere since, it hands nothing over there.
            for agent in agents.iter_mut().filter(|a| a.on_mission.is_some()) {
                let launch = launches
                    .iter()
                    .find(|r| Some(&r.id) == agent.launch.as_ref());
                if launch.is_none_or(|record| record.mission != agent.mission) {
                    agent.on_mission = None;
                }
            }
            let notices = crate::notices::read(&notices_path(path));
            let now = i64::try_from(
                SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis()),
            )
            .unwrap_or(i64::MAX);
            let reports = crate::reports::read(&path.with_file_name(crate::reports::FILE));
            for agent in &mut agents {
                agent.report = reports.view(&agent.session_id, now);
            }
            self.mark_ended(&mut agents);
            for agent in &mut agents {
                agent.role_notice = notices
                    .iter()
                    .find(|n| n.session_id == agent.session_id)
                    .map(|n| n.view(now));
            }
        }
        self.mark_names(&mut missions);
        self.mark_leads(&mut agents);
        self.former_leads(&launches, &mut agents);
        // What was left is its worktree: once that went, so does its line, though
        // Claude Code may still list the session.
        agents.retain(|agent| {
            agent.alive
                || agent.left_by.is_none() && agent.former_lead.is_none()
                || agent.place_guessed
                || agent.folder().is_dir()
        });
        // Who stays and what each is are known: the colours are chosen for that.
        self.dress(&mut agents);
        if let Some(store) = self.store() {
            crate::letters::show(&store, &mut agents, crate::acts::now_ms());
        }
        if let Some(path) = self.files.roles_file.as_deref() {
            let path = path.with_file_name(crate::tune::FILE);
            crate::tune::show(&path, &launches, &|id| self.digest(id), &mut agents);
            let fresh = path.with_file_name(crate::fresh::kept::FILE);
            crate::fresh::service::show(&fresh, &mut agents);
            decisions.extend(crate::tune::card::requests(&agents));
        }
        let missions_closed = |name: &str| {
            let mut named = missions.iter().filter(|mission| mission.name == name);
            named.clone().next().is_some() && named.all(|mission| mission.closed_on.is_some())
        };
        let (kept, went_on) = self.store().map_or_else(Default::default, |store| {
            let went_on = store.went_on().unwrap_or_else(|error| {
                tracing::warn!(%error, "cannot read which sessions went on in another one");
                Vec::new()
            });
            (crate::waits::Kept::read(&store), went_on)
        });
        let asked = self.store().and_then(|store| {
            let asked = store.opinions_asked_at();
            asked
                .inspect_err(|error| tracing::warn!(%error, "cannot read who asked for an opinion"))
                .ok()
        });
        let asked = asked.unwrap_or_default();
        let read = |session: &str| self.digest(session);
        for agent in &mut agents {
            let digest = crate::waits::digest_of(&agent.session_id, &went_on, &read);
            agent.last_said = digest.last_said();
            agent.did = digest.lately.did();
        }
        shown::unfinish(&mut agents, &now.rested);
        self.count_deliveries(&launches, &mut agents);
        let lapsed = crate::waits::mark(
            &mut agents,
            &crate::waits::Scene {
                decisions: &decisions,
                settled: &settled,
                kept: &kept,
                missions: &missions,
                closed: &missions_closed,
                digest: &|session| crate::waits::digest_of(session, &went_on, &read),
                started: &|session| {
                    let mut cards = view.agents.iter();
                    let card = cards.find(|card| card.session_id == session)?;
                    Some(card.started_at.filter(|_| card.alive)?.as_millis())
                },
                letter: &|key| {
                    let letter = self.store()?.letter_of(key).ok()??;
                    Some(crate::letters::view(letter))
                },
                asked: &|session| asked.get(session).copied(),
                now: crate::acts::now_ms(),
            },
        );
        // A held request says since when better than the last hook does.
        for agent in &mut agents {
            let asks =
                |d: &&DecisionCard| d.session_id == agent.session_id && !d.is_about_settings();
            if let Some(held) = decisions.iter().find(asks) {
                agent.since = Some(held.created_at);
            }
        }
        // Before the first listing, nobody knows who runs.
        let ended = if view.updated_at.is_some() && view.error.is_none() {
            self.again(
                (&agents, now.whole),
                &missions,
                &crate::waits::asked_by(&decisions, &lapsed),
            )
        } else {
            Vec::new()
        };
        let (rested, again): (Vec<_>, Vec<_>) = ended.into_iter().partition(|(_, rested)| *rested);
        let rows = |found: Vec<(Start, bool)>| found.into_iter().map(|(s, _)| s.agent).collect();
        let beside = self.store().map_or_else(Vec::new, |store| {
            crate::missions::pending::Kept::shown(&store, &launches)
        });
        // Two questions, which are not shown alike.
        let (above, beside) = beside.into_iter().partition(|one| one.above.is_some());
        Snapshot {
            above,
            beside,
            lapsed,
            opinions: Vec::new(),
            revision: 0,
            updated_at: view.updated_at.map(volee_core::time::Timestamp::as_millis),
            error: view.error.clone(),
            unread: !now.whole,
            agents,
            decisions,
            missions,
            settled,
            lead_answers: false,
            language: None,
            settings: Vec::new(),
            practice: volee_proto::practice::View::default(),
            lead_first: BTreeMap::new(),
            looks_again: true,
            again: rows(again),
            rested: rows(rested),
            disk_low: None,
            machine: None,
            limit: None,
            unreadable: None,
        }
    }

    /// The agents that ended and can go on where they were (ADR 0052). `whole` says that
    /// git was read once.
    fn again(
        &self,
        (agents, whole): (&[UiAgent], bool),
        missions: &[MissionCard],
        asked: &HashSet<String>,
    ) -> Vec<(Start, bool)> {
        let Some(roles_file) = self.files.roles_file.as_deref() else {
            return Vec::new();
        };
        let launches: Vec<LaunchRecord> = self
            .store()
            .and_then(|store| store.open_launches().ok())
            .unwrap_or_default()
            .iter()
            .filter_map(|body| serde_json::from_str(body).ok())
            .collect();
        let reports = crate::reports::read(&roles_file.with_file_name(crate::reports::FILE));
        // Unread, one may wait: nobody is then taken for done.
        let letters = self
            .store()
            .and_then(|store| store.open_letters(crate::acts::now_ms()).ok());
        crate::again::Scene {
            launches: &launches,
            roles: &self.roles(),
            missions,
            agents,
            whole,
            digest: &|session| self.digest(session),
            awaited: &|session| {
                let waits = |a: &UiAgent| a.session_id == session && a.waits_for_person.is_some();
                asked.contains(session)
                    || agents.iter().any(waits)
                    || letters.as_ref().is_none_or(|letters| {
                        letters.iter().any(|letter| {
                            letter.session_id == session
                                && matches!(letter.state, LetterState::Waiting | LetterState::Sent)
                        })
                    })
            },
            ended: &|session, sign| reports.ended_by_person(session, sign),
            doubt: &|session| {
                let agent = agents.iter().find(|a| a.session_id == session)?;
                volee_proto::mission::doubt_of(agent)
            },
            conversation: &|session, cwd| {
                let projects = self.files.projects.as_deref()?;
                Some(transcript::locate(projects, cwd, session).is_some())
            },
            life: self.life,
            now: crate::acts::now_ms(),
        }
        .again()
    }

    /// What each agent is for, as written (ADR 0033).
    fn describe(&self, agents: &mut [UiAgent]) {
        let Some(store) = self.store() else {
            return;
        };
        let stored = store.descriptions().unwrap_or_else(|error| {
            tracing::warn!(%error, "cannot read the descriptions");
            HashMap::new()
        });
        drop(store);
        for agent in agents {
            agent.description = stored.get(&agent.session_id).map(|stored| Description {
                text: stored.text.clone(),
                by: if stored.by == "model" {
                    DescribedBy::Model
                } else {
                    DescribedBy::Excerpt
                },
            });
        }
    }

    /// The programs each agent launched. The process table is read again only
    /// while an interface is `watched`: nothing else uses them, and what was
    /// last seen is kept meanwhile.
    fn add_programs(&self, agents: &mut [UiAgent], watched: bool) {
        let now = i64::try_from(
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis()),
        )
        .unwrap_or(i64::MAX);
        let mut known = self.programs.lock().unwrap_or_else(PoisonError::into_inner);
        let mut in_front = self.in_front.lock().unwrap_or_else(PoisonError::into_inner);
        let mut processes = self
            .processes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (read, table) = &mut *processes;
        // Two wakes in a row read it once.
        if watched
            && !agents.is_empty()
            && read.is_none_or(|at| at.elapsed() >= PROGRAMS_EVERY)
            && table.refresh()
        {
            let lately = read.is_some_and(|at| at.elapsed() < 3 * PROGRAMS_EVERY);
            *read = Some(std::time::Instant::now());
            let pid = |agent: &UiAgent| agent.pid.filter(|_| agent.alive);
            let programs::Table { procs, shared, .. } = table;
            let machine = programs::Machine::new(procs, agents.iter().filter_map(pid));
            for agent in agents.iter() {
                let before = known.entry(agent.session_id.clone()).or_default();
                // A script found once stays the agent's while it runs, even
                // when the child that showed its tag is not there this time.
                let kept: Vec<(u32, i64)> = before
                    .iter()
                    .filter(|d| d.ended_at.is_none())
                    .filter_map(|d| Some((d.id.parse().ok()?, d.started_at)))
                    .collect();
                let digest = self.digest(&agent.session_id);
                let waited = machine.in_front(pid(agent), digest.lately.open(), now);
                let seen = in_front.entry(agent.session_id.clone()).or_default();
                let nobody = |id: &str| digest.lately.nobody_said(id);
                programs::wait(seen, waited, nobody, lately, now);
                let told: Vec<&str> = agent
                    .drones
                    .iter()
                    .chain(seen.iter())
                    .filter(|d| d.ended_at.is_none())
                    .filter_map(|d| d.command.as_deref())
                    .collect();
                let from = programs::Launcher {
                    told: &told,
                    pid: pid(agent),
                    launch: agent.launch.as_deref(),
                    session: &agent.session_id,
                    earlier: &agent.earlier,
                };
                let from = machine.proven(from, shared);
                programs::follow(before, machine.launched_by(from, &kept, now), now);
            }
            known.retain(|session, _| agents.iter().any(|a| a.session_id == *session));
            in_front.retain(|session, _| agents.iter().any(|a| a.session_id == *session));
        }
        for agent in agents {
            if let Some(waited) = in_front.get(&agent.session_id).filter(|w| !w.is_empty()) {
                // Its hooks may have said since that it ended.
                let digest = self.digest(&agent.session_id);
                let ours =
                    |one: &&Drone| digest.lately.nobody_said(&one.id) && programs::shows(one, now);
                agent.drones.extend(waited.iter().filter(ours).cloned());
                agent.drones.sort_by_key(|drone| drone.started_at);
            }
            if let Some(programs) = known.get(&agent.session_id) {
                agent.drones.extend(programs.iter().cloned());
                agent.drones.sort_by_key(|drone| drone.started_at);
            }
        }
    }

    fn closed_missions(&self) -> Vec<MissionCard> {
        let Some(store) = self.store() else {
            return Vec::new();
        };
        store
            .closed_missions(CLOSED)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "cannot read the closed missions");
                Vec::new()
            })
            .into_iter()
            .map(closed_card)
            .collect()
    }

    /// How many commits each worker with a branch of its own delivered to its
    /// mission since it got its place there.
    fn count_deliveries(&self, launches: &[LaunchRecord], agents: &mut [UiAgent]) {
        let placed = |agent: &UiAgent| {
            let of = |r: &&LaunchRecord| Some(&r.id) == agent.launch.as_ref();
            let record = launches.iter().find(of)?;
            let seat = record.seat.as_ref().filter(|seat| seat.own)?;
            agent.on_mission.is_some().then_some((record, seat))
        };
        if !agents.iter().any(|agent| placed(agent).is_some()) {
            return;
        }
        let mut read = self
            .delivered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let (last, told) = &mut *read;
        // Only what the journal has since: it only grows.
        let Some(Ok((to, new))) = self.store().map(|store| store.deliveries(*last)) else {
            return;
        };
        *last = to;
        told.extend(new);
        for agent in agents {
            let Some((record, seat)) = placed(agent) else {
                continue;
            };
            let repo = record.cwd.to_string_lossy();
            // One started again under its name delivers for itself from then on.
            let next = launches
                .iter()
                .filter(|r| r.name == record.name && r.cwd == record.cwd)
                .filter_map(|r| r.seat.as_ref())
                .filter(|s| s.branch == seat.branch && s.given_at > seat.given_at)
                .map(|s| s.given_at)
                .min();
            let its = told.iter().filter(|told| {
                told.at >= seat.given_at
                    && next.is_none_or(|next| told.at < next)
                    && told.repo == repo
                    && told.branch == seat.branch
            });
            let commits = its.filter_map(|told| {
                crate::trees::commits_said(&told.message, &record.name, &seat.branch)
            });
            agent.delivered = Some(commits.sum());
        }
    }

    /// Names the lead that is gone, for the workers it left. Its launch may be
    /// taken back, or the person may have linked it as a lead.
    fn former_leads(&self, launches: &[LaunchRecord], agents: &mut [UiAgent]) {
        let every = std::cell::OnceCell::new();
        records::former_leads(launches, agents, &|lead| {
            let every: &Vec<LaunchRecord> = every.get_or_init(|| {
                let all = self.store().and_then(|store| store.all_launches().ok());
                let all = all.unwrap_or_default();
                all.iter()
                    .filter_map(|body| serde_json::from_str(body).ok())
                    .collect()
            });
            let of = |r: &&LaunchRecord| r.session_id.as_deref() == Some(lead);
            let name = every.iter().rev().find(of).map(|r| r.name.clone());
            name.or_else(|| {
                let roles = roles::read(self.files.roles_file.as_deref()?).roles;
                roles.into_iter().find(|r| r.session_id == lead)?.name
            })
        });
    }

    /// Where an agent works: the worktree it was given or started in. Its last
    /// hook may name any other folder. `false`: that is a guess.
    fn place_of(&self, launches: &[LaunchRecord], agent: &UiAgent) -> (PathBuf, bool) {
        let of = |record: &&LaunchRecord| record.session_id.as_ref() == Some(&agent.session_id);
        let seat = launches.iter().rfind(of).and_then(|r| r.seat.as_ref());
        let digest = self.digest(&agent.session_id);
        crate::agents_view::place(seat.map(|s| s.folder.as_path()), &digest, &agent.cwd)
    }

    /// The open launches, the oldest first, each with the whole id of its session
    /// as soon as `agents` show it and it is proven to be born of that launch
    /// ([`Self::proven`]). The store is not held while that is looked for.
    fn launches_of(
        &self,
        agents: &[UiAgent],
        linked: &volee_proto::roles::RolesFile,
        started: &dyn Fn(&str) -> Option<i64>,
    ) -> Vec<LaunchRecord> {
        let read = || crate::launches::open(&*self.store()?).ok();
        let mut launches = read().unwrap_or_default();
        self.tabs_came(&mut launches, agents);
        if launches.iter().all(|r| born::listed(r, agents).is_empty()) && !self.heard_a_hook() {
            return launches;
        }
        let linked = linked.roles.iter().map(|r| r.session_id.clone()).collect();
        let proven = self.proven(&launches, agents, &linked, started);
        if !proven.is_empty() {
            // Read again: the person may have linked one of them meanwhile.
            let came = self
                .store()
                .map(|store| crate::launches::came(&store, &proven, &self.linked()));
            if let Some(Err(error)) = came {
                tracing::warn!(%error, "cannot write down which session a launch started");
            }
            launches = read().unwrap_or(launches);
        }
        for record in &mut launches {
            // Nothing proves that it is this one: it gets no role from it.
            if !born::listed(record, agents).is_empty() {
                record.said = Some(SaidSession {
                    session_id: None,
                    short_id: record.short_id.take(),
                });
            }
        }
        launches
    }

    /// The agents of an open mission whose session Claude Code no longer
    /// lists, as volee knows them.
    fn ended(&self, launches: &[LaunchRecord], agents: &[UiAgent]) -> Vec<UiAgent> {
        let is_listed = |id: &str| agents.iter().any(|a| a.session_id == id);
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        for id in launches.iter().filter_map(|r| r.session_id.as_deref()) {
            if let Some(agent) = agents.iter().find(|a| a.session_id == id) {
                let seen = listed.entry(id.to_owned()).or_default();
                // A read without git facts does not forget the ones known.
                if agent.repo.is_some() {
                    seen.repo.clone_from(&agent.repo);
                    seen.branch.clone_from(&agent.branch);
                }
            }
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        let mut ended: Vec<UiAgent> = Vec::new();
        for record in records::lasting(launches) {
            let Some(session) = record.session_id.as_deref() else {
                continue;
            };
            if is_listed(session) || ended.iter().any(|a| a.session_id == session) {
                continue;
            }
            let digest = self.digest(session);
            let last = digest.last.as_ref();
            let known = listed.get(session);
            let over = known.is_some()
                || last.is_some_and(|last| last.event == "SessionEnd" || now - last.at > SILENT_MS);
            if !over {
                continue;
            }
            let cwd = last
                .and_then(|event| event.cwd.as_ref())
                .map_or_else(|| record.cwd.clone(), PathBuf::from);
            let meta = self.meta(session, &cwd);
            let at = last.map(|last| last.at);
            let mut drones = digest.drones();
            launched::cut(&mut drones);
            ended.push(UiAgent {
                session_id: session.to_owned(),
                name: Some(record.name.clone()),
                state: Some(AgentState::Stopped),
                since: at,
                repo: known.and_then(|seen| seen.repo.clone()).or_else(|| {
                    record
                        .cwd
                        .file_name()
                        .or_else(|| cwd.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                }),
                branch: known.and_then(|seen| seen.branch.clone()),
                cwd,
                model: meta.as_ref().map(|m| m.model.clone()),
                context_tokens: meta.as_ref().map(|m| m.context_tokens),
                drones,
                ..UiAgent::default()
            });
        }
        ended
    }

    fn agent(&self, card: &AgentCard) -> UiAgent {
        let seen = self.digest(&card.session_id);
        let meta = self.meta(&card.session_id, &card.cwd);
        let interrupted = self.cut_at(&card.session_id).filter(|_| card.alive);
        let since = match &card.state {
            AgentState::NeedsInput { .. } => card.hooks.last_event_at,
            AgentState::Working | AgentState::Launching => seen.prompted_at,
            _ => card.hooks.activity.last_stop_at,
        };
        let busy = matches!(
            card.state,
            AgentState::Working | AgentState::NeedsInput { .. }
        );
        let mut drones = seen.drones();
        // A session that ended took its drones with it.
        if !card.alive {
            launched::cut(&mut drones);
        }
        let (state, waiting_for, since, quota) = standing(card, &seen, since);
        let repo = card.repo.as_ref();
        let weight = &seen.weight;
        let (context_window, cache) = self.weighed(card, &seen, meta.as_ref());
        // A session that waits and has sent no hook: say why when the
        // settings of its project explain it.
        let hooks_lead = (card.alive
            && matches!(card.state, AgentState::NeedsInput { .. })
            && card.hooks.events == 0)
            .then(|| {
                let root = repo.map(|repo| repo.root.as_path());
                let tree = repo.and_then(|repo| repo.worktree.as_deref());
                let places: Vec<&Path> = [Some(card.cwd.as_path()), tree, root]
                    .into_iter()
                    .flatten()
                    .collect();
                let account = crate::reach::account_settings();
                crate::reach::lead(&places, self.files.hook_port, account.as_deref())
            });
        UiAgent {
            session_id: card.session_id.clone(),
            name: card.name.clone(),
            state: Some(state),
            waiting_for,
            // Without a hook that says since when, no age is shown: how old
            // the session is would read as how long it has been idle.
            since,
            background: card.background,
            alive: card.alive,
            pid: card.pid,
            cwd: card.cwd.clone(),
            repo: repo.map(|repo| repo.name.clone()),
            branch: repo.and_then(|repo| repo.branch.clone()),
            base: repo.and_then(|repo| repo.base.clone()),
            base_source: repo.and_then(|repo| repo.base_source.clone()),
            proof: None,
            changes: card.git.as_ref().map(|git| Changes {
                ahead: git.ahead,
                files: git.diff.files,
                insertions: git.diff.insertions,
                deletions: git.diff.deletions,
                dirty: git.dirty,
                merged: git.merged,
                pull_request: git.pull_request.as_ref().map(|pr| pr.number),
            }),
            merged_commit: card.git.as_ref().and_then(|git| git.merged_commit.clone()),
            merged_into: card.git.as_ref().and_then(|git| git.merged_into.clone()),
            taken_over: card.git.as_ref().and_then(|git| {
                let by = git.taken_by.clone()?;
                Some(TakenOver { by, noted: false })
            }),
            lines_landed: card.git.as_ref().and_then(|git| git.lines_landed),
            finished: card.finished_work,
            git_silence: card.git_silence.clone(),
            model: meta
                .as_ref()
                .map(|meta| meta.model.clone())
                .or_else(|| seen.model.as_deref().map(transcript::model_label)),
            context_percent: meta
                .as_ref()
                .zip(context_window)
                .and_then(|(meta, window)| window.share(meta.context_tokens)),
            context_tokens: meta.map(|meta| meta.context_tokens),
            context_window,
            cache,
            resumed: weight.resumed,
            compacted: weight.compactions.said(),
            instructions: u32::try_from(weight.instructions.len())
                .ok()
                .filter(|count| *count > 0),
            quota,
            crons: weight
                .crons
                .and_then(|crons| u32::try_from(crons).ok())
                .filter(|c| *c > 0),
            drones,
            stopped_last: card.hooks.activity.stopped_last(),
            doing: seen.doing.clone().filter(|_| busy),
            doing_for: seen.doing_for.clone().filter(|_| busy),
            sent: seen.sent.clone(),
            hooks_lead,
            interrupted,
            ..UiAgent::default()
        }
    }

    /// The window the size of a session is a share of and the state of its
    /// cache, once its transcript said a size.
    fn weighed(
        &self,
        card: &AgentCard,
        seen: &Digest,
        meta: Option<&Meta>,
    ) -> (
        Option<volee_proto::weight::ContextWindow>,
        Option<volee_proto::weight::Cache>,
    ) {
        let Some(meta) = meta else {
            return (None, None);
        };
        let repo = card.repo.as_ref();
        let root = repo.map(|repo| repo.root.as_path());
        let tree = repo.and_then(|repo| repo.worktree.as_deref());
        let places: Vec<&Path> = [Some(card.cwd.as_path()), tree, root]
            .into_iter()
            .flatten()
            .collect();
        let model = seen.runs_with.model.as_ref();
        let model = model.map(|said| said.value.as_str());
        let window = self.window(&card.session_id, seen.weight.window, &places, model);
        let now = crate::clock::Clock::now(&crate::clock::SystemClock).as_millis();
        let cache = crate::weight::cache(meta, seen.weight.resumed.as_ref(), now);
        (window, Some(cache))
    }

    /// The window the size of `session` is a share of, when it is known. The
    /// settings files are read again at most every [`SETTINGS_EVERY`].
    fn window(
        &self,
        session: &str,
        stated: Option<u64>,
        places: &[&Path],
        model: Option<&str>,
    ) -> Option<volee_proto::weight::ContextWindow> {
        // Nothing is read for a window that nothing stated.
        stated?;
        let mut read = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = read
            .get(session)
            .filter(|(at, _)| at.elapsed() < SETTINGS_EVERY);
        let said = if let Some((_, said)) = fresh {
            *said
        } else {
            // Claude Code's account settings are beside its `projects`.
            let account = self.files.projects.as_deref().and_then(Path::parent);
            let account = account.map(|dir| dir.join("settings.json"));
            let said = crate::weight::settings(places, account.as_deref(), model);
            read.insert(session.to_owned(), (std::time::Instant::now(), said));
            said
        };
        crate::weight::window(stated, said)
    }

    /// When the last turn of `session` was cut, as [`Self::meta`] last read it.
    fn cut_at(&self, session: &str) -> Option<i64> {
        let cache = self
            .transcripts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache.get(session)?.cut
    }

    /// The model and context of `session`, read again only when its
    /// transcript changed.
    fn meta(&self, session: &str, cwd: &Path) -> Option<Meta> {
        let projects = self.files.projects.as_deref()?;
        let mut cache = self
            .transcripts
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let cached = cache.get(session).filter(|c| c.path.is_file()).cloned();
        let mut entry = match cached {
            Some(entry) => entry,
            None => CachedMeta {
                path: transcript::locate(projects, cwd, session)?,
                stamp: None,
                meta: None,
                cut: None,
            },
        };
        let stamp = std::fs::metadata(&entry.path)
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        if stamp != entry.stamp {
            entry.stamp = stamp;
            // A reply that scrolled out of the tail does not erase what was
            // known, nor does one that says nothing of the cache erase its kind.
            entry.meta = transcript::meta(&entry.path, entry.meta.as_ref()).or(entry.meta);
            entry.cut = transcript::cut_at(&entry.path);
        }
        let meta = entry.meta.clone();
        cache.insert(session.to_owned(), entry);
        meta
    }
}

/// What a session at rest is, when its last turn did not end well: Claude Code
/// lists one whose turn failed as idle, and only the hook says that it stopped on
/// an error. One that a usage limit stopped waits for the quota: it did not fail
/// (ADR 0079, 5.9).
fn standing(
    card: &AgentCard,
    seen: &Digest,
    since: Option<i64>,
) -> (
    AgentState,
    Option<String>,
    Option<i64>,
    Option<volee_proto::weight::QuotaWait>,
) {
    let at_rest = card.alive && matches!(card.state, AgentState::Idle | AgentState::Done);
    let failed = seen.failed.clone().filter(|_| at_rest);
    let quota = seen.weight.quota.filter(|_| at_rest);
    match (failed, quota) {
        (Some(failed), _) => (
            AgentState::Failed,
            failed.kind.map(|kind| format!("error: {kind}")),
            Some(failed.at),
            None,
        ),
        (None, Some(wait)) => (
            card.state.clone(),
            Some(wait.words().to_owned()),
            Some(wait.since),
            quota,
        ),
        (None, None) => (card.state.clone(), card.waiting_for.clone(), since, None),
    }
}

#[cfg(test)]
mod close_tests {
    use super::{close_message, split_records};
    use volee_proto::records::LaunchRecord;
    use volee_proto::ui::Place;

    fn record(id: &str, kind: Place, parent: Option<&str>) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            kind,
            name: id.to_owned(),
            session_id: Some(format!("s-{id}")),
            mission: Some("m".to_owned()),
            objective: Some("Sell".to_owned()),
            parent: parent.map(str::to_owned),
            ..LaunchRecord::default()
        }
    }

    #[test]
    #[allow(clippy::assert_is_empty)]
    fn a_worker_that_stays_moves_under_the_lead_and_the_rest_is_taken_back() {
        let coordinator = record("boss", Place::Mission, Some("s-lead"));
        let kept = record("api", Place::Worker, Some("s-boss"));
        let gone = record("web", Place::Worker, Some("s-boss"));
        let all = [&coordinator, &kept, &gone];
        // By session id, and by name.
        for key in ["s-api", "api"] {
            let (taken, moved) = split_records(&all, &[key.to_owned()]);
            assert_eq!(taken, ["boss", "web"]);
            assert_eq!(moved.len(), 1);
            let body: LaunchRecord = serde_json::from_str(&moved[0].1).unwrap();
            assert_eq!(moved[0].0, "api");
            assert_eq!(body.parent.as_deref(), Some("s-lead"));
            assert_eq!((body.mission, body.objective), (None, None));
            assert_eq!(body.left_by.as_deref(), Some("m"));
        }
        // A name is a worktree's: it never keeps a coordinator.
        let (taken, moved) = split_records(&all, &["boss".to_owned()]);
        assert_eq!(taken.len(), 3);
        assert!(moved.is_empty());
        // One that could not be stopped is named by its session.
        let (taken, moved) = split_records(&all, &["s-boss".to_owned()]);
        assert_eq!(taken, ["api", "web"]);
        let body: LaunchRecord = serde_json::from_str(&moved[0].1).unwrap();
        assert_eq!(
            (body.kind, body.left_by.as_deref()),
            (Place::Worker, Some("m"))
        );
    }

    #[test]
    fn the_journal_says_who_closed_the_mission_and_what_was_done() {
        assert_eq!(
            close_message(None, "Refunds work", ""),
            "closed by you: Refunds work"
        );
        assert_eq!(
            close_message(Some("boss"), "Refunds work", "stopped api; kept db"),
            "closed by agent boss: Refunds work. stopped api; kept db"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use volee_proto::methods::AgentsView;

    /// The launches were read, then a launch came and its preparation began.
    #[test]
    fn a_window_without_the_focus_is_not_looked_at() {
        let open = Open::default();
        assert!(!open.any() && !open.looked_at());
        let first = open.enter(Some(1));
        assert!(open.looked_at(), "it never spoke of its focus");
        open.focus(1, false);
        open.focus(9, false);
        assert!(open.any() && !open.looked_at());
        // A second one, whose terminal says nothing.
        let second = open.enter(None);
        assert!(open.looked_at());
        drop(second);
        assert!(!open.looked_at());
        open.focus(1, true);
        assert!(open.looked_at());
        open.focus(1, false);
        drop(first);
        // The same process opens again: what it said is over.
        let _again = open.enter(Some(1));
        assert!(open.looked_at());
    }

    #[test]
    fn deliveries_are_counted_for_a_branch_of_its_own_and_read_once() {
        let store = Store::open_in_memory().unwrap();
        let told = |ui: &Ui, at, message: &str| {
            let entry = volee_store::NewJournalEntry {
                at,
                repo: "/work",
                branch: "mission/cart",
                tip: "abc",
                kind: "deliver",
                ok: true,
                automatic: false,
                message,
            };
            ui.sources.store().unwrap().journal_add(&entry).unwrap();
        };
        let launch = |id: &str, own| LaunchRecord {
            id: id.to_owned(),
            name: id.to_owned(),
            cwd: "/work".into(),
            seat: Some(volee_proto::records::Seat {
                branch: "mission/cart".to_owned(),
                own,
                given_at: 10,
                ..volee_proto::records::Seat::default()
            }),
            ..LaunchRecord::default()
        };
        let launches = [launch("own", true), launch("right-on-it", false)];
        let mut agents = ["own", "right-on-it"].map(|id| UiAgent {
            launch: Some(id.to_owned()),
            on_mission: Some(volee_proto::ui::OnMission::Delivered),
            ..UiAgent::default()
        });
        let ui = Ui::late(Snapshot::default(), UiFiles::default(), store);
        told(
            &ui,
            5,
            "own: Delivered into mission/cart: 7 commits, 1 file",
        );
        told(
            &ui,
            11,
            "own: Delivered into mission/cart: 3 commits, 1 file",
        );
        ui.sources.count_deliveries(&launches, &mut agents);
        assert_eq!(agents[0].delivered, Some(3), "since it has its place");
        assert_eq!(agents[1].delivered, None, "it has no count of its own");
        told(
            &ui,
            12,
            "own: Delivered into mission/cart: 1 commit, 1 file",
        );
        for _ in 0..2 {
            ui.sources.count_deliveries(&launches, &mut agents);
            assert_eq!(agents[0].delivered, Some(4));
            assert_eq!(ui.sources.delivered.lock().unwrap().1.len(), 3);
        }
        // Released, and another one started under its name: each has its own.
        let mut launches = launches.to_vec();
        let mut again = launches[0].clone();
        again.id = "own-again".to_owned();
        again.seat.as_mut().unwrap().given_at = 20;
        launches.push(again);
        agents[1].launch = Some("own-again".to_owned());
        told(
            &ui,
            21,
            "own: Delivered into mission/cart: 2 commits, 1 file",
        );
        ui.sources.count_deliveries(&launches, &mut agents);
        assert_eq!(agents[0].delivered, Some(4), "not what came after it");
        assert_eq!(agents[1].delivered, Some(2));
    }

    #[test]
    fn a_preparation_that_begins_while_the_launches_are_read_stays() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("db")).unwrap();
        let one = Preparation {
            launch: "l1".to_owned(),
            ..Preparation::default()
        };
        let body = serde_json::json!({ "view": one }).to_string();
        store.put_preparation("l1", &body, 1).unwrap();
        let all = Preparations::open(&dir.path().join("db"), 1).unwrap();
        prepared(&all, &[], &[], &mut Vec::new(), &|_| false);
        assert_eq!(all.views().len(), 1);
        // Seen before, and its launch is over.
        prepared(&all, &all.views(), &[], &mut Vec::new(), &|_| false);
        assert_eq!(all.views().len(), 0);
    }

    /// A session on its own that Claude Code lists.
    fn listed(id: &str, name: &str) -> AgentCard {
        AgentCard {
            session_id: id.to_owned(),
            name: Some(name.to_owned()),
            background: true,
            handle: None,
            alive: true,
            pid: None,
            cwd: "/work".into(),
            started_at: None,
            state: AgentState::Idle,
            waiting_for: None,
            waits_for_person: None,
            asks_above: None,
            interrupted: None,
            repo: None,
            git: None,
            git_error: None,
            git_silence: None,
            hooks: volee_proto::methods::HookFacts::default(),
            finished_work: false,
        }
    }

    /// Until it runs, the card is the agent: under its mission and whoever leads it, with
    /// its colours and its settings, wherever its preparation is. A session that only has
    /// its name gets nothing of that.
    #[test]
    #[allow(clippy::too_many_lines)] // One agent, in each of its states.
    fn an_agent_that_did_not_start_is_in_its_mission() {
        use volee_proto::prepare::Phase;

        const CAME: &str = "28ea197e-1111-4222-8333-444455556666";
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        let launch = |id: &str, kind| LaunchRecord {
            id: id.to_owned(),
            name: id.to_owned(),
            cwd: "/work".into(),
            mission: Some("cart".to_owned()),
            kind,
            ..LaunchRecord::default()
        };
        let coordinator = LaunchRecord {
            session_id: Some("coord".to_owned()),
            ..launch("chief", Place::Mission)
        };
        let worker = LaunchRecord {
            parent: Some("coord".to_owned()),
            options: vec!["--effort".to_owned(), "high".to_owned()],
            permission_mode: Some("plan".to_owned()),
            lead_answers: Some(false),
            ..launch("till", Place::Worker)
        };
        for record in [coordinator, worker.clone()] {
            crate::launches::told(&store, record, None, 1).unwrap();
        }
        let files = UiFiles {
            roles_file: Some(dir.path().join("roles.json")),
            ..UiFiles::default()
        };
        let ui = Ui::late(Snapshot::default(), files, store);
        let view = |session: &str| AgentsView {
            agents: vec![listed("coord", "chief"), listed(session, "till")],
            ..AgentsView::default()
        };
        let mut worn = Vec::new();
        for (phase, step) in [
            (Phase::Queued, ""),
            (Phase::Running, "bun install"),
            (Phase::Ready, "bun install"),
            (Phase::Asks, ""),
            (Phase::Failed, "bun install"),
            // It was starting, and nothing showed it.
            (Phase::Failed, crate::prepare::STARTING),
            (Phase::Cancelled, ""),
        ] {
            let one = Preparation {
                launch: "till".to_owned(),
                folder: "/work/.claude/worktrees/till".into(),
                phase,
                step: step.to_owned(),
                ..Preparation::default()
            };
            let all = Preparations::holding(&dir.path().join("db"), one);
            let sources = &ui.sources;
            let now = sources.snapshot(
                &view("mine").into(),
                Vec::new(),
                Vec::new(),
                false,
                Some(&all),
            );
            let of = |id: &str| now.agents.iter().find(|a| a.session_id == id).unwrap();
            let card = of("launch:till");
            let role = |a: &UiAgent| (a.place, a.mission.clone(), a.parent.clone());
            let its = (
                Place::Worker,
                Some("cart".to_owned()),
                Some("coord".to_owned()),
            );
            assert_eq!(role(card), its, "{phase:?}");
            assert!(card.kept, "{phase:?}");
            assert_eq!(card.effort.as_deref(), Some("high"), "{phase:?}");
            assert_eq!(card.permission_mode.as_deref(), Some("plan"), "{phase:?}");
            assert_eq!(card.lead_answers, Some(false), "{phase:?}");
            let asks = now.decisions.iter().any(|d| d.session_id == "launch:till");
            assert_eq!(asks, phase.needs_the_person(), "{phase:?}");
            assert_eq!(now.missions.len(), 1, "{phase:?}");
            worn.push(card.plumage);
            // The person's own, of the same name.
            assert_eq!(role(of("mine")), (Place::Own, None, None), "{phase:?}");
            assert_eq!(of("mine").launch, None, "{phase:?}");
        }
        let came = LaunchRecord {
            short_id: Some("28ea197e".to_owned()),
            ..worker
        };
        crate::launches::told(&ui.sources.store().unwrap(), came, None, 2).unwrap();
        let one = Preparation {
            launch: "till".to_owned(),
            phase: Phase::Ready,
            ..Preparation::default()
        };
        let all = Preparations::holding(&dir.path().join("db"), one);
        // The start of its id is written, and Claude Code does not list it yet.
        let sources = &ui.sources;
        let now = sources.snapshot(
            &view("mine").into(),
            Vec::new(),
            Vec::new(),
            false,
            Some(&all),
        );
        let mut its = now.agents.iter().filter(|a| a.mission.is_some());
        let its = its.find(|a| a.place == Place::Worker).unwrap();
        assert_eq!((its.session_id.as_str(), its.kept), ("launch:till", true));
        worn.push(its.plumage);
        // It runs: the session takes the place of its card, in the same colours.
        let mut runs = view(CAME);
        runs.agents[1].started_at = Some(volee_core::time::Timestamp::from_millis(3));
        let now = (ui.sources).snapshot(&runs.into(), Vec::new(), Vec::new(), false, Some(&all));
        let its: Vec<_> = (now.agents.iter())
            .filter(|a| a.launch.as_deref() == Some("till"))
            .collect();
        assert_eq!(its.len(), 1);
        assert_eq!(its[0].session_id, CAME);
        assert_eq!(its[0].mission.as_deref(), Some("cart"));
        assert!(worn.iter().all(|w| w.is_some() && *w == its[0].plumage));
    }

    /// It was at rest when the person was asked, and works when the first agent is to be
    /// stopped.
    #[test]
    fn a_mission_does_not_end_once_one_of_its_agents_works_again() {
        let of = |state: AgentState| Snapshot {
            agents: vec![UiAgent {
                session_id: "w".to_owned(),
                name: Some("api".to_owned()),
                place: Place::Worker,
                mission: Some("cart".to_owned()),
                alive: true,
                state: Some(state),
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        assert_eq!(still_ends(&of(AgentState::Idle), "cart"), Ok(()));
        let why = still_ends(&of(AgentState::Working), "cart").unwrap_err();
        assert!(why.starts_with(volee_proto::mission::NOT_CLOSED), "{why}");
        assert!(why.contains("api"), "{why}");
        assert_eq!(still_ends(&of(AgentState::Working), "docs"), Ok(()));
    }

    /// Its agent was stopped for its settings between the two looks: the mission stays,
    /// and closing it again works once the agent is let go.
    #[test]
    fn a_mission_waits_for_one_that_comes_back_since_it_was_looked_at() {
        let nobody = || Ok(None);
        let looks = std::cell::Cell::new(0);
        let changed = std::cell::Cell::new(false);
        let lives = || {
            looks.set(looks.get() + 1);
            if looks.get() == 1 {
                return Ok(Some("cart runs in it".to_owned()));
            }
            changed.set(looks.get() == 2);
            Ok(None)
        };
        let comes_back = || changed.get().then(|| "volee stopped cart".to_owned());
        let patience = Duration::from_secs(60);
        assert_eq!(comes_back(), None, "nothing at the first look");
        let said = nobody_left(&lives, &comes_back, patience);
        assert_eq!(said, Err("volee stopped cart".to_owned()));
        assert_eq!(nobody_left(&lives, &comes_back, patience), Ok(()));
        // Whoever lives there, or cannot be read, holds it; nothing is waited for.
        for said in [Ok(Some("it runs".to_owned())), Err("it runs".to_owned())] {
            let lives = || said.clone();
            let found = nobody_left(&lives, &|| None, Duration::ZERO);
            assert_eq!(found, Err("it runs".to_owned()));
        }
        assert_eq!(nobody_left(&nobody, &|| None, Duration::ZERO), Ok(()));
    }
}
