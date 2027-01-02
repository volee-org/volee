//! A fresh coordinator above the agents of a mission that grew (ADR 0084).
//!
//! A mission of one agent has no coordinator (ADR 0079, 5.11). When a second
//! agent comes and their works depend on each other, or a third one comes,
//! volee proposes one. **The daemon starts none** (ADR 0015): the client that
//! reads the yes, or the terminal the person or the lead above types in,
//! starts the session as it starts any agent. The daemon only writes:
//!
//! - [`grow`] turns the launch of the mission into the launch of its
//!   coordinator, to be proven by its hook as any launch (ADR 0059), and gives
//!   what volee knows of the mission for its brief. Nobody is stopped and
//!   nothing is moved: the agents, their launches, their actions, the branch
//!   of the mission and its worktree stay as they are (ADR 0050). Once the
//!   coordinator is seen, its agents are under it by the rule of every
//!   mission, and their next report goes to it (ADR 0030);
//! - [`back`] is the way back: the mission is again what it was;
//! - [`watch`] looks at each snapshot: it offers the advice on a fact, takes
//!   it back when the fact is gone, tells the agents once whom they report to,
//!   and puts back a mission whose coordinator never came.

mod handover;
pub(crate) mod place;
mod when;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::watch;
use volee_core::practice::{COORDINATOR_WORTH, Part, Place as Where, Subject, Verdict};
use volee_proto::act::Acted;
use volee_proto::grow::{BackParams, Fact, Grew, GrowParams, Grown};
use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::Step;
use volee_store::NewJournalEntry;

use crate::acts::{caller_of, now_ms};
use crate::asides::Aside;
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::missions::above;
use crate::missions::{
    Launches, STARTS_MS, asker, led, linked_coordinator, may_lead, preparations, record_of, whose,
};
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::{ONE, asides_file};
use crate::ui::LaunchStore;

/// The kind of its lines in the Journal.
const KIND: &str = "coordinator";
/// How often the missions are looked at when nothing changes.
const LOOK: Duration = Duration::from_secs(5);

fn date(at: i64) -> String {
    chrono::DateTime::from_timestamp_millis(at).map_or_else(
        || at.to_string(),
        |date| date.format("%Y-%m-%d %H:%M UTC").to_string(),
    )
}

/// The command that is the way back, for the Journal and the answers.
fn way_back(volee: &str, mission: &str) -> String {
    format!("{volee} mission coordinate {mission} --back")
}

/// What each agent of the mission was asked: the task of its launch and the
/// words of the action it does. One that is being started counts.
fn tasks_of(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    under_way: &dyn Fn(&LaunchRecord) -> bool,
    mission: &LaunchRecord,
) -> Vec<when::Task> {
    let name = mission.mission.as_deref().unwrap_or(&mission.name);
    let lives = |agent: &&UiAgent| agent.alive && agent.ended.is_none();
    let mut tasks = Vec::new();
    let of_it = |record: &&LaunchRecord| {
        record.kind == Place::Worker
            && record.mission.as_deref() == Some(name)
            && record.done_at.is_none()
            && record.left_by.is_none()
    };
    for record in launches.iter().filter(of_it) {
        let mut all = snapshot.agents.iter();
        let agent = all.find(|agent| agent.launch.as_deref() == Some(&record.id));
        // One a link put elsewhere since its launch is not of it any more.
        let elsewhere = agent.is_some_and(|agent| agent.mission.as_deref() != Some(name));
        let counts = match agent {
            Some(agent) => lives(&agent) && !elsewhere,
            None => under_way(record),
        };
        if !counts {
            continue;
        }
        let does = |a: &&volee_proto::work::Action| {
            a.state == Step::Doing && a.agent.as_deref() == Some(&record.id)
        };
        let action = mission
            .actions
            .iter()
            .filter(does)
            .max_by_key(|a| a.started_at);
        let asked = action.map(|a| a.words.clone().unwrap_or_else(|| a.goal.clone()));
        let task = record.task.clone().unwrap_or_default();
        tasks.push(when::Task {
            name: record.name.clone(),
            action: action.map(|a| a.id).or(record.action),
            words: format!("{task}\n{}", asked.unwrap_or_default()),
        });
    }
    // One the person linked to the mission by hand has no launch in it.
    let linked = snapshot.agents.iter().filter(|agent| {
        lives(agent)
            && agent.place == Place::Worker
            && agent.mission.as_deref() == Some(name)
            // One launched in it was counted above, or was released.
            && !launches.iter().any(|record| {
                record.mission.as_deref() == Some(name)
                    && agent.launch.as_deref() == Some(&record.id)
            })
    });
    tasks.extend(linked.map(|agent| when::Task {
        name: display_name(agent),
        action: agent.action,
        words: String::new(),
    }));
    tasks
}

