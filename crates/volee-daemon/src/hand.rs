//! The work that is left goes to another mission, with the agent that holds
//! it (ADR 0085).
//!
//! A mission ends while one of its agents still holds commits nothing
//! delivered, and another open mission of the same repository is where they
//! belong. **No commit moves.** The daemon only writes:
//!
//! - [`hand_over`] rewrites the launch of the agent in place: it is of the
//!   other mission from now on, with a place on its branch, and keeps a mark
//!   ([`Handed`]) of what it was. One action is added to that mission, already
//!   in the hands of the agent, so that no letter leaves and nobody is woken;
//! - the agent reads once, at its next step, what it is now and how its
//!   commits get there: its ordinary `volee deliver`, after it brought the
//!   branch of the mission into its own with `git merge`. volee writes no
//!   commit, rebases, merges and pushes nothing, and moves no branch;
//! - [`back`] is the way back: the launch is put back from the mark.
//!
//! A daemon that dies in between leaves the mark, and [`finish`] adds what is
//! missing at the next look. Nothing here changes a ref, an index or a file
//! of a worktree. Reading whether a merge would conflict makes git write
//! loose objects that nothing refers to, in the object store of the
//! repository, which git prunes by itself: that is the one thing written.

pub(crate) mod when;

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use volee_git::{GitCli, left};
use volee_proto::act::Acted;
use volee_proto::hand::{HandOverParams, Handed};
use volee_proto::mission::display_name;
use volee_proto::records::{LaunchRecord, MissionTree, Seat};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Asker, Origin, Step};
use volee_store::NewJournalEntry;

use crate::acts::{caller_of, now_ms};
use crate::asides::Aside;
use crate::delegation::Caller;
use crate::error::DaemonError;
use crate::missions::{asker, called, may_lead, record_of, whose};
use crate::server::Shared;
use crate::support::blocking;
use crate::trees::{ONE, asides_file};
use crate::ui::LaunchStore;
use when::{Chosen, Left, Refusal, Sure, Target};

/// The kind of its lines in the Journal.
const KIND: &str = "handover";

/// The command that hands `agent` over to `mission`, or takes it back.
pub(crate) fn command(volee: &str, agent: &str, mission: Option<&str>) -> String {
    let quote = volee_mux::shell::quote;
    match mission {
        Some(mission) => format!(
            "{volee} mission handover {} {}",
            quote(agent),
            quote(mission)
        ),
        None => format!("{volee} mission handover {} --back", quote(agent)),
    }
}

pub(crate) fn real(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

pub(crate) fn local(branch: &str) -> String {
    format!("refs/heads/{branch}")
}

pub(crate) fn remote(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

fn name_of(record: &LaunchRecord) -> String {
    (record.mission.clone()).unwrap_or_else(|| record.name.clone())
}

/// What people call the mission `name`.
fn shown(snapshot: &Snapshot, name: &str) -> String {
    let mut cards = snapshot.missions.iter().filter(|m| m.closed_on.is_none());
    let card = cards.find(|card| card.name == name);
    card.and_then(|card| card.shown.clone())
        .unwrap_or_else(|| name.to_owned())
}

/// The work an agent holds, and the missions that may take it.
#[derive(Clone, Debug)]
pub(crate) struct Case {
    /// The agent.
    pub(crate) session: String,
    /// Its launch.
    pub(crate) record: LaunchRecord,
    /// The mission it is of, as it was opened.
    pub(crate) from: String,
    /// The project it works in, by name.
    pub(crate) project: Option<String>,
    /// What is left.
    pub(crate) left: Left,
    /// Its last commit.
    pub(crate) tip: String,
    /// The missions that may take it.
    pub(crate) targets: Vec<Target>,
    /// It sits in the folder of its mission, and that mission holds an agent
    /// that was handed over to it: what the branch has beyond its base is what
    /// that agent delivers there, not work this one left. volee then neither
    /// proposes it nor does it alone; the person's own command stays.
    pub(crate) hosts: bool,
}

impl Case {
    /// What names this state of the work: the same one is said once.
    pub(crate) fn key(&self) -> String {
        format!("{}@{}", self.record.id, self.tip)
    }
}

/// The open launch of a worker that `agent` was started by.
fn launch_of<'a>(launches: &'a [LaunchRecord], agent: &UiAgent) -> Option<&'a LaunchRecord> {
    let its = |record: &&LaunchRecord| {
        record.kind == Place::Worker
            && record.done_at.is_none()
            && (agent.launch.as_deref() == Some(&record.id)
                || record.session_id.as_deref() == Some(&agent.session_id))
    };
    launches.iter().rev().find(its)
}

