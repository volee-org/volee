//! `mission.split` (ADR 0093, section 6): an action leaves the mission it was put in,
//! for one of its own or for another that is open.
//!
//! Git is only read, but for the branch a mission gets when it has none. What moves is
//! written as one fact ([`crate::ui::LaunchStore::change_together`]): a daemon that dies leaves the
//! action in one mission or in the other, never in none and never in both. The person
//! said what the subject is, so the rule of ADR 0093 is not asked again.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use volee_git::left::{Made, made};
use volee_git::{Git as _, GitCli, GitError};
use volee_mux::programs::ReadMachine;
use volee_proto::hand::Handed;
use volee_proto::paths::command_name;
use volee_proto::records::{LaunchRecord, LaunchedFor, MissionTree, Seat};
use volee_proto::split::SplitParams;
use volee_proto::ui::Place;
use volee_proto::work::{Action, Answer, Origin, Step, name_from, one_line};

use super::acts::{self, Did, Here};
use super::{
    add, closed_list, led, letter_key, may_lead, new, next, number, opened_by, record_of, version,
};
use crate::error::DaemonError;
use crate::hand::{self, when};
use crate::server::Shared;

/// What it is, for a refusal.
const SPLITS: &str = "takes an action out of it, or puts one in from another mission";

/// How many commits are listed one by one.
const LISTED: usize = 40;

/// What the split needs besides what it reads.
struct With<'a> {
    config: &'a volee_config::Config,
    machine: ReadMachine,
    git: GitCli,
}

/// What an action did by now, which says how it leaves.
enum Stands<'a> {
    /// Nobody has it: it goes.
    Waits,
    /// Its agent has a folder of its own, and the mission got nothing of it: both go.
    Apart(Box<Apart<'a>>),
    /// What was done for it is among the work of the mission.
    Mixed {
        /// The branch that has it.
        branch: Option<String>,
        /// The commits made since it started, the oldest first.
        commits: Vec<Made>,
    },
}

/// An agent that leaves with its action.
struct Apart<'a> {
    launch: &'a LaunchRecord,
    seat: &'a Seat,
    /// The branch of the mission it leaves.
    tree: &'a MissionTree,
    tip: String,
    /// The commits it made that no mission has.
    held: Vec<Made>,
    /// How many commits of that mission are under them, which its base lacks.
    under: usize,
    /// The action is all its mission is, and the agent works in its worktree.
    whole: bool,
}

/// What is said beside the answer: a line of the Journal for the mission that is left.
type Left = Arc<Mutex<Option<(String, String)>>>;

/// `mission.split`.
pub(crate) async fn split(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: SplitParams,
) -> Result<Answer, DaemonError> {
    let (config, machine) = (shared.settings.clone(), shared.programs);
    let left = Left::default();
    let said = Arc::clone(&left);
    let by = params.by.clone();
    let answer = acts::alone(shared, peer, by, move |here| {
        let with = With {
            config: &config,
            machine,
            git: GitCli::new(),
        };
        one(here, &with, &params, &said)
    })
    .await?;
    let left = left.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some((mission, text)) = left.filter(|_| answer.ok) {
        acts::noted(shared, &mission, &text, &volee_proto::work::Asker::person());
        // An agent that moved reads once what it is now. When the daemon dies here, the
        // next look at what was handed over tells it.
        let (shared, store) = (Arc::clone(shared), crate::ui::launch_store(shared)?);
        crate::support::blocking(move || {
            let _one = crate::trees::ONE
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            hand::finish(&shared, &store);
        })
        .await?;
    }
    Ok(answer)
}

fn name_of(mission: &LaunchRecord) -> &str {
    mission.mission.as_deref().unwrap_or(&mission.name)
}

fn command(mission: &str, id: u32, into: Option<&str>) -> String {
    let into = into.map_or_else(String::new, |into| format!(" --into {into}"));
    format!("{} mission split {mission}/{id}{into}", command_name())
}

/// What undoes a join, for the Journal and for who may ask it.
pub(super) fn out_of(mission: &str, id: u32) -> String {
    let line = command(mission, id, None);
    format!("Not the same subject? Until it is done: `{line}`")
}

