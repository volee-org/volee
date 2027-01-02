//! The socket server: one task per connection, one task per request.

use std::fs::{self, File, TryLockError};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinSet;
use volee_core::time::Timestamp;
use volee_git::Git;
use volee_harness::Harness;
use volee_proto::methods::{ForgeStatus, HarnessStatus, Method, Shutdown};
use volee_proto::paths::Paths;
use volee_proto::rpc::{self, Id, Outcome, Request, Response, RpcError, Version2};
use volee_proto::ui::UiSubscribe;

use crate::asked::{Arrived, Fate, Requests};
use crate::clock::Clock;
use crate::error::DaemonError;
use crate::evidence::EvidenceSources;
use crate::handlers::{dispatch, unknown};

/// What the daemon needs to run.
pub struct Config {
    /// Where the socket, the lock and the state live.
    pub paths: Paths,
    /// The clock.
    pub clock: Arc<dyn Clock>,
    /// What is known about the harnesses on this machine.
    pub harnesses: Vec<HarnessStatus>,
    /// The harness the agents view lists, when one is
    /// installed.
    pub harness: Option<Arc<dyn Harness>>,
    /// Where workspaces and delivery evidence are read from:
    /// [`EvidenceSources::default()`] reads nothing.
    pub evidence: EvidenceSources,
    /// The hook server that receives Claude Code's `http` hooks; `None`
    /// starts none.
    pub hook_server: Option<crate::hook_server::HookServerConfig>,
    /// The agents view: `claude agents --json` joined to hooks and git, read
    /// every `poll_interval`; `None` starts none.
    pub agents_view: Option<crate::agents_view::AgentsViewConfig>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("paths", &self.paths)
            .field("clock", &self.clock)
            .field("evidence", &self.evidence)
            .finish_non_exhaustive()
    }
}

/// State shared by every connection.
pub(crate) struct Shared {
    /// When the daemon started.
    pub(crate) started_at: Timestamp,
    clock: Arc<dyn Clock>,
    /// What agents asked the person with `ask_human`.
    pub(crate) questions: crate::questions::Questions,
    pub(crate) harnesses: Vec<HarnessStatus>,
    pub(crate) git: Option<Arc<dyn Git>>,
    /// The forge client, for the pull request of a finished change.
    pub(crate) forge_client: Option<Arc<dyn volee_git::Forge>>,
    /// How the running programs are read.
    pub(crate) programs: volee_mux::programs::ReadMachine,
    /// How a caller's process and its ancestors are read.
    pub(crate) callers: volee_mux::process::ReadLine,
    /// How the AI that runs a process is read.
    pub(crate) agent_at: volee_mux::programs::ReadAgent,
    /// Who the open interfaces are.
    openers: crate::asked::Openers,
    /// What was asked and is being done.
    pub(crate) under_way: crate::asked::UnderWay,
    /// What the interfaces show in their live views.
    pub(crate) views: crate::release::Views,
    /// The list of the worktrees, as far as it is read.
    pub(crate) worktrees: crate::worktrees::Board,
    /// What they weigh.
    pub(crate) weights: Arc<crate::disk::Weights>,
    pub(crate) settings: volee_config::Config,
    /// The settings the person changes in volee, read live (ADR 0066).
    pub(crate) live: Arc<crate::settings::Live>,
    /// What volee does of good practice by itself (ADR 0079): what every
    /// automatism asks before it does or says anything unasked.
    pub(crate) practice: Arc<crate::practice::Practices>,
    /// The whole test runs seen at once, and the next actions that wait for
    /// them (ADR 0079, 5.16).
    pub(crate) share: Arc<crate::share::Share>,
    /// How near the limit of the subscription is, and what waits for it (ADR 0094).
    pub(crate) limit: Arc<crate::limit::Service>,
    /// Whether the lead may answer for the person, read live.
    pub(crate) delegation: Arc<crate::delegation::Setting>,
    /// Where fix requests are delivered and confirmed.
    pub(crate) fix: crate::actions::FixSources,
    /// The delays of the reports and of the missions.
    pub(crate) pace: crate::pace::Pace,
    /// The agents view, when configured and Claude Code is available.
    pub(crate) agents: Option<Arc<crate::agents_view::Agents>>,
    /// The snapshot the terminal interface reads, set before the first
    /// connection when there is an agents view.
    pub(crate) ui: std::sync::OnceLock<Arc<crate::ui::Ui>>,
    /// What prepares the new worktrees (ADR 0053), set before the first
    /// connection when there is a database.
    pub(crate) preparations: std::sync::OnceLock<Arc<crate::prepare::Preparations>>,
    /// The explanations of finished works, when the AI review is there.
    pub(crate) explains: std::sync::OnceLock<Arc<crate::explain::Explains>>,
    /// What the socket's actions use, set when the hook
    /// server starts.
    pub(crate) services: std::sync::OnceLock<crate::services::Services>,
    /// What the daemon learned about the forge, once it checked.
    forge: std::sync::Mutex<Option<ForgeStatus>>,
    shutdown: watch::Sender<bool>,
}