/// The branch of the mission of `record` its agent has a place on.
pub(crate) fn tree_of<'a>(mission: &'a LaunchRecord, seat: &Seat) -> Option<&'a MissionTree> {
    let mut trees = mission.trees.iter().flatten();
    trees.find(|tree| tree.branch == seat.branch && tree.folder == seat.mission_folder)
}

/// Reads what the agent of `session` holds, and who may take it. Blocking: it
/// asks git, and writes nothing.
pub(crate) fn read(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    is_closing: &dyn Fn(&str) -> bool,
    session: &str,
) -> Result<Case, Refusal> {
    let mut agents = snapshot.agents.iter();
    let agent = agents
        .find(|agent| agent.session_id == session)
        .ok_or_else(|| Refusal::Unreadable("no agent of that session is listed".to_owned()))?;
    let name = display_name(agent);
    when::at_rest(agent, snapshot)?;
    let record = launch_of(launches, agent)
        .ok_or_else(|| Refusal::Unreadable(format!("volee holds no launch of {name}")))?;
    if let Some(handed) = &record.handed {
        return Err(Refusal::Already(name, shown(snapshot, &handed.to)));
    }
    let unplaced = || Refusal::Unreadable(format!("{name} has no place on a branch of a mission"));
    let seat = record.seat.as_ref().ok_or_else(unplaced)?;
    let from_name = record.mission.as_deref().ok_or_else(unplaced)?;
    // A link by hand says another mission than its launch: the person moves it.
    if crate::trees::is_linked(agent) && agent.mission.as_deref() != Some(from_name) {
        return Err(Refusal::Unreadable(format!(
            "{name} was linked elsewhere by hand since its launch: link it yourself"
        )));
    }
    let from = record_of(launches, from_name).ok_or_else(unplaced)?;
    let tree = tree_of(from, seat).ok_or_else(unplaced)?;
    if let Some(action) = when::still_does(&from.actions, &record.id) {
        return Err(Refusal::StillDoes(name, action));
    }
    let said = |error: volee_git::GitError| Refusal::Unreadable(error.to_string());
    let git = GitCli::new();
    let folder = &seat.folder;
    let tip = git.head(folder).map_err(said)?;
    let tip = tip.ok_or_else(|| Refusal::NothingLeft(name.clone()))?;
    let (base, origin) = (local(&tree.base), remote(&tree.base));
    let delivered = local(&tree.branch);
    // In its own worktree: what the mission did not get. In the worktree of the
    // mission: what the base of the mission did not get.
    let lacking: Vec<&str> = if seat.own {
        vec![&delivered, &base, &origin]
    } else {
        vec![&base, &origin]
    };
    let commits = left::beyond(folder, &tip, &lacking).map_err(said)?;
    if commits == 0 {
        return Err(Refusal::NothingLeft(name));
    }
    let dirty = git.uncommitted(folder).map_err(said)?;
    let published = git.published_in(folder, &tip).map_err(said)?.is_some();
    let repo = real(&tree.repo);
    let mut targets = Vec::new();
    let others = launches.iter().filter(|other| {
        other.kind == Place::Mission && other.id != from.id && other.mission.is_some()
    });
    for other in others {
        let other_name = name_of(other);
        let mut trees = other.trees.iter().flatten();
        let Some(theirs) = trees.find(|theirs| real(&theirs.repo) == repo && theirs.made_at != 0)
        else {
            continue;
        };
        if is_closing(&other_name) {
            continue;
        }
        let branch = local(&theirs.branch);
        let (their_base, their_origin) = (local(&theirs.base), remote(&theirs.base));
        // Of the work that is left only: what the mission it leaves delivered,
        // and that another mission then took, is not that work.
        let mut beyond = lacking.clone();
        beyond.extend([&*their_base, &*their_origin]);
        let held = left::held_by(folder, &tip, &branch, &beyond).map_err(said)?;
        let (asked, hinted) = when::asked_in(&other.actions, &[from_name, &from.name]);
        let sure = match (held, asked) {
            (1.., _) => Some(Sure::Holds(held)),
            (0, Some(action)) => Some(Sure::Asked(action)),
            (0, None) => None,
        };
        // It has all of it already: nothing is left to deliver there.
        if left::beyond(folder, &tip, &[&branch]).map_err(said)? == 0 {
            continue;
        }
        targets.push(Target {
            called: shown(snapshot, &other_name),
            name: other_name,
            sure,
            hinted,
            conflicts: left::conflicts(folder, &tip, &branch).map_err(said)?,
        });
    }
    Ok(Case {
        session: session.to_owned(),
        record: record.clone(),
        from: from_name.to_owned(),
        project: agent.repo.clone(),
        left: Left {
            agent: name,
            from: shown(snapshot, from_name),
            commits,
            in_mission_folder: !seat.own,
            dirty: dirty.into_iter().collect(),
            published,
        },
        tip,
        targets,
        // A stored fact: a launch that keeps the mark of a hand over to this mission.
        hosts: !seat.own
            && launches.iter().any(|other| {
                let mark = other.handed.as_ref();
                other.done_at.is_none() && mark.is_some_and(|mark| mark.to == from_name)
            }),
    })
}