/// What joins the mission that `record` opens to one of `others`, for the Journal.
/// `None` for a mission with a coordinator: it opens with no action of its own.
pub(super) fn into_one(record: &LaunchRecord, others: &[&str]) -> Option<String> {
    let (first, more) = others.split_first()?;
    if record.kind != Place::Worker {
        return None;
    }
    let line = command(name_of(record), 1, Some(first));
    let or = if more.is_empty() {
        String::new()
    } else {
        format!(" (or {})", more.join(", "))
    };
    Some(format!("The same subject? Until it is done: `{line}`{or}"))
}

fn count(commits: usize) -> String {
    format!("{commits} commit{}", if commits == 1 { "" } else { "s" })
}

fn one(here: &Here<'_>, with: &With<'_>, params: &SplitParams, left: &Left) -> Result<Did, String> {
    let (name, id) = (params.mission.as_str(), params.id);
    let source = acts::open(here, name)?;
    // Who asks is judged before anything is said of the mission.
    let may = |mission| {
        let led = led(mission, here.snapshot);
        may_lead(here.snapshot, here.caller, &led, true, SPLITS)
    };
    may(source)?;
    let target = match &params.into {
        Some(into) => {
            let target = acts::open(here, into)?;
            may(target)?;
            Some(target)
        }
        None => None,
    };
    let action = source.actions.iter().find(|action| action.id == id);
    let action = action.ok_or_else(|| {
        format!(
            "the mission {name} has no action {id}: it was dropped, or left for another mission. \
             The Journal says which"
        )
    })?;
    may_leave(here, source, action, target)?;
    let stands = stands(here, with, source, action, target)?;
    let did = match &stands {
        Stands::Waits => waits(here, with, source, action, target)?,
        Stands::Apart(apart) => goes_along(here, with, (source, action), apart, target)?,
        Stands::Mixed { branch, commits } => {
            let branch = branch.as_deref();
            stays(here, with, (source, action), (branch, commits), target)?
        }
    };
    let text = did.answer.action.as_ref().map(|to| {
        let by = if here.by.is_person() {
            String::new()
        } else {
            format!(" (by {})", here.by.spoken())
        };
        let (to, goal) = (format!("{}/{}", to.mission, to.id), &action.goal);
        let what = match &stands {
            Stands::Waits => format!("went to {to}"),
            Stands::Apart(apart) => format!("went to {to} with {}", apart.launch.name),
            Stands::Mixed { .. } => format!("was split off to {to}, and its work stays here"),
        };
        format!("{name}: action {id} {what}. {goal}{by}")
    });
    *left.lock().unwrap_or_else(PoisonError::into_inner) = text.map(|text| (name.to_owned(), text));
    Ok(did)
}

/// Why `action` does not leave `source`, whatever it did.
fn may_leave(
    here: &Here<'_>,
    source: &LaunchRecord,
    action: &Action,
    target: Option<&LaunchRecord>,
) -> Result<(), String> {
    let (name, id) = (name_of(source), action.id);
    if action.release {
        return Err(format!(
            "action {id} is the release of this version: it stays in {name}"
        ));
    }
    if action.state == Step::Done {
        return Err(format!(
            "action {id} is done: what was done stays in {name}, with its commits. Ask for what is \
             left of it where it belongs: {} mission ask <mission> \"<what is left>\"",
            command_name()
        ));
    }
    if let Some(why) = closed_list(source) {
        return Err(why.to_owned());
    }
    if let Some(there) = (action.split.as_deref()).filter(|n| record_of(here.launches, n).is_some())
    {
        return Err(format!(
            "action {id} was split off into {there} already: its work stays here, and an action \
             there says what to bring over"
        ));
    }
    let Some(target) = target else {
        let others = source.actions.iter().filter(|a| a.id != id && !a.release);
        if others.count() == 0 && source.version.is_none() {
            return Err(format!(
                "action {id} is all there is in {name}: it has a mission of its own already. To put \
                 it in another one: {}",
                command(name, id, Some("<mission>"))
            ));
        }
        return Ok(());
    };
    if target.id == source.id {
        return Err(format!("action {id} is in {name} already"));
    }
    if let Some(why) = closed_list(target) {
        return Err(why.to_owned());
    }
    Ok(())
}

fn said(error: &GitError) -> String {
    format!("nothing was changed: {error}")
}

/// The repositories of a mission: its main checkouts.
fn repos_of(git: &GitCli, mission: &LaunchRecord) -> Vec<PathBuf> {
    let mut repos: Vec<PathBuf> = (mission.trees.iter().flatten())
        .map(|tree| hand::real(&tree.repo))
        .collect();
    if let Ok(Some(info)) = git.repo_info(&mission.cwd) {
        repos.push(hand::real(&info.main_checkout));
    }
    repos
}