impl Shared {
    /// The time, in milliseconds since the Unix epoch.
    pub(crate) fn now(&self) -> i64 {
        self.clock.now().as_millis()
    }

    pub(crate) fn request_shutdown(&self) {
        let _ = self.shutdown.send(true);
    }

    pub(crate) fn forge_status(&self) -> Option<ForgeStatus> {
        // A plain value that is never left half-written: a poisoned lock
        // still holds a valid one.
        self.forge
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn set_forge_status(&self, status: ForgeStatus) {
        *self
            .forge
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(status);
    }
}

/// The volee daemon.
#[derive(Debug)]
pub struct Daemon;

impl Daemon {
    /// Takes the lock of the one daemon there is, waiting for one that stops.
    /// Before anything of the state directory is chosen or written, the port
    /// for the hooks included: a second daemon must leave the first one's.
    pub async fn lock(paths: &Paths) -> Result<DaemonLock, DaemonError> {
        // Before anything is written, locked or removed: the directory may be
        // the one of a volee whose database this one does not touch.
        volee_store::refuse_earlier(&paths.database())?;
        create_private_dir(&paths.state_dir)?;
        acquire_lock(&paths.lock_file(), &paths.socket, HANDOVER).await
    }

    /// Runs the daemon until a client asks it to stop or the process
    /// receives SIGINT or SIGTERM: opens the database, then listens on the
    /// socket with user-only permissions.
    pub async fn run(config: Config, lock: DaemonLock) -> Result<(), DaemonError> {
        let socket = config.paths.socket.clone();
        let listener = bind(&socket).await?;
        let result = Self::serve(listener, config).await;
        let _ = fs::remove_file(&socket);
        // Work that cannot be cut, such as a merge, ends after this returns
        // and may still write: the lock is the process's, until it is gone.
        std::mem::forget(lock);
        result
    }