/// The mission `wanted` among those that may take the work of `case`, by any of
/// its names; why it cannot when it is not one of them.
fn named(
    case: &Case,
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    is_closing: &dyn Fn(&str) -> bool,
    wanted: &str,
) -> Result<Target, Refusal> {
    let is = |target: &&Target| target.name == wanted || target.called == wanted;
    if let Some(target) = case.targets.iter().find(is) {
        return Ok(target.clone());
    }
    if wanted == case.from || wanted == case.left.from {
        return Err(Refusal::Same(case.left.from.clone()));
    }
    let known = launches.iter().find(|record| {
        record.kind == Place::Mission
            && (name_of(record) == wanted || shown(snapshot, &name_of(record)) == wanted)
    });
    Err(match known {
        None => Refusal::Unknown(wanted.to_owned()),
        Some(record) if is_closing(&name_of(record)) => Refusal::Closing(wanted.to_owned()),
        Some(_) => Refusal::OtherProject(wanted.to_owned()),
    })
}

/// What the agent reads once, at its next step.
fn words(case: &Case, target: &Target, tree: &MissionTree, to: &str, by: &By) -> String {
    // The exact fact, and never "the person" for a lead or for the setting.
    let who = match by {
        By::Asked(asker) if asker.is_person() => {
            "The person asked for this hand over, in volee.".to_owned()
        }
        By::Asked(asker) => format!(
            "{} asked for this hand over, in volee: not the person.",
            whose(asker)
        ),
        By::Setting => "Nobody asked for this one: volee did it by itself, as the setting the \
                        person chose says (hand_over)."
            .to_owned(),
    };
    let action = volee_proto::hand::ACTION;
    let left = &case.left;
    let count = left.commits;
    let conflicts = if target.conflicts.is_empty() {
        String::new()
    } else {
        format!(
            " That merge conflicts in {}: settle it, with their author by message when needed.",
            target.conflicts.join(", ")
        )
    };
    let dirty = if left.dirty.is_empty() {
        ""
    } else {
        " Commit first what is not committed in your folder."
    };
    format!(
        "From volee (said once): the mission \"{}\" ends, and you still hold {count} commit{} it \
         did not deliver. You are a worker of the mission \"{}\" from now on, and report to {to}. \
         Nothing was moved: your commits are where they were, in {}.{dirty} To deliver them: bring \
         the branch of that mission into yours with `git merge {}` (never a rebase, which would \
         write your commits again), run the tests, then `volee deliver`, and say `volee done \
         \"<what came of it>\" --action {action}`.{conflicts} {who} volee wrote \
         this notice. If the merge or the delivery is refused to you, do not work around it and \
         try no other words: keep your commits where they are, and say `volee done --stuck \
         \"<what was refused>\" --action {action}`, so that the person sees that this work \
         waits for them.",
        left.from,
        if count == 1 { "" } else { "s" },
        target.called,
        case.record
            .seat
            .as_ref()
            .map_or_else(String::new, |seat| seat.folder.display().to_string()),
        tree.branch,
    )
}

/// The key of that action: it is added once, whatever dies in between.
fn action_key(launch: &str, at: i64) -> String {
    format!("{}{launch}:{at}", when::HANDED)
}