/// The mission as [`when::may`] reads it.
fn now_of<'a>(
    store: &LaunchStore,
    snapshot: &'a Snapshot,
    record: &'a LaunchRecord,
    agents: usize,
    wanted: &'a str,
) -> when::Now<'a> {
    let name = record.mission.as_deref().unwrap_or(&record.name);
    let linked = linked_coordinator(&snapshot.agents, name).map(display_name);
    let has =
        |agent: &UiAgent| agent.alive && agent.ended.is_none() && display_name(agent) == wanted;
    when::Now {
        name,
        state: if store.is_closing(name) {
            when::State::Closing
        } else if record.grew.is_some() {
            when::State::Growing
        } else if record.no_session {
            when::State::Alone
        } else {
            when::State::Coordinated
        },
        linked,
        agents,
        wanted,
        taken: snapshot.agents.iter().any(has),
    }
}

/// The last report of each agent, from the file of the reports.
fn last_reports(shared: &Shared) -> Vec<handover::Last> {
    let file = shared.services.get().and_then(|s| s.reports_file.clone());
    let Some(file) = file.filter(|file| file.exists()) else {
        return Vec::new();
    };
    let reports = crate::reports::read(&file).reports;
    let of = |report: &crate::reports::Report| handover::Last {
        child: report.child.clone(),
        at: report.created_at,
        summary: report.summary.clone(),
    };
    reports.iter().map(of).collect()
}

/// Who is above the mission `record`, by name: the lead that asked for it.
fn above(snapshot: &Snapshot, record: &LaunchRecord) -> Option<String> {
    let parent = record.parent.as_deref()?;
    let mut all = snapshot.agents.iter();
    all.find(|agent| agent.session_id == parent)
        .map(display_name)
}

fn journal(shared: &Shared, mission: &str, ok: bool, automatic: bool, message: &str) {
    let actions = shared.services.get().and_then(|s| s.actions.clone());
    if let Some(actions) = actions {
        actions.note(&NewJournalEntry {
            at: now_ms(),
            repo: "",
            branch: mission,
            tip: "",
            kind: KIND,
            ok,
            automatic,
            message,
        });
    }
}

fn tell(shared: &Shared, session: &str, mission: &str, text: String) {
    if let Some(path) = asides_file(shared) {
        let aside = Aside {
            session: session.to_owned(),
            text,
            at: now_ms(),
            // Given one and taken back before it read either: the last word only.
            about: Some(format!("coordinator of {mission}")),
        };
        crate::asides::put(&path, aside);
    }
}

/// What "volee looks after it" says of this mission: whether the client that
/// launched an agent into it starts the coordinator in the same go.
fn by_setting(
    shared: &Shared,
    projects: &place::Projects,
    name: &str,
    fact: Option<&Fact>,
) -> Result<(), No> {
    // The setting does not ask for it here: nothing to tell who launched.
    let quiet = |why: String| No { why, quiet: true };
    let Some(fact) = fact else {
        return Err(quiet(format!(
            "nothing says that the works of the mission {name} depend on each other: no \
             coordinator is started"
        )));
    };
    let Some(practice) = volee_core::practice::find(COORDINATOR_WORTH) else {
        return Err(quiet("this volee knows no such practice".to_owned()));
    };
    match stance_of(shared, practice, projects, name).verdict {
        // The person asked for it, and this version does not do it: that is said.
        Verdict::Do if volee_proto::grow::ONLY_ON_A_YES => Err(No {
            why: format!(
                "{}: {}. It is proposed, and a yes starts it",
                fact.says(),
                volee_proto::grow::WHY_ONLY_ON_A_YES
            ),
            quiet: false,
        }),
        Verdict::Do => Ok(()),
        Verdict::Propose => Err(quiet(format!(
            "{}: a coordinator above them is proposed to the person, and none is started here",
            fact.says()
        ))),
        Verdict::Nothing => Err(quiet(
            "the person's setting says nothing is proposed here".to_owned(),
        )),
    }
}