/// Refuses a mission of another project: what an action asks is about files it has not.
fn same_project(
    with: &With<'_>,
    source: &LaunchRecord,
    target: &LaunchRecord,
    repo: Option<&Path>,
) -> Result<(), String> {
    let (from, to) = (repos_of(&with.git, source), repos_of(&with.git, target));
    let there = match repo {
        Some(repo) => to.contains(&hand::real(repo)),
        None => from.iter().any(|repo| to.contains(repo)) || from == to,
    };
    if there {
        return Ok(());
    }
    Err(format!(
        "{} works in another repository: nothing goes from one project to another",
        name_of(target)
    ))
}

fn stands<'a>(
    here: &Here<'a>,
    with: &With<'_>,
    source: &'a LaunchRecord,
    action: &Action,
    target: Option<&LaunchRecord>,
) -> Result<Stands<'a>, String> {
    let id = action.id;
    if action.state == Step::Next {
        if next::is_launching(action, here.now) {
            return Err(format!(
                "a new agent is being launched for action {id}: split it once it is there"
            ));
        }
        acts::still_comes(here, action)?;
        if let Some(target) = target {
            same_project(with, source, target, None)?;
        }
        return Ok(Stands::Waits);
    }
    let launch = here
        .launches
        .iter()
        .find(|l| Some(&l.id) == action.agent.as_ref());
    let launch = launch.filter(|l| !crate::trees::is_by_hand(l));
    let seat = launch.and_then(|l| l.seat.as_ref());
    let tree = match seat {
        Some(seat) => hand::tree_of(source, seat),
        // Who did it is not known: the only branch there is has it.
        None => source.trees.iter().flatten().next(),
    };
    let Some(tree) = tree.filter(|tree| tree.made_at != 0) else {
        return Ok(Stands::Mixed {
            branch: None,
            commits: Vec::new(),
        });
    };
    if let Some(target) = target {
        same_project(with, source, target, Some(&tree.repo))?;
    }
    if let (Some(launch), Some(seat)) = (launch, seat)
        && let Some(apart) = apart(here, with, (source, action), (launch, seat, tree), target)?
    {
        return Ok(Stands::Apart(Box::new(apart)));
    }
    let branch = hand::local(&tree.branch);
    let tip = seat.and_then(|seat| with.git.head(&seat.folder).ok()?);
    let tips: Vec<&str> = [Some(branch.as_str()), tip.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let (base, origin) = (hand::local(&tree.base), hand::remote(&tree.base));
    let mut commits = made(&tree.repo, &tips, &[&base, &origin]).map_err(|error| said(&error))?;
    commits.retain(|one| is_since(one, action));
    Ok(Stands::Mixed {
        branch: Some(tree.branch.clone()),
        commits,
    })
}

/// Whether a commit was made while `action` was in progress. Git counts in seconds.
fn is_since(one: &Made, action: &Action) -> bool {
    one.at * 1000 + 999 >= action.started_at.unwrap_or(action.at)
}