/// Who asks, for a hand over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The person, or a lead above both missions.
    Asked(Asker),
    /// Nobody: the setting of the person, and only for the clean case with one
    /// sure mission.
    Setting,
}

fn journal(shared: &Shared, repo: &str, mission: &str, automatic: bool, message: &str) {
    let actions = shared.services.get().and_then(|s| s.actions.clone());
    if let Some(actions) = actions {
        actions.note(&NewJournalEntry {
            at: now_ms(),
            repo,
            branch: mission,
            tip: "",
            kind: KIND,
            ok: true,
            automatic,
            message,
        });
    }
}

fn tell(shared: &Shared, session: &str, text: String) {
    if let Some(path) = asides_file(shared) {
        let aside = Aside {
            session: session.to_owned(),
            text,
            at: now_ms(),
            // Handed over and taken back before it read either: the last word only.
            about: Some(KIND.to_owned()),
        };
        crate::asides::put(&path, aside);
    }
}

/// Who the list and the reminder say asked and started the action of a hand
/// over: the person, the lead by its session, or volee by the setting. Never
/// the person for what somebody else did.
fn asker_of(by_session: Option<&str>, by: &str) -> Asker {
    match by_session {
        None => Asker::person(),
        Some(session) => Asker::agent(session, by),
    }
}

/// The action of the mission `to` that the mark of `record` asks for, added
/// once and already in the hands of its agent: no letter takes it there.
fn give_action(store: &LaunchStore, record: &LaunchRecord, goal: &str) -> Result<u32, String> {
    let handed = record.handed.as_ref().ok_or("it was not handed over")?;
    let launches = store.open()?;
    let mission = record_of(&launches, &handed.to)
        .ok_or_else(|| format!("the mission {} was closed meanwhile", handed.to))?;
    let key = action_key(&record.id, handed.at);
    let mut id = 0;
    let (launch, at, by) = (record.id.clone(), handed.at, handed.by.clone());
    let by_session = handed.by_session.clone();
    store.rewrite(&mission.id, |mission| {
        let known = |action: &Action| action.key.as_deref() == Some(&key);
        if let Some(action) = mission.actions.iter().find(|action| known(action)) {
            id = action.id;
            return;
        }
        let asker = asker_of(by_session.as_deref(), &by);
        id = crate::missions::add(mission, goal, Origin::Asked, asker.clone(), at);
        if let Some(action) = mission.actions.iter_mut().find(|action| action.id == id) {
            action.key = Some(key.clone());
            (action.state, action.agent) = (Step::Doing, Some(launch));
            (action.started_by, action.started_at) = (Some(asker), Some(at));
        }
    })?;
    store.rewrite(&record.id, |record| {
        if let Some(handed) = &mut record.handed {
            handed.action = Some(id);
        }
    })?;
    Ok(id)
}