    /// Serves an already bound listener. Used by [`Daemon::run`] and by tests.
    #[allow(clippy::too_many_lines)]
    pub async fn serve(listener: UnixListener, config: Config) -> Result<(), DaemonError> {
        // Refused here when the database is not one this volee may write.
        let questions =
            crate::questions::Questions::new(volee_store::Store::open(&config.paths.database())?);
        let (shutdown, mut stop) = watch::channel(false);
        // The one set of loaded rules: the finished-work rule, the card's
        // risk, the review plan and the held question delay all ask it.
        let rules = crate::rules::RulesService::new(config.paths.config_dir.clone());
        let agents = crate::agents_view::build(
            config.agents_view.as_ref(),
            config.harness.clone(),
            config.evidence.git.clone(),
            config.evidence.forge.clone(),
            Some(Arc::clone(&rules)),
            config.evidence.settings.clone(),
            Arc::new(crate::ignored::Ignored::load(
                config.paths.state_dir.join("ignored-projects.json"),
            )),
            config.evidence.git_patience,
        );
        let live = crate::settings::Live::new(
            config.paths.config_file(),
            &config.evidence.settings,
            Some(volee_store::Store::open(&config.paths.database())?),
        );
        let live = Arc::new(live.beside_claude(crate::reach::account_settings()));
        let listed = Arc::clone(&rules);
        let practice = Arc::new(crate::practice::Practices::new(
            config.paths.config_file(),
            Box::new(move || listed.info(None).auto_merge_repos),
            Some(volee_store::Store::open(&config.paths.database())?),
        ));
        let share = crate::share::Values::read(config.evidence.settings.share, |name| {
            std::env::var(name).ok()
        });
        let store = volee_store::Store::open(&config.paths.database())?;
        let limit = crate::limit::Service::new(config.evidence.settings.limit, Some(&store));
        let shared = Arc::new(Shared {
            practice,
            limit: Arc::new(limit),
            share: Arc::new(crate::share::Share::new(share)),
            started_at: config.clock.now(),
            clock: config.clock,
            questions,
            harnesses: config.harnesses,
            git: config.evidence.git.clone(),
            forge_client: config.evidence.forge.clone(),
            programs: config.evidence.programs,
            callers: config.evidence.callers,
            agent_at: config.evidence.agent_at,
            openers: crate::asked::Openers::default(),
            under_way: crate::asked::UnderWay::default(),
            views: crate::release::Views::default(),
            worktrees: crate::worktrees::Board::default(),
            weights: Arc::default(),
            settings: config.evidence.settings.clone(),
            delegation: Arc::new(crate::delegation::Setting::new(Arc::clone(&live))),
            live,
            fix: config.evidence.fix.clone(),
            pace: config.evidence.pace,
            agents: agents.clone(),
            ui: std::sync::OnceLock::new(),
            preparations: std::sync::OnceLock::new(),
            explains: std::sync::OnceLock::new(),
            services: std::sync::OnceLock::new(),
            forge: std::sync::Mutex::new(None),
            shutdown,
        });
        check_forge(&shared, config.evidence.forge.clone());
        let mut ui_files = config.evidence.ui.clone();
        ui_files.hook_port = config.hook_server.as_ref().map(|hooks| hooks.addr.port());
        let notifier = config.evidence.notifier.clone();
        let chime = config.evidence.chime.clone();
        let polling = crate::agents_view::spawn_poll(config.agents_view.as_ref(), agents, &stop);
        let reviews = open_reviews(&shared, config.hook_server.as_ref(), &rules, &stop);
        let explains = open_explains(
            &shared,
            config.hook_server.as_ref(),
            reviews.as_ref(),
            &stop,
        );
        let watching_rules = tokio::spawn(Arc::clone(&rules).watch(stop.clone()));
        let reviewing = reviews
            .as_ref()
            .zip(shared.agents.clone())
            .map(|(reviews, agents)| {
                tokio::spawn(crate::review::watch_finished(
                    Arc::clone(reviews),
                    explains.clone(),
                    agents,
                    stop.clone(),
                ))
            });
        let descriptions = open_descriptions(&shared, config.hook_server.as_ref(), &stop);
        let described = descriptions.as_ref().map(|d| d.subscribe());
        let decisions = config
            .hook_server
            .as_ref()
            .map(|hooks| crate::decisions::Decisions::new(hooks.hold));
        open_preparations(
            &shared,
            config
                .agents_view
                .as_ref()
                .map(|view| view.database.as_path()),
            &stop,
        );
        let ui = crate::ui::start(
            &shared,
            shared.agents.clone(),
            decisions.clone(),
            config
                .agents_view
                .as_ref()
                .map(|view| view.database.as_path()),
            ui_files,
            notifier,
            described,
            chime,
            &stop,
        );
        let describing = ui
            .as_ref()
            .zip(descriptions.as_ref())
            .zip(shared.agents.clone())
            .map(|(((ui, _), descriptions), agents)| {
                tokio::spawn(crate::describe::watch(
                    Arc::clone(descriptions),
                    agents,
                    ui.launches(),
                    stop.clone(),
                ))
            });
        let erasing =
            config
                .hook_server
                .as_ref()
                .zip(shared.agents.clone())
                .map(|(hooks, agents)| {
                    tokio::spawn(crate::history::keep_short(
                        hooks.database.clone(),
                        reports_beside(&hooks.database),
                        shared.settings.history.days,
                        agents,
                        Arc::clone(&shared.clock),
                        stop.clone(),
                    ))
                });
        let feeding = ui.map(|(ui, task)| {
            let _ = shared.ui.set(ui);
            task
        });
        let (hooks, merging) = start_hook_server(
            config.hook_server,
            decisions,
            shared.agents.clone(),
            reviews,
            Arc::clone(&rules),
            &shared,
            &stop,
        )
        .await?;
        let adding_up = crate::usage::Reader::of(&shared)
            .map(|reader| tokio::spawn(crate::usage::watch(reader, stop.clone())));
        tracing::info!(socket = ?listener.local_addr().ok(), "volee daemon ready");
        let mut connections = JoinSet::new();
        let (cut, uncut) = watch::channel(false);
        loop {
            tokio::select! {
                accepted = listener.accept() => match accepted {
                    Ok((stream, _)) => {
                        let shared = Arc::clone(&shared);
                        // Which process is at the other end: an agent's command is known
                        // by it. Asked at once, the system forgets it when it leaves.
                        let peer = stream.peer_cred().ok();
                        let peer = peer.and_then(|peer| u32::try_from(peer.pid()?).ok());
                        let cut = uncut.clone();
                        connections.spawn(serve_connection(stream, peer, shared, cut));
                    }
                    Err(error) => tracing::warn!(%error, "accept failed"),
                },
                _ = stop.changed() => break,
                () = terminate() => break,
            }
        }
        tracing::info!("volee daemon stopping");
        // For the work on other threads, when a signal stopped the daemon.
        shared.request_shutdown();
        if let Some(all) = shared.preparations.get().cloned() {
            let _ = tokio::task::spawn_blocking(move || all.shut_down()).await;
        }
        // What was answered leaves first: whoever asked for the stop waits for it.
        let _ = cut.send(true);
        let written = async { while connections.join_next().await.is_some() {} };
        if tokio::time::timeout(LAST_WORDS, written).await.is_err() {
            tracing::info!("a client does not read, or what it asked is not done: it is cut");
            crate::asked::note_cut(&shared);
        }
        connections.abort_all();
        for task in [
            feeding,
            hooks,
            merging,
            polling,
            reviewing,
            describing,
            erasing,
            adding_up,
            Some(watching_rules),
        ]
        .into_iter()
        .flatten()
        {
            task.abort();
        }
        // Where git hangs, nobody would be left to stop it.
        if let Some(agents) = shared.agents.clone() {
            let ended = tokio::task::spawn_blocking(move || agents.leash().pull()).await;
            if !ended.unwrap_or(false) {
                tracing::warn!("a git command may still run");
            }
        }
        Ok(())
    }
}

/// Opens what prepares the new worktrees, in the database of the launches.
fn open_preparations(shared: &Shared, database: Option<&Path>, stop: &watch::Receiver<bool>) {
    let Some(database) = database else {
        return;
    };
    match crate::prepare::Preparations::open(database, shared.settings.prepare.minutes) {
        Ok(all) => {
            let all = Arc::new(all);
            let _ = shared.preparations.set(Arc::clone(&all));
            let mut stop = stop.clone();
            // Nothing else happens when an agent never comes.
            tokio::spawn(async move {
                let beat = crate::prepare::LOOKS;
                while tokio::time::timeout(beat, stop.changed()).await.is_err() {
                    all.not_shown(crate::acts::now_ms());
                }
            });
        }
        Err(error) => tracing::warn!(%error, "no worktree is prepared"),
    }
}

/// The descriptions of agents, when they are on and there is a database to
/// read the tasks from (the hook server's).
fn open_descriptions(
    shared: &Shared,
    hook_server: Option<&crate::hook_server::HookServerConfig>,
    stop: &watch::Receiver<bool>,
) -> Option<Arc<crate::describe::Descriptions>> {
    let settings = shared.settings.descriptions.clone();
    if !settings.enabled {
        return None;
    }
    let database = &hook_server?.database;
    let writer = Arc::new(crate::describe::ClaudeWriter::new(
        shared.settings.claude.command.clone(),
        Duration::from_secs(settings.timeout),
        stop.clone(),
    ));
    let digests = shared
        .agents
        .as_ref()
        .map(|agents| Arc::clone(agents.digests()))
        .unwrap_or_default();
    match crate::describe::Descriptions::open(
        settings,
        database,
        digests,
        writer,
        crate::reach::account_settings(),
    ) {
        Ok(descriptions) => Some(Arc::new(descriptions.following(Arc::clone(&shared.live)))),
        Err(error) => {
            tracing::warn!(%error, "the descriptions of agents are unavailable");
            None
        }
    }
}

/// The explanations of finished works (ADR 0092), when the AI review is there:
/// they are kept beside its database, and their session is the review's.
fn open_explains(
    shared: &Arc<Shared>,
    hook_server: Option<&crate::hook_server::HookServerConfig>,
    reviews: Option<&Arc<crate::review::Reviews>>,
    stop: &watch::Receiver<bool>,
) -> Option<Arc<crate::explain::Explains>> {
    let state = hook_server?.database.parent()?;
    let session = Arc::new(crate::explain::session::ClaudeSession::new(
        shared.settings.claude.command.clone(),
        Duration::from_secs(shared.settings.review.timeout),
        stop.clone(),
    ));
    let facts = crate::explain::facts_of(shared);
    let explains = Arc::new(crate::explain::Explains::open(
        state,
        session,
        Arc::clone(reviews?),
        facts,
    ));
    let _ = shared.explains.set(Arc::clone(&explains));
    Some(explains)
}

/// The AI pre-review service, when it is on and there is a database to keep
/// it in (the hook server's).
fn open_reviews(
    shared: &Shared,
    hook_server: Option<&crate::hook_server::HookServerConfig>,
    rules: &Arc<crate::rules::RulesService>,
    stop: &watch::Receiver<bool>,
) -> Option<Arc<crate::review::Reviews>> {
    let settings = shared.settings.review.clone();
    if !settings.enabled {
        return None;
    }
    let database = &hook_server?.database;
    let reviewer = Arc::new(
        crate::review::ClaudeReviewer::new(
            shared.settings.claude.command.clone(),
            Duration::from_secs(settings.timeout),
            stop.clone(),
        )
        .following(Arc::clone(&shared.live)),
    );
    match crate::review::Reviews::open(settings, Arc::clone(rules), database, reviewer) {
        Ok(reviews) => Some(Arc::new(reviews.following(Arc::clone(&shared.live)))),
        Err(error) => {
            tracing::warn!(%error, "the AI pre-review is unavailable");
            None
        }
    }
}

/// The reports to parents, beside the database.
fn reports_beside(database: &Path) -> Option<std::path::PathBuf> {
    database.parent().map(|dir| dir.join(crate::reports::FILE))
}

/// Starts the hook server when one is configured: binds first, so that a port
/// already in use stops the daemon with a message instead of failing later.
async fn start_hook_server(
    config: Option<crate::hook_server::HookServerConfig>,
    decisions: Option<Arc<crate::decisions::Decisions>>,
    agents: Option<Arc<crate::agents_view::Agents>>,
    reviews: Option<Arc<crate::review::Reviews>>,
    rules: Arc<crate::rules::RulesService>,
    shared: &Arc<Shared>,
    stop: &watch::Receiver<bool>,
) -> Result<
    (
        Option<tokio::task::JoinHandle<()>>,
        Option<tokio::task::JoinHandle<()>>,
    ),
    DaemonError,
> {
    let Some(hook_config) = config else {
        return Ok((None, None));
    };
    let listener = crate::hook_server::bind(&hook_config).await?;
    let store = volee_store::Store::open(&hook_config.database).map_err(|error| {
        DaemonError::Unavailable(format!("cannot open the hook database: {error}"))
    })?;
    tracing::info!(addr = ?listener.local_addr().ok(), "hook server ready");
    // What can decide and act, when there are agents to show.
    let decisions = decisions.unwrap_or_else(|| crate::decisions::Decisions::new(hook_config.hold));
    let assessments = match crate::assess::Assessments::open(rules, &hook_config.database) {
        Ok(assessments) => Some(Arc::new(assessments)),
        Err(error) => {
            tracing::warn!(%error, "the risk of changes is unavailable");
            None
        }
    };
    let mut services = agents.clone().map(|agents| {
        let mut services = crate::services::Services::detect(agents, decisions);
        services.reviews = reviews;
        services.assessments.clone_from(&assessments);
        services.notices_file = hook_config
            .database
            .parent()
            .map(|dir| dir.join(crate::notices::FILE));
        services.database = Some(hook_config.database.clone());
        services.reports_file = reports_beside(&hook_config.database);
        services
    });
    // The actions on finished changes: merge and fix requests.
    let mut merging = None;
    if let (Some(found), Some(assessments), Some(agents)) = (services.as_mut(), assessments, agents)
    {
        let methods = shared
            .settings
            .repos
            .values()
            .filter_map(|repo| {
                let method = match repo.merge? {
                    volee_config::MergeMethod::Merge => volee_git::MergeMethod::Merge,
                    volee_config::MergeMethod::Squash => volee_git::MergeMethod::Squash,
                    volee_config::MergeMethod::Rebase => volee_git::MergeMethod::Rebase,
                };
                Some((repo.path.clone(), method))
            })
            .collect();
        let parts = crate::actions::Parts {
            git: shared.git.clone(),
            forge: shared.forge_client.clone(),
            methods,
            resumer: Arc::new(crate::actions::fix::ClaudeCli::new(
                &shared.settings.claude.command,
            )),
            timing: crate::actions::fix::Timing::of(&shared.fix, shared.pace),
            assessments,
            agents: Arc::clone(&agents),
            projects: shared
                .fix
                .projects
                .clone()
                .or_else(|| found.projects.clone()),
        };
        match crate::actions::Actions::open(parts, &hook_config.database) {
            Ok(actions) => {
                let actions = Arc::new(crate::proof::wired(shared, &hook_config.database, actions));
                merging = Some(tokio::spawn(crate::actions::watch_auto_merge(
                    Arc::clone(&actions),
                    agents,
                    stop.clone(),
                )));
                spawn_tuner(shared, found, &actions, stop);
                spawn_reports(shared, found, &actions, &hook_config.database, stop);
                found.post = spawn_post(shared, found, &actions, &hook_config.database, stop);
                found.actions = Some(actions);
            }
            Err(error) => tracing::warn!(%error, "the actions on finished changes are unavailable"),
        }
    }
    if let Some(services) = &services {
        let _ = shared.services.set(services.clone());
    }
    Ok((
        Some(tokio::spawn(async move {
            if let Err(error) =
                crate::hook_server::serve_with(listener, hook_config.token, store, services).await
            {
                tracing::error!(%error, "the hook server stopped");
            }
        })),
        merging,
    ))
}

/// Starts what volee does by itself where the person chose so (ADR 0079), and
/// what changes the settings of agents (ADR 0067). First of all, the second
/// holds those a daemon that was cut left stopped.
fn spawn_tuner(
    shared: &Arc<Shared>,
    found: &crate::services::Services,
    actions: &Arc<crate::actions::Actions>,
    stop: &watch::Receiver<bool>,
) {
    tokio::spawn(crate::by_itself::watch(
        Arc::clone(shared),
        Arc::clone(actions),
        stop.clone(),
    ));
    let Some(notices) = found.notices_file.as_ref() else {
        return;
    };
    let path = notices.with_file_name(crate::tune::FILE);
    let unread = crate::tune::hold(&path, actions, || {
        let store = crate::ui::launch_store(shared).map_err(|error| error.to_string())?;
        store.open()
    });
    tokio::spawn(crate::fresh::service::watch(
        Arc::clone(shared),
        path.with_file_name(crate::fresh::kept::FILE),
        Arc::clone(actions),
        stop.clone(),
    ));
    tokio::spawn(crate::grow::watch(Arc::clone(shared), stop.clone()));
    tokio::spawn(crate::tune::watch(
        Arc::clone(shared),
        path,
        Arc::clone(actions),
        unread,
        stop.clone(),
    ));
}

/// Starts the reports to parents (ADR 0030), when the interface keeps a
/// snapshot to read who is above whom.
fn spawn_reports(
    shared: &Arc<Shared>,
    found: &crate::services::Services,
    actions: &Arc<crate::actions::Actions>,
    database: &Path,
    stop: &watch::Receiver<bool>,
) {
    let (Some(ui), Some(path)) = (shared.ui.get(), found.reports_file.clone()) else {
        return;
    };
    tokio::spawn(crate::reports::watch(
        crate::reports::Watcher {
            path,
            database: database.to_path_buf(),
            live: Arc::clone(&shared.live),
            delegation: Arc::clone(&shared.delegation),
            practices: Arc::clone(&shared.practice),
            actions: Arc::clone(actions),
            agents: Arc::clone(&found.agents),
            snapshots: ui.snapshots(),
            pace: shared.pace,
        },
        stop.clone(),
    ));
}

/// Starts what carries the messages written for agents (ADR 0051).
fn spawn_post(
    shared: &Arc<Shared>,
    found: &crate::services::Services,
    actions: &Arc<crate::actions::Actions>,
    database: &Path,
    stop: &watch::Receiver<bool>,
) -> Option<Arc<crate::letters::Post>> {
    let ui = Arc::clone(shared.ui.get()?);
    match crate::letters::Post::open(database, Arc::clone(actions), Arc::clone(&ui)) {
        Ok(post) => {
            let post = Arc::new(post);
            tokio::spawn(crate::letters::watch(Arc::clone(&post), stop.clone()));
            tokio::spawn(crate::missions::look(
                crate::missions::Looker::new(
                    ui.launch_store(),
                    Arc::clone(&found.agents),
                    database.to_path_buf(),
                    actions.projects().map(Path::to_path_buf),
                ),
                Arc::clone(&ui),
                shared.pace.facts,
                stop.clone(),
            ));
            tokio::spawn(crate::missions::watch(
                crate::missions::Keeper {
                    store: ui.launch_store(),
                    post: Arc::clone(&post),
                    agents: Arc::clone(&found.agents),
                    database: database.to_path_buf(),
                    ui,
                    program: crate::reports::program(),
                    machine: shared.programs,
                    halves: std::sync::Mutex::default(),
                    preparations: shared.preparations.get().cloned(),
                    unseen: std::sync::Mutex::default(),
                    pace: shared.pace,
                    share: Arc::clone(&shared.share),
                    limit: Arc::clone(&shared.limit),
                    practice: Arc::clone(&shared.practice),
                    scale: crate::fresh::next::Scale::new(shared),
                },
                stop.clone(),
            ));
            Some(post)
        }
        Err(error) => {
            tracing::warn!(%error, "messages to agents are unavailable");
            None
        }
    }
}

/// Asks the forge client whether it can be used, for `daemon status`. It may
/// reach the network: in the background.
fn check_forge(shared: &Arc<Shared>, forge: Option<Arc<dyn volee_git::Forge>>) {
    let Some(forge) = forge else {
        return;
    };
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        let Ok(status) = tokio::task::spawn_blocking(move || forge.status()).await else {
            return;
        };
        if status.available {
            tracing::info!(program = %status.program, version = ?status.version, "forge");
        } else {
            tracing::info!(
                program = %status.program,
                detail = ?status.detail,
                "the forge is unavailable; pull requests are not looked up"
            );
        }
        shared.set_forge_status(ForgeStatus {
            program: status.program,
            available: status.available,
            version: status.version,
            detail: status.detail,
        });
    });
}