/// What the person's setting says of a coordinator above the mission `name`,
/// asked in its projects: several, the most careful holds; not all known, volee
/// never looks after it by itself (ADR 0079).
fn stance_of(
    shared: &Shared,
    practice: &volee_core::practice::Practice,
    projects: &place::Projects,
    name: &str,
) -> volee_core::practice::Stance {
    let place = Where {
        project: projects.project(),
        mission: Some(name),
    };
    let subject = Subject::Mission(name.to_owned());
    shared
        .practice
        .stance(practice, Part::Advice, &place, Some(&subject))
}

/// Why a mission gets no coordinator. `quiet`: it was asked by the setting, and
/// the setting does not ask for it here, which is nothing to tell who launched.
struct No {
    why: String,
    quiet: bool,
}

impl From<String> for No {
    fn from(why: String) -> Self {
        Self { why, quiet: false }
    }
}

fn grown(done: Result<(String, String), No>) -> Grown {
    match done {
        Ok((message, handover)) => Grown {
            ok: true,
            message,
            handover,
            quiet: false,
        },
        Err(no) => Grown {
            ok: false,
            message: no.why,
            handover: String::new(),
            quiet: no.quiet,
        },
    }
}

/// `mission.grow`: the mission has a coordinator from now on, which the
/// caller starts right after. Refused, with nothing changed, for anybody but
/// the person and the lead above the mission.
pub(crate) async fn grow(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: GrowParams,
) -> Result<Grown, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, params.by.clone()).await;
    let store = crate::ui::launch_store(shared)?;
    let shared = Arc::clone(shared);
    blocking(move || grown(begin(&shared, &store, &snapshot, &caller, &params))).await
}

fn begin(
    shared: &Arc<Shared>,
    store: &LaunchStore,
    snapshot: &Snapshot,
    caller: &Caller,
    params: &GrowParams,
) -> Result<(String, String), No> {
    // One at a time, and never while a place is given in the mission.
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    // Read again under the lock: who works in it, who was linked and what
    // names are taken are those of now, not of before the wait for it.
    let fresh = shared.ui.get().and_then(|ui| ui.with_roles());
    let snapshot = fresh.as_deref().unwrap_or(snapshot);
    let launches = store.open()?;
    let record = record_of(&launches, &params.mission)
        .ok_or_else(|| format!("no open mission is called {}", params.mission))?;
    let name = record
        .mission
        .clone()
        .unwrap_or_else(|| record.name.clone());
    may_lead(
        snapshot,
        caller,
        &led(record, snapshot),
        true,
        "starts a coordinator above the agents of a mission",
    )?;
    volee_proto::work::check_name(&params.name)?;
    if *caller != Caller::Person {
        let projects = place::projects(record, snapshot);
        let effort = params.options.windows(2).find(|two| two[0] == "--effort");
        let named = (params.model.as_deref(), effort.map(|two| two[1].as_str()));
        above::of_coordinator(&shared.practice.table(), &projects, &name, named)?;
    }
    let preparations = preparations(shared);
    let all = Launches {
        store,
        snapshot,
        preparations: &preparations,
    };
    let under_way = |launch: &LaunchRecord| matches!(all.why(launch), Ok(Some(_)));
    let tasks = tasks_of(snapshot, &launches, &under_way, record);
    when::may(&now_of(store, snapshot, record, tasks.len(), &params.name))?;
    let fact = when::fact(&name, &tasks);
    if params.by_setting {
        by_setting(
            shared,
            &place::projects(record, snapshot),
            &name,
            fact.as_ref(),
        )?;
    }
    let by = asker(snapshot, caller);
    let volee = crate::reports::program();
    let journal_lines = shared.services.get().and_then(|s| s.actions.clone());
    let journal_lines = journal_lines.map_or_else(Vec::new, |actions| actions.journal(200));
    let named = handover::Named {
        volee: &volee,
        coordinator: &params.name,
        when: &date,
        now: now_ms(),
        under_way: &under_way,
    };
    let text = handover::text(
        snapshot,
        record,
        &launches,
        &last_reports(shared),
        &journal_lines,
        above(snapshot, record).as_deref(),
        &named,
    );
    let now = now_ms();
    let who = whose(&by);
    let written = store.with(|store| {
        crate::launches::rewrite(store, &record.id, |record| turn(record, params, &who, now))
    })?;
    if !written {
        return Err(format!("the mission {name} was closed meanwhile").into());
    }
    let agents: Vec<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
    let read = fact.map_or_else(String::new, |fact| format!(" ({})", fact.says()));
    let how = if params.by_setting {
        "by itself, as you set it".to_owned()
    } else {
        format!("asked by {who}")
    };
    let message = format!(
        "the mission {name} gets a fresh coordinator, {}, above {}{read}: {how}. Nobody \
         was stopped, and its branch did not move. To go back: {}",
        params.name,
        agents.join(", "),
        way_back(&volee, &name)
    );
    journal(shared, &name, true, params.by_setting, &message);
    // The advice stays until its coordinator is seen: a start that fails gives
    // it back as it was.
    crate::ui::launches_changed(shared);
    Ok((message, text))
}

