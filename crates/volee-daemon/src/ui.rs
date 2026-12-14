//! The snapshot the terminal interface draws: the agents view joined to the
//! held requests, to what hooks say of subagents, to the transcripts' model
//! and context, and to the lab's registry for who works for whom.
//!
//! One task keeps the last snapshot and publishes a new one only when it
//! differs, so that an interface has nothing to redraw while nothing changes.

mod hooks;
mod lab;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use serde_json::Value;
use tokio::sync::{mpsc, watch};
use volee_core::state::AgentState;
use volee_proto::methods::{AgentCard, AgentsView, Method};
use volee_proto::rpc::{Notification, RpcError, Version2};
use volee_proto::ui::{
    AgentPanes, Changes, DecisionCard, PaneInfo, PaneParams, Snapshot, UI_SNAPSHOT, UiAgent,
    UiSubscribe,
};
use volee_store::Store;

use crate::agents_view::Agents;
use crate::decisions::Decisions;
use crate::error::DaemonError;
use crate::server::{Shared, response, send};
use crate::transcript::{self, Meta};

/// How long after a change the snapshot is built, so that a burst of hook
/// events is told once.
const SETTLE: Duration = Duration::from_millis(100);

/// The files beside the daemon's own that the snapshot reads, both read only.
#[derive(Clone, Debug, Default)]
pub struct UiFiles {
    /// Claude Code's `projects` directory, for the model and context of each
    /// session.
    pub projects: Option<PathBuf>,
    /// The registry of rex-cockpit (`agents.json`), for the lead and mission
    /// links until volee launches agents itself.
    pub lab_registry: Option<PathBuf>,
}

/// What the connections read.
pub(crate) struct Ui {
    latest: watch::Receiver<Option<Arc<Snapshot>>>,
    sources: Arc<Sources>,
}

/// Where a snapshot comes from, besides the view and the held requests.
struct Sources {
    files: UiFiles,
    store: Option<Mutex<Store>>,
    /// Where each session's transcript is, and what it said when last read.
    transcripts: Mutex<HashMap<String, CachedMeta>>,
}

#[derive(Clone)]
struct CachedMeta {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    meta: Option<Meta>,
}