/// Hands the work of `session` over to the mission `to`, on the facts as they
/// are now. `Ok`: what was done, for the Journal and the answer.
#[allow(clippy::too_many_lines)] // one step after the other, under one lock
pub(crate) fn hand_over(
    shared: &Arc<Shared>,
    store: &LaunchStore,
    snapshot: &Snapshot,
    session: &str,
    to: Option<&str>,
    by: &By,
    dry_run: bool,
) -> Result<String, String> {
    // One at a time, and never while a place is given in a mission.
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    let is_closing = |name: &str| store.is_closing(name);
    let case = read(snapshot, &launches, &is_closing, session).map_err(|why| why.says())?;
    let said = |why: Refusal| why.says();
    let target = match (to, by) {
        (Some(wanted), _) => {
            named(&case, snapshot, &launches, &is_closing, wanted).map_err(said)?
        }
        (None, By::Setting) => match when::choose(&case.targets).map_err(said)? {
            Chosen::Sure(target) => target,
            Chosen::Candidate(target) => {
                return Err(format!(
                    "{} may take it, and nothing proves it: it is proposed to the person",
                    target.called
                ));
            }
            Chosen::Several(names) => return Err(several(&names)),
        },
        (None, By::Asked(_)) => match when::choose(&case.targets).map_err(said)? {
            Chosen::Sure(target) | Chosen::Candidate(target) => target,
            Chosen::Several(names) => return Err(several(&names)),
        },
    };
    if *by == By::Setting {
        when::alone(&case.left, &target).map_err(said)?;
    }
    let to_record = record_of(&launches, &target.name)
        .ok_or_else(|| Refusal::Unknown(target.called.clone()).says())?;
    let repo = (case.record.seat.as_ref())
        .and_then(|seat| record_of(&launches, &case.from).and_then(|from| tree_of(from, seat)))
        .map(|tree| real(&tree.repo));
    let mut trees = to_record.trees.iter().flatten();
    let tree = trees
        .find(|tree| Some(real(&tree.repo)) == repo)
        .ok_or_else(|| Refusal::OtherProject(target.called.clone()).says())?;
    let volee = crate::reports::program();
    let agents = &snapshot.agents;
    let who = agents.iter().find(|agent| agent.session_id == session);
    let who = who.map_or_else(|| case.left.agent.clone(), |agent| called(agent, agents));
    let because = target.because(&case.left.from);
    if dry_run {
        return Ok(format!(
            "Would hand {} over to {}: {} ({because}). No commit moves: it delivers them itself",
            case.left.agent,
            target.called,
            case.left.says(),
        ));
    }
    let now = now_ms();
    let coordinator = agents.iter().find(|agent| {
        agent.place == Place::Mission && agent.mission.as_deref() == Some(&target.name)
    });
    let above =
        (coordinator.map(|agent| agent.session_id.clone())).or_else(|| to_record.parent.clone());
    let above_name = above.as_ref().and_then(|id| {
        let mut all = agents.iter();
        all.find(|agent| agent.session_id == *id).map(display_name)
    });
    let reports_to =
        above_name.map_or_else(|| "the person".to_owned(), |name| format!("\"{name}\""));
    let asked_by = match by {
        By::Asked(asker) => whose(asker),
        By::Setting => "volee".to_owned(),
    };
    let text = words(&case, &target, tree, &reports_to, by);
    let seat = case.record.seat.clone().ok_or("it has no place")?;
    let handed = Handed {
        from: case.from.clone(),
        to: target.name.clone(),
        at: now,
        by: asked_by.clone(),
        by_session: match by {
            By::Asked(asker) => asker.session.clone(),
            By::Setting => Some(volee_proto::hand::BY_VOLEE.to_owned()),
        },
        parent: case.record.parent.clone(),
        seat: Some(seat.clone()),
        objective: case.record.objective.clone(),
        tip: case.tip.clone(),
        commits: case.left.commits,
        words: text,
        action: None,
        told: false,
        split: false,
    };
    let (parent, objective) = (to_record.parent.clone(), to_record.objective.clone());
    let place = Seat {
        branch: tree.branch.clone(),
        mission_folder: tree.folder.clone(),
        folder: seat.folder,
        // Its folder is no longer the worktree of its mission: it delivers.
        own: true,
        given_at: now,
    };
    // The one write that hands over: the mark and what it changes, together.
    let written = store.rewrite(&case.record.id, |record| {
        record.mission = Some(handed.to.clone());
        (record.parent, record.objective) = (parent, objective);
        record.seat = Some(place);
        record.handed = Some(handed);
    })?;
    if !written {
        return Err(format!(
            "the launch of {} was closed meanwhile",
            case.left.agent
        ));
    }
    let how = match by {
        By::Asked(_) => format!("asked by {asked_by}"),
        By::Setting => "by itself, as you set it".to_owned(),
    };
    let stays = if case.left.in_mission_folder {
        format!(
            " {} stays open: its own folder is where {} works, so volee does not close it. Close \
             it yourself once that work is delivered (space a c), which keeps what is not proven.",
            case.left.from, case.left.agent
        )
    } else {
        String::new()
    };
    let message = format!(
        "Handed {} over to {}: {} ({because}); {how}. No commit moved: it delivers them itself \
         with `volee deliver`, and reads that once at its next turn, without being woken: write \
         to it to start it.{stays} To go back: {}",
        case.left.agent,
        target.called,
        case.left.says(),
        command(&volee, &who, None),
    );
    journal(
        shared,
        case.project.as_deref().unwrap_or_default(),
        &target.name,
        *by == By::Setting,
        &message,
    );
    shared
        .practice
        .withdraw(volee_core::practice::HAND_OVER, &subject(session));
    // What is left of it: done again at the next look when the daemon dies here.
    finish(shared, store);
    crate::ui::launches_changed(shared);
    Ok(message)
}

fn several(names: &[String]) -> String {
    format!(
        "{} could each take it, and nothing says which: name one, `volee mission handover \
         <agent> <mission>`",
        names.join(", ")
    )
}