/// Turns the launch of a mission nobody coordinates into the launch of its
/// coordinator, to be proven as any launch, and keeps what the way back gives
/// again.
fn turn(record: &mut LaunchRecord, params: &GrowParams, by: &str, now: i64) {
    let grew = Grew {
        at: now,
        by: by.to_owned(),
        name_before: record.name.clone(),
        before: Some(Box::new(volee_proto::grow::Before {
            cwd: record.cwd.clone(),
            said: record.said.clone(),
            options: record.options.clone(),
            model: record.model.clone(),
            in_worktree: record.in_worktree,
            starts_at: record.starts_at,
        })),
        told_to: Vec::new(),
    };
    record.no_session = false;
    (record.session_id, record.short_id, record.said) = (None, None, None);
    record.name.clone_from(&params.name);
    record.options.clone_from(&params.options);
    record.model.clone_from(&params.model);
    record.cwd.clone_from(&params.cwd);
    record.in_worktree = Some(false);
    record.starts_at = Some(now);
    record.grew = Some(grew);
}

/// The launch of `record` as it was before it was given a coordinator.
fn put_back(record: &mut LaunchRecord) {
    let Some(grew) = record.grew.take() else {
        return;
    };
    record.no_session = true;
    record.session_id = Some(record.id.clone());
    record.short_id = None;
    if !grew.name_before.is_empty() {
        record.name = grew.name_before;
    }
    let before = grew.before.map(|before| *before).unwrap_or_default();
    if before.cwd.as_os_str().is_empty() {
        // Written by a volee that kept the name only: where it is stays.
    } else {
        record.cwd = before.cwd;
    }
    record.said = before.said;
    record.options = before.options;
    record.model = before.model;
    record.in_worktree = before.in_worktree;
    record.starts_at = before.starts_at;
}

/// `mission.grow_back`: the mission is again under whoever asked for it.
pub(crate) async fn back(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: BackParams,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, params.by.clone()).await;
    let store = crate::ui::launch_store(shared)?;
    let shared = Arc::clone(shared);
    blocking(move || {
        let done = undo(&shared, &store, &snapshot, Some(&caller), &params);
        match done {
            Ok(message) => Acted { ok: true, message },
            Err(message) => Acted { ok: false, message },
        }
    })
    .await
}

/// Puts the mission back, for `caller`; for volee itself with none, when the
/// coordinator never came.
fn undo(
    shared: &Arc<Shared>,
    store: &LaunchStore,
    snapshot: &Snapshot,
    caller: Option<&Caller>,
    params: &BackParams,
) -> Result<String, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    let record = record_of(&launches, &params.mission)
        .ok_or_else(|| format!("no open mission is called {}", params.mission))?;
    let name = record
        .mission
        .clone()
        .unwrap_or_else(|| record.name.clone());
    if record.grew.is_none() {
        return Err(format!(
            "the mission {name} was given no coordinator since it was opened: there is nothing \
             to go back to"
        ));
    }
    let by = match caller {
        Some(caller) => {
            // As it was asked for: above its coordinator, never that one itself.
            may_lead(
                snapshot,
                caller,
                record,
                true,
                "takes the coordinator of a mission back",
            )?;
            whose(&asker(snapshot, caller))
        }
        None => "volee".to_owned(),
    };
    if store.is_closing(&name) {
        return Err(format!("the mission {name} is being closed"));
    }
    let coordinator = record.as_said().session_id;
    // "It did not start" is the word of a caller: once a session is proven or
    // seen, it is a way back like any other, and everybody is told.
    let came = seen(snapshot, record).is_some() || !record.is_unproven();
    let failed = params.failed.as_ref().filter(|_| !came);
    let was = record.name.clone();
    let id = record.id.clone();
    let written = store.with(|store| crate::launches::rewrite(store, &id, put_back))?;
    if !written {
        return Err(format!("the mission {name} was closed meanwhile"));
    }
    let above = above(snapshot, record);
    let to = above.map_or_else(
        || "the person".to_owned(),
        |lead| format!("the lead \"{lead}\""),
    );
    let message = if let Some(why) = failed {
        format!(
            "the coordinator {was} of the mission {name} did not start ({why}): the mission is \
             as it was, under {to}, and nobody was stopped"
        )
    } else {
        for agent in handover::agents_of(snapshot, &name) {
            let text = format!(
                "the mission \"{name}\" has no coordinator any more: {by} took \"{was}\" back. \
                 volee reports the end of your turns to {to} again, and a technical question \
                 goes there. Nothing changes for the work in progress, your branch and your \
                 action."
            );
            tell(shared, &agent.session_id, &name, text);
        }
        if let Some(session) = &coordinator {
            let text = format!(
                "{by} took the coordination of the mission \"{name}\" back: you coordinate \
                 nothing any more, and its agents report to {to} again. Launch nobody, change \
                 nothing, write to nobody, and end your turn. volee stops nobody: the person \
                 ends this session."
            );
            tell(shared, session, &name, text);
        }
        format!(
            "the mission {name} is again under {to}: {by} took its coordinator {was} back. Its \
             agents are told once, at their next step, and none was stopped; {was} is told that \
             it coordinates nothing any more, and stays until the person ends it"
        )
    };
    journal(shared, &name, failed.is_none(), caller.is_none(), &message);
    crate::ui::launches_changed(shared);
    Ok(message)
}