/// Starts the task that keeps the snapshot, when there is an agents view.
pub(crate) fn start(
    agents: Option<Arc<Agents>>,
    decisions: Option<Arc<Decisions>>,
    database: Option<&Path>,
    files: UiFiles,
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
    let sources = Arc::new(Sources {
        files,
        store,
        transcripts: Mutex::default(),
    });
    let (sender, latest) = watch::channel(None);
    let task = tokio::spawn(feed(
        agents,
        decisions,
        Arc::clone(&sources),
        sender,
        stop.clone(),
    ));
    Some((Arc::new(Ui { latest, sources }), task))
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

async fn feed(
    agents: Arc<Agents>,
    decisions: Option<Arc<Decisions>>,
    sources: Arc<Sources>,
    sender: watch::Sender<Option<Arc<Snapshot>>>,
    mut stop: watch::Receiver<bool>,
) {
    let mut readings = Some(agents.subscribe());
    let mut hooks = Some(agents.subscribe_hooks());
    let mut held = decisions.as_ref().map(|decisions| decisions.subscribe());
    let mut revision = 0;
    let mut published = Snapshot::default();
    loop {
        // Seen now: what changes while building wakes the loop again.
        for receiver in [&mut readings, &mut hooks, &mut held].into_iter().flatten() {
            receiver.borrow_and_update();
        }
        let view = match agents.peek() {
            Some(view) => view,
            None => agents.latest().await,
        };
        let cards = decisions
            .as_ref()
            .map(|decisions| decisions.cards())
            .unwrap_or_default();
        let reader = Arc::clone(&sources);
        let built = tokio::task::spawn_blocking(move || reader.snapshot(&view, cards)).await;
        match built {
            Ok(mut snapshot) => {
                // The time of the reading moves at every poll and is not a
                // change.
                let same = |a: &Snapshot, b: &Snapshot| {
                    a.agents == b.agents && a.decisions == b.decisions && a.error == b.error
                };
                if revision == 0 || !same(&snapshot, &published) {
                    revision += 1;
                    snapshot.revision = revision;
                    published = snapshot.clone();
                    sender.send_replace(Some(Arc::new(snapshot)));
                }
            }
            Err(error) => tracing::warn!(%error, "cannot build the interface's snapshot"),
        }
        tokio::select! {
            () = changed(&mut readings) => {}
            () = changed(&mut hooks) => {}
            () = changed(&mut held) => {}
            _ = stop.changed() => return,
        }
        tokio::time::sleep(SETTLE).await;
    }
}

/// `ui.subscribe`: the current snapshot, then each new one.
pub(crate) async fn subscribe(
    ui: Option<Arc<Ui>>,
    request: volee_proto::rpc::Request,
    outgoing: mpsc::UnboundedSender<String>,
) {
    let answer = |snapshot: &Snapshot| {
        serde_json::to_value(snapshot)
            .map_err(|error| RpcError::new(volee_proto::rpc::INTERNAL_ERROR, error.to_string()))
    };
    let Some(ui) = ui else {
        let none = Snapshot {
            error: Some(
                "this daemon found no Claude Code to list, see `volee daemon status`".to_owned(),
            ),
            ..Snapshot::default()
        };
        tracing::debug!(method = UiSubscribe::NAME, "no agents view");
        send(&outgoing, &response(request.id, answer(&none)));
        return;
    };
    let mut latest = ui.latest.clone();
    let Ok(first) = latest.wait_for(Option::is_some).await.map(|v| v.clone()) else {
        return;
    };
    let Some(first) = first else {
        return;
    };
    send(&outgoing, &response(request.id, answer(&first)));
    while latest.changed().await.is_ok() {
        let Some(snapshot) = latest.borrow_and_update().clone() else {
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
    let view = agents.latest().await;
    let agent = view
        .agents
        .iter()
        .find(|agent| agent.session_id == params.session_id)
        .ok_or_else(|| DaemonError::NotFound("this agent is gone".to_owned()))?;
    let (pid, cwd, background) = (agent.pid, agent.cwd.clone(), agent.background);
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
    })
}

impl Sources {
    fn store(&self) -> Option<std::sync::MutexGuard<'_, Store>> {
        self.store
            .as_ref()
            .map(|store| store.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The pane variables of the session's last start.
    fn pane_variables(&self, session: &str) -> std::collections::BTreeMap<String, String> {
        let Some(store) = self.store() else {
            return std::collections::BTreeMap::new();
        };
        hooks::pane_variables(&store, session)
    }

    fn snapshot(&self, view: &AgentsView, decisions: Vec<DecisionCard>) -> Snapshot {
        let mut agents: Vec<UiAgent> = view.agents.iter().map(|card| self.agent(card)).collect();
        if let Some(registry) = self.files.lab_registry.as_deref()
            && let Ok(text) = std::fs::read_to_string(registry)
            && let Ok(value) = serde_json::from_str::<Value>(&text)
        {
            lab::link(&value, &mut agents, &|session| {
                self.pane_variables(session).remove("REX_BLOCK")
            });
        }
        // A held request says since when better than the last hook does.
        for agent in &mut agents {
            if let Some(held) = decisions.iter().find(|d| d.session_id == agent.session_id) {
                agent.since = Some(held.created_at);
            }
        }
        Snapshot {
            revision: 0,
            updated_at: view.updated_at.map(volee_core::time::Timestamp::as_millis),
            error: view.error.clone(),
            agents,
            decisions,
        }
    }

    fn agent(&self, card: &AgentCard) -> UiAgent {
        let seen = self
            .store()
            .map(|store| hooks::read(&store, &card.session_id))
            .unwrap_or_default();
        let meta = self.meta(&card.session_id, &card.cwd);
        let since = match &card.state {
            AgentState::NeedsInput { .. } => card.hooks.last_event_at,
            AgentState::Working | AgentState::Launching => seen.prompted_at,
            _ => card.hooks.activity.last_stop_at,
        };
        let busy = matches!(
            card.state,
            AgentState::Working | AgentState::NeedsInput { .. }
        );
        let mut subagents = seen.subagents;
        // A session that ended took its subagents with it.
        if !card.alive {
            for subagent in &mut subagents {
                subagent.ended_at.get_or_insert(subagent.started_at);
            }
        }
        let repo = card.repo.as_ref();
        UiAgent {
            session_id: card.session_id.clone(),
            name: card.name.clone(),
            state: Some(card.state.clone()),
            waiting_for: card.waiting_for.clone(),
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
            changes: card.git.as_ref().map(|git| Changes {
                ahead: git.ahead,
                files: git.diff.files,
                insertions: git.diff.insertions,
                deletions: git.diff.deletions,
                dirty: git.dirty,
                merged: git.merged,
                pull_request: git.pull_request.as_ref().map(|pr| pr.number),
            }),
            finished: card.finished_work,
            model: meta
                .as_ref()
                .map(|meta| meta.model.clone())
                .or_else(|| seen.model.as_deref().map(transcript::model_label)),
            context_percent: meta.map(|meta| meta.context_percent),
            subagents,
            doing: seen.doing.filter(|_| busy),
            ..UiAgent::default()
        }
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
            },
        };
        let stamp = std::fs::metadata(&entry.path)
            .ok()
            .and_then(|m| Some((m.modified().ok()?, m.len())));
        if stamp != entry.stamp {
            entry.stamp = stamp;
            // A reply that scrolled out of the tail does not erase what was
            // known.
            entry.meta = transcript::meta(&entry.path).or(entry.meta);
        }
        let meta = entry.meta.clone();
        cache.insert(session.to_owned(), entry);
        meta
    }
}
