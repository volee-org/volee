//! What is asked of the settings of an agent, and the task that makes the
//! changes when their time comes.
//!
//! The daemon starts no agent but here, for a letter and for a report, and here
//! only to serve one request that was written down, once, for that session.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use volee_mux::process;
use volee_proto::act::{Acted, AgentRef};
use volee_proto::methods::AgentCard;
use volee_proto::mission::display_name;
use volee_proto::records::{EndingParams, LaunchRecord};
use volee_proto::tune::{
    AskParams, Busy, CancelParams, Change, ModeMoved, Progress, Temporary, Tuning, Wanted, Way,
};
use volee_proto::ui::{Snapshot, UiAgent};
use volee_store::NewJournalEntry;

use super::change::{self, End, Plan, Stage};
use super::claude::{self, Claude};
use super::kept::{self, Entry, Given, Undo};
use super::plan::{self, Ground};
use super::{
    Agreed, Next, ends_with, fixed, is_open, may_change, next, person_says, taken_back, valid,
    values, way,
};
use crate::actions::Actions;
use crate::acts::{caller_of, now_ms};
use crate::delegation::{Caller, answers_for};
use crate::digest::Digest;
use crate::error::DaemonError;
use crate::missions::above;
use crate::prepare::cards::is_card_of;
use crate::server::Shared;
use crate::support::blocking;
use crate::ui::LaunchStore;

/// How often the changes that wait are looked at when nothing moves.
const LOOK: Duration = Duration::from_secs(2);

/// How long a change that is over is still shown on its agent.
const SHOWN_MS: i64 = 10 * 60_000;

/// The same when the person said that the agent is gone: as long as a message waits.
const GONE_MS: i64 = 24 * 60 * 60_000;

/// For how long an agent may be out of sight after its stop before the person is
/// told, and how often it is looked for from then on.
const DOUBT_MS: i64 = 60_000;

fn acted(ok: bool, message: impl Into<String>) -> Acted {
    Acted {
        ok,
        message: message.into(),
    }
}

/// The file, beside the other ones of the state directory.
fn file(shared: &Shared) -> Result<PathBuf, DaemonError> {
    let notices = shared.services.get().and_then(|s| s.notices_file.as_ref());
    notices
        .map(|file| file.with_file_name(kept::FILE))
        .ok_or_else(|| DaemonError::Unavailable("this daemon changes no agent".to_owned()))
}

/// What is known of one agent.
struct Known {
    agent: UiAgent,
    record: Option<LaunchRecord>,
    digest: Arc<Digest>,
    /// The models that already worked here.
    models: Vec<String>,
}

impl Known {
    /// Whether the person changed its permission mode in its session.
    fn moved(&self, kept: &kept::Kept) -> Option<ModeMoved> {
        let record = self.record.as_ref()?;
        let given = kept.given.get(&self.agent.session_id);
        let runs = plan::current(record, &self.digest.runs_with, given);
        plan::moved(record, &runs, given)
    }
}

/// Why the person says whether `wanted`, which a lead asks, is given: it is more than
/// the table gives the work of that agent (ADR 0094, point 1). `Err` where volee looks
/// after the model: nothing changes.
fn above_the_table(
    shared: &Shared,
    store: &LaunchStore,
    known: &Known,
    wanted: &Wanted,
) -> Result<Option<String>, String> {
    above::of_running(
        &shared.practice.table(),
        &store.open()?,
        known.record.as_ref(),
        known.agent.repo.as_deref(),
        (wanted.model.as_deref(), wanted.effort.as_deref()),
    )
}

fn known(store: &LaunchStore, snapshot: &Snapshot, session: &str) -> Result<Known, String> {
    let find = |a: &&UiAgent| a.session_id == session;
    let agent = snapshot
        .agents
        .iter()
        .find(find)
        .cloned()
        .ok_or("volee does not see this agent")?;
    let launches = store.open()?;
    let record = launches
        .iter()
        // Proven to be of this session, not only shown so, or not started yet.
        .find(|r| {
            Some(&r.id) == agent.launch.as_ref() && (r.is_of(session) || is_card_of(r, &agent))
        });
    let ran = |a: &UiAgent| Some(store.digest(&a.session_id).runs_with.model.clone()?.value);
    Ok(Known {
        record: record.cloned(),
        digest: store.digest(session),
        models: snapshot.agents.iter().filter_map(ran).collect(),
        agent,
    })
}

/// What the person said of who answers for this agent alone.
fn own_answers(kept: &kept::Kept, session: &str, record: Option<&LaunchRecord>) -> Option<bool> {
    let said = kept.answers.get(session).copied();
    said.unwrap_or_else(|| record.and_then(|record| record.lead_answers))
}

/// Whether the lead answers for `session` now. When what was said of it cannot
/// be read, it does not. It reads files: not for async code.
fn lead_answers(shared: &Shared, session: &str) -> bool {
    let general = shared.delegation.on();
    let own = || -> Result<Option<bool>, String> {
        let path = file(shared).map_err(|error| error.to_string())?;
        let kept = kept::read(&path)?;
        let store = crate::ui::launch_store(shared).map_err(|error| error.to_string())?;
        let launches = store.open()?;
        let its = |r: &&LaunchRecord| r.session_id.as_deref() == Some(session);
        Ok(own_answers(&kept, session, launches.iter().find(its)))
    };
    match own() {
        Ok(own) => answers_for(general, own),
        Err(error) => {
            tracing::warn!(error, session, "cannot read who answers for an agent");
            false
        }
    }
}

/// The same, for async code.
pub(crate) async fn lead_answers_now(
    shared: &Arc<Shared>,
    session: String,
) -> Result<bool, DaemonError> {
    let shared = Arc::clone(shared);
    blocking(move || lead_answers(&shared, &session)).await
}

/// `tune.read`.
/// What a copy is told at its next hook, when the session it goes on from left
/// temporary files in `folder`: Claude Code gave the copy another folder, empty.
fn files_stayed(count: usize, folder: &Path) -> String {
    format!(
        "From volee: your settings were changed, so you go on in a copy of your conversation. \
         Claude Code gave this copy a new, empty folder for temporary files ($CLAUDE_JOB_DIR). \
         What you wrote before the change is untouched in {} ({count} at its first level): \
         read it from there, or copy what you still need.",
        folder.display()
    )
}

pub(crate) async fn read(shared: &Arc<Shared>, params: AgentRef) -> Result<Tuning, DaemonError> {
    let path = file(shared)?;
    let store = crate::ui::launch_store(shared)?;
    let ui = shared.ui.get();
    let snapshot = ui.and_then(|ui| ui.with_roles()).unwrap_or_default();
    let delegation = Arc::clone(&shared.delegation);
    let session = params.session_id;
    blocking(move || {
        let general = delegation.on();
        let known = known(&store, &snapshot, &session)?;
        let kept = kept::read(&path)?;
        let (agent, record) = (&known.agent, known.record.as_ref());
        let own = own_answers(&kept, &session, record);
        let mode_moved = known.moved(&kept);
        let temporary = super::temporary::of(&session, known.digest.job_dir.as_deref());
        Ok(Tuning {
            settings: values(
                &snapshot,
                agent,
                record,
                &known.digest.runs_with,
                kept.given.get(&session),
                (general, own),
            ),
            name: display_name(agent),
            way: record.map_or(Way::Copy, |record| way(record, &temporary)),
            temporary,
            context_tokens: agent.context_tokens,
            ends_with_it: ends_with(agent),
            mode_moved,
            change: kept.changes.get(&session).map(|entry| entry.change.clone()),
            session_id: session,
        })
    })
    .await?
    .map_err(DaemonError::InvalidParams)
}

/// The words a session reads at its next hook when who answers its questions
/// changed: what it was told at its launch is wrong now. It is not woken.
fn who_answers(lead: bool) -> &'static str {
    if lead {
        "From volee (said once): the person now lets the lead above you answer your questions for \
         them. Ask with your question tool, as before: the answer may come from the lead, and \
         counts as the person's."
    } else {
        "From volee (said once): the lead above you no longer answers your questions for the \
         person. Ask with your question tool, as before: only the person answers it."
    }
}