/// The coordinator of the mission `record` makes, once its session is seen.
fn seen<'a>(snapshot: &'a Snapshot, record: &LaunchRecord) -> Option<&'a UiAgent> {
    let mut agents = snapshot.agents.iter();
    agents.find(|agent| {
        agent.launch.as_deref() == Some(&record.id)
            && agent.place == Place::Mission
            && agent.alive
            && agent.ended.is_none()
    })
}

/// The agents of the mission `record` makes that are still to be told whom
/// they report to: those that live in it, were not told, and were not launched
/// under `coordinator`, whose brief says it already.
fn to_tell<'a>(
    snapshot: &'a Snapshot,
    launches: &[LaunchRecord],
    record: &LaunchRecord,
    grew: &Grew,
    coordinator: &str,
) -> Vec<&'a UiAgent> {
    let name = record.mission.as_deref().unwrap_or(&record.name);
    let under_it = |agent: &UiAgent| {
        let launch = agent.launch.as_deref();
        let launch = launch.and_then(|id| launches.iter().find(|one| one.id == id));
        launch.is_some_and(|launch| launch.parent.as_deref() == Some(coordinator))
    };
    let agents = handover::agents_of(snapshot, name).into_iter();
    agents
        .filter(|agent| agent.alive && agent.ended.is_none())
        .filter(|agent| !grew.told_to.contains(&agent.session_id) && !under_it(agent))
        .collect()
}

/// The advice of a coordinator above the agents of the mission `record`
/// makes, on `fact`. `yes` is what the daemon does of a yes.
fn advice_of(
    snapshot: &Snapshot,
    record: &LaunchRecord,
    tasks: &[when::Task],
    fact: &Fact,
    yes: crate::practice::Act,
) -> crate::practice::Offer {
    let name = record
        .mission
        .clone()
        .unwrap_or_else(|| record.name.clone());
    let card = snapshot.missions.iter().find(|card| card.name == name);
    let about = card.map_or_else(|| name.clone(), |card| card.called().to_owned());
    let agents: Vec<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
    let projects = place::projects(record, snapshot);
    let always = projects.always(&name);
    crate::practice::Offer {
        practice: COORDINATOR_WORTH,
        part: Part::Advice,
        subject: Subject::Mission(name.clone()),
        about,
        event: format!("grows:{}:{}", record.id, fact.key()),
        agent: None,
        // Filed under its one sure project; judged again in all of them, as
        // the round asked, so that it shows where they all say propose.
        project: projects.one().map(str::to_owned),
        mission: Some(name),
        projects: Some((projects.names.clone(), projects.sure)),
        seen: format!("{} agents and no coordinator: {}", tasks.len(), fact.says()),
        why: format!(
            "a fresh coordinator above {} says who touches what and reads their reports. \
             It adds about a third to what two workers cost, a quarter from three, by what was \
             measured on few missions. Nobody is stopped, and one command goes back",
            agents.join(" and ")
        ),
        cost: 0,
        yes: Some(("start a fresh coordinator above them".to_owned(), yes)),
        always,
    }
}

/// The look at the missions.
struct Service {
    shared: Arc<Shared>,
    /// The missions an advice is offered for, to take it back once.
    offered: Mutex<HashSet<String>>,
}