async fn terminate() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut interrupt), Ok(mut term)) = (
            signal(SignalKind::interrupt()),
            signal(SignalKind::terminate()),
        ) else {
            std::future::pending::<()>().await;
            return;
        };
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = term.recv() => {}
        }
    }
}

fn create_private_dir(dir: &Path) -> Result<(), DaemonError> {
    fs::create_dir_all(dir).map_err(|source| DaemonError::Setup {
        action: "cannot create",
        path: dir.to_owned(),
        source,
    })?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|source| {
        DaemonError::Setup {
            action: "cannot restrict permissions of",
            path: dir.to_owned(),
            source,
        }
    })
}

/// How long a daemon that starts waits for the one that stops: more than what
/// it finishes, but for a merge that hangs.
const HANDOVER: Duration = Duration::from_secs(60);

/// Takes the lock of the one daemon there is. One that stops still holds it
/// and no longer listens on `socket`: it is waited for, `patience` at most.
async fn acquire_lock(
    path: &Path,
    socket: &Path,
    patience: Duration,
) -> Result<DaemonLock, DaemonError> {
    let failed = |action| {
        move |source| DaemonError::Setup {
            action,
            path: path.to_owned(),
            source,
        }
    };
    let mut file = open_lock(path).map_err(failed("cannot create the lock"))?;
    let asked = tokio::time::Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) => {
                if asked.elapsed() >= patience || UnixStream::connect(socket).await.is_ok() {
                    return Err(DaemonError::AlreadyRunning(path.to_owned()));
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(TryLockError::Error(source)) => return Err(failed("cannot lock")(source)),
        }
    }
    file.set_len(0)
        .and_then(|()| writeln!(file, "{}", std::process::id()))
        .map_err(failed("cannot write the lock"))?;
    Ok(DaemonLock { _file: file })
}