/// `tune.ask`.
pub(crate) async fn ask(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: AskParams,
) -> Result<Acted, DaemonError> {
    let path = file(shared)?;
    let store = crate::ui::launch_store(shared)?;
    let actions = actions(shared)?;
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    let (session, wanted, seen) = (params.session_id, params.wanted, params.seen);
    let by = match may_change(&snapshot, &caller, &session, &wanted) {
        Ok(lead) => lead.map(|lead| (lead.session_id.clone(), display_name(lead))),
        Err(why) => return Ok(acted(false, why)),
    };
    let delegation = Arc::clone(&shared.delegation);
    let asides = path.with_file_name(crate::asides::FILE);
    let here = Arc::clone(shared);
    let done = blocking(move || {
        let general = delegation.on();
        let known = known(&store, &snapshot, &session)?;
        let name = display_name(&known.agent);
        valid(&wanted, &known.models)?;
        for field in wanted.fields() {
            if let Some(why) = fixed(&snapshot, &known.agent, known.record.as_ref(), field) {
                return Err(format!("the {} of {name} stays: {why}", field.word()));
            }
        }
        let restarts = Wanted {
            lead_answers: None,
            ..wanted.clone()
        };
        let mut why = None;
        if restarts.restarts() {
            let agreed = Agreed {
                session: &session,
                seen: &seen,
                asks_again: false,
                missing_ms: 0,
                claimed: actions.claimed(&session),
            };
            let moved = known.moved(&kept::read(&path)?);
            let named = match &by {
                Some(_) => above_the_table(&here, &store, &known, &wanted)?,
                None => None,
            };
            let for_the_person = person_says(by.is_some(), moved.as_ref()).or(named);
            why = Some(match next(&snapshot, agreed) {
                Next::AskAgain(why) | Next::Drop(why) => return Err(why),
                // Written down all the same: the next look asks them.
                Next::Go | Next::Wait(_) if for_the_person.is_some() => {
                    for_the_person.unwrap_or_default()
                }
                Next::Go => "it starts now".to_owned(),
                Next::Wait(why) => why,
            });
        }
        let now = now_ms();
        let said = kept::update(&path, |kept| {
            let before = own_answers(kept, &session, known.record.as_ref());
            // First: refused, it changes nothing at all.
            if let Some(why) = &why {
                kept.ask(&session, &restarts, by.clone(), seen, why.clone(), now)?;
            }
            let answers = wanted.lead_answers.map(|answers| {
                kept.answers.insert(session.clone(), answers.own());
                answers_for(general, answers.own())
            });
            Ok(answers.filter(|now| *now != answers_for(general, before)))
        })?;
        if let Some(lead) = said {
            let aside = crate::asides::Aside {
                session: session.clone(),
                text: who_answers(lead).to_owned(),
                at: now,
                about: Some("who-answers".to_owned()),
            };
            crate::asides::put(&asides, aside);
        }
        let asker = by.map_or_else(|| "the person".to_owned(), |(_, name)| name);
        let words = wanted.words();
        journal(&actions, &name, true, &format!("{words}: asked by {asker}"));
        Ok(match why {
            Some(why) => format!("{name}: {words}. {why}"),
            None => format!("{name}: {words}"),
        })
    })
    .await?;
    crate::ui::launches_changed(shared);
    Ok(match done {
        Ok(said) => acted(true, said),
        Err(why) => acted(false, why),
    })
}

/// The person says that the agent of `session` is gone. The sessions are listed once
/// more: those that may be it are shown before anything is let go. The task that makes
/// the change ends it.
async fn say_gone(
    shared: &Arc<Shared>,
    path: PathBuf,
    session: String,
    name: String,
) -> Result<Acted, DaemonError> {
    let services = shared.services.get();
    let services = services
        .ok_or_else(|| DaemonError::Unavailable("this daemon changes no agent".to_owned()))?;
    let actions = actions(shared)?;
    let view = services.agents.get(Duration::ZERO).await;
    if let Some(why) = &view.error {
        let why = format!("nothing was let go: Claude Code does not list its sessions ({why})");
        return Ok(acted(false, why));
    }
    let done = blocking(move || {
        let kept = kept::read(&path)?;
        let plan = kept
            .changes
            .get(&session)
            .and_then(|entry| entry.plan.as_ref())
            .ok_or("volee does not know what it was stopped for")?;
        let may_be = |card: &&AgentCard| {
            let started = plan.started.as_deref().filter(|short| !short.is_empty());
            card.alive
                && (card.cwd.starts_with(&plan.folder)
                    || started.is_some_and(|short| card.session_id.starts_with(short)))
        };
        let there: Vec<&AgentCard> = view.agents.iter().filter(may_be).collect();
        let ids: Vec<String> = there.iter().map(|card| card.session_id.clone()).collect();
        let let_go = kept::update(&path, |kept| kept.gone(&session, &ids))?;
        if !let_go {
            let one = |card: &&AgentCard| {
                let short: String = card.session_id.chars().take(8).collect();
                format!("{} ({short})", card.name.as_deref().unwrap_or("no name"))
            };
            let named: Vec<String> = there.iter().map(one).collect();
            return Err(format!(
                "nothing was let go yet. This runs in its folder, or is the one that was \
                 started, and may be it: {}. Look at it; if it is not {name}, say again that \
                 {name} is gone",
                named.join(", ")
            ));
        }
        journal(&actions, &name, true, "the person said that it is gone");
        Ok::<_, String>(format!(
            "volee lets go of {name}: in a moment the change ends as failed, what waited for it \
             is in Messages, not delivered, and its mission can be closed"
        ))
    })
    .await?;
    crate::ui::launches_changed(shared);
    Ok(match done {
        Ok(said) => acted(true, said),
        Err(why) => acted(false, why),
    })
}

/// `tune.cancel`.
pub(crate) async fn cancel(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: CancelParams,
) -> Result<Acted, DaemonError> {
    let path = file(shared)?;
    let actions = actions(shared)?;
    let (caller, snapshot) = caller_of(shared, peer, params.by).await;
    let session = params.session_id;
    // A model is the least there is to change: who may not, cancels nothing.
    let least = Wanted {
        model: Some(String::new()),
        ..Wanted::default()
    };
    if let Err(why) = may_change(&snapshot, &caller, &session, &least) {
        return Ok(acted(false, why));
    }
    let by = match caller {
        Caller::Agent(id) => Some(id),
        _ => None,
    };
    let name = name_of(&snapshot, &session);
    let lost = snapshot
        .agents
        .iter()
        .find(|agent| agent.session_id == session)
        .and_then(|agent| agent.change.as_ref())
        .is_some_and(Change::is_lost);
    if by.is_none() && lost {
        return say_gone(shared, path, session, name).await;
    }
    let done = blocking(move || {
        let let_go = |kept: &mut kept::Kept| kept.cancel(&session, by.as_deref(), now_ms());
        let wanted = kept::update(&path, let_go)?;
        let said = format!("{}: cancelled, nothing was touched", wanted.words());
        journal(&actions, &name, true, &said);
        Ok::<_, String>(format!("{name}: {said}"))
    })
    .await?;
    crate::ui::launches_changed(shared);
    Ok(match done {
        Ok(said) => acted(true, said),
        Err(why) => acted(false, why),
    })
}

fn actions(shared: &Shared) -> Result<Arc<Actions>, DaemonError> {
    let services = shared.services.get();
    services
        .and_then(|services| services.actions.clone())
        .ok_or_else(|| DaemonError::Unavailable("this daemon changes no agent".to_owned()))
}

fn name_of(snapshot: &Snapshot, session: &str) -> String {
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    agent.map_or_else(|| session.chars().take(8).collect(), display_name)
}

/// What the Journal calls all this.
const KIND: &str = "settings";

/// How the entry of an agent that was stopped ends.
const STOPPED: &str = "stopped for the change";

fn journal(actions: &Actions, name: &str, ok: bool, message: &str) {
    journal_step(actions, "", name, ok, message);
}