/// Looks at the missions until `stop`.
pub(crate) async fn watch(shared: Arc<Shared>, mut stop: watch::Receiver<bool>) {
    let Some(ui) = shared.ui.get().cloned() else {
        return;
    };
    let mut snapshots = ui.snapshots();
    let service = Arc::new(Service {
        shared,
        offered: Mutex::default(),
    });
    loop {
        let round = Arc::clone(&service);
        if let Err(error) = blocking(move || round.round()).await {
            tracing::warn!(%error, "a look at the missions that grow failed");
        }
        tokio::select! {
            changed = snapshots.changed() => if changed.is_err() { return },
            () = tokio::time::sleep(LOOK) => {}
            _ = stop.changed() => return,
        }
        // Snapshots come in bursts: one look serves them all.
        tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(500)) => {}
            _ = stop.changed() => return,
        }
    }
}

impl Service {
    fn round(&self) {
        let snapshot = self.shared.ui.get().and_then(|ui| ui.with_roles());
        // Before the first listing, nobody knows who runs.
        let Some(snapshot) = snapshot.filter(|snapshot| snapshot.updated_at.is_some()) else {
            return;
        };
        let Ok(store) = crate::ui::launch_store(&self.shared) else {
            return;
        };
        let Ok(launches) = store.open() else {
            return;
        };
        let preparations = preparations(&self.shared);
        let all = Launches {
            store: &store,
            snapshot: &snapshot,
            preparations: &preparations,
        };
        let missions = launches
            .iter()
            .filter(|record| record.kind == Place::Mission && record.mission.is_some());
        for record in missions {
            let name = record.mission.as_deref().unwrap_or(&record.name);
            if let Some(grew) = &record.grew {
                // Awaited, its advice stays: the client that started it answers
                // it, and a start that fails gives it back as it was.
                if seen(&snapshot, record).is_some() {
                    self.withdraw(name);
                }
                self.follow(&store, &snapshot, &all, &launches, record, grew);
                continue;
            }
            let under_way = |launch: &LaunchRecord| matches!(all.why(launch), Ok(Some(_)));
            let tasks = tasks_of(&snapshot, &launches, &under_way, record);
            let now = now_of(&store, &snapshot, record, tasks.len(), "");
            let fact = when::may(&now).ok().and_then(|()| when::fact(name, &tasks));
            // What the board cannot ask for several projects is asked here: where
            // the setting says nothing is proposed, nothing is offered.
            let silent = volee_core::practice::find(COORDINATOR_WORTH).is_none_or(|practice| {
                let projects = place::projects(record, &snapshot);
                stance_of(&self.shared, practice, &projects, name).verdict == Verdict::Nothing
            });
            match fact.filter(|_| !silent) {
                Some(fact) => self.offer(&snapshot, record, &tasks, &fact),
                None => self.withdraw(name),
            }
        }
    }

    fn withdraw(&self, mission: &str) {
        let mut offered = self.offered.lock().unwrap_or_else(PoisonError::into_inner);
        if offered.remove(mission) {
            let subject = Subject::Mission(mission.to_owned());
            self.shared.practice.withdraw(COORDINATOR_WORTH, &subject);
        }
    }

    fn offer(&self, snapshot: &Snapshot, record: &LaunchRecord, tasks: &[when::Task], fact: &Fact) {
        // The daemon starts no agent (ADR 0015): the client that reads the yes
        // starts it, then answers. This only says whether it did, so that the
        // Journal never says of a coordinator that it starts when none did.
        let (shared, mission) = (Arc::clone(&self.shared), record.mission.clone());
        let mission = mission.unwrap_or_else(|| record.name.clone());
        let yes: crate::practice::Act = Arc::new(move || {
            let volee = crate::reports::program();
            let store = crate::ui::launch_store(&shared).map_err(|error| error.to_string())?;
            let launches = store.open()?;
            let grew = record_of(&launches, &mission).and_then(|record| record.grew.as_ref());
            match grew {
                Some(_) => Ok(format!(
                    "a fresh coordinator is started above its agents, and nobody was stopped. \
                     To go back: {}",
                    way_back(&volee, &mission)
                )),
                None => Err(format!(
                    "no coordinator was started: volee's daemon starts no agent, the interface \
                     that reads the yes does. From a terminal: {volee} mission coordinate \
                     {mission}"
                )),
            }
        });
        let offer = advice_of(snapshot, record, tasks, fact, yes);
        let name = offer.mission.clone().unwrap_or_default();
        self.shared.practice.offer(offer);
        let mut offered = self.offered.lock().unwrap_or_else(PoisonError::into_inner);
        offered.insert(name);
    }