/// The subject of its advice.
pub(crate) fn subject(session: &str) -> volee_core::practice::Subject {
    volee_core::practice::Subject::Agent(session.to_owned())
}

/// Gives each agent that was handed over what its mark still asks for: its
/// action in the mission it joined, then the words it reads once. Each is done
/// once, so a daemon that died between two writes loses nothing.
pub(crate) fn finish(shared: &Shared, store: &LaunchStore) {
    let Ok(launches) = store.open() else { return };
    let marked = launches.iter().filter(|record| {
        (record.handed.as_ref()).is_some_and(|handed| handed.action.is_none() || !handed.told)
    });
    for record in marked {
        let Some(handed) = &record.handed else {
            continue;
        };
        if handed.action.is_none() {
            let short: String = handed.tip.chars().take(7).collect();
            let goal = format!(
                "Deliver what {} left of {}: {} commit{} up to {short}",
                record.name,
                handed.from,
                handed.commits,
                if handed.commits == 1 { "" } else { "s" },
            );
            if let Err(why) = give_action(store, record, &goal) {
                tracing::warn!(launch = record.id, %why, "a handed over agent has no action yet");
                continue;
            }
        }
        let Some(session) = &record.session_id else {
            continue;
        };
        if !handed.told {
            // Read again: its action has its number now.
            let action = (store.open().ok())
                .and_then(|all| all.into_iter().find(|one| one.id == record.id))
                .and_then(|one| one.handed.and_then(|handed| handed.action));
            let Some(action) = action else { continue };
            let named = format!("{}/{action}", handed.to);
            let words = handed.words.replace(volee_proto::hand::ACTION, &named);
            tell(shared, session, words);
            let told = store.rewrite(&record.id, |record| {
                if let Some(handed) = &mut record.handed {
                    handed.told = true;
                }
            });
            if let Err(why) = told {
                tracing::warn!(launch = record.id, %why, "a handed over agent may be told twice");
            }
        }
    }
}

/// Takes a hand over back: the launch is put back from its mark.
pub(crate) fn back(
    shared: &Arc<Shared>,
    store: &LaunchStore,
    snapshot: &Snapshot,
    session: &str,
    by: &Asker,
) -> Result<String, String> {
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let launches = store.open()?;
    let agents = &snapshot.agents;
    let agent = agents.iter().find(|agent| agent.session_id == session);
    let record = agent.and_then(|agent| launch_of(&launches, agent));
    let (Some(agent), Some(record)) = (agent, record) else {
        return Err("volee holds no launch of that agent".to_owned());
    };
    let name = display_name(agent);
    let Some(handed) = record.handed.clone() else {
        return Err(format!(
            "{name} was not handed over: there is nothing to go back to"
        ));
    };
    if handed.split {
        return Err(format!(
            "{name} came with its action, which goes back with it: {} mission split {}/{} --into {}",
            crate::reports::program(),
            shown(snapshot, &handed.to),
            handed.action.unwrap_or_default(),
            shown(snapshot, &handed.from),
        ));
    }
    if record_of(&launches, &handed.from).is_none() {
        return Err(format!(
            "the mission {} was closed since: {name} stays a worker of {}",
            handed.from, handed.to
        ));
    }
    if store.is_closing(&handed.from) || store.is_closing(&handed.to) {
        return Err("one of the two missions is being closed".to_owned());
    }
    // Only between two turns, as the hand over itself.
    when::at_rest(agent, snapshot).map_err(|why| why.says())?;
    // What it delivered there since stays there: git is only read.
    let delivered = record.seat.as_ref().and_then(|seat| {
        let head = GitCli::new().head(&seat.folder).ok()??;
        left::beyond(&seat.folder, &head, &[&local(&seat.branch)]).ok()
    });
    let mark = handed.clone();
    let written = store.rewrite(&record.id, |record| {
        record.mission = Some(mark.from);
        (record.parent, record.objective) = (mark.parent, mark.objective);
        (record.seat, record.handed) = (mark.seat, None);
        record.taken_back = Some(now_ms());
    })?;
    if !written {
        return Err(format!("the launch of {name} was closed meanwhile"));
    }
    // Its action there goes with it, unless it said that it is done.
    let key = action_key(&record.id, handed.at);
    if let Some(mission) = record_of(&launches, &handed.to) {
        store.rewrite(&mission.id, |mission| {
            mission
                .actions
                .retain(|action| action.key.as_deref() != Some(&key) || action.state == Step::Done);
        })?;
    }
    let who = whose(by);
    tell(
        shared,
        session,
        format!(
            "From volee (said once): {who} took your hand over back. You are a worker of the \
             mission \"{}\" again, as before, and the action you were given in \"{}\" is gone. \
             Nothing was moved or undone in git: what you delivered there stays there.",
            handed.from, handed.to
        ),
    );
    let stays = match delivered {
        Some(0) => format!(
            " Its commits are in the branch of {} already, and stay there: nothing is undone in \
             git.",
            handed.to
        ),
        _ => String::new(),
    };
    let message = format!(
        "{name} is a worker of {} again: {who} took its hand over to {} back. It is told once, \
         at its next turn, and no commit moved.{stays}",
        shown(snapshot, &handed.from),
        shown(snapshot, &handed.to),
    );
    journal(
        shared,
        agent.repo.as_deref().unwrap_or_default(),
        &handed.from,
        false,
        &message,
    );
    crate::ui::launches_changed(shared);
    Ok(message)
}