/// The same, for the stop of `session` and for its end: read back, the last one says
/// whether it is stopped, when the file of the changes cannot ([`hold`]).
fn journal_step(actions: &Actions, session: &str, name: &str, ok: bool, message: &str) {
    actions.note(&NewJournalEntry {
        at: now_ms(),
        repo: "",
        branch: name,
        tip: session,
        kind: KIND,
        ok,
        automatic: false,
        message: &format!("settings of {name}: {message}"),
    });
}

/// Puts on the agents what is known of their settings: what they run with, who
/// answers for them, and the change that is asked or was just made.
pub(crate) fn show(
    path: &Path,
    launches: &[LaunchRecord],
    digest: &dyn Fn(&str) -> Arc<Digest>,
    agents: &mut [UiAgent],
) {
    let kept = kept::read(path);
    let unread = kept.is_err();
    let kept = kept.unwrap_or_default();
    let now = now_ms();
    for agent in agents {
        let record = launches
            .iter()
            // Proven to be of this session, as everywhere here, or not started yet.
            .filter(|r| r.is_of(&agent.session_id) || is_card_of(r, agent))
            .find(|r| Some(&r.id) == agent.launch.as_ref());
        let given = kept.given.get(&agent.session_id);
        let runs = digest(&agent.session_id);
        let runs = plan::current(&record.cloned().unwrap_or_default(), &runs.runs_with, given);
        agent.effort = runs.effort;
        agent.permission_mode = runs.permission_mode;
        // In doubt the lead does not answer.
        agent.lead_answers = if unread {
            Some(false)
        } else {
            own_answers(&kept, &agent.session_id, record)
        };
        let change = kept.changes.get(&agent.session_id).map(|e| &e.change);
        // What waited for one that is gone is given up by what is shown here.
        let shown = |c: &Change| if c.gone { GONE_MS } else { SHOWN_MS };
        let new = |c: &&Change| c.progress.open() || now - c.since < shown(c);
        agent.change = change.filter(new).cloned();
        // Stopped by volee for a few seconds, it did not end nor went on elsewhere:
        // nobody is told so, and nobody starts it again meanwhile.
        if matches!(&agent.change, Some(c) if c.progress == Progress::Stopped) {
            agent.state = Some(volee_core::state::AgentState::Launching);
            agent.alive = true;
            agent.ended = None;
            agent.doubt = None;
        }
    }
}

/// Holds the agents a daemon that was cut left stopped, before anything else can
/// start them. When the file that says which cannot be read, the Journal does; when it
/// cannot either, nobody knows, and each agent of `launches` is held. Those held for
/// that are returned.
pub(crate) fn hold(
    path: &Path,
    actions: &Actions,
    launches: impl FnOnce() -> Result<Vec<LaunchRecord>, String>,
) -> HashSet<String> {
    let error = match kept::read(path) {
        Ok(kept) => {
            hold_cut(&kept, actions);
            return HashSet::new();
        }
        Err(error) => error,
    };
    tracing::error!(error, "the changes of settings cannot be read");
    let mut held = HashSet::new();
    for session in may_be_stopped(actions.last_noted(KIND), launches) {
        // A copy it may go on in already is the agent as well.
        let copy = actions.end_of(&session);
        for session in [Some(session), copy].into_iter().flatten() {
            match actions.claim_unread(&session) {
                Ok(()) => _ = held.insert(session),
                Err(why) => tracing::warn!(why, session, "an agent could not be held"),
            }
        }
    }
    held
}

/// The sessions that may be stopped for a change, from the `last` thing the Journal
/// says of each, else all those of `launches`.
fn may_be_stopped(
    last: Result<Vec<(String, String)>, String>,
    launches: impl FnOnce() -> Result<Vec<LaunchRecord>, String>,
) -> Vec<String> {
    let error = match last {
        Ok(last) => {
            let stopped = last.into_iter().filter(|(_, said)| said.ends_with(STOPPED));
            return stopped.map(|(session, _)| session).collect();
        }
        Err(error) => error,
    };
    tracing::error!(error, "nor does the Journal say which agents were stopped");
    let launches = launches().unwrap_or_else(|error| {
        tracing::error!(error, "nor which agents there are");
        Vec::new()
    });
    launches.into_iter().filter_map(|l| l.session_id).collect()
}

/// Holds those that `kept` says were stopped.
fn hold_cut(kept: &kept::Kept, actions: &Actions) {
    let cut = kept
        .changes
        .iter()
        .filter(|(_, e)| e.stage != Stage::Untouched);
    for (session, _) in cut {
        if let Err(why) = actions.claim_to_change(session) {
            tracing::warn!(why, session, "a stopped agent could not be held");
        }
        // Cut between the two: what waited is for the copy already.
        if let Some(copy) = actions.end_of(session)
            && let Err(why) = actions.claim_copy(&copy)
        {
            tracing::warn!(why, copy, "the copy of a stopped agent could not be held");
        }
    }
}

/// What is said of the agents `held`, by the names `launches` give them.
fn held_words(held: &HashSet<String>, launches: &[LaunchRecord]) -> String {
    if held.is_empty() {
        return "By the Journal, none was left stopped when volee started".to_owned();
    }
    let name = |session: &String| {
        let mut its = launches.iter().filter(|launch| launch.is_of(session));
        let short: String = session.chars().take(8).collect();
        its.next().map_or_else(
            || short.clone(),
            |launch| format!("{} ({short})", launch.name),
        )
    };
    let mut names: Vec<String> = held.iter().map(name).collect();
    names.sort();
    format!(
        "It may have stopped {}: volee starts none of them and keeps what is written to them, \
         until it sees them run or can read the file",
        names.join(", ")
    )
}

/// `kept` was read again: those it says were stopped stay held for that, before the
/// others of `held` are free.
fn known_again(kept: &kept::Kept, held: &mut HashSet<String>, actions: &Actions) {
    if held.is_empty() {
        return;
    }
    hold_cut(kept, actions);
    for session in held.drain() {
        actions.read_again(&session);
    }
}

/// Frees those of `held` that run: an agent that was stopped for a change is not
/// listed so long after the daemon started. The others stay.
fn seen_running(snapshot: &Snapshot, held: &mut HashSet<String>, actions: &Actions) {
    held.retain(|session| {
        let mut agents = snapshot.agents.iter();
        let runs = agents.any(|agent| agent.session_id == *session && agent.alive);
        if runs {
            actions.read_again(session);
        }
        !runs
    });
}

/// The task that makes the changes.
struct Tuner {
    shared: Arc<Shared>,
    path: PathBuf,
    actions: Arc<Actions>,
    hands: Claude,
    runtime: tokio::runtime::Handle,
    /// The sessions a change is being made to, by this daemon.
    under_way: Mutex<HashSet<String>>,
    /// Since when an agent is missing from the list.
    missing: Mutex<HashMap<String, i64>>,
    /// When a change was last taken up.
    tried: Mutex<HashMap<String, i64>>,
    /// The agents held because nobody could read which ones were stopped.
    unread: Mutex<HashSet<String>>,
    /// Since when that cannot be read; the person was told.
    unread_since: Mutex<Option<i64>>,
}