/// The file of the lock, never emptied here: another daemon may hold it, and
/// it names its process.
fn open_lock(path: &Path) -> io::Result<File> {
    fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
}

/// The lock of the one daemon there is, held until its process is gone.
#[derive(Debug)]
pub struct DaemonLock {
    _file: File,
}

/// Who holds the lock of the daemon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockHolder {
    /// Nobody: no daemon runs, not even one that ends.
    Nobody,
    /// A daemon, with its pid when the file says it (0.23 and later).
    Daemon(Option<u32>),
}

/// Who holds the lock of the daemon now, listening or not.
pub fn lock_holder(paths: &Paths) -> LockHolder {
    let Ok(mut file) = File::open(paths.lock_file()) else {
        return LockHolder::Nobody;
    };
    if !matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)) {
        return LockHolder::Nobody;
    }
    let mut pid = String::new();
    let _ = file.read_to_string(&mut pid);
    LockHolder::Daemon(pid.trim().parse().ok())
}

/// Binds the socket, replacing a stale socket file left by a crash, and
/// restricts it to the current user.
///
/// Only a socket is ever replaced: a `VOLEE_SOCKET` that names another kind
/// of file by mistake stops the daemon instead of deleting the file.
///
/// The socket is created with the process's umask, then restricted to
/// 0600. The umask is not narrowed around `bind`: it is process-wide, so
/// changing it would race with every other thread that creates files, and
/// setting it needs `unsafe`, which the workspace forbids. The directory
/// closes that gap instead: the default place is private (the state
/// directory, made 0700 before `bind`), so no other user can reach the
/// socket before its mode is restricted. A directory that lets others in gets a warning.
async fn bind(path: &Path) -> Result<UnixListener, DaemonError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_socket() => {
            if UnixStream::connect(path).await.is_ok() {
                return Err(DaemonError::AlreadyRunning(path.to_owned()));
            }
            fs::remove_file(path).map_err(|source| DaemonError::Setup {
                action: "cannot remove the stale socket",
                path: path.to_owned(),
                source,
            })?;
        }
        Ok(_) => {
            return Err(DaemonError::Setup {
                action: "will not replace",
                path: path.to_owned(),
                source: io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "it is not a socket; remove it, or set VOLEE_SOCKET to another path",
                ),
            });
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(DaemonError::Setup {
                action: "cannot inspect",
                path: path.to_owned(),
                source,
            });
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| DaemonError::Setup {
            action: "cannot create",
            path: parent.to_owned(),
            source,
        })?;
        warn_if_others_can_enter(parent);
    }
    let listener = UnixListener::bind(path).map_err(|source| DaemonError::Setup {
        action: "cannot listen on",
        path: path.to_owned(),
        source,
    })?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|source| {
        DaemonError::Setup {
            action: "cannot restrict permissions of",
            path: path.to_owned(),
            source,
        }
    })?;
    Ok(listener)
}

