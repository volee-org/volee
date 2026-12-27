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
use volee_proto::act::{Acted, AgentRef};
use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::tune::{AskParams, CancelParams, Change, Progress, Tuning, Wanted, Way};
use volee_proto::ui::{Snapshot, UiAgent};
use volee_store::NewJournalEntry;

use super::change::{self, End, Plan, Stage};
use super::claude::Claude;
use super::kept::{self, Entry, Given, Undo};
use super::plan::{self, Ground};
use super::{Agreed, Next, ends_with, fixed, may_change, next, valid, values, way};
use crate::actions::Actions;
use crate::acts::{caller_of, now_ms};
use crate::delegation::{Caller, answers_for};
use crate::digest::Digest;
use crate::error::DaemonError;
use crate::server::Shared;
use crate::support::blocking;
use crate::ui::LaunchStore;

/// How often the changes that wait are looked at when nothing moves.
const LOOK: Duration = Duration::from_secs(2);

/// How long a change that is over is still shown on its agent.
const SHOWN_MS: i64 = 10 * 60_000;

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
        .find(|r| Some(&r.id) == agent.launch.as_ref());
    let ran = |a: &UiAgent| store.digest(&a.session_id).runs_with.model.clone();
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
/// be read, it does not.
pub(crate) fn lead_answers(shared: &Shared, session: &str) -> bool {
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

/// `tune.read`.
pub(crate) async fn read(shared: &Arc<Shared>, params: AgentRef) -> Result<Tuning, DaemonError> {
    let path = file(shared)?;
    let store = crate::ui::launch_store(shared)?;
    let ui = shared.ui.get();
    let snapshot = ui.and_then(|ui| ui.with_roles()).unwrap_or_default();
    let general = shared.delegation.on();
    let session = params.session_id;
    blocking(move || {
        let known = known(&store, &snapshot, &session)?;
        let kept = kept::read(&path)?;
        let (agent, record) = (&known.agent, known.record.as_ref());
        let own = own_answers(&kept, &session, record);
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
            way: record.map_or(Way::Copy, way),
            context_tokens: agent.context_tokens,
            ends_with_it: ends_with(agent),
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
    let general = shared.delegation.on();
    let asides = path.with_file_name(crate::asides::FILE);
    let done = blocking(move || {
        let known = known(&store, &snapshot, &session)?;
        let name = display_name(&known.agent);
        valid(&wanted, &known.models)?;
        for field in wanted.fields() {
            if let Some(why) = fixed(&snapshot, &known.agent, known.record.as_ref(), field) {
                return Err(format!("the {} of {name} stays: {why}", field.word()));
            }
        }
        let copies = known.record.as_ref().is_none_or(|r| way(r) == Way::Copy);
        if copies && wanted.restarts() && !super::FOLLOWS {
            let why = "Claude Code would go on in a copy of its conversation, which this volee \
                       does not follow yet";
            return Err(format!("the settings of {name} stay: {why}"));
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
            why = Some(match next(&snapshot, agreed) {
                Next::Go => "it starts now".to_owned(),
                Next::Wait(why) => why,
                Next::AskAgain(why) | Next::Drop(why) => return Err(why),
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

fn journal(actions: &Actions, name: &str, ok: bool, message: &str) {
    actions.note(&NewJournalEntry {
        at: now_ms(),
        repo: "",
        branch: name,
        tip: "",
        kind: "settings",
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
        let new = |c: &&Change| c.progress.open() || now - c.since < SHOWN_MS;
        agent.change = change.filter(new).cloned();
        // Stopped by volee for a few seconds, it did not end: nobody is told so,
        // and nobody starts it again meanwhile.
        if matches!(&agent.change, Some(c) if c.progress == Progress::Stopped) {
            agent.state = Some(volee_core::state::AgentState::Launching);
            agent.alive = true;
            agent.ended = None;
        }
    }
}

/// Holds the agents a daemon that was cut left stopped, before anything else can
/// start them.
pub(crate) fn hold(path: &Path, actions: &Actions) {
    let kept = match kept::read(path) {
        Ok(kept) => kept,
        Err(error) => {
            tracing::error!(
                error,
                "the changes of settings that were asked are lost to volee"
            );
            return;
        }
    };
    let cut = kept
        .changes
        .iter()
        .filter(|(_, e)| e.stage != Stage::Untouched);
    for (session, _) in cut {
        if let Err(why) = actions.claim(session) {
            tracing::warn!(why, session, "a stopped agent could not be held");
        }
    }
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
}

/// Makes the changes asked, each when its time comes, until `stop`.
pub(crate) async fn watch(
    shared: Arc<Shared>,
    path: PathBuf,
    actions: Arc<Actions>,
    mut stop: watch::Receiver<bool>,
) {
    let Some(ui) = shared.ui.get().cloned() else {
        return;
    };
    let mut snapshots = ui.snapshots();
    let tuner = Arc::new(Tuner {
        hands: Claude {
            program: shared.settings.claude.command.clone(),
            git: shared.git.clone(),
        },
        path,
        actions,
        runtime: tokio::runtime::Handle::current(),
        under_way: Mutex::default(),
        missing: Mutex::default(),
        shared,
    });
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
                tracing::warn!(error, "cannot read the changes of settings");
                return;
            }
        };
        for (session, entry) in &kept.changes {
            let busy = self
                .under_way
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if busy.contains(session) {
                continue;
            }
            drop(busy);
            match (&entry.change.progress, &entry.plan) {
                // The daemon before this one was cut.
                (_, Some(plan)) if entry.stage != Stage::Untouched => {
                    self.make(session, plan.clone(), entry.clone());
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

    /// Notes where the change of `session` is, and says it in the Journal when
    /// that is new.
    fn progress(&self, session: &str, name: &str, progress: Progress) {
        let said = match &progress {
            Progress::Waiting { .. } => None,
            Progress::AskAgain { why } => Some((true, format!("it needs a new yes: {why}"))),
            Progress::Dropped { why } => Some((true, format!("let go: {why}"))),
            Progress::Failed { why, restored } => Some((false, failed(why, *restored))),
            Progress::Stopped | Progress::Back { .. } => None,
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
        let next = next(snapshot, agreed);
        // The hooks know a turn that starts before the list does.
        let working = crate::ui::launch_store(&self.shared).is_ok_and(|store| {
            let digest = store.digest(session);
            let ended = digest.ended.as_ref().map_or(0, |turn| turn.at);
            digest.active.is_some_and(|(_, at)| at > ended)
        });
        match next {
            Next::Go if working => {
                Next::Wait("it works: the change waits for the end of its turn".to_owned())
            }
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
                if let Err(why) = self.actions.claim(session) {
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
                    Ok(None) => {
                        self.actions.release(session, false);
                    }
                    Err(why) => {
                        self.actions.release(session, false);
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
        let now = plan::current(record, &known.digest.runs_with, kept.given.get(session));
        let new = match &entry.undo {
            Some(undo) => undo.to.clone(),
            None => plan::changed(&now, &entry.change.wanted),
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
        };
        let mut plan = plan::plan(&known.agent, record, &ground, &now, &new)?;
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

    fn run(&self, session: &str, mut plan: Plan, entry: &Entry) {
        self.actions.renew(session);
        let name = plan.name.clone();
        let stage = entry.stage;
        let mut superseded = false;
        let end = change::make(&self.hands, &mut plan, stage, &mut |stage, plan| {
            self.actions.renew(session);
            kept::update(&self.path, |kept| {
                let there = kept.changes.get_mut(session);
                let there = there.ok_or("the request is gone")?;
                // The last moment: cancelled, or asked otherwise, it is not made.
                if stage == Stage::Stopping && there.change != entry.change {
                    superseded = true;
                    return Err("it is not what was asked any more".to_owned());
                }
                *there = Entry {
                    stage,
                    plan: Some(plan.clone()),
                    ..entry.clone()
                };
                there.change.progress = Progress::Stopped;
                there.change.since = now_ms();
                Ok(())
            })?;
            if stage == Stage::Stopping {
                journal(&self.actions, &name, true, "stopped for the change");
            }
            crate::ui::launches_changed(&self.shared);
            Ok(())
        });
        if superseded {
            self.actions.release(session, false);
            return;
        }
        let mut goes_on = None;
        let progress = match end {
            End::Back(new) => match self.back(session, &new, entry) {
                Ok(progress) => {
                    goes_on = Some(new);
                    progress
                }
                Err(why) => {
                    // Held as it is: the next round finds it started, and only
                    // does this again.
                    tracing::error!(why, session, new, "an agent goes on, but is not followed");
                    return;
                }
            },
            End::Untouched(why) => Progress::Failed {
                why,
                restored: true,
            },
            End::Failed(why, restored) => {
                let why = match &entry.undo {
                    Some(undo) => format!("{}; {why}", undo.why),
                    None => why,
                };
                Progress::Failed { why, restored }
            }
        };
        self.over(session, &name, progress, goes_on.as_deref());
    }

    /// Follows the agent into `new`, and writes down what it runs with: all of
    /// it before anything that was held reaches it.
    fn back(&self, session: &str, new: &str, entry: &Entry) -> Result<Progress, String> {
        if new != session {
            self.runtime
                .block_on(super::follow(&self.shared, session, new))?;
        }
        let gets = entry.gets.clone().unwrap_or_default();
        if let Some(launch) = &entry.launch {
            let store = crate::ui::launch_store(&self.shared).map_err(|e| e.to_string())?;
            store.rewrite(launch, |record| plan::write_down(record, &gets))?;
        }
        kept::update(&self.path, |kept| {
            let at = now_ms();
            kept.given.insert(session.to_owned(), Given { at, ..gets });
            Ok(())
        })?;
        Ok(match &entry.undo {
            Some(undo) => Progress::Failed {
                why: undo.why.clone(),
                restored: true,
            },
            None => Progress::Back {
                session_id: new.to_owned(),
                model_to_confirm: entry.change.wanted.model.is_some(),
            },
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
            _ => (true, String::new()),
        };
        let noted = kept::update(&self.path, |kept| {
            kept.progress(session, progress, now_ms());
            if let Some(entry) = kept.changes.get_mut(session) {
                entry.stage = Stage::Untouched;
                entry.plan = None;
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
        journal(&self.actions, name, ok, &said);
        // Its process was seen in the list: nothing has to wait for that.
        self.actions.release(session, false);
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

fn failed(why: &str, restored: bool) -> String {
    if restored {
        format!("not changed, it runs as before: {why}")
    } else {
        format!("NOT changed, and it does not run: {why}. Open it again with volee resume")
    }
}