/// The agent of `action` and its work, when nothing else of the mission is in it. `None`:
/// it is mixed. An agent that works, or asks, is not moved: it is refused.
fn apart<'a>(
    here: &Here<'a>,
    with: &With<'_>,
    (source, action): (&'a LaunchRecord, &Action),
    (launch, seat, tree): (&'a LaunchRecord, &'a Seat, &'a MissionTree),
    target: Option<&LaunchRecord>,
) -> Result<Option<Apart<'a>>, String> {
    let others = |l: &&LaunchRecord| l.id != launch.id && l.kind == Place::Worker;
    let crew = next::crew(source, here.launches);
    // A mission that is only this action is as much a folder of its own.
    let whole = !seat.own
        && target.is_some()
        && source.no_session
        && source.actions.len() == 1
        && !crew.into_iter().any(|l| others(&l));
    if !seat.own && !whole {
        return Ok(None);
    }
    if seat.own && has_delivered(here, launch, seat, action)? {
        return Ok(None);
    }
    if !seat.folder.is_dir() {
        return Err(format!(
            "nothing was changed: the folder where {} works is gone: {}",
            launch.name,
            seat.folder.display()
        ));
    }
    let tip = with.git.head(&seat.folder).map_err(|error| said(&error))?;
    let Some(tip) = tip else {
        return Ok(None);
    };
    let (branch, base) = (hand::local(&tree.branch), hand::local(&tree.base));
    let origin = hand::remote(&tree.base);
    let bases = [base.as_str(), origin.as_str()];
    // What another mission has is not its work either: the one it goes to, and the one
    // it came from when it was split off before.
    let there = target.into_iter().flat_map(|t| t.trees.iter().flatten());
    let there = there.filter(|t| t.repo == tree.repo).map(|t| &t.branch);
    let before = launch.handed.as_ref().and_then(|h| h.seat.as_ref());
    let known: Vec<String> = (there.chain(before.map(|seat| &seat.branch)))
        .map(|name| hand::local(name))
        .collect();
    let mut lacking = bases.to_vec();
    if seat.own {
        lacking.push(&branch);
    }
    lacking.extend(known.iter().map(String::as_str));
    let held = made(&seat.folder, &[&tip], &lacking).map_err(|error| said(&error))?;
    if held.iter().any(|one| !is_since(one, action)) {
        // It holds what it did for something else, and never delivered.
        return Ok(None);
    }
    let all = made(&seat.folder, &[&tip], &bases)
        .map_err(|error| said(&error))?
        .len();
    let (id, name) = (action.id, &launch.name);
    let has =
        |a: &&Action| a.id != id && a.state != Step::Done && a.agent.as_ref() == Some(&launch.id);
    if let Some(other) = source.actions.iter().find(has) {
        return Err(format!(
            "{name} also has action {} of {}: say that it is done, or drop it, first",
            other.id,
            name_of(source)
        ));
    }
    if launch.handed.as_ref().is_some_and(|handed| !handed.split) {
        return Err(format!(
            "{name} was handed over to {} with its work: take that back first, with {} mission \
             handover {name} --back",
            name_of(source),
            command_name()
        ));
    }
    let agent = next::agent_of(here.snapshot, launch);
    let agent = agent.ok_or_else(|| {
        format!("volee does not see {name} now, which does action {id}: ask again once it is there")
    })?;
    if crate::trees::is_linked(agent) && agent.mission != source.mission {
        return Err(format!(
            "{name} was linked elsewhere by hand since its launch: link it yourself"
        ));
    }
    when::at_rest(agent, here.snapshot).map_err(|why| why.says())?;
    Ok(Some(Apart {
        launch,
        seat,
        tree,
        tip,
        under: all.saturating_sub(held.len()),
        held,
        whole,
    }))
}

/// Whether the mission got commits of `launch` since it has `action`.
fn has_delivered(
    here: &Here<'_>,
    launch: &LaunchRecord,
    seat: &Seat,
    action: &Action,
) -> Result<bool, String> {
    let since = action.started_at.unwrap_or(action.at);
    let (_, all) = here.store.with(|store| store.deliveries(0))?;
    Ok(all.iter().any(|one| {
        one.at >= since
            && one.branch == seat.branch
            && crate::trees::commits_said(&one.message, &launch.name, &seat.branch).is_some()
    }))
}

/// `action` as it goes to another mission, not started: what was asked, and how.
fn fresh(action: &Action) -> Action {
    let by_hand = |by: &volee_proto::work::Asker| by.is_person();
    let kept = action.origin == Origin::Proposed || action.started_by.as_ref().is_some_and(by_hand);
    Action {
        goal: action.goal.clone(),
        words: action.words.clone(),
        origin: action.origin,
        by: action.by.clone(),
        at: action.at,
        model: action.model.clone(),
        effort: action.effort.clone(),
        // Who coordinates starts what was asked there, and is told of it.
        started_by: action.started_by.clone().filter(|_| kept),
        chosen_at: action.chosen_at.filter(|_| kept),
        fresh: action.fresh,
        ..Action::default()
    }
}

/// Puts `action` in the list of `record`, before its release.
fn insert(record: &mut LaunchRecord, action: &Action) {
    let last = record.actions.iter().position(|a| a.release);
    let place = last.unwrap_or(record.actions.len());
    record.actions.insert(place, action.clone());
}