/// Warns when users other than this one can enter `dir`, the socket's
/// directory: between `bind` and the chmod that follows, they could
/// connect.
fn warn_if_others_can_enter(dir: &Path) {
    if let Ok(metadata) = fs::metadata(dir)
        && metadata.permissions().mode() & 0o011 != 0
    {
        tracing::warn!(
            directory = %dir.display(),
            "other users can enter the directory of the socket: set VOLEE_SOCKET to a path \
             in a directory only you can enter"
        );
    }
}

/// How long a daemon that stops waits for what was asked to be done, and for its clients
/// to read what it answered. What still runs then is cut.
const LAST_WORDS: Duration = Duration::from_secs(2);

/// Answers one client until it leaves, or until the daemon stops (`cut`): then
/// what is answered already is still written. What acts for somebody goes to its end
/// all the same ([`crate::asked`]).
async fn serve_connection(
    stream: UnixStream,
    peer: Option<u32>,
    shared: Arc<Shared>,
    mut cut: watch::Receiver<bool>,
) {
    let known = shared.openers.of(peer);
    let mut opened = None;
    let (read, mut write) = stream.into_split();
    let (outgoing, mut lines_out) = mpsc::unbounded_channel::<Out>();
    let writer = tokio::spawn(async move {
        while let Some((line, heard)) = lines_out.recv().await {
            if write.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if let Some(heard) = heard {
                let _ = heard.send(());
            }
        }
    });
    let mut requests = Requests::default();
    let mut lines = BufReader::new(read).lines();
    loop {
        let line = tokio::select! {
            line = lines.next_line() => line,
            _ = cut.wait_for(|cut| *cut) => break,
        };
        let Ok(Some(line)) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let request = match serde_json::from_str::<Request>(&line) {
            Ok(request) => request,
            Err(error) => {
                send(
                    &outgoing,
                    &response(
                        None,
                        Err(RpcError::new(rpc::PARSE_ERROR, error.to_string())),
                    ),
                );
                continue;
            }
        };
        let Some(fate) = crate::asked::fate_of(&request.method) else {
            if let Some(id) = request.id {
                let error = unknown(&request.method);
                send(&outgoing, &response(Some(id), Err(error)));
            }
            continue;
        };
        if request.method == UiSubscribe::NAME {
            if opened.is_none() {
                opened = shared.openers.enter(shared.callers, peer);
            }
            let ui = shared.ui.get().cloned();
            requests.start(
                fate,
                crate::ui::subscribe(ui, request, peer, outgoing.clone()),
            );
            continue;
        }
        let work = answer(
            Arc::clone(&shared),
            peer,
            request,
            (fate, known.clone()),
            outgoing.clone(),
        );
        requests.start(fate, work);
    }
    drop(opened);
    requests.finish().await;
    drop(outgoing);
    let _ = writer.await;
}