    /// A mission that was given a coordinator: each of its agents is told once
    /// it is seen, and it is put back when nobody came.
    fn follow(
        &self,
        store: &LaunchStore,
        snapshot: &Snapshot,
        all: &Launches<'_>,
        launches: &[LaunchRecord],
        record: &LaunchRecord,
        grew: &Grew,
    ) {
        let name = record.mission.as_deref().unwrap_or(&record.name);
        if let Some(coordinator) = seen(snapshot, record) {
            let called = display_name(coordinator);
            let agents = to_tell(snapshot, launches, record, grew, &coordinator.session_id);
            let mut told = Vec::new();
            for agent in agents {
                let text = format!(
                    "the mission \"{name}\" has a coordinator now, \"{called}\": {} started it \
                     above you. From now on volee reports the end of your turns to it, and a \
                     technical question goes to it by message (SendMessage). What only the \
                     person can decide is still asked with the question tool. Nothing changes \
                     for the work in progress, your branch and your action.",
                    grew.by
                );
                // The line first, then the mark: a daemon that stops in between
                // says it again, where the other order would say it to nobody. One
                // that was not read yet is replaced, not doubled.
                tell(&self.shared, &agent.session_id, name, text);
                let session = agent.session_id.clone();
                let marked = store.with(|store| {
                    crate::launches::rewrite(store, &record.id, |record| {
                        if let Some(grew) = &mut record.grew
                            && !grew.told_to.contains(&session)
                        {
                            grew.told_to.push(session.clone());
                        }
                    })
                });
                if matches!(marked, Ok(true)) {
                    told.push(display_name(agent));
                }
            }
            if !told.is_empty() {
                let message = format!(
                    "{called} coordinates the mission {name}: {} told once, at the next step, \
                     to report to it. Nobody was woken",
                    told.join(", ")
                );
                journal(&self.shared, name, true, true, &message);
            }
            return;
        }
        // Nobody came: a client that died between the two, or a start that
        // failed without a word. While a program of it may run, nothing is said.
        let late = now_ms() - grew.at > STARTS_MS;
        if late && record.is_unproven() && matches!(all.why(record), Ok(None)) {
            let params = BackParams {
                mission: name.to_owned(),
                failed: Some("nobody came within two minutes".to_owned()),
                by: None,
            };
            if let Err(why) = undo(&self.shared, store, snapshot, None, &params) {
                tracing::warn!(
                    why,
                    "a mission whose coordinator never came is not put back"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use volee_core::practice::Scope;
    use volee_core::state::AgentState;

    use super::*;

    fn worker(id: &str, mission: &str, task: &str) -> LaunchRecord {
        LaunchRecord {
            id: id.to_owned(),
            kind: Place::Worker,
            name: id.to_owned(),
            mission: Some(mission.to_owned()),
            session_id: Some(format!("s-{id}")),
            task: Some(task.to_owned()),
            ..LaunchRecord::default()
        }
    }

    fn agent(id: &str, mission: &str) -> UiAgent {
        UiAgent {
            session_id: format!("s-{id}"),
            name: Some(id.to_owned()),
            place: Place::Worker,
            mission: Some(mission.to_owned()),
            launch: Some(id.to_owned()),
            alive: true,
            state: Some(AgentState::Working),
            ..UiAgent::default()
        }
    }

    fn mission() -> LaunchRecord {
        crate::missions::new("m".to_owned(), "refunds", "Refunds", "/code".as_ref(), None)
    }

    #[test]
    fn only_the_agents_that_live_or_come_are_counted() {
        let launches = [
            mission(),
            worker("cart", "refunds", "Change src/cart.rs"),
            worker("totals", "refunds", "Read src/cart.rs"),
            worker("gone", "refunds", "Change src/cart.rs"),
            worker("coming", "refunds", "x"),
            worker("other", "elsewhere", "Change src/cart.rs"),
            LaunchRecord {
                done_at: Some(1),
                ..worker("released", "refunds", "x")
            },
        ];
        let mut gone = agent("gone", "refunds");
        gone.alive = false;
        let snapshot = Snapshot {
            agents: vec![
                agent("cart", "refunds"),
                agent("totals", "refunds"),
                gone,
                agent("other", "elsewhere"),
                agent("released", "refunds"),
            ],
            ..Snapshot::default()
        };
        let under_way = |launch: &LaunchRecord| launch.id == "coming";
        let tasks = tasks_of(&snapshot, &launches, &under_way, &launches[0]);
        let names: Vec<&str> = tasks.iter().map(|task| task.name.as_str()).collect();
        assert_eq!(names, ["cart", "totals", "coming"]);
        assert!(matches!(
            when::fact("refunds", &tasks),
            Some(Fact::Path { .. })
        ));
    }

    #[test]
    fn the_words_of_the_action_an_agent_does_count_too() {
        let mut record = mission();
        let asked = volee_proto::work::Asker::default();
        let id = crate::missions::add(
            &mut record,
            "Go on with it\nin src/totals.rs",
            volee_proto::work::Origin::Asked,
            asked,
            1,
        );
        record.actions[0].state = Step::Doing;
        record.actions[0].agent = Some("totals".to_owned());
        let launches = [
            record,
            worker("cart", "refunds", "Change src/totals.rs"),
            worker("totals", "refunds", "Something else"),
        ];
        let snapshot = Snapshot {
            agents: vec![agent("cart", "refunds"), agent("totals", "refunds")],
            ..Snapshot::default()
        };
        let tasks = tasks_of(&snapshot, &launches, &|_| false, &launches[0]);
        assert_eq!(tasks[1].action, Some(id));
        assert!(matches!(
            when::fact("refunds", &tasks),
            Some(Fact::Path { .. })
        ));
    }

    #[test]
    fn the_way_back_leaves_the_mission_as_it_was_opened() {
        let mut opened = mission();
        // What a mission may hold of its own before it grows.
        opened.said = Some(volee_proto::records::SaidSession {
            session_id: Some("somebody".to_owned()),
            short_id: None,
        });
        opened.options = vec!["--add-dir=/code/site".to_owned()];
        opened.model = Some("haiku".to_owned());
        opened.in_worktree = Some(true);
        opened.starts_at = Some(3);
        let mut record = opened.clone();
        let params = GrowParams {
            mission: "refunds".to_owned(),
            name: "refunds-coordinator".to_owned(),
            options: vec!["--name".to_owned(), "refunds-coordinator".to_owned()],
            model: Some("opus".to_owned()),
            // Not where the mission was opened.
            cwd: "/code/elsewhere".into(),
            ..GrowParams::default()
        };
        turn(&mut record, &params, "the person", 7);
        assert!(!record.no_session && record.is_unproven());
        assert_eq!(record.name, "refunds-coordinator");
        assert_eq!(record.cwd, std::path::PathBuf::from("/code/elsewhere"));
        // Its session came, and the daemon wrote what it does of a launch.
        record.short_id = Some("0a1b2c3d".to_owned());
        record.session_id = Some("0a1b2c3d-coordinator".to_owned());
        put_back(&mut record);
        assert_eq!(record, opened);
    }

    fn nothing() -> crate::practice::Act {
        Arc::new(|| Ok(String::new()))
    }

    fn in_project(id: &str, repo: &str) -> UiAgent {
        UiAgent {
            repo: Some(repo.to_owned()),
            ..agent(id, "refunds")
        }
    }

    /// ADR 0079: the advice is asked in the project of the mission, and "always"
    /// is never for everything.
    #[test]
    fn the_advice_is_asked_in_the_project_of_the_mission_and_always_is_never_for_all() {
        let record = mission();
        let tasks = [when::Task::default(), when::Task::default()];
        let fact = Fact::Many { agents: 3 };
        let one = Snapshot {
            agents: vec![in_project("cart", "shop"), in_project("totals", "shop")],
            ..Snapshot::default()
        };
        let offer = advice_of(&one, &record, &tasks, &fact, nothing());
        assert_eq!(offer.project.as_deref(), Some("shop"));
        assert_eq!(offer.always, Scope::Project("shop".to_owned()));
        let two = Snapshot {
            agents: vec![in_project("cart", "shop"), in_project("totals", "site")],
            ..Snapshot::default()
        };
        let offer = advice_of(&two, &record, &tasks, &fact, nothing());
        assert_eq!(offer.project, None);
        // Judged again as it was made: in both projects, all known.
        let both = vec!["shop".to_owned(), "site".to_owned()];
        assert_eq!(offer.projects, Some((both, true)));
        assert_eq!(offer.mission.as_deref(), Some("refunds"));
        assert_eq!(offer.always, Scope::Mission("refunds".to_owned()));
        let unknown = Snapshot {
            agents: vec![agent("cart", "refunds")],
            ..Snapshot::default()
        };
        let offer = advice_of(&unknown, &record, &tasks, &fact, nothing());
        assert_eq!(offer.always, Scope::Mission("refunds".to_owned()));
    }
}