/// The mission of its own that `words` open, which is not written yet. It goes under
/// whoever is above `source`.
fn own_mission(
    here: &Here<'_>,
    with: &With<'_>,
    source: &LaunchRecord,
    goal: &str,
    words: &str,
    repo: Option<&Path>,
) -> Result<LaunchRecord, String> {
    let dir = repo.unwrap_or(&source.cwd);
    let home = with.git.repo_info(dir).ok().flatten();
    let home = home.map_or_else(|| dir.to_owned(), |info| info.main_checkout);
    let name = version::free(here, &with.git, &home, &name_from(goal))?;
    let id = opened_by(&format!("split-{name}-{}", here.now));
    Ok(new(id, &name, words, dir, source.parent.clone()))
}

fn closed() -> String {
    "nothing was changed: a mission was closed meanwhile".to_owned()
}

/// Nobody has it: it leaves as it is.
fn waits(
    here: &Here<'_>,
    with: &With<'_>,
    source: &LaunchRecord,
    action: &Action,
    target: Option<&LaunchRecord>,
) -> Result<Did, String> {
    let id = action.id;
    // A letter that nobody read takes it nowhere any more.
    if action.on_its_way()
        && !here
            .store
            .take_letter_back(&letter_key(&source.id, action))?
    {
        return Err(format!(
            "action {id} is on its way to {}: split it once it is there",
            acts::name_of_agent(here, action)
        ));
    }
    let mut gone = fresh(action);
    let leaves = |record: &mut LaunchRecord| record.actions.retain(|a| a.id != id);
    let whole = action.words.as_deref().unwrap_or(&action.goal);
    let Some(target) = target else {
        let mut mission = own_mission(here, with, source, &action.goal, whole, None)?;
        gone.id = 1;
        insert(&mut mission, &gone);
        let store = here.store;
        if !store.change_together(Some(&mission), &[&source.id], leaves)? {
            return Err(closed());
        }
        let name = name_of(&mission);
        let wanted = next::is_wanted(&gone);
        let then = if wanted {
            "a new agent does it".to_owned()
        } else {
            proposed(name, 1)
        };
        let message = format!(
            "action {id} of {} is the mission {name} now: {then}\nTo go back while it is not \
             started: {}",
            name_of(source),
            command(name, 1, Some(name_of(source)))
        );
        let mut did = Did::done(name, Some(1), message);
        did.answer.opened = true;
        did.noted = Some(format!(
            "{name}: split off from {}/{id}, and opened as {name}. {}",
            name_of(source),
            action.goal
        ));
        if wanted {
            did.answer.launch = Some(Box::new(acts::new_agent(here, &mission, &gone)));
        }
        return Ok(did);
    };
    gone.id = number(&target.actions);
    let mut after = target.clone();
    insert(&mut after, &gone);
    if next::is_wanted(&gone) {
        next::name_one(here.snapshot, &mut after, gone.id, here.launches, false);
        let named = after.actions.iter().find(|a| a.id == gone.id);
        gone.named = named.and_then(|a| a.named.clone());
    }
    let moved = here
        .store
        .change_together(None, &[&source.id, &target.id], |record| {
            if record.id == source.id {
                leaves(record);
            } else {
                insert(record, &gone);
            }
        })?;
    if !moved {
        return Err(closed());
    }
    let ended = close_empty(here, with, source)?;
    let name = name_of(target);
    let mut did = if next::is_wanted(&gone) {
        acts::said(here, &after, gone.id, false, "there")
    } else {
        Did::done(name, Some(gone.id), proposed(name, gone.id))
    };
    let then = did.answer.message;
    let named = format!("action {} is there: ", gone.id);
    did.answer.message = format!(
        "action {id} of {} is {name}/{} now: {}{}",
        name_of(source),
        gone.id,
        then.strip_prefix(&named).unwrap_or(&then),
        ended.said(name_of(source), (name, gone.id)),
    );
    did.noted = Some(joined(source, id, name, gone.id, &action.goal));
    Ok(did)
}

fn proposed(name: &str, id: u32) -> String {
    format!(
        "it is proposed there, and `{} mission start {name} {id}` starts it",
        command_name()
    )
}

fn joined(source: &LaunchRecord, id: u32, name: &str, there: u32, goal: &str) -> String {
    format!(
        "{name}: {}/{id} joined {name} as action {there}. {goal}",
        name_of(source)
    )
}

/// What became of the mission an action left.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// It is open: it has more, or something is left in it.
    Open,
    /// It is open with nothing in it, and something there may be lost.
    Kept,
    /// It held nothing, and is closed.
    Closed,
}