/// A line for a client, and who hears that it was written.
type Out = (String, Option<oneshot::Sender<()>>);
/// The way to a client.
pub(crate) type Outgoing = mpsc::UnboundedSender<Out>;

/// Answers one request: what becomes of it, and who asks, when it is an interface that is
/// open.
async fn answer(
    shared: Arc<Shared>,
    peer: Option<u32>,
    request: Request,
    (fate, known): (Fate, Option<Arrived>),
    outgoing: Outgoing,
) {
    let work = dispatch(&shared, peer, &request.method, request.params);
    let result = match fate {
        Fate::ToItsEnd(what) => {
            let who = Arrived::read(shared.callers, peer, known);
            let _doing = shared.under_way.begin(what);
            // Boxed: the answer to every request is one future, and it grows with them.
            Box::pin(who.doing(work)).await
        }
        Fate::WithItsClient => work.await,
    };
    let stops = request.method == Shutdown::NAME && result.is_ok();
    let (says, heard) = oneshot::channel();
    if let Some(id) = request.id {
        queue(&outgoing, &response(Some(id), result.clone()), Some(says));
    } else {
        drop(says);
    }
    // Once the answer is queued: the stop ends this connection. A client that does not read
    // it holds nothing.
    if stops {
        shared.request_shutdown();
    }
    // Nobody reads the answer: the client left.
    if let Fate::ToItsEnd(what) = fate
        && heard.await.is_err()
    {
        crate::asked::note(&shared, what, &result);
    }
}

pub(crate) fn response(id: Option<Id>, result: Result<Value, RpcError>) -> Response {
    Response {
        jsonrpc: Version2,
        id,
        outcome: match result {
            Ok(value) => Outcome::Result(value),
            Err(error) => Outcome::Error(error),
        },
    }
}

/// Queues one JSON line; returns `false` when the connection is gone.
pub(crate) fn send<T: serde::Serialize>(outgoing: &Outgoing, message: &T) -> bool {
    queue(outgoing, message, None)
}

/// [`send`], where `heard` is told once the line is written.
fn queue<T: serde::Serialize>(
    outgoing: &Outgoing,
    message: &T,
    heard: Option<oneshot::Sender<()>>,
) -> bool {
    match serde_json::to_string(message) {
        Ok(mut line) => {
            line.push('\n');
            outgoing.send((line, heard)).is_ok()
        }
        Err(error) => {
            tracing::error!(%error, "cannot serialize a response");
            true
        }
    }
}