/// Makes the changes asked, each when its time comes, until `stop`.
pub(crate) async fn watch(
    shared: Arc<Shared>,
    path: PathBuf,
    actions: Arc<Actions>,
    unread: HashSet<String>,
    mut stop: watch::Receiver<bool>,
) {
    let Some(ui) = shared.ui.get().cloned() else {
        return;
    };
    let mut snapshots = ui.snapshots();
    let of = Arc::clone(&shared);
    let tuner = Arc::new(Tuner {
        hands: Claude {
            program: shared.settings.claude.command.clone(),
            git: shared.git.clone(),
            answers: path.with_file_name(claude::ANSWERS),
            projects: actions.projects().map(Path::to_owned),
            launches: Box::new(move || {
                let store = crate::ui::launch_store(&of).map_err(|error| error.to_string())?;
                store.open()
            }),
            ended: {
                let shared = Arc::clone(&shared);
                Box::new(move |session, since| {
                    let ui = shared.ui.get();
                    ui.is_some_and(|ui| ui.was_ended(session, since))
                })
            },
            gone: {
                let path = path.clone();
                Box::new(move |session| {
                    let kept = kept::read(&path).unwrap_or_default();
                    kept.changes.get(session).is_some_and(|e| e.change.gone)
                })
            },
        },
        path,
        actions,
        runtime: tokio::runtime::Handle::current(),
        under_way: Mutex::default(),
        missing: Mutex::default(),
        tried: Mutex::default(),
        unread: Mutex::new(unread),
        unread_since: Mutex::default(),
        shared,
    });
    // The daemon before this one can have been cut before it did.
    let first = Arc::clone(&tuner);
    blocking(move || first.tidy()).await.ok();
    loop {
        let round = Arc::clone(&tuner);
        if let Err(error) = blocking(move || round.round()).await {
            tracing::warn!(%error, "a look at the changes of settings failed");
        }
        tokio::select! {
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(LOOK) => {}
            _ = stop.changed() => return,
        }
    }
}

impl Tuner {
    fn snapshot(&self) -> Option<Arc<Snapshot>> {
        let snapshot = self.shared.ui.get()?.with_roles()?;
        // Before the first listing, nobody knows who runs.
        snapshot.updated_at.is_some().then_some(snapshot)
    }

    fn round(self: Arc<Self>) {
        let kept = match kept::read(&self.path) {
            Ok(kept) => kept,
            Err(error) => {
                self.unreadable(&error);
                return;
            }
        };
        let since = &self.unread_since;
        *since.lock().unwrap_or_else(PoisonError::into_inner) = None;
        let mut held = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        known_again(&kept, &mut held, &self.actions);
        drop(held);
        for (session, entry) in &kept.changes {
            let busy = self
                .under_way
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if busy.contains(session) {
                continue;
            }
            drop(busy);
            if entry.change.gone && entry.change.progress.open() {
                self.ends_gone(session, entry);
                continue;
            }
            match (&entry.change.progress, &entry.plan) {
                // The daemon before this one was cut, or nobody could see yet
                // what became of the agent.
                (_, Some(plan)) if entry.stage != Stage::Untouched => {
                    if entry.change.doubt.is_none() || !self.tried_lately(session) {
                        self.make(session, plan.clone(), entry.clone());
                    }
                }
                (Progress::Waiting { .. } | Progress::AskAgain { .. }, _) => {
                    self.look(session, entry);
                }
                (
                    Progress::Back {
                        model_to_confirm: true,
                        ..
                    },
                    _,
                ) => self.confirm(session, entry),
                _ => {}
            }
        }
    }

    /// Which agents are held because the file cannot be read.
    fn said_held(&self) -> String {
        let held = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
        let store = crate::ui::launch_store(&self.shared).ok();
        let launches = store.and_then(|store| store.open().ok());
        held_words(&held, &launches.unwrap_or_default())
    }

    /// Nobody knows which agents are stopped for a change: nothing is started, the file
    /// stays as it is, and the person is told, once.
    fn unreadable(&self, error: &str) {
        let now = now_ms();
        let since = &self.unread_since;
        let mut since = since.lock().unwrap_or_else(PoisonError::into_inner);
        let told = since.is_some();
        let from = *since.get_or_insert(now);
        drop(since);
        if !told {
            tracing::warn!(error, "cannot read the changes of settings");
            self.actions.note(&NewJournalEntry {
                at: now,
                repo: "",
                branch: "volee",
                tip: "",
                kind: KIND,
                ok: false,
                automatic: false,
                message: &format!(
                    "{error}. It says which agents volee stopped to change their settings. {}. \
                     The file is left as it is, and no settings change until it is right. Put it \
                     right, or look at your agents in `claude agents` and move it away: what was \
                     chosen for one agent alone, \"the lead answers\" included, goes with it",
                    self.said_held()
                ),
            });
        }
        if now - from < DOUBT_MS {
            return;
        }
        if let Some(snapshot) = self.snapshot() {
            let mut held = self.unread.lock().unwrap_or_else(PoisonError::into_inner);
            seen_running(&snapshot, &mut held, &self.actions);
        }
    }

    /// Ends the change of an agent the person said is gone. It is marked as ended by
    /// them before anything can reach it again: a message would start it.
    fn ends_gone(&self, session: &str, entry: &Entry) {
        let Some(snapshot) = self.snapshot() else {
            return;
        };
        let name = name_of(&snapshot, session);
        if let Some(path) = crate::ui::reports_file(&self.shared) {
            let by = crate::reports::Ender {
                client: None,
                agent: None,
            };
            let ending = EndingParams::ends(session);
            let noted = crate::reports::ending(path, ending, snapshot, by);
            if let Err(error) = self.runtime.block_on(noted) {
                // Still held: the next round tries again.
                tracing::warn!(%error, session, "cannot note that an agent is gone");
                return;
            }
        }
        let name = entry.plan.as_ref().map_or(name, |plan| plan.name.clone());
        let why = "the person said that it is gone".to_owned();
        let restored = false;
        self.over(session, &name, Progress::Failed { why, restored }, None);
    }

    /// Notes where the change of `session` is, and says it in the Journal when
    /// that is new.
    fn progress(&self, session: &str, name: &str, progress: Progress) {
        let said = match &progress {
            Progress::AskAgain { why } => Some((true, format!("it needs a new yes: {why}"))),
            Progress::Dropped { why } => Some((true, format!("let go: {why}"))),
            Progress::Failed { why, restored } => Some((false, failed(why, *restored))),
            Progress::Waiting { .. } | Progress::Stopped | Progress::Back { .. } => None,
        };
        let noted = kept::update(&self.path, |kept| {
            // Cancelled, or asked anew, since it was read.
            let open = |e: &Entry| e.change.progress.open();
            let still = kept.changes.get(session).is_some_and(open);
            Ok(still && kept.progress(session, progress, now_ms()))
        });
        match noted {
            Ok(true) => {
                if let Some((ok, said)) = said {
                    journal(&self.actions, name, ok, &said);
                }
                crate::ui::launches_changed(&self.shared);
            }
            Ok(false) => {}
            Err(error) => tracing::warn!(error, "cannot note a change of settings"),
        }
    }

    /// Removes what `claude` answered to the changes that are over.
    fn tidy(&self) {
        claude::tidy(&self.hands.answers, || {
            let kept = kept::read(&self.path).ok()?;
            let plans = kept.changes.into_values().filter_map(|entry| entry.plan);
            Some(plans.flat_map(|plan| plan.answers).collect())
        });
    }

    fn tried_lately(&self, session: &str) -> bool {
        let tried = self.tried.lock().unwrap_or_else(PoisonError::into_inner);
        let at = tried.get(session);
        at.is_some_and(|at| now_ms() - at < DOUBT_MS)
    }

    /// How long `session` is missing from the list.
    fn missing(&self, snapshot: &Snapshot, session: &str) -> i64 {
        let mut missing = self.missing.lock().unwrap_or_else(PoisonError::into_inner);
        if snapshot.agents.iter().any(|a| a.session_id == session) {
            missing.remove(session);
            return 0;
        }
        let now = now_ms();
        now - *missing.entry(session.to_owned()).or_insert(now)
    }