impl Ended {
    fn said(self, source: &str, (name, id): (&str, u32)) -> String {
        match self {
            Self::Closed => format!(
                "\n{source} had nothing else, and is closed. To take it out again: {}",
                command(name, id, None)
            ),
            Self::Open => format!("\nTo go back: {}", command(name, id, Some(source))),
            Self::Kept => format!(
                "\n{source} has nothing left to do, and stays open: its branch or its worktree \
                 holds something. `{} mission close {source}` says what",
                command_name()
            ),
        }
    }
}

/// Closes `source` when nothing is left in it: no action, no agent, nobody who leads it,
/// nothing that waits beside it, and a branch with no commit and no file of its own.
fn close_empty(here: &Here<'_>, with: &With<'_>, source: &LaunchRecord) -> Result<Ended, String> {
    let launches = here.store.open()?;
    let Some(now) = launches.iter().find(|l| l.id == source.id) else {
        return Ok(Ended::Closed);
    };
    if !now.actions.is_empty() {
        return Ok(Ended::Open);
    }
    let its = |l: &LaunchRecord| l.id != now.id && l.mission == now.mission;
    let waits = super::subject::kept(here.store, here.now)?;
    let held = !now.no_session
        || now.version.is_some()
        || launches.iter().any(its)
        || here.store.is_linked(name_of(now))
        || waits.is_beside(&now.id);
    if held || !crate::trees::take_back(now, with.machine) {
        return Ok(Ended::Kept);
    }
    here.store.close(&now.id)?;
    Ok(Ended::Closed)
}

/// Who an agent of `target` reports to, in words.
fn reports_to(here: &Here<'_>, target: &LaunchRecord) -> String {
    let above = target.session_id.as_ref().filter(|_| !target.no_session);
    let above = above.or(target.parent.as_ref());
    let agent = above.and_then(|id| here.snapshot.agents.iter().find(|a| a.session_id == *id));
    agent.map_or_else(
        || "the person".to_owned(),
        |agent| format!("\"{}\"", volee_proto::mission::display_name(agent)),
    )
}

/// Writes that `action` and its agent are in `mission` now, as action `there`: in the
/// list they leave, in the one they join and in the launch of that agent, at once.
fn take_along(
    here: &Here<'_>,
    (source, action): (&LaunchRecord, &Action),
    apart: &Apart<'_>,
    (mission, there): (&LaunchRecord, u32),
    tree: &MissionTree,
) -> Result<(), String> {
    let (store, id, from) = (here.store, action.id, name_of(source));
    let name = name_of(mission);
    let mut gone = Action {
        id: there,
        key: None,
        named: None,
        unsure: false,
        split: None,
        ..action.clone()
    };
    // Whoever coordinates there did not start it, and has nothing to do about it.
    gone.started_by = Some(action.started_by.clone().unwrap_or_else(|| here.by.clone()));
    let handed = Handed {
        from: from.to_owned(),
        to: name.to_owned(),
        at: here.now,
        by: super::whose(&here.by),
        by_session: here.by.session.clone(),
        parent: apart.launch.parent.clone(),
        seat: Some(apart.seat.clone()),
        objective: apart.launch.objective.clone(),
        tip: apart.tip.clone(),
        commits: u32::try_from(apart.held.len()).unwrap_or(u32::MAX),
        words: notice(here, source, apart, mission, tree),
        action: Some(there),
        told: false,
        split: true,
    };
    let seat = Seat {
        branch: tree.branch.clone(),
        mission_folder: tree.folder.clone(),
        folder: apart.seat.folder.clone(),
        // Back in the worktree of its first mission, what it commits is there.
        own: apart.seat.folder != tree.folder,
        given_at: here.now,
    };
    let launch = apart.launch;
    let result = format!("It went on in {name} as action {there}, with its agent");
    let moved = store.change_together(None, &[&source.id, &mission.id, &launch.id], |record| {
        if record.id == mission.id {
            insert(record, &gone);
        } else if record.id == launch.id {
            record.mission = Some(name.to_owned());
            record.parent.clone_from(&mission.parent);
            record.objective.clone_from(&mission.objective);
            record.seat = Some(seat.clone());
            record.action = Some(there);
            let its = (record.launched_for.as_ref()).is_some_and(|its| its.mission == source.id);
            if its {
                record.launched_for = Some(LaunchedFor {
                    mission: mission.id.clone(),
                    action: there,
                    at: gone.at,
                });
            }
            record.handed = Some(handed.clone());
        } else if apart.whole {
            // Its worktree is where that agent works: the mission is not an empty one.
            for action in &mut record.actions {
                action.state = Step::Done;
                action.result = Some(result.clone());
                (action.done_by, action.done_at) = (Some(here.by.clone()), Some(here.now));
                (action.silent_at, action.missed, action.named) = (None, None, None);
            }
        } else {
            record.actions.retain(|a| a.id != id);
            for action in &mut record.actions {
                // What waited for that agent goes to another one.
                action.named = action.named.take().filter(|named| *named != launch.id);
            }
        }
    })?;
    if !moved {
        // What was made for it stays empty, and is taken away by the next round.
        return Err(closed());
    }
    Ok(())
}