/// Whoever leads both missions hands an agent over between them: the person,
/// or a lead above both. Never a coordinator, and never the agent itself.
fn may(
    snapshot: &Snapshot,
    launches: &[LaunchRecord],
    caller: &Caller,
    missions: &[&str],
) -> Result<(), String> {
    for name in missions {
        if let Some(mission) = record_of(launches, name) {
            let led = crate::missions::led(mission, snapshot);
            may_lead(
                snapshot,
                caller,
                &led,
                true,
                "hands an agent over to another mission",
            )?;
        }
    }
    Ok(())
}

/// `mission.hand_over`.
pub(crate) async fn asked(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: HandOverParams,
) -> Result<Acted, DaemonError> {
    let (caller, snapshot) = caller_of(shared, peer, params.by.clone()).await;
    let store = crate::ui::launch_store(shared)?;
    let shared = Arc::clone(shared);
    blocking(move || {
        let done = (|| {
            let session = crate::ui::session_named(&params.agent, &snapshot)?;
            let launches = store.open()?;
            let agent = snapshot.agents.iter().find(|a| a.session_id == session);
            let record = agent.and_then(|agent| launch_of(&launches, agent));
            let mark = record.and_then(|record| record.handed.as_ref());
            // The mission it is of, the one it goes to, and the one it came from.
            let mut missions: Vec<&str> = Vec::new();
            missions.extend(record.and_then(|record| record.mission.as_deref()));
            missions.extend(params.to.as_deref());
            missions.extend(mark.map(|mark| mark.from.as_str()));
            may(&snapshot, &launches, &caller, &missions)?;
            let by = asker(&snapshot, &caller);
            if params.back {
                return back(&shared, &store, &snapshot, &session, &by);
            }
            let to = params.to.as_deref();
            // A lead is above the mission it names only once that one is chosen.
            let done = hand_over(
                &shared,
                &store,
                &snapshot,
                &session,
                to,
                &By::Asked(by),
                params.dry_run || (to.is_none() && caller != Caller::Person),
            )?;
            if to.is_none() && caller != Caller::Person && !params.dry_run {
                return Err(format!("name the mission it goes to. {done}"));
            }
            Ok(done)
        })();
        match done {
            Ok(message) => Acted { ok: true, message },
            Err(message) => Acted { ok: false, message },
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list and the reminder name who really handed over: a lead by its
    /// session, volee by the setting, and the person only for their own.
    #[test]
    fn the_action_of_a_hand_over_says_who_really_asked() {
        assert!(asker_of(None, "the person").is_person());
        let lead = asker_of(Some("s-lead"), "boss");
        assert_eq!(lead, Asker::agent("s-lead", "boss"));
        let volee = asker_of(Some(volee_proto::hand::BY_VOLEE), "volee");
        assert!(!volee.is_person());
        assert_eq!(volee.spoken(), "volee");
        // What volee wrote, whoever it says asked, never makes a mission sure.
        let written = Action {
            id: 4,
            goal: "Deliver what wren left of refunds/2".to_owned(),
            origin: Origin::Asked,
            by: asker_of(None, "the person"),
            key: Some(action_key("l1", 5)),
            ..Action::default()
        };
        assert_eq!(when::asked_in(&[written], &["refunds"]), (None, None));
    }
}