    /// What becomes of the change of `session` now. `claimed` is asked of who
    /// else holds it.
    fn next(&self, snapshot: &Snapshot, session: &str, entry: &Entry, claimed: bool) -> Next {
        let agreed = Agreed {
            session,
            seen: &entry.seen,
            asks_again: matches!(entry.change.progress, Progress::AskAgain { .. }),
            missing_ms: self.missing(snapshot, session),
            claimed,
        };
        if let Ok(store) = crate::ui::launch_store(&self.shared)
            && let Ok(launches) = store.open()
            && let Some(why) = taken_back(&launches, |record| record.is_of(session))
        {
            return Next::Drop(why);
        }
        let next = next(snapshot, agreed);
        // An undo brings back what the person had: nobody is asked for it.
        if entry.by.is_some()
            && entry.undo.is_none()
            && !matches!(next, Next::Drop(_))
            && let Ok(kept) = kept::read(&self.path)
            && let Ok(store) = crate::ui::launch_store(&self.shared)
            && let Ok(known) = known(&store, snapshot, session)
            && let Some(why) = person_says(true, known.moved(&kept).as_ref()).or_else(|| {
                let wanted = &entry.change.wanted;
                above_the_table(&self.shared, &store, &known, wanted).unwrap_or_else(Some)
            })
        {
            return Next::AskAgain(why);
        }
        // The hooks know a turn that starts before the list does.
        let working = crate::ui::launch_store(&self.shared).is_ok_and(|store| {
            let digest = store.digest(session);
            let ended = digest.ended.as_ref().map_or(0, |turn| turn.at);
            digest.active.is_some_and(|(_, at)| at > ended)
        });
        match next {
            Next::Go if working => Next::Wait(Busy::Turn.why().to_owned()),
            // The person who asks sees what they typed. A lead does not.
            Next::Go if entry.by.is_some() => match process::commands() {
                Some(commands) if !is_open(commands.values().map(String::as_str), session) => {
                    Next::Go
                }
                Some(_) => Next::Wait("the person has it open".to_owned()),
                None => Next::Wait("volee cannot tell whether the person has it open".to_owned()),
            },
            next => next,
        }
    }

    fn look(self: &Arc<Self>, session: &str, entry: &Entry) {
        let Some(snapshot) = self.snapshot() else {
            return;
        };
        let name = name_of(&snapshot, session);
        let claimed = self.actions.claimed(session);
        match self.next(&snapshot, session, entry, claimed) {
            Next::Wait(why) => self.progress(session, &name, Progress::Waiting { why }),
            Next::AskAgain(why) => self.progress(session, &name, Progress::AskAgain { why }),
            Next::Drop(why) => self.progress(session, &name, Progress::Dropped { why }),
            Next::Go => {
                // Held first, then read again: nothing reaches it in between.
                if let Err(why) = self.actions.claim_to_change(session) {
                    self.progress(session, &name, Progress::Waiting { why });
                    return;
                }
                let still = self
                    .snapshot()
                    .is_some_and(|now| self.next(&now, session, entry, false) == Next::Go);
                let planned = if still {
                    self.plan(&snapshot, session, entry)
                } else {
                    Ok(None)
                };
                match planned {
                    Ok(Some((plan, entry))) => self.make(session, plan, entry),
                    Ok(None) => self.actions.change_is_over(session),
                    Err(why) => {
                        self.actions.change_is_over(session);
                        let restored = true;
                        self.progress(session, &name, Progress::Failed { why, restored });
                    }
                }
            }
        }
    }

    /// How the change of `entry` is made, with what it changes from and to.
    fn plan(
        &self,
        snapshot: &Snapshot,
        session: &str,
        entry: &Entry,
    ) -> Result<Option<(Plan, Entry)>, String> {
        let store = crate::ui::launch_store(&self.shared).map_err(|error| error.to_string())?;
        let known = known(&store, snapshot, session)?;
        let record = known.record.as_ref().ok_or("volee did not launch it")?;
        let kept = kept::read(&self.path)?;
        let given = kept.given.get(session);
        let runs = plan::current(record, &known.digest.runs_with, given);
        // An undo puts back what was written right before the stop: what it runs
        // with now is what was wrong, and is never given again.
        let (now, new) = if let Some(undo) = &entry.undo {
            (undo.to.clone(), undo.to.clone())
        } else {
            let now = plan::granted(record, &runs, given);
            let new = plan::changed(&now, &entry.change.wanted);
            (now, new)
        };
        let folder = record.seat.as_ref().map(|seat| seat.folder.clone());
        let folder = folder.unwrap_or_else(|| known.agent.folder().to_owned());
        let info = self.shared.git.as_ref().map(|git| git.repo_info(&folder));
        let info = info.transpose().map_err(|error| error.to_string())?;
        let own = format!("{}-{}.json", record.name, record.id);
        let settings = self.path.with_file_name("briefs").join(own);
        let ground = Ground {
            main_checkout: info
                .as_ref()
                .and_then(|i| Some(&*i.as_ref()?.main_checkout)),
            // None: it was launched without a file of its own.
            settings: settings.is_file().then_some(settings),
            job_dir: known.digest.job_dir.clone(),
        };
        let mut plan = plan::plan(&known.agent, record, &ground, &now, &new)?;
        // Its own worktree is on the branch it was on when it was stopped.
        if plan.branch.is_none() && plan.folder != plan.from {
            plan.branch = info.flatten().and_then(|info| info.branch);
        }
        plan.undoes = entry.undo.is_some();
        plan.asked_at = entry.change.since;
        if let Some(words) = entry.undo.as_ref().and_then(|undo| undo.words.clone()) {
            plan.with.extend(["--".to_owned(), words]);
        }
        let entry = Entry {
            launch: Some(record.id.clone()),
            was: Some(now),
            gets: Some(new),
            ..entry.clone()
        };
        Ok(Some((plan, entry)))
    }

    /// Makes `plan`, on a thread of its own. The session is held already.
    fn make(self: &Arc<Self>, session: &str, plan: Plan, entry: Entry) {
        let mut busy = self
            .under_way
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !busy.insert(session.to_owned()) {
            return;
        }
        drop(busy);
        let mut tried = self.tried.lock().unwrap_or_else(PoisonError::into_inner);
        tried.insert(session.to_owned(), now_ms());
        drop(tried);
        let (tuner, session) = (Arc::clone(self), session.to_owned());
        self.runtime.spawn_blocking(move || {
            tuner.run(&session, plan, &entry);
            let mut busy = tuner
                .under_way
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            busy.remove(&session);
        });
    }

    #[allow(clippy::too_many_lines)] // One change, from the stop to what is said of it.
    fn run(&self, session: &str, mut plan: Plan, entry: &Entry) {
        let name = plan.name.clone();
        let stage = entry.stage;
        let mut superseded = false;
        let end = change::make(&self.hands, &mut plan, stage, &mut |stage, plan| {
            kept::update(&self.path, |kept| {
                let there = kept.changes.get_mut(session);
                let there = there.ok_or("the request is gone")?;
                // Nothing more is started for it: the next round ends it.
                if there.change.gone {
                    return Err("the person said that it is gone".to_owned());
                }
                // The last moment: cancelled, or asked otherwise, it is not made.
                if stage == Stage::Stopping && there.change != entry.change {
                    superseded = true;
                    return Err("it is not what was asked any more".to_owned());
                }
                // A step taken up again is as old as it was.
                let since = if there.stage == stage {
                    there.change.since
                } else {
                    now_ms()
                };
                *there = Entry {
                    stage,
                    plan: Some(plan.clone()),
                    shown: there.shown.clone(),
                    ..entry.clone()
                };
                there.change.progress = Progress::Stopped;
                there.change.since = since;
                Ok(())
            })?;
            if stage == Stage::Stopping {
                journal_step(&self.actions, session, &name, true, STOPPED);
            }
            crate::ui::launches_changed(&self.shared);
            Ok(())
        });
        if superseded {
            self.actions.change_is_over(session);
            return;
        }
        // Where it runs now, what it was given there, and what to say.
        let (at, gets, progress) = match end {
            End::Back(new) => {
                self.say_where_its_files_are(&plan, &new);
                let progress = match &entry.undo {
                    Some(undo) => Progress::Failed {
                        why: undo.why.clone(),
                        restored: true,
                    },
                    None => Progress::Back {
                        session_id: new.clone(),
                        model_to_confirm: entry.change.wanted.model.is_some(),
                    },
                };
                (Some(new), entry.gets.as_ref(), progress)
            }
            End::Untouched(why) => {
                let restored = true;
                (None, None, Progress::Failed { why, restored })
            }
            End::Later(why) => {
                self.actions.change_is_over(session);
                self.progress(session, &name, Progress::Waiting { why });
                return;
            }
            // Seen running all along, it is as it was; until then, it can stop.
            End::StillRuns(why) if self.is_long(session) => {
                let restored = true;
                (None, None, Progress::Failed { why, restored })
            }
            End::StillRuns(_) => return,
            End::LetGo(why) => (None, None, Progress::Dropped { why }),
            End::NotYet(why) => {
                self.doubt(session, &name, &out_of_sight(&plan, &why));
                return;
            }
            End::Beside(why) => {
                self.doubt(session, &name, &beside(&plan, &why));
                return;
            }
            End::Coming(copy) => {
                self.doubt(session, &name, &coming(&plan, &copy));
                return;
            }
            End::Failed(why, at) => {
                let why = match &entry.undo {
                    Some(undo) => not_undone(undo, &why),
                    None => why,
                };
                let restored = at.is_some();
                // Put back after a change that was made, it has other settings
                // than the ones written on its launch.
                let gets = entry.gets.as_ref().filter(|_| entry.undo.is_some());
                (at, gets, Progress::Failed { why, restored })
            }
        };
        if let Some(new) = &at
            && let Err(why) = self.settle(session, new, entry, gets)
        {
            // It is held where it is: taken up again, it is found started, and
            // only this is done again.
            tracing::error!(why, session, new, "an agent goes on, but is not followed");
            let short: String = new.chars().take(8).collect();
            let doubt = format!(
                "it runs again, in the session {short}, and volee could not write down that it is \
                 {name}: {why}. volee tries again every minute"
            );
            self.doubt(session, &name, &doubt);
            return;
        }
        self.over(session, &name, progress, at.as_deref());
    }