/// The agent goes along with its action, as in a hand over (ADR 0085): its launch is
/// rewritten in place, and no commit moves.
fn goes_along(
    here: &Here<'_>,
    with: &With<'_>,
    (source, action): (&LaunchRecord, &Action),
    apart: &Apart<'_>,
    target: Option<&LaunchRecord>,
) -> Result<Did, String> {
    let (store, id, from) = (here.store, action.id, name_of(source));
    let repo = &apart.tree.repo;
    let whole = action.words.as_deref().unwrap_or(&action.goal);
    let mission = if let Some(target) = target {
        target.clone()
    } else {
        let mission = own_mission(here, with, source, &action.goal, whole, Some(repo))?;
        // Empty until its branch is there: a daemon that dies meanwhile leaves a mission
        // with nothing in it, which the next one takes away.
        if !store.join(&mission, None, |_| {}, None)? {
            return Err("the mission could not be opened: try again".to_owned());
        }
        mission
    };
    let placed = crate::trees::branch_of(store, with.config, here.launches, &mission, repo);
    let (tree, _) = match placed {
        Ok(placed) => placed,
        Err(why) => {
            if target.is_none() {
                store.close(&mission.id)?;
            }
            return Err(format!("nothing was changed: {why}"));
        }
    };
    let name = name_of(&mission);
    let there = number(&mission.actions);
    let launch = apart.launch;
    take_along(here, (source, action), apart, (&mission, there), &tree)?;
    let ended = if target.is_some() && !apart.whole {
        close_empty(here, with, source)?
    } else {
        Ended::Open
    };
    let mut message = format!(
        "action {id} of {from} is {name}/{there} now, and {} goes along with {}. No commit moved: \
         they are in {}, and it delivers them there with `volee deliver`. It reads that once, at \
         its next turn",
        launch.name,
        count(apart.held.len()),
        apart.seat.folder.display(),
    );
    if apart.under > 0 {
        let _ = write!(
            message,
            "\nIts branch started on {from}: {} of it are under its own, and come along when it \
             delivers",
            count(apart.under)
        );
    }
    if apart.whole {
        let _ = write!(
            message,
            "\n{from} stays open: its worktree is where {} works. Close it once that work is \
             delivered",
            launch.name
        );
    } else {
        message.push_str(&ended.said(from, (name, there)));
    }
    let mut did = Did::done(name, Some(there), message);
    did.answer.opened = target.is_none();
    did.noted = Some(if target.is_some() {
        joined(source, id, name, there, &action.goal)
    } else {
        format!(
            "{name}: split off from {from}/{id} with {}, and opened as {name}. {}",
            launch.name, action.goal
        )
    });
    Ok(did)
}

/// What the agent reads once, at its next step.
fn notice(
    here: &Here<'_>,
    source: &LaunchRecord,
    apart: &Apart<'_>,
    target: &LaunchRecord,
    tree: &MissionTree,
) -> String {
    let (action, volee) = (volee_proto::hand::ACTION, command_name());
    let who = if here.by.is_person() {
        "The person asked for it, in volee.".to_owned()
    } else {
        format!(
            "{} asked for it, in volee: not the person.",
            super::whose(&here.by)
        )
    };
    let under = if apart.under == 0 {
        String::new()
    } else {
        format!(
            " Your branch also has {} of \"{}\" under yours: leave them as they are.",
            count(apart.under),
            name_of(source)
        )
    };
    let deliver = if apart.seat.folder == tree.folder {
        "You work in the worktree of that mission: what you commit there is delivered.".to_owned()
    } else {
        format!(
            "To deliver: bring the branch of that mission into yours with `git merge {}` (never a \
             rebase, which would write your commits again), run the tests, then `{volee} deliver`.",
            tree.branch
        )
    };
    format!(
        "From volee (said once): what you do was split off from the mission \"{}\". You are a \
         worker of the mission \"{}\" from now on, and report to {}. Go on with it: it is the \
         action {action} now. Nothing was moved: your commits and your files are where they were, \
         in {}.{under} {deliver} When it is done, say `{volee} done \"<what came of it>\" --action \
         {action}`. {who} volee wrote this notice.",
        name_of(source),
        name_of(target),
        reports_to(here, target),
        apart.seat.folder.display(),
    )
}