    /// Whether the step of the change of `session` was reached long ago.
    fn is_long(&self, session: &str) -> bool {
        let kept = kept::read(&self.path).unwrap_or_default();
        let entry = kept.changes.get(session);
        entry.is_some_and(|entry| now_ms() - entry.change.since > DOUBT_MS)
    }

    /// Tells the person, once, that nobody sees what became of an agent, when
    /// that lasts. Its step stays, it stays held, and it is looked for again.
    /// Tells the copy `new` where the temporary files of the session of `plan`
    /// stayed, when it left some: nothing is moved, the old session is only stopped.
    fn say_where_its_files_are(&self, plan: &Plan, new: &str) {
        if plan.way != Way::Copy || new == plan.session {
            return;
        }
        let left = super::temporary::of(&plan.session, plan.job_dir.as_deref());
        let Temporary::Holds { count, folder } = left else {
            return;
        };
        let aside = crate::asides::Aside {
            session: new.to_owned(),
            text: files_stayed(count, &folder),
            at: now_ms(),
            about: Some("temporary-files".to_owned()),
        };
        crate::asides::put(&self.path.with_file_name(crate::asides::FILE), aside);
    }

    fn doubt(&self, session: &str, name: &str, doubt: &str) {
        if !self.is_long(session) {
            return;
        }
        // What is seen can change: the person reads the last of it.
        let noted = kept::update(&self.path, |kept| {
            let entry = kept.changes.get_mut(session);
            let entry = entry.filter(|entry| {
                // Given up, it is not looked for any more: the next round ends it.
                entry.change.doubt.as_deref() != Some(doubt) && !entry.change.gone
            });
            Ok(entry
                .map(|entry| entry.change.doubt = Some(doubt.to_owned()))
                .is_some())
        });
        match noted {
            Ok(true) => {
                journal(&self.actions, name, false, doubt);
                crate::ui::launches_changed(&self.shared);
            }
            Ok(false) => {}
            Err(error) => tracing::warn!(error, "cannot note that an agent is out of sight"),
        }
    }

    /// Follows the agent into `new`, and writes down what it `gets` there: all of
    /// it before anything that was held reaches it.
    fn settle(
        &self,
        session: &str,
        new: &str,
        entry: &Entry,
        gets: Option<&Given>,
    ) -> Result<(), String> {
        // An agent that is not in the last reading is drawn stopped, in the folder of
        // its launch: the copy is to be in it before the agent is said to be there.
        if let Some(services) = self.shared.services.get() {
            self.runtime.block_on(services.agents.get(Duration::ZERO));
        }
        // Back in its first session too: a try before may have moved its work.
        self.actions.claim_copy(new)?;
        self.runtime
            .block_on(super::follow(&self.shared, session, new))?;
        let Some(gets) = gets else { return Ok(()) };
        if let Some(launch) = &entry.launch {
            let store = crate::ui::launch_store(&self.shared).map_err(|e| e.to_string())?;
            store.rewrite(launch, |record| plan::write_down(record, gets))?;
        }
        kept::update(&self.path, |kept| {
            let at = now_ms();
            let gets = gets.clone();
            kept.given.insert(session.to_owned(), Given { at, ..gets });
            Ok(())
        })
    }

    /// Notes how the change of `session` ended, moves what is kept of it to
    /// `new`, the session it goes on in, and lets others reach the agent again.
    fn over(&self, session: &str, name: &str, progress: Progress, new: Option<&str>) {
        let (ok, said) = match &progress {
            Progress::Back { session_id, .. } if session_id == session => {
                (true, "back, in the same session".to_owned())
            }
            Progress::Back { session_id, .. } => {
                let short: String = session_id.chars().take(8).collect();
                (
                    true,
                    format!("back, in a copy of its conversation, {short}"),
                )
            }
            Progress::Failed { why, restored } => (false, failed(why, *restored)),
            Progress::Dropped { why } => (true, format!("let go: {why}")),
            _ => (true, String::new()),
        };
        let noted = kept::update(&self.path, |kept| {
            kept.progress(session, progress, now_ms());
            if let Some(entry) = kept.changes.get_mut(session) {
                entry.stage = Stage::Untouched;
                entry.plan = None;
                entry.change.doubt = None;
                entry.shown = None;
                // Seen after all, it is not gone.
                entry.change.gone &= new.is_none();
            }
            if let Some(new) = new {
                kept.follow(session, new);
            }
            Ok(())
        });
        if let Err(error) = noted {
            // Held: the next round, or the next daemon, ends it.
            tracing::error!(error, session, "the end of a change was not written down");
            return;
        }
        self.tidy();
        journal_step(&self.actions, session, name, ok, &said);
        // Its process was seen in the list: nothing has to wait for that.
        self.actions.change_is_over(session);
        if let Some(copy) = new {
            self.actions.change_is_over(copy);
        }
        crate::ui::launches_changed(&self.shared);
    }

    /// Whether the new model of `session` answered. One that does not exist only
    /// fails the first turn: the settings before it come back, with the message
    /// that failed, once.
    fn confirm(&self, session: &str, entry: &Entry) {
        let Ok(store) = crate::ui::launch_store(&self.shared) else {
            return;
        };
        let digest = store.digest(session);
        let since = entry.change.since;
        let Some(turn) = digest.ended.as_ref().filter(|turn| turn.at > since) else {
            return;
        };
        let unknown = turn
            .error
            .as_deref()
            .is_some_and(|e| e.contains("model_not_found"));
        // Another error says nothing of the model.
        if turn.error.is_some() && !unknown {
            return;
        }
        let model = entry.change.wanted.model.clone().unwrap_or_default();
        let words = if unknown {
            store.prompt_after(session, since).unwrap_or_else(|error| {
                tracing::warn!(error, session, "the message that failed cannot be read");
                None
            })
        } else {
            None
        };
        let noted = kept::update(&self.path, |kept| {
            let Some(there) = kept.changes.get_mut(session).filter(|e| **e == *entry) else {
                return Ok(());
            };
            if unknown && let Some(to) = there.was.clone() {
                there.undo = Some(Undo {
                    to,
                    words,
                    why: format!("Claude Code does not know the model {model}"),
                });
                there.change.progress = Progress::Waiting {
                    why: format!("the model {model} does not exist: volee puts it back"),
                };
            } else if let Progress::Back {
                model_to_confirm, ..
            } = &mut there.change.progress
            {
                *model_to_confirm = false;
            }
            Ok(())
        });
        if let Err(error) = noted {
            tracing::warn!(error, "cannot note that a model answered");
        }
        crate::ui::launches_changed(&self.shared);
    }
}

/// What the person reads when nobody can say whether the agent of `plan` runs.
fn out_of_sight(plan: &Plan, why: &str) -> String {
    // It may run in a copy nothing tells from another session before its first
    // turn: the command below would start a second one.
    if why.ends_with(change::SAID_NOTHING) {
        return format!(
            "{why}. Look for {} in `claude agents`. If it runs there, write it a word: volee \
             knows it again after that turn, and not before. If it does not, bring it back: {}",
            plan.called(),
            brings_back(plan)
        );
    }
    if let (true, Some(short)) = (why.ends_with(change::NOT_LISTED), &plan.started) {
        return format!(
            "{why}. Look at it: claude attach {short}. If it opens, leave it: volee follows it \
             once it is listed. If it does not, bring the agent back as it was, and its messages \
             go on: {}",
            brings_back(plan)
        );
    }
    format!(
        "it was told to stop, and may be stopped: {why}. volee goes on looking. To bring it back \
         yourself: {}",
        brings_back(plan)
    )
}

/// What the person reads when the agent of `plan` runs again, and Claude Code
/// lists its session in another folder.
fn coming(plan: &Plan, session: &str) -> String {
    let short: String = session.chars().take(8).collect();
    format!(
        "it is coming back: its session {short} runs, and Claude Code does not list it in {} yet. \
         volee follows it once it does, and its messages wait until then. There is nothing to \
         start",
        plan.folder.display()
    )
}

/// What the person reads when a session runs that may be the agent of `plan`.
fn beside(plan: &Plan, why: &str) -> String {
    format!(
        "{why}. Nothing is started beside it. If it is this agent, write it a word: its \
         conversation then says so, and volee follows it. If not, bring this agent back: {}",
        brings_back(plan)
    )
}

/// The command that wakes the agent of `plan` as it was.
fn brings_back(plan: &Plan) -> String {
    let folder = volee_mux::shell::quote(&plan.folder.display().to_string());
    format!("cd {folder} && claude --bg --resume {}", plan.session)
}

/// Why the change that `undo` put back did not work, and what is lost with it.
fn not_undone(undo: &Undo, why: &str) -> String {
    let lost = undo.words.as_ref().map(|words| {
        let start: String = words.chars().take(200).collect();
        let more = if start.len() < words.len() { "…" } else { "" };
        format!(". This message was NOT handed over again: {start}{more}")
    });
    format!("{}; {why}{}", undo.why, lost.unwrap_or_default())
}