/// The commits, for an action to bring over.
fn listed(commits: &[Made]) -> String {
    let mut lines: Vec<String> = (commits.iter().take(LISTED))
        .map(|one| {
            let short: String = one.id.chars().take(10).collect();
            format!("  {short} {}", one_line(&one.subject))
        })
        .collect();
    if commits.len() > LISTED {
        lines.push(format!("  and {} more", commits.len() - LISTED));
    }
    lines.join("\n")
}

/// Its work is among the work of the mission: it stays there, whole. The other mission
/// gets an action that says which commits to bring over, and that somebody starts.
fn stays(
    here: &Here<'_>,
    with: &With<'_>,
    (source, action): (&LaunchRecord, &Action),
    (branch, commits): (Option<&str>, &[Made]),
    target: Option<&LaunchRecord>,
) -> Result<Did, String> {
    let (id, from) = (action.id, name_of(source));
    let whole = action.words.as_deref().unwrap_or(&action.goal);
    let found = if commits.is_empty() {
        "No commit was made while it was in progress there.".to_owned()
    } else {
        format!(
            "These {} were made while it was in progress there. Others may be among them:\n{}",
            count(commits.len()),
            listed(commits)
        )
    };
    let branch = branch.unwrap_or("its branch");
    let words = format!(
        "{whole}\n\nThis was split off from {from}/{id}, where it was started already: its work \
         stays on {branch}. {found}\nBring over those that are about this, the oldest first, with \
         `git cherry-pick -x`, then do what is left. Change nothing on {branch}."
    );
    let repo = source.trees.iter().flatten().next().map(|tree| &tree.repo);
    let opened = match target {
        Some(_) => None,
        None => Some(own_mission(
            here,
            with,
            source,
            &action.goal,
            whole,
            repo.map(PathBuf::as_path),
        )?),
    };
    let mut mission = opened.as_ref().or(target).ok_or_else(closed)?.clone();
    let name = name_of(&mission).to_owned();
    let there = add(
        &mut mission,
        &words,
        Origin::Proposed,
        here.by.clone(),
        here.now,
    );
    acts::name(
        &mut mission,
        there,
        (action.model.clone(), action.effort.clone()),
    );
    let new = mission.actions.iter().find(|a| a.id == there);
    let new = new.ok_or_else(closed)?.clone();
    let marks = |record: &mut LaunchRecord| {
        if record.id == source.id {
            if let Some(action) = record.actions.iter_mut().find(|a| a.id == id) {
                action.split = Some(name.clone());
            }
        } else {
            insert(record, &new);
        }
    };
    let written = if opened.is_some() {
        here.store
            .change_together(Some(&mission), &[&source.id], marks)?
    } else {
        here.store
            .change_together(None, &[&source.id, &mission.id], marks)?
    };
    if !written {
        return Err(closed());
    }
    let what = if opened.is_some() { "opened" } else { "joined" };
    let message = format!(
        "{name} is {what}, and nothing else was changed: the work of action {id} is mixed with the \
         rest of {from}, and every branch is as it was. {found}\n{name}/{there} brings them over: \
         {}\n{from}/{id} goes on where it is, and {} is not told: tell it to stop, or say that it \
         is done. Taking commits out of {branch} is yours to do",
        proposed(&name, there),
        acts::name_of_agent(here, action),
    );
    let mut did = Did::done(&name, Some(there), message);
    did.answer.opened = opened.is_some();
    did.noted = Some(format!(
        "{name}: {what} for {from}/{id}, whose work stays on {branch}: {} to bring over. {}",
        count(commits.len()),
        action.goal
    ));
    Ok(did)
}