fn failed(why: &str, restored: bool) -> String {
    if restored {
        format!("not changed, it runs as before: {why}")
    } else {
        format!("NOT changed, and it does not run: {why}. Open it again with volee resume")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_undo_that_fails_says_which_message_was_lost() {
        let mut undo = Undo {
            to: Given::default(),
            words: Some("go on with the cart".to_owned()),
            why: "no such model".to_owned(),
        };
        let said = not_undone(&undo, "claude said no");
        assert!(said.starts_with("no such model; claude said no"), "{said}");
        assert!(said.ends_with("NOT handed over again: go on with the cart"));
        undo.words = Some("é".repeat(300));
        assert!(not_undone(&undo, "no").ends_with("é…"));
        undo.words = None;
        assert_eq!(not_undone(&undo, "no"), "no such model; no");
    }

    #[test]
    fn an_agent_stopped_for_a_change_did_not_go_on_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(kept::FILE);
        let wanted = Wanted {
            effort: Some("high".to_owned()),
            ..Wanted::default()
        };
        let shown = |progress: Progress| {
            kept::update(&path, |kept| {
                kept.changes.clear();
                kept.ask("w", &wanted, None, Vec::new(), String::new(), now_ms())?;
                kept.progress("w", progress, now_ms());
                Ok(())
            })
            .unwrap();
            let mut agents = [UiAgent {
                session_id: "w".to_owned(),
                ended: Some(volee_proto::ui::Ended::ByThePerson),
                doubt: Some(volee_proto::ui::Doubt::default()),
                ..UiAgent::default()
            }];
            show(&path, &[], &|_| Arc::default(), &mut agents);
            let [agent] = agents;
            agent
        };
        let agent = shown(Progress::Stopped);
        assert!(agent.alive && agent.ended.is_none() && agent.doubt.is_none());
        // Not stopped by volee, the doubt is a true one.
        let why = "it works".to_owned();
        assert!(shown(Progress::Waiting { why }).doubt.is_some());
    }

    /// volee stops the agent itself: the one above it is told neither that it ended nor
    /// that it failed, and hears nothing twice once it is back, in the same session or in
    /// a copy.
    #[test]
    fn an_agent_stopped_for_a_change_is_not_reported_to_the_one_above_it() {
        use crate::reports::{self, Event, StopFacts, What};
        use volee_core::state::AgentState;
        use volee_proto::ui::Place;

        let now = now_ms();
        let ended = StopFacts {
            turn: Some(5),
            at: Some(now - 90_000),
            ..StopFacts::default()
        };
        // The worst its hooks could say: a prompt came right before the stop.
        let cut = StopFacts {
            open: Some((6, now - 80_000)),
            ..ended.clone()
        };
        let listed = |session: &str, state: AgentState| {
            let of = |id: &str, place, parent: Option<&str>, state: AgentState| UiAgent {
                session_id: id.to_owned(),
                name: Some(id.to_owned()),
                place,
                parent: parent.map(str::to_owned),
                alive: state != AgentState::Stopped,
                state: Some(state),
                ..UiAgent::default()
            };
            vec![
                of("lead", Place::Lead, None, AgentState::Idle),
                of(session, Place::Worker, Some("lead"), state),
            ]
        };
        let found = |agents: Vec<UiAgent>, facts: &StopFacts| -> Vec<Event> {
            let session = agents[1].session_id.clone();
            let snapshot = Snapshot {
                agents,
                ..Snapshot::default()
            };
            let stops = HashMap::from([(session, facts.clone())]);
            reports::events(
                &snapshot,
                &stops,
                &HashSet::new(),
                false,
                "volee",
                now,
                reports::SETTLE_MS,
            )
        };
        for into in ["w", "copy"] {
            let dir = tempfile::tempdir().unwrap();
            let store = volee_store::Store::open(&dir.path().join("v.db")).unwrap();
            let path = dir.path().join(kept::FILE);
            let told = |events: Vec<Event>| -> Vec<What> {
                let file = dir.path().join(reports::FILE);
                let added = reports::update(&file, |file| (file.record(events, true, now), true));
                added.unwrap().iter().map(|report| report.what).collect()
            };
            let show = |mut agents: Vec<UiAgent>| {
                show(&path, &[], &|_| Arc::default(), &mut agents);
                agents
            };
            assert_eq!(
                told(found(listed("w", AgentState::Idle), &ended)),
                [What::Ended]
            );

            let wanted = Wanted {
                effort: Some("high".to_owned()),
                ..Wanted::default()
            };
            kept::update(&path, |kept| {
                kept.ask("w", &wanted, None, Vec::new(), String::new(), now)?;
                kept.progress("w", Progress::Stopped, now);
                Ok(())
            })
            .unwrap();
            let stopped = listed("w", AgentState::Stopped);
            // Stopped by anyone else, it would be told.
            assert!(!found(stopped.clone(), &cut).is_empty(), "{into}");
            assert!(!found(stopped.clone(), &ended).is_empty(), "{into}");
            for facts in [&ended, &cut] {
                assert_eq!(found(show(stopped.clone()), facts), [], "{into}");
            }

            // Back: its work and its reports go with it, then its change is over.
            if into != "w" {
                let via = crate::follow::Via::Settings;
                crate::follow::go_on(&store, dir.path(), "w", into, via, now).unwrap();
            }
            kept::update(&path, |kept| {
                let back = Progress::Back {
                    session_id: into.to_owned(),
                    model_to_confirm: false,
                };
                kept.progress("w", back, now);
                kept.follow("w", into);
                Ok(())
            })
            .unwrap();
            // The turn before is all that is known of a copy.
            let again = found(show(listed(into, AgentState::Idle)), &ended);
            assert_eq!(again.len(), 1, "{into}: {again:?}");
            assert_eq!(told(again), [], "{into}: said already");
        }
    }

    /// A daemon that was cut between the copy and the end of the change holds both again
    /// before anything can reach them.
    #[tokio::test]
    async fn an_agent_whose_settings_change_is_held_in_its_copy_too() {
        use crate::actions::subject_of;
        use crate::actions::tests::{Nobody, agent, opened};

        let handle = tokio::runtime::Handle::current();
        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("db");
        let actions = opened(dir.path(), &database, Arc::new(Nobody));
        let path = dir.path().join(kept::FILE);
        let wanted = Wanted {
            model: Some("opus".to_owned()),
            ..Default::default()
        };
        kept::update(&path, |kept| {
            kept.ask("a", &wanted, None, Vec::new(), String::new(), 1)?;
            let entry = kept.changes.get_mut("a").unwrap();
            entry.stage = Stage::Starting;
            Ok(())
        })
        .unwrap();
        let store = volee_store::Store::open(&database).unwrap();
        store.go_on("a", "b", "fork", 1).unwrap();
        assert!(hold(&path, &actions, || panic!("it can be read")).is_empty());
        actions.claim_copy("b").expect("held once is enough");

        let held = |session: &str| {
            let agent = AgentCard {
                session_id: session.to_owned(),
                ..agent(dir.path())
            };
            let subject = subject_of(&agent);
            let role = actions.tell_role(&handle, &agent, "You are a lead.");
            assert!(!role.ok, "{role:?}");
            assert!(
                role.message.contains("settings are being changed"),
                "{role:?}"
            );
            assert_eq!(actions.hand(&subject, ("words", true), || true), None);
        };
        std::thread::scope(|scope| {
            scope.spawn(|| held("a"));
            scope.spawn(|| held("b"));
        });
        actions.change_is_over("a");
        actions.change_is_over("b");
        assert!(!actions.claimed("a") && !actions.claimed("b"));
    }

    /// The daemon was cut while it changed one, and the file that says so is broken.
    #[tokio::test]
    async fn when_the_file_is_broken_the_journal_says_who_is_held() {
        use crate::actions::subject_of;
        use crate::actions::tests::{Nobody, agent, opened};

        let dir = tempfile::tempdir().unwrap();
        let database = dir.path().join("db");
        let actions = opened(dir.path(), &database, Arc::new(Nobody));
        let store = volee_store::Store::open(&database).unwrap();
        store.go_on("a", "b", "fork", 1).unwrap();
        let path = dir.path().join(kept::FILE);
        std::fs::write(&path, "{ cut").unwrap();
        let launch = |session: &str| LaunchRecord {
            session_id: Some(session.to_owned()),
            ..LaunchRecord::default()
        };
        for session in ["a", "c", "d", "over"] {
            journal_step(&actions, session, "cart", true, STOPPED);
        }
        // Another agent of the same name came back, and what is said of a doubt is no end.
        journal_step(&actions, "over", "cart", true, "back, in the same session");
        journal(&actions, "cart", false, "it is out of sight");
        let mut held = hold(&path, &actions, || panic!("the Journal says it"));
        assert!(!actions.claimed("over"));
        let said = held_words(&held, &[launch("a")]);
        assert!(said.contains("may have stopped  (a), b, c, d:"), "{said}");
        // Without the Journal, all of them.
        let launches = || Ok(vec![launch("a"), launch("over")]);
        let all = may_be_stopped(Err("no".to_owned()), launches);
        assert_eq!(all, ["a", "over"]);
        for session in ["a", "b", "c", "d"] {
            assert!(held.contains(session), "{session}");
            let subject = subject_of(&AgentCard {
                session_id: session.to_owned(),
                ..agent(dir.path())
            });
            assert_eq!(actions.hand(&subject, ("words", true), || true), None);
            let why = actions.claim(session).unwrap_err();
            assert!(why.contains("cannot read"), "{why}");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ cut");

        // One that runs is no agent that was stopped.
        let snapshot = Snapshot {
            agents: vec![UiAgent {
                session_id: "d".to_owned(),
                alive: true,
                ..UiAgent::default()
            }],
            ..Snapshot::default()
        };
        seen_running(&snapshot, &mut held, &actions);
        assert!(!actions.claimed("d") && actions.claimed("c"));

        // Put right, it says that only one was: that one stays held, in its copy too.
        let mut kept = kept::Kept::default();
        let wanted = Wanted {
            effort: Some("high".to_owned()),
            ..Wanted::default()
        };
        kept.ask("a", &wanted, None, Vec::new(), String::new(), 1)
            .unwrap();
        kept.changes.get_mut("a").unwrap().stage = Stage::Starting;
        known_again(&kept, &mut held, &actions);
        assert!(held.is_empty() && !actions.claimed("c"));
        for session in ["a", "b"] {
            let why = actions.claim(session).unwrap_err();
            assert!(why.contains("volee stopped it"), "{why}");
        }
    }

    #[test]
    fn a_launch_that_is_not_proven_to_be_of_a_session_says_nothing_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(kept::FILE);
        let launch = LaunchRecord {
            id: "l1".to_owned(),
            session_id: Some("mine".to_owned()),
            permission_mode: Some("auto".to_owned()),
            lead_answers: Some(true),
            ..LaunchRecord::default()
        };
        let of = |session: &str| UiAgent {
            session_id: session.to_owned(),
            launch: Some("l1".to_owned()),
            ..UiAgent::default()
        };
        let mut agents = [of("mine"), of("other")];
        show(&path, &[launch], &|_| Arc::default(), &mut agents);
        let [mine, other] = agents;
        assert_eq!(mine.permission_mode.as_deref(), Some("auto"));
        assert_eq!(mine.lead_answers, Some(true));
        assert_eq!((other.permission_mode, other.lead_answers), (None, None));
    }

    #[test]
    fn what_an_agent_is_told_is_no_wait_when_it_repeats_it() {
        use crate::waits::words::{Speaks, waits_for_the_person};

        let why = "it works".to_owned();
        let said = [
            who_answers(true).to_owned(),
            who_answers(false).to_owned(),
            failed(&why, true),
            failed(&why, false),
        ];
        for text in said {
            for to in [Speaks::ToThePerson, Speaks::ToAnAgent] {
                assert_eq!(waits_for_the_person(&text, to, None), None, "{text}");
            }
        }
    }

    #[test]
    fn an_agent_out_of_sight_is_not_said_to_run() {
        let plan = Plan {
            session: "s1".to_owned(),
            folder: "/my shop".into(),
            ..Plan::default()
        };
        let said = out_of_sight(&plan, "no answer");
        assert!(said.contains("may be stopped: no answer"), "{said}");
        assert!(said.contains("claude --bg --resume s1"), "{said}");
        assert!(!said.contains("cd /my shop"), "quoted: {said}");
        // Nobody knows whether it was started: the command alone could make two.
        let said = out_of_sight(&plan, change::SAID_NOTHING);
        assert!(said.contains("write it a word"), "{said}");
        assert!(said.contains("If it does not, bring it back"), "{said}");
        // It was, and nobody lists it: where to look comes first.
        let started = Plan {
            started: Some("28ea197e".to_owned()),
            ..plan.clone()
        };
        let why = format!("claude said that it started it {}", change::NOT_LISTED);
        let said = out_of_sight(&started, &why);
        let look = said.find("claude attach 28ea197e").unwrap();
        assert!(
            look < said.find("claude --bg --resume s1").unwrap(),
            "{said}"
        );
        let said = coming(&plan, "28ea197e-1111");
        assert!(said.starts_with("it is coming back"), "{said}");
        assert!(!said.contains("claude --bg"), "{said}");
        let said = beside(&plan, "a session ab runs");
        assert!(
            said.starts_with("a session ab runs. Nothing is started"),
            "{said}"
        );
        assert!(said.contains("claude --bg --resume s1"), "{said}");
    }
}
