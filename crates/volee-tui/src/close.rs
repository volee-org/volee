//! Closing a mission (ADR 0028), for the interface (`space a c`) and the
//! command (`volee mission close`): one rule, one plan, one way to do it.
//!
//! The refusal is `volee_proto::mission`, shared with the daemon. What
//! follows is the client's work, as for ending an agent (ADR 0020):
//!
//! 1. the agents of the mission that are not at work are stopped, through the
//!    same safe path as `space a k`: only a session found for sure is
//!    touched, the others are left and named;
//! 2. a worker's worktree is removed only by the Worktrees rule (ADR 0006):
//!    work proven delivered, clean tree, no agent inside; else it stays, with
//!    the reason;
//! 3. with a worktree goes the local branch volee created for it, when its
//!    content is proven in the base (ADR 0035); any other branch stays;
//! 4. the daemon records the mission as closed. The workers that stay move
//!    under the lead.
//!
//! [`plan`] decides, from facts, without touching anything: it is what
//! `--dry-run` and the confirmation window show. [`run`] does it.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use volee_git::sensitive::{self, Sensitive};
use volee_mux::Vars;
use volee_proto::act::{
    BranchFate, ListWorktrees, TidyWorktree, WorktreeList, WorktreeRow, WorktreesList,
    WorktreesTidy,
};
use volee_proto::blocking::{self, BlockingError};
use volee_proto::methods::Empty;
use volee_proto::mission::{display_name, frozen, frozen_line, parts, refusal, resumed};
use volee_proto::records::{CloseMissionParams, EndingParams, LaunchRecord, RecordsCloseMission};
use volee_proto::ui::{AgentPanes, PaneParams, Place, Snapshot, UiAgent, UiSubscribe};
use volee_proto::work::{self, Action, VersionCard};

use crate::end::{self, Target};

use decide::Open;
use programs::{Program, Ties};

/// What the client needs to reach the machine.
#[derive(Clone, Debug)]
pub struct Reach {
    /// The daemon's socket.
    pub socket: PathBuf,
    /// The person's home, for the multiplexers' settings.
    pub home: PathBuf,
    /// The Claude Code program.
    pub claude: String,
    /// The environment the multiplexers are found from.
    pub env: Vars,
    /// How the running programs are read.
    pub machine: programs::ReadMachine,
}

/// An agent to stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    /// Its name.
    pub name: String,
    /// Its session.
    pub session: String,
    /// Where it works.
    pub cwd: PathBuf,
    /// How it is ended, found for sure.
    pub target: Target,
}

/// Something left alone, and why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Note {
    /// The agent, or the worker whose worktree it is.
    pub name: String,
    /// The branch, when it is about a worktree.
    pub branch: Option<String>,
    /// Why.
    pub why: String,
    /// What names this item in `--remove`, when it is kept for something the
    /// person alone may give up: ignored files nothing else holds.
    pub consent: Option<String>,
    /// Only a proof is missing: what the person may decide of it.
    pub open: Option<Open>,
}

/// A worktree to remove once its agents are gone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tidy {
    /// The workers it holds.
    pub name: String,
    /// The repository's main checkout.
    pub repo: PathBuf,
    /// The worktree.
    pub path: PathBuf,
    /// Its branch.
    pub branch: String,
    /// What becomes of its local branches: planned, then done.
    pub branches: Vec<BranchFate>,
    /// The person agreed, by name, to lose the ignored files it holds.
    pub consented: bool,
}

impl Tidy {
    /// The note that says why it stays after all.
    fn stays(&self, why: String) -> Note {
        Note {
            name: self.name.clone(),
            branch: Some(self.branch.clone()),
            why,
            ..Note::default()
        }
    }
}

/// What closing a mission will do, decided before it does anything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The mission.
    pub mission: String,
    /// What people call it, when that is another name (ADR 0068).
    pub called: Option<String>,
    /// What was asked in it and nobody said to be done.
    pub undone: Vec<Action>,
    /// How many opinions its agents asked for that the person did not give: they
    /// end with it (ADR 0072).
    pub unanswered: usize,
    /// Agents to stop.
    pub stop: Vec<Stop>,
    /// Agents volee cannot place with certainty: not touched.
    pub untouched: Vec<Note>,
    /// Worktrees to remove.
    pub tidy: Vec<Tidy>,
    /// Worktrees that stay, with the reason.
    pub kept: Vec<Note>,
    /// Which of those the person decides of the keys are on.
    pub on: usize,
    /// The workers that stay, which move under the lead.
    pub under_lead: Vec<String>,
    /// Who stands for the worktree of the mission if it stays: a worker in it,
    /// else the coordinator. A second close finds the mission by them.
    pub stands: Option<String>,
    /// The mission is closed already: this takes up what that close left.
    pub resumed: bool,
    /// Coordinators listed as working that seem frozen: closing past them
    /// needs the person's confirmation.
    pub frozen: Vec<String>,
    /// The processes of the agents to stop: what runs under them is read
    /// before they are stopped.
    pub roots: Vec<u32>,
    /// The launches of the mission's agents that are stopped or ended.
    pub launches: Vec<String>,
    /// Those that live and are not stopped, by session. The report names them,
    /// and the daemon refuses the close when another one lives.
    pub leaves: Vec<String>,
    /// The sessions of those agents, those they had before too.
    pub sessions: Vec<String>,
    /// The programs left in the terminals they were moved out of with the left
    /// arrow: only the person closes those.
    pub terminals: Vec<u32>,
    /// The worktrees of the mission's agents, those that stay too.
    pub places: Vec<PathBuf>,
    /// Programs tied to the mission, as far as the plan could see (set where
    /// the machine is read, `plan_for`), and whether each is stopped.
    pub programs: Vec<Program>,
}

/// What was done, or what would be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The mission.
    pub mission: String,
    /// What people call it, when that is another name.
    pub called: Option<String>,
    /// Nothing was done: this is what would.
    pub dry_run: bool,
    /// The mission was closed already: this is about what that close left.
    pub resumed: bool,
    /// What was asked and nobody said to be done, closed past on confirmation.
    pub undone: Vec<Action>,
    /// How many opinions were asked for in it and not given.
    pub unanswered: usize,
    /// Agents stopped.
    pub stopped: Vec<String>,
    /// Agents left alone, with why.
    pub untouched: Vec<Note>,
    /// Worktrees removed.
    pub tidied: Vec<Tidy>,
    /// Worktrees kept, with why.
    pub kept: Vec<Note>,
    /// What was done of the work nothing proves, as the person decided.
    pub decided: Vec<String>,
    /// Worktrees the daemon was asked to remove without saying what it did.
    pub unknown: Vec<Note>,
    /// Coordinators that seemed frozen, closed past on confirmation.
    pub frozen: Vec<String>,
    /// Programs the mission had left running, stopped.
    pub ended: Vec<Program>,
    /// Programs that seem left by the mission and still run: not proven its
    /// own, or that did not quit.
    pub left: Vec<Program>,
    /// The mission is closed, and none of its agents stays with what was kept:
    /// a second close would not find it.
    pub adrift: bool,
}

/// The text Claude Code's listing gives for a session that ended.
pub(crate) const ENDED: &str = "Claude Code no longer lists it";

/// What the plan reads of the machine, so that it can be decided without
/// touching it.
#[allow(missing_debug_implementations)] // It holds closures.
pub struct Machine<'a> {
    /// The worktrees.
    pub rows: &'a [WorktreeRow],
    /// How an agent is ended, or why it cannot be.
    pub find: &'a dyn Fn(&UiAgent) -> Result<Target, String>,
    /// What a worktree holds that would be lost with it.
    pub inspect: &'a dyn Fn(&WorktreeRow) -> Sensitive,
}

/// Whether the person named this worktree to give up what it holds: by the
/// name of one of its workers, its branch or the name of its folder.
fn allowed(allow: &[String], names: &str, row: &WorktreeRow) -> bool {
    let folder = row
        .path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned());
    allow.iter().any(|wanted| {
        names.split(", ").any(|name| name == wanted)
            || row.branch.as_ref() == Some(wanted)
            || folder.as_ref() == Some(wanted)
    })
}

/// What is said, for a worktree kept for what the plain rule says, of what it
/// holds: how many, and where.
fn detailed(why: String, sensitive: &Sensitive) -> String {
    if why.starts_with("uncommitted changes") && !sensitive.changes_words().is_empty() {
        format!("{why}: {}", sensitive.changes_words())
    } else if why.starts_with("no proof") && sensitive.ahead > 0 {
        let commits = if sensitive.ahead == 1 {
            "commit"
        } else {
            "commits"
        };
        let then = if why.contains(": ") { ";" } else { ":" };
        format!(
            "{why}{then} {} {commits} the base does not have",
            sensitive.ahead
        )
    } else {
        why
    }
}

/// Decides what closing `mission` does. `Err` carries the refusal, one line
/// each. `machine` says how an agent is ended, what the worktrees are and what
/// they hold; `caller` is the session that asks, which is never stopped;
/// `allow` names the worktrees whose ignored files the person agreed to lose.
///
/// # Errors
///
/// The lines of the refusal, when an agent of the mission works or waits.
#[allow(clippy::too_many_lines)] // One decision, in the order it is made.
pub fn plan(
    snapshot: &Snapshot,
    mission: &str,
    caller: Option<&str>,
    machine: &Machine,
    allow: &[String],
) -> Result<Plan, Vec<String>> {
    let (rows, find) = (machine.rows, machine.find);
    // Only what really holds it open: a frozen coordinator is a confirmation
    // the person gives, said by the plan.
    if let Some(lines) = refusal(snapshot, mission, true) {
        return Err(lines);
    }
    let mut plan = Plan {
        mission: mission.to_owned(),
        called: Some(volee_proto::mission::called(&snapshot.missions, mission))
            .filter(|called| *called != mission)
            .map(str::to_owned),
        resumed: resumed(snapshot, mission),
        frozen: frozen(snapshot, mission),
        undone: asked_in(snapshot, mission, work::undone),
        ..Plan::default()
    };
    // A lead is never part of what closing tidies.
    let agents: Vec<&UiAgent> = parts(snapshot, mission)
        .into_iter()
        .filter(|a| a.place != Place::Lead)
        .collect();
    let mut unplaced: Vec<&str> = Vec::new();
    // Ended, though the snapshot and the worktrees still show them.
    let mut ended: Vec<&UiAgent> = Vec::new();
    for agent in agents.iter().filter(|a| a.alive) {
        let name = display_name(agent);
        if caller == Some(agent.session_id.as_str()) {
            plan.untouched.push(Note {
                name,
                branch: None,
                why: "it is the one that asks".to_owned(),
                ..Note::default()
            });
            unplaced.push(&agent.session_id);
            plan.leaves.push(agent.session_id.clone());
            continue;
        }
        match find(agent) {
            Ok(target) => plan.stop.push(Stop {
                name,
                session: agent.session_id.clone(),
                cwd: agent.cwd.clone(),
                target,
            }),
            // It ended since the snapshot.
            Err(why) if why.starts_with(ENDED) => ended.push(agent),
            Err(why) => {
                plan.untouched.push(Note {
                    name,
                    branch: None,
                    why,
                    ..Note::default()
                });
                unplaced.push(&agent.session_id);
                // The card of one that is being launched is no agent yet.
                if agent.preparation.is_none() {
                    plan.leaves.push(agent.session_id.clone());
                }
            }
        }
    }
    plan.roots = agents
        .iter()
        .filter(|a| plan.stop.iter().any(|s| s.session == a.session_id))
        .filter_map(|a| a.pid)
        .collect();
    let gone: Vec<&&UiAgent> = agents
        .iter()
        .filter(|a| {
            !a.alive
                || plan.stop.iter().any(|s| s.session == a.session_id)
                || ended.iter().any(|e| e.session_id == a.session_id)
        })
        .collect();
    plan.launches = gone.iter().filter_map(|a| a.launch.clone()).collect();
    plan.sessions = gone.iter().flat_map(|a| sessions_of(a)).collect();
    plan.terminals = gone.iter().flat_map(|a| terminals_of(a)).collect();
    let ended: Vec<String> = ended.into_iter().map(display_name).collect();
    let stopping: Vec<&str> = plan
        .stop
        .iter()
        .map(|s| s.name.as_str())
        .chain(ended.iter().map(String::as_str))
        .collect();
    plan.places = agents
        .iter()
        .filter_map(|agent| Some((agent, place_of(agent, rows)?)))
        .filter(|(agent, row)| !row.main && known(agent, row, mission))
        .map(|(_, row)| row)
        .map(|row| row.path.clone())
        .collect();
    let branch = format!("mission/{mission}");
    // The worktrees already judged, and whether each stays.
    let mut seen: Vec<(&Path, bool)> = Vec::new();
    for agent in &agents {
        let Some(row) = place_of(agent, rows) else {
            continue;
        };
        let name = display_name(agent);
        let mut stays = unplaced.contains(&agent.session_id.as_str());
        let sure = known(agent, row, mission);
        if !row.main && !sure {
            // It may be anybody's: it is neither judged nor offered.
            if agent.place == Place::Worker {
                plan.kept.push(Note {
                    name,
                    branch: row.branch.clone(),
                    why: "volee is not sure that it works there, so it may be somebody \
                          else's. Worktrees is where to remove it"
                        .to_owned(),
                    ..Note::default()
                });
                stays = true;
            }
        } else if row.main {
            // Taken up again, only what can still be tidied counts. The worktree
            // of a worker that was released is gone: nothing of it was kept.
            let gone = agent.folder().starts_with(row.path.join(WORKTREES));
            if agent.place == Place::Worker && !plan.resumed && !gone {
                plan.kept.push(Note {
                    name,
                    branch: agent.branch.clone(),
                    why: "it works in the main checkout, which is never removed".to_owned(),
                    ..Note::default()
                });
                stays = true;
            }
        } else if let Some((_, kept)) = seen.iter().find(|(path, _)| *path == row.path.as_path()) {
            // The same worktree, another of its workers: it stays with it.
            stays = *kept;
        } else {
            let names = names_in(&agents, row);
            let others: Vec<String> = agents
                .iter()
                .filter(|a| a.place == Place::Worker && !a.folder().starts_with(&row.path))
                .map(|a| display_name(a))
                .collect();
            match judge(row, names, (&stopping, &others), machine, allow).named_for(row, &branch) {
                Judged::Kept(note) => {
                    plan.kept.push(note);
                    stays = true;
                }
                Judged::Tidy(tidy) => plan.tidy.push(tidy),
            }
            seen.push((&row.path, stays));
        }
        if stays && agent.place == Place::Worker {
            plan.under_lead.push(agent.session_id.clone());
        }
    }
    // The branch of the mission goes last: the others are proven in it. Its
    // worktree may have no worker left, and that of a released worker may have
    // stayed (ADR 0050).
    for row in rows.iter().filter(|row| {
        row.mission.as_deref() == Some(mission)
            && (row.branch.as_ref() == Some(&branch) || row.base.as_ref() == Some(&branch))
            && !seen.iter().any(|(path, _)| *path == row.path.as_path())
    }) {
        match judge(row, consent_word(row), (&stopping, &[]), machine, allow) {
            Judged::Kept(note) => plan.kept.push(note),
            Judged::Tidy(tidy) => plan.tidy.push(tidy),
        }
        plan.places.push(row.path.clone());
    }
    plan.tidy.sort_by_key(|tidy| tidy.branch == branch);
    // Its workers may all be released: the coordinator is what a second close
    // finds the mission by.
    let coordinator = agents
        .iter()
        .find(|a| a.place == Place::Mission && caller != Some(a.session_id.as_str()))
        .map(|a| a.session_id.clone());
    if !plan.kept.is_empty() && plan.under_lead.is_empty() {
        plan.under_lead.extend(coordinator.clone());
    }
    let inside = agents.iter().find(|a| {
        let place = place_of(a, rows).filter(|_| a.place == Place::Worker);
        place.is_some_and(|row| row.branch.as_ref() == Some(&branch))
    });
    plan.stands = inside.map(|a| a.session_id.clone()).or(coordinator);
    // A coordinator that cannot be placed stays too, for a second close; the
    // one that asks is only itself.
    for agent in agents
        .iter()
        .filter(|a| a.alive && caller != Some(a.session_id.as_str()))
    {
        if unplaced.contains(&agent.session_id.as_str())
            && !plan.under_lead.contains(&agent.session_id)
        {
            plan.under_lead.push(agent.session_id.clone());
        }
    }
    let ends = |session: &String| {
        agents.iter().any(|a| a.session_id == *session) && !plan.under_lead.contains(session)
    };
    let asked = snapshot.opinions.iter();
    plan.unanswered = asked
        .filter(|one| one.session_id.as_ref().is_some_and(ends))
        .count();
    Ok(plan)
}

/// The actions of `mission` that `which` takes, told whether its version is out.
fn asked_in(
    snapshot: &Snapshot,
    mission: &str,
    which: fn(&[Action], bool) -> Vec<&Action>,
) -> Vec<Action> {
    let mut cards = snapshot.missions.iter();
    let card = cards.find(|m| m.name == mission && m.closed_on.is_none());
    card.map_or_else(Vec::new, |card| {
        let released = card.version.as_ref().is_some_and(VersionCard::released);
        which(&card.actions, released)
            .into_iter()
            .cloned()
            .collect()
    })
}

/// Where the worktrees of agents are, in the main checkout.
const WORKTREES: &str = ".claude/worktrees";

/// Whether it is known that an agent of `mission` works in `row`: volee made
/// that worktree for the mission, or the agent was given it or started in it.
/// The directory of a last command proves nothing.
fn known(agent: &UiAgent, row: &WorktreeRow, mission: &str) -> bool {
    !agent.place_guessed || row.mission.as_deref() == Some(mission)
}

/// A repository of the mission git did not answer for. It lists the main checkout of
/// each one it answers for: without a row, nothing is known of a repository, whether
/// or not the daemon says why.
fn silent_for(snapshot: &Snapshot, mission: &str, listed: &WorktreeList) -> Option<PathBuf> {
    let same = |a: &Path, b: &Path| {
        a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
    };
    let cards = snapshot.missions.iter().filter(|card| card.name == mission);
    let trees = cards
        .flat_map(|card| &card.trees)
        .filter(|tree| tree.folder.is_dir())
        .map(|tree| tree.repo.clone());
    let agents = parts(snapshot, mission)
        .into_iter()
        .filter(|agent| agent.place != Place::Lead)
        .filter_map(|agent| match place_of(agent, &listed.rows) {
            Some(row) => Some(row.repo.clone()),
            None if agent.folder().is_dir() => volee_git::main_checkout(agent.folder()),
            None => None,
        });
    let mut its = trees.chain(agents);
    its.find(|repo| {
        listed.silent.iter().any(|silent| same(silent, repo))
            || !listed.rows.iter().any(|row| same(&row.repo, repo))
    })
}

/// The worktree an agent works in, never that of its last command only.
fn place_of<'a>(agent: &UiAgent, rows: &'a [WorktreeRow]) -> Option<&'a WorktreeRow> {
    rows.iter()
        .filter(|row| agent.folder().starts_with(&row.path))
        .max_by_key(|row| row.path.components().count())
}

/// What closing does with one worktree.
enum Judged {
    Kept(Note),
    Tidy(Tidy),
}

impl Judged {
    /// The worktree of the mission is nobody's: it goes by the name of the
    /// mission, its folder, whoever works in it.
    fn named_for(mut self, row: &WorktreeRow, branch: &str) -> Self {
        if row.branch.as_deref() == Some(branch) {
            match &mut self {
                Self::Kept(Note { name, .. }) | Self::Tidy(Tidy { name, .. }) => {
                    *name = consent_word(row);
                }
            }
        }
        self
    }
}

/// Judges one worktree of the mission: the Worktrees rule, then what it holds
/// that git ignores, which only the person may give up.
fn judge(
    row: &WorktreeRow,
    names: String,
    (stopping, others): (&[&str], &[String]),
    machine: &Machine,
    allow: &[String],
) -> Judged {
    let sensitive = (machine.inspect)(row);
    if let Some(why) = still_kept(row, stopping) {
        let landed = WorktreeRow {
            delivered: Some(String::new()),
            ..row.clone()
        };
        let only_proof = !row.unread
            && still_kept(&landed, stopping).is_none()
            && sensitive.lost_words().is_none();
        return Judged::Kept(Note {
            open: decide::open(row, only_proof, others),
            name: names,
            branch: row.branch.clone(),
            why: detailed(why, &sensitive),
            ..Note::default()
        });
    }
    let lost = sensitive.lost_words();
    let consented = lost.is_some();
    let unknown = sensitive.unknown().is_some();
    if let Some(why) = lost.filter(|_| unknown || !allowed(allow, &names, row)) {
        // Clean to git, but not empty: only the person may give it up, and nobody
        // what is not known.
        return Judged::Kept(Note {
            name: names,
            branch: row.branch.clone(),
            why,
            consent: (!unknown).then(|| consent_word(row)),
            open: None,
        });
    }
    Judged::Tidy(Tidy {
        name: names,
        repo: row.repo.clone(),
        path: row.path.clone(),
        branch: row.branch.clone().unwrap_or_default(),
        branches: row.branches.clone(),
        consented,
    })
}

/// What names a worktree in `--remove`: its folder.
fn consent_word(row: &WorktreeRow) -> String {
    row.path.file_name().map_or_else(
        || row.path.display().to_string(),
        |f| f.to_string_lossy().into_owned(),
    )
}

/// The names of the mission's agents that work in `row`.
fn names_in(agents: &[&UiAgent], row: &WorktreeRow) -> String {
    let names: Vec<String> = agents
        .iter()
        .filter(|a| a.folder().starts_with(&row.path))
        .map(|a| display_name(a))
        .collect();
    names.join(", ")
}

/// Why the worktree would stay once `stopping` agents are gone: the rule of
/// the Worktrees view (`WorktreeRow::why_kept`, the daemon's too), with those
/// agents counted out. The daemon judges again right before removing.
fn still_kept(row: &WorktreeRow, stopping: &[&str]) -> Option<String> {
    // The daemon's reason, when it is a lock, is the lock's own words.
    let locked = row
        .kept_because
        .as_deref()
        .and_then(|why| why.strip_prefix("locked"))
        .map(str::trim);
    row.why_kept(locked, stopping)
}

impl Plan {
    /// The mission, as people call it.
    pub(crate) fn named(&self) -> &str {
        self.called.as_deref().unwrap_or(&self.mission)
    }

    /// What ties a program to this close; `others` are the other living
    /// agents.
    fn ties(&self, others: Vec<u32>) -> Ties {
        Ties {
            roots: self.roots.clone(),
            launches: self.launches.clone(),
            sessions: self.sessions.clone(),
            trees: self.trees(),
            places: self.places.clone(),
            others,
        }
    }

    /// The worktrees to remove, where a program may run.
    #[must_use]
    pub fn trees(&self) -> Vec<PathBuf> {
        self.tidy.iter().map(|t| t.path.clone()).collect()
    }

    /// Whether there is nothing to stop, tidy or keep.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.stop.is_empty()
            && self.tidy.is_empty()
            && self.kept.is_empty()
            && self.untouched.is_empty()
            && self.undone.is_empty()
            && !self.programs.iter().any(|p| p.proven)
    }

    /// What would happen, as a report.
    #[must_use]
    pub fn expected(&self) -> Report {
        Report {
            mission: self.mission.clone(),
            called: self.called.clone(),
            dry_run: true,
            resumed: self.resumed,
            undone: self.undone.clone(),
            unanswered: self.unanswered,
            stopped: self.stop.iter().map(|s| s.name.clone()).collect(),
            untouched: self.untouched.clone(),
            tidied: self.tidy.clone(),
            kept: self.kept.clone(),
            decided: Vec::new(),
            unknown: Vec::new(),
            frozen: self.frozen.clone(),
            ended: self.programs.iter().filter(|p| p.proven).cloned().collect(),
            left: self
                .programs
                .iter()
                .filter(|p| !p.proven)
                .cloned()
                .collect(),
            adrift: false,
        }
    }
}

impl Report {
    /// The mission, as people call it.
    fn named(&self) -> &str {
        self.called.as_deref().unwrap_or(&self.mission)
    }

    /// The report in words, a line per thing.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let (closed, stopped, tidied) = if self.dry_run {
            ("Would close", "Would stop", "Would remove the worktree of")
        } else {
            ("Closed", "Stopped", "Removed the worktree of")
        };
        let nothing = self.stopped.is_empty()
            && self.tidied.is_empty()
            && self.kept.is_empty()
            && self.unknown.is_empty()
            && self.untouched.is_empty()
            && self.decided.is_empty()
            && self.ended.is_empty()
            && self.seem_left().next().is_none();
        let mut lines = vec![match (self.resumed, nothing) {
            (true, true) => format!(
                "The mission {} is already closed, and it left nothing to tidy.",
                self.named()
            ),
            (true, false) => format!(
                "The mission {} is already closed: this takes up what it left.",
                self.named()
            ),
            (false, _) => format!("{closed} the mission {}.", self.named()),
        }];
        for name in &self.frozen {
            lines.push(if self.dry_run {
                format!(
                    "Needs your confirmation: {} It is closed past only with `--frozen`, \
                     or Enter in the window.",
                    frozen_line(name)
                )
            } else {
                format!("{name} seemed frozen: closed past it on your confirmation.")
            });
        }
        lines.extend(self.opinions_line().map(|line| format!("{line}.")));
        lines.extend(self.action_lines());
        if !self.stopped.is_empty() {
            lines.push(format!("{stopped}: {}.", self.stopped.join(", ")));
        }
        for tidy in &self.tidied {
            if tidy.branches.is_empty() {
                lines.push(format!(
                    "{tidied}: {} (branch {} stays).",
                    tidy.name, tidy.branch
                ));
            } else {
                lines.push(format!("{tidied}: {}.", tidy.name));
            }
            lines.extend(tidy.branches.iter().map(|b| self.branch_line(b)));
        }
        lines.extend(self.program_lines());
        // Each ends with a command to paste.
        lines.extend(self.decided.iter().cloned());
        for note in &self.kept {
            let branch = note
                .branch
                .as_ref()
                .map_or_else(String::new, |b| format!(" (branch {b})"));
            lines.push(format!(
                "Kept the worktree of {}{branch}: {}.",
                note.name, note.why
            ));
            if let Some(word) = note.consent.as_ref().filter(|_| !self.adrift) {
                lines.push(format!(
                    "  To remove it anyway, and lose that: {} mission close {} --remove {word}",
                    volee_proto::command_name(),
                    self.mission
                ));
            }
        }
        for note in &self.unknown {
            lines.push(format!(
                "Not known: the worktree of {}: {}.",
                note.name, note.why
            ));
        }
        for note in &self.untouched {
            lines.push(format!("Not touched: {}: {}", note.name, note.why));
        }
        let stays = [&self.kept, &self.unknown, &self.untouched]
            .iter()
            .any(|notes| !notes.is_empty());
        if self.adrift {
            lines.push(
                "Worktrees is where to remove what was kept, once its reason is gone.".to_owned(),
            );
        } else if stays && !self.dry_run {
            lines.push(format!(
                "What stays can be taken up later, once its reason is gone: {} mission close {}",
                volee_proto::command_name(),
                self.mission
            ));
        }
        lines
    }

    /// Everything that was done, then the error that ended the close: what
    /// was stopped or removed is never lost with it.
    fn unfinished(&self, error: &str) -> String {
        let nothing = self.stopped.is_empty()
            && self.ended.is_empty()
            && self.tidied.is_empty()
            && self.unknown.is_empty()
            && self.decided.is_empty();
        if nothing {
            let stay = self.untouched.iter();
            let stay = stay.map(|note| format!("\nNot touched: {}: {}", note.name, note.why));
            return error.to_owned() + &stay.collect::<String>();
        }
        // The daemon speaks of its own part: something changed before it.
        let error = error
            .strip_prefix(volee_proto::mission::NOT_CLOSED)
            .map_or(error, str::trim_start);
        // The first line says that the mission is closed: it is not.
        let mut lines: Vec<String> = self.lines().into_iter().skip(1).collect();
        lines.insert(0, "Done before the close failed:".to_owned());
        lines.push(format!("The close is not finished: {error}"));
        lines.push("Close it again to take up the rest.".to_owned());
        lines.join("\n")
    }

    /// The programs to tell of. Claude Code's own serve every session and end by
    /// themselves: nobody left them, and nobody should be told to kill them.
    /// What keeps a worktree is said with that worktree.
    fn seem_left(&self) -> impl Iterator<Item = &Program> {
        self.left.iter().filter(|p| !programs::claude_code(p))
    }

    /// What is said of the programs: stopped, or still running and why.
    fn program_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for program in &self.ended {
            let line = program.line();
            lines.push(if self.dry_run {
                format!("Would stop, if it outlives its agent: {line}.")
            } else {
                format!("Stopped a program the mission had left: {line}.")
            });
        }
        for program in self.seem_left() {
            let line = program.line();
            if let Some(why) = &program.failed {
                lines.push(format!("Still running: {line}: {why}."));
                continue;
            }
            lines.push(if self.dry_run {
                format!("Runs now and seems left by the mission, but nothing proves it: {line}.")
            } else {
                format!("Still running, seems left by the mission, not stopped: {line}.")
            });
            lines.push(format!("  To stop it yourself: kill {}", program.pid));
        }
        lines
    }

    /// What is said of the opinions nobody gave.
    fn opinions_line(&self) -> Option<String> {
        match self.unanswered {
            0 => None,
            1 => Some("1 opinion asked, not answered".to_owned()),
            many => Some(format!("{many} opinions asked, not answered")),
        }
    }

    /// What is said of the actions nobody said to be done.
    fn action_lines(&self) -> Vec<String> {
        let line = |action: &Action| {
            let line = work::undone_line(action);
            if self.dry_run {
                format!(
                    "Needs your confirmation: {line}. It is closed past only with `--undone {}`, \
                     or Enter in the window.",
                    action.id
                )
            } else {
                format!("Closed on your confirmation: {line}.")
            }
        };
        self.undone.iter().map(line).collect()
    }

    /// What is said of one branch.
    fn branch_line(&self, branch: &BranchFate) -> String {
        let BranchFate { name, tip, why, .. } = branch;
        match (branch.goes, self.dry_run) {
            (true, true) => format!("Would delete the local branch {name}: {why}."),
            (true, false) => format!(
                "Deleted the local branch {name}: {why}. To bring it back: git branch {name} {tip}"
            ),
            (false, true) => format!("Keeps the branch {name}: {why}."),
            (false, false) => format!("Kept the branch {name}: {why}."),
        }
    }

    /// One line for the journal.
    #[must_use]
    pub fn line(&self) -> String {
        let mut parts = Vec::new();
        parts.extend(self.undone.iter().map(work::undone_line));
        parts.extend(self.opinions_line());
        if !self.stopped.is_empty() {
            parts.push(format!("stopped {}", self.stopped.join(", ")));
        }
        if !self.tidied.is_empty() {
            let names: Vec<&str> = self.tidied.iter().map(|t| t.name.as_str()).collect();
            parts.push(format!("tidied {}", names.join(", ")));
        }
        let gone: Vec<&str> = self
            .tidied
            .iter()
            .flat_map(|t| &t.branches)
            .filter(|b| b.goes)
            .map(|b| b.name.as_str())
            .collect();
        if !gone.is_empty() {
            parts.push(format!("deleted the branches {}", gone.join(", ")));
        }
        if !self.ended.is_empty() {
            let names: Vec<String> = self
                .ended
                .iter()
                .map(|p| format!("{} (pid {})", p.name, p.pid))
                .collect();
            parts.push(format!("stopped the programs {}", names.join(", ")));
        }
        if !self.kept.is_empty() {
            let names: Vec<&str> = self.kept.iter().map(|n| n.name.as_str()).collect();
            parts.push(format!("kept {}", names.join(", ")));
        }
        if !self.unknown.is_empty() {
            let names: Vec<&str> = self.unknown.iter().map(|n| n.name.as_str()).collect();
            parts.push(format!("does not know about {}", names.join(", ")));
        }
        if !self.untouched.is_empty() {
            let names: Vec<&str> = self.untouched.iter().map(|n| n.name.as_str()).collect();
            parts.push(format!("not touched {}", names.join(", ")));
        }
        parts.join("; ")
    }

    /// The report as JSON.
    #[must_use]
    pub fn json(&self) -> Value {
        let note = |n: &Note| json!({"name": n.name, "branch": n.branch, "why": n.why, "consent": n.consent});
        let program = |p: &Program| {
            json!({
                "pid": p.pid, "name": p.name, "since": p.since, "cwd": p.cwd,
                "proven": p.proven, "failed": p.failed,
            })
        };
        json!({
            "mission": self.mission,
            "dry_run": self.dry_run,
            "resumed": self.resumed,
            "stopped": self.stopped,
            "frozen": self.frozen,
            "undone": self.undone,
            "unanswered": self.unanswered,
            "ended": self.ended.iter().map(program).collect::<Vec<_>>(),
            "left": self.seem_left().map(program).collect::<Vec<_>>(),
            "tidied": self.tidied.iter().map(|t| json!({
                "name": t.name, "branch": t.branch, "path": t.path,
                "branches": t.branches.iter().map(|b| json!({
                    "name": b.name, "tip": b.tip, "goes": b.goes, "why": b.why,
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "kept": self.kept.iter().map(note).collect::<Vec<_>>(),
            "unknown": self.unknown.iter().map(note).collect::<Vec<_>>(),
            "untouched": self.untouched.iter().map(note).collect::<Vec<_>>(),
        })
    }
}

/// How an agent is found, for real: Claude Code's listing, then the daemon's
/// word on where it runs, then the multiplexers.
fn finder(reach: &Reach) -> impl Fn(&UiAgent) -> Result<Target, String> + '_ {
    let listing = end::listing(&reach.claude);
    let adapters = volee_mux::detect(&reach.home, &reach.env);
    move |agent| {
        let listed = listing.as_ref().map_err(Clone::clone)?;
        let info = blocking::call::<AgentPanes>(
            &reach.socket,
            PaneParams {
                session_id: agent.session_id.clone(),
            },
            Duration::from_secs(5),
        )
        .map_err(|error| error.to_string())?;
        end::find(&agent.session_id, listed, &info, &adapters)
    }
}

/// How one agent is ended, found for sure, or why it is not.
pub(crate) fn find_one(agent: &UiAgent, reach: &Reach) -> Result<Target, String> {
    finder(reach)(agent)
}

/// The worktree at `folder` of the worker `name`, about to be ended, when
/// nothing keeps it; else why it stays.
pub(crate) fn one_worktree(folder: &Path, name: &str, reach: &Reach) -> Result<Tidy, String> {
    let rows = blocking::call::<WorktreesList>(&reach.socket, ListWorktrees::default(), SLOW)
        .map_err(|error| error.to_string())?
        .rows;
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let row = rows
        .iter()
        .find(|row| real(&row.path) == real(folder))
        .ok_or("volee does not list it")?;
    let machine = Machine {
        rows: &rows,
        find: &|_| Err(String::new()),
        inspect: &|row| sensitive::inspect(&row.path, row.base.as_deref()),
    };
    match judge(row, name.to_owned(), (&[name], &[]), &machine, &[]) {
        Judged::Kept(note) => Err(note.why),
        Judged::Tidy(tidy) => Ok(tidy),
    }
}

/// The session of `agent` and those it had before: what it started carries the
/// one it had then.
fn sessions_of(agent: &UiAgent) -> impl Iterator<Item = String> + '_ {
    let before = agent.earlier.iter().map(|one| &one.session);
    std::iter::once(&agent.session_id).chain(before).cloned()
}

/// The programs of its earlier sessions that are not its own.
fn terminals_of(agent: &UiAgent) -> impl Iterator<Item = u32> + '_ {
    let earlier = agent.earlier.iter().filter_map(|one| one.pid);
    earlier.filter(|pid| agent.pid != Some(*pid))
}

/// The plan that ends one worker and removes its worktree. `Err` when a program
/// that may be somebody else's runs in there.
pub(crate) fn plan_of_one(
    mission: String,
    stop: Option<Stop>,
    tidy: Option<Tidy>,
    agent: Option<&UiAgent>,
    record: &LaunchRecord,
    reach: &Reach,
) -> Result<Plan, String> {
    let mut plan = Plan {
        mission,
        roots: agent
            .filter(|_| stop.is_some())
            .and_then(|agent| agent.pid)
            .into_iter()
            .collect(),
        launches: vec![record.id.clone()],
        sessions: agent.map_or_else(
            || record.session_id.clone().into_iter().collect(),
            |agent| sessions_of(agent).collect(),
        ),
        terminals: agent.into_iter().flat_map(terminals_of).collect(),
        // Only its own folder: the one of the mission has other workers.
        places: tidy.iter().map(|tidy| tidy.path.clone()).collect(),
        stop: stop.into_iter().collect(),
        tidy: tidy.into_iter().collect(),
        ..Plan::default()
    };
    plan.programs = tied_now(&plan, reach).map_err(|why| unread(&why))?;
    let foreign: Vec<Program> = plan
        .programs
        .iter()
        .filter(|program| !program.proven)
        .cloned()
        .collect();
    if let Some(note) = plan
        .tidy
        .iter()
        .find_map(|tidy| occupied(tidy, &foreign, &plan.terminals))
    {
        return Err(note.why);
    }
    Ok(plan)
}

/// Ends the one agent of `plan`, then what it left running.
pub(crate) fn end_one(plan: &Plan, report: &mut Report, reach: &Reach) -> Result<(), String> {
    let quiet = |_: &str| {};
    for stop in &plan.stop {
        stop_one(stop, false, reach, &quiet)?;
    }
    match stop_programs(plan, &plan.programs, reach, true, &quiet) {
        Ok((ended, left)) => {
            report.ended = ended;
            report.left = left;
        }
        Err(why) => {
            report.ended.clear();
            report.left.clone_from(&plan.programs);
            for program in &mut report.left {
                program.failed = Some(why.clone());
            }
        }
    }
    Ok(())
}

/// Removes the one worktree of `plan`, judged again by the daemon.
pub(crate) fn tidy_the_one(plan: &Plan, by: Option<&str>, report: &mut Report, reach: &Reach) {
    report.tidied.clear();
    for tidy in &plan.tidy {
        if let Some(note) = occupied(tidy, &report.left, &plan.terminals) {
            report.kept.push(note);
            continue;
        }
        match tidy_one(tidy, (&plan.mission, by), reach, &|_| {}, SLOW) {
            Outcome::Removed(done) => report.tidied.push(done),
            Outcome::Kept(note) => report.kept.push(note),
            Outcome::Unknown(note) => report.unknown.push(note),
        }
    }
}

/// Reads the machine and decides, touching nothing. `allow` names the
/// worktrees whose ignored files the person agreed to lose.
///
/// # Errors
///
/// The refusal's lines, or why the machine could not be read.
pub fn plan_for(
    snapshot: &Snapshot,
    mission: &str,
    caller: Option<&str>,
    allow: &[String],
    reach: &Reach,
) -> Result<Plan, Vec<String>> {
    let listed = blocking::call::<WorktreesList>(
        &reach.socket,
        ListWorktrees::default(),
        Duration::from_secs(180),
    )
    .map_err(|error| {
        let why = end::no_word(&error);
        vec![format!("Not closed, nothing changed: {why}")]
    })?;
    // Nobody is stopped for a close that cannot say what would be lost.
    if let Some(repo) = silent_for(snapshot, mission, &listed) {
        return Err(vec![format!(
            "Not closed, nothing changed: {} does not answer (git or GitHub), so nothing says \
             what would be lost. Try again.",
            repo.display()
        )]);
    }
    let rows = listed.rows;
    let find = finder(reach);
    let inspect = |row: &WorktreeRow| sensitive::inspect(&row.path, row.base.as_deref());
    let machine = Machine {
        rows: &rows,
        find: &find,
        inspect: &inspect,
    };
    let mut found = plan(snapshot, mission, caller, &machine, allow)?;
    // What the person reads is what they decide of: the daemon refuses once it
    // moved.
    for open in found.kept.iter_mut().filter_map(|note| note.open.as_mut()) {
        open.tip = volee_git::GitCli::new().head(&open.path).ok().flatten();
    }
    match tied_now(&found, reach) {
        Ok(programs) => found.programs = programs,
        // What runs in them is not known, and that is not "nothing".
        Err(why) => {
            for tidy in std::mem::take(&mut found.tidy) {
                let names = tidy.name.split(", ").map(str::to_owned);
                found.under_lead.extend(names);
                found.kept.push(tidy.stays(unread(&why)));
            }
        }
    }
    Ok(found)
}

/// Tells the daemon that a mission is being closed, before anything is
/// stopped, and that it is over when dropped, however the close ends: until
/// then it wakes nobody about the mission's agents, and it never starts again
/// the ones stopped here (ADR 0030).
struct Announced<'a> {
    mission: &'a str,
    by: Option<&'a str>,
    socket: &'a Path,
}

impl<'a> Announced<'a> {
    fn new(
        plan: &'a Plan,
        closing: &'a Closing,
        reach: &'a Reach,
        judged: Duration,
    ) -> Result<Self, String> {
        let by = closing.by.as_deref();
        // Taken back when it is dropped, even when nothing says that it was heard.
        let told = Self {
            mission: &plan.mission,
            by,
            socket: &reach.socket,
        };
        let sessions = plan.stop.iter().map(|stop| stop.session.clone()).collect();
        end::allowed(
            &reach.socket,
            EndingParams {
                sessions,
                mission: Some(plan.mission.clone()),
                undone: closing.undone.clone(),
                leaves: Some(plan.leaves.clone()),
                ends: true,
                by: by.map(str::to_owned),
            },
            judged,
        )?;
        Ok(told)
    }
}

impl Drop for Announced<'_> {
    fn drop(&mut self) {
        let _ = end::announce(
            self.socket,
            EndingParams {
                sessions: Vec::new(),
                mission: Some(self.mission.to_owned()),
                undone: Vec::new(),
                leaves: None,
                ends: false,
                by: self.by.map(str::to_owned),
            },
        );
    }
}

/// What the person or the agent says when closing.
#[derive(Clone, Debug, Default)]
pub struct Closing {
    /// The line to keep.
    pub summary: String,
    /// The session of the agent that asks.
    pub by: Option<String>,
    /// The person confirmed that a coordinator which seems frozen may be
    /// closed past (`--frozen`, or Enter in the window).
    pub frozen: bool,
    /// The numbers of what was asked and nobody said to be done, that the person
    /// agreed to close past (`--undone`, or Enter in the window).
    pub undone: Vec<u32>,
    /// Only when the mission is entirely over (`--finished`), and what the close
    /// may do then. Each guard is judged again right before each stop.
    pub finished: Option<finished::Asked>,
}

/// How long a stopped agent has to leave the daemon's view before its
/// worktree is judged, and how often it is read again.
const SETTLE: (u32, Duration) = (8, Duration::from_millis(1000));

/// Does what `plan` says, then closes the mission. The sessions are looked up
/// again right before each is ended, and a worktree is judged again by the
/// daemon right before it is removed. `say` is told each step as it happens.
///
/// # Errors
///
/// The daemon's refusal or failure to close the mission, in words.
pub fn run(
    plan: &Plan,
    closing: &Closing,
    reach: &Reach,
    say: &(dyn Fn(&str) + Sync),
) -> Result<Report, String> {
    run_within(plan, closing, reach, say, end::JUDGED)
}

/// The same, when the daemon has `judged` to say whether the agents may be stopped.
#[allow(clippy::too_many_lines)] // One story, told in order.
fn run_within(
    plan: &Plan,
    closing: &Closing,
    reach: &Reach,
    say: &(dyn Fn(&str) + Sync),
    judged: Duration,
) -> Result<Report, String> {
    still_allowed(plan, closing, reach)?;
    let mut report = Report {
        mission: plan.mission.clone(),
        called: plan.called.clone(),
        resumed: plan.resumed,
        frozen: plan.frozen.clone(),
        undone: plan.undone.clone(),
        unanswered: plan.unanswered,
        untouched: plan.untouched.clone(),
        kept: plan.kept.clone(),
        ..Report::default()
    };
    // Nothing was left by the first close: nobody to ask, and no record to change.
    if plan.resumed && plan.is_empty() {
        return Ok(report);
    }
    let mut under_lead = plan.under_lead.clone();
    let mut leaves = plan.leaves.clone();
    let mut all_stopped = true;
    let _closing = Announced::new(plan, closing, reach, judged).map_err(|why| {
        if why.starts_with(volee_proto::mission::NOT_CLOSED) {
            return why;
        }
        format!("{} {why}", volee_proto::mission::NOT_CLOSED)
    })?;
    // Entirely over, or nothing at all: what holds an agent is read now, not from
    // the plan, which can be minutes old.
    if let Some(asked) = closing.finished {
        let why = finished::look(plan, reach).map(|now| finished::guards(plan, &now, asked));
        let why = why.unwrap_or_else(|why| vec![why]);
        if !why.is_empty() {
            return Err(finished::refusal(&plan.mission, &why).join("\n"));
        }
    }
    // Read again before the agents are stopped: afterwards the link is lost.
    let (before, mut blind) = match tied_now(plan, reach) {
        Ok(now) => (announced(plan, now), None),
        Err(why) => (plan.programs.clone(), Some(why)),
    };
    if !plan.stop.is_empty() {
        let names: Vec<&str> = plan.stop.iter().map(|s| s.name.as_str()).collect();
        say(&format!("Stopping {}...", names.join(", ")));
    }
    let ended: Vec<Result<String, String>> = if let Some(asked) = closing.finished {
        stop_in_turn(plan, asked, reach, say)
    } else {
        stop_at_once(plan, reach, say)
    };
    if closing.finished.is_some() && ended.iter().any(Result::is_err) {
        return Err(finished::late(plan, &ended).join("\n"));
    }
    for (stop, ended) in plan.stop.iter().zip(ended) {
        match ended {
            Ok(_) => report.stopped.push(stop.name.clone()),
            Err(why) => {
                all_stopped = false;
                leaves.push(stop.session.clone());
                report.untouched.push(Note {
                    name: stop.name.clone(),
                    why,
                    ..Note::default()
                });
                if !under_lead.contains(&stop.session) {
                    under_lead.push(stop.session.clone());
                }
            }
        }
    }
    let left = match stop_programs(plan, &before, reach, all_stopped, say) {
        Ok((ended, left)) => {
            report.ended = ended;
            left
        }
        Err(why) => {
            let failed = Some(format!("{why}: nothing was done"));
            blind = Some(why);
            let unseen = before.iter().cloned();
            unseen
                .map(|program| Program {
                    failed: failed.clone(),
                    ..program
                })
                .collect()
        }
    };
    report.left.clone_from(&left);
    let by = closing.by.as_deref();
    for tidy in &plan.tidy {
        if let Some(why) = &blind {
            report.kept.push(tidy.stays(unread(why)));
            continue;
        }
        if let Some(note) = occupied(tidy, &left, &plan.terminals) {
            report.kept.push(note);
            continue;
        }
        match tidy_one(tidy, (&plan.mission, by), reach, say, SLOW) {
            Outcome::Removed(done) => report.tidied.push(done),
            Outcome::Kept(note) => report.kept.push(note),
            Outcome::Unknown(note) => report.unknown.push(note),
        }
    }
    // A worktree that could not be removed at run time keeps its workers,
    // named as the daemon's records name them.
    let late = report.kept.iter().skip(plan.kept.len());
    for name in late.chain(&report.unknown).flat_map(|n| who_stays(plan, n)) {
        if !under_lead.contains(&name) {
            under_lead.push(name);
        }
    }
    let adrift = under_lead.is_empty() && !(report.kept.is_empty() && report.unknown.is_empty());
    let params = CloseMissionParams {
        name: plan.mission.clone(),
        summary: closing.summary.clone(),
        by: closing.by.clone(),
        keep: under_lead,
        report: report.line(),
        frozen: closing.frozen,
        undone: closing.undone.clone(),
        leaves: Some(leaves),
    };
    blocking::call::<RecordsCloseMission>(&reach.socket, params, QUICK)
        .map_err(|error| report.unfinished(&end::no_word(&error)))?;
    report.adrift = adrift;
    // Only in the window: a person decided, and the daemon asks who.
    if closing.by.is_none() {
        decide::carry_out(plan, &mut report, reach, SETTLE.1);
    }
    Ok(report)
}

/// Refuses when the mission cannot be closed any more. The plan can be minutes
/// old: the person read it, and an agent may have gone back to work since.
fn still_allowed(plan: &Plan, closing: &Closing, reach: &Reach) -> Result<(), String> {
    let confirmed = |names: &[String]| {
        if names.is_empty() || closing.frozen {
            return Ok(());
        }
        let mut lines = vec![volee_proto::mission::NOT_CLOSED.to_owned()];
        lines.extend(names.iter().map(|name| frozen_line(name)));
        lines.push(format!(
            "To close anyway: {} mission close {} --frozen.",
            volee_proto::command_name(),
            plan.mission
        ));
        Err(lines.join("\n"))
    };
    confirmed(&plan.frozen)?;
    if plan.stop.is_empty() && plan.tidy.is_empty() && !plan.programs.iter().any(|p| p.proven) {
        // Nothing to end: the daemon judges the close itself.
        return Ok(());
    }
    let now = blocking::call::<UiSubscribe>(&reach.socket, Empty {}, QUICK)
        .map_err(|error| format!("Not closed, nothing changed: {}", end::no_word(&error)))?;
    if let Some(lines) = refusal(&now, &plan.mission, true) {
        return Err(lines.join("\n"));
    }
    confirmed(&frozen(&now, &plan.mission))
}

/// The agents that stay with a worktree that could not be removed: its
/// workers. That of the mission goes by the name of the mission, which is no
/// agent's.
fn who_stays(plan: &Plan, note: &Note) -> Vec<String> {
    if note.branch.as_deref() == Some(format!("mission/{}", plan.mission).as_str()) {
        return plan.stands.iter().cloned().collect();
    }
    note.name.split(", ").map(str::to_owned).collect()
}

/// What became of one worktree.
#[derive(Debug)]
enum Outcome {
    Removed(Tidy),
    Kept(Note),
    /// The daemon was asked, and did not say what it did.
    Unknown(Note),
}

/// Asks the daemon to remove one worktree, and waits at most `wait` each time.
fn tidy_one(
    tidy: &Tidy,
    (mission, by): (&str, Option<&str>),
    reach: &Reach,
    say: &(dyn Fn(&str) + Sync),
    wait: Duration,
) -> Outcome {
    let params = TidyWorktree {
        repo: tidy.repo.clone(),
        path: tidy.path.clone(),
        lose_ignored: tidy.consented,
        delete_branches: true,
        closing: Some(mission.to_owned()),
        by: by.map(str::to_owned),
        ..TidyWorktree::default()
    };
    // Read again right before: what is in a worktree may have changed since
    // the plan, and only the person's word lets ignored files go.
    if let Some(note) = guard(tidy, &sensitive::inspect(&tidy.path, None)) {
        return Outcome::Kept(note);
    }
    say(&format!(
        "Looking at the worktree of {} again...",
        tidy.name
    ));
    let mut attempt = 0;
    let why = loop {
        attempt += 1;
        // One that fails does not hold back the rest: it is said, and a second
        // close takes it up.
        let acted = match blocking::call::<WorktreesTidy>(&reach.socket, params.clone(), wait) {
            Ok(acted) => acted,
            // Nothing was asked, or the daemon says why it did nothing.
            Err(
                error @ (BlockingError::Unreachable(_)
                | BlockingError::Rpc(_)
                | BlockingError::OlderDaemon),
            ) => {
                break format!("the daemon did not remove it: {error}");
            }
            // It was asked: it may have done it, or do it still.
            Err(error) => {
                say(&format!(
                    "Nothing says what became of the worktree of {}.",
                    tidy.name
                ));
                return Outcome::Unknown(tidy.stays(if tidy.path.exists() {
                    format!("{error}. It is still there, and the daemon may still be at it")
                } else {
                    format!(
                        "{error}. It is gone; the Journal says what became of the branch {}",
                        tidy.branch
                    )
                }));
            }
        };
        if acted.ok {
            say(&format!("Removed the worktree of {}.", tidy.name));
            return Outcome::Removed(Tidy {
                branches: acted.branches,
                ..tidy.clone()
            });
        }
        // The daemon may still list a stopped agent for a moment.
        if !acted.message.contains(" is in it") || attempt >= SETTLE.0 {
            break acted.message;
        }
        thread::sleep(SETTLE.1);
    };
    say(&format!("Kept the worktree of {}.", tidy.name));
    Outcome::Kept(tidy.stays(why.trim_start_matches("Kept: ").to_owned()))
}

/// The processes of the living agents that `plan` does not stop, as Claude
/// Code lists them now.
fn other_agents(plan: &Plan, claude: &str) -> Result<Vec<u32>, String> {
    let listed = end::listing(claude)?;
    let listed: Vec<Value> = serde_json::from_str(&listed)
        .map_err(|_| "Claude Code did not say which sessions run".to_owned())?;
    Ok(listed
        .iter()
        .filter(|entry| {
            let session = entry.get("sessionId").and_then(Value::as_str);
            !plan
                .stop
                .iter()
                .any(|s| Some(s.session.as_str()) == session)
        })
        .filter_map(|entry| entry.get("pid")?.as_u64())
        .filter_map(|pid| u32::try_from(pid).ok())
        .collect())
}

/// The programs tied to the mission now. When Claude Code does not say which
/// sessions run, nothing is proven: one of them may be another agent's.
fn tied_now(plan: &Plan, reach: &Reach) -> Result<Vec<Program>, String> {
    let others = other_agents(plan, &reach.claude);
    let known = others.is_ok();
    let mut found = programs::collect(&plan.ties(others.unwrap_or_default()), reach.machine)?;
    for program in &mut found {
        program.proven &= known;
    }
    Ok(found)
}

/// Why a worktree stays when nothing says what runs in it.
fn unread(why: &str) -> String {
    format!("volee could not read which programs run in it: {why}")
}

/// What the plan announced, and what came since. Only what the person was
/// told of is stopped: the rest is shown.
fn announced(plan: &Plan, now: Vec<Program>) -> Vec<Program> {
    let mut before = plan.programs.clone();
    for mut program in now {
        if let Some(known) = before.iter_mut().find(|p| p.is(&program)) {
            // It may have become somebody else's.
            known.proven &= program.proven;
        } else {
            program.proven = false;
            before.push(program);
        }
    }
    before
}

/// Stops what the mission's agents left running, as the plan announced it,
/// once they are gone: what was stopped, and what still runs. When one of
/// them could not be stopped (`all_stopped`), nothing else is. `Err` when
/// nothing says what still runs.
fn stop_programs(
    plan: &Plan,
    before: &[Program],
    reach: &Reach,
    all_stopped: bool,
    say: &(dyn Fn(&str) + Sync),
) -> Result<(Vec<Program>, Vec<Program>), String> {
    // Most end with their agent.
    let mut read = Ok(Vec::new());
    for _ in 0..6 {
        read = (reach.machine)().map(|now| programs::survivors(before, &now));
        if read.as_ref().is_ok_and(Vec::is_empty) {
            return Ok((Vec::new(), Vec::new()));
        }
        thread::sleep(Duration::from_millis(500));
    }
    let left = read?;
    let others = other_agents(plan, &reach.claude);
    let (mut ended, mut running) = (Vec::new(), Vec::new());
    for mut program in left {
        if !program.proven {
            running.push(program);
            continue;
        }
        let stopped = match &others {
            Err(why) => Err(format!("{why}: nothing was done")),
            Ok(_) if !all_stopped => {
                Err("an agent of the mission still runs: nothing was done".to_owned())
            }
            Ok(others) => programs::stop(&program, others),
        };
        match stopped {
            Ok(()) => {
                say(&format!("Stopped {}.", program.line()));
                ended.push(program);
            }
            Err(why) => {
                say(&format!("Still running: {}.", program.line()));
                program.failed = Some(why);
                running.push(program);
            }
        }
    }
    Ok((ended, running))
}

/// Stops the agents of `plan` all at once: each has its own process, and may
/// take ten seconds to quit.
fn stop_at_once(
    plan: &Plan,
    reach: &Reach,
    say: &(dyn Fn(&str) + Sync),
) -> Vec<Result<String, String>> {
    thread::scope(|scope| {
        let ending: Vec<_> = plan
            .stop
            .iter()
            .map(|stop| {
                let frozen = plan.frozen.contains(&stop.name);
                scope.spawn(move || stop_one(stop, frozen, reach, say))
            })
            .collect();
        ending
            .into_iter()
            .map(|one| {
                one.join()
                    .unwrap_or_else(|_| Err("stopping it did not finish: look at it".to_owned()))
            })
            .collect()
    })
}

/// Stops the agents of a mission that is entirely over, one after the other:
/// what holds one is read again right before it is stopped, and the first that
/// is held or cannot be stopped ends it. Nobody is stopped after that.
fn stop_in_turn(
    plan: &Plan,
    asked: finished::Asked,
    reach: &Reach,
    say: &(dyn Fn(&str) + Sync),
) -> Vec<Result<String, String>> {
    let mut ended: Vec<Result<String, String>> = Vec::new();
    for stop in &plan.stop {
        if ended.iter().any(Result::is_err) {
            ended.push(Err(finished::NOT_TRIED.to_owned()));
            continue;
        }
        let held = match finished::look(plan, reach) {
            Ok(now) => finished::holds(plan, stop, &now, asked),
            Err(why) => Some(why),
        };
        ended.push(match held {
            Some(why) => {
                say(&format!("Not stopped: {why}"));
                Err(why)
            }
            None => stop_one(stop, false, reach, say),
        });
    }
    ended
}

/// Ends one agent, looked up again right before. One that is `frozen` says it works,
/// and the person agreed to that.
fn stop_one(
    stop: &Stop,
    frozen: bool,
    reach: &Reach,
    say: &(dyn Fn(&str) + Sync),
) -> Result<String, String> {
    let listed = end::listing(&reach.claude).unwrap_or_default();
    let ended = if !end::still(&stop.session, &listed, &stop.target) {
        // It ended or changed: nothing is signalled.
        Err("it changed since volee looked: nothing was done".to_owned())
    } else if !frozen && end::is_in_a_turn(&stop.session, &listed) {
        Err("it went back to work since volee looked: nothing was done".to_owned())
    } else {
        end::end(&stop.target, &reach.claude, &stop.cwd)
    };
    match &ended {
        Ok(_) => say(&format!("Stopped {}.", stop.name)),
        Err(why) => {
            let _ = end::announce(&reach.socket, EndingParams::kept(&stop.session));
            say(&format!("Not stopped: {}: {why}", stop.name));
        }
    }
    ended
}

/// How long the daemon has to remove a worktree. Its git may take ten minutes
/// (`GitCli::DEFAULT_WRITE_TIMEOUT`), after the forge was asked: past this it
/// has given up too.
const SLOW: Duration = Duration::from_secs(20 * 60);
/// How long it has for what it does at once.
const QUICK: Duration = Duration::from_secs(60);

/// Keeps a worktree where a program that seems left by the mission still
/// runs: removing it would pull the floor from under that program.
fn occupied(tidy: &Tidy, left: &[Program], terminals: &[u32]) -> Option<Note> {
    let inside = |program: &&Program| {
        let cwd = program.cwd.as_deref();
        cwd.is_some_and(|cwd| cwd.starts_with(&tidy.path))
    };
    // What runs under that terminal goes with it.
    let first = left
        .iter()
        .filter(inside)
        .find(|p| terminals.contains(&p.pid));
    let why = if let Some(first) = first {
        format!(
            "the terminal it was in before the left arrow is still open there, on Claude Code's \
             list of agents (process {}): quit it",
            first.pid
        )
    } else {
        let program = left.iter().find(inside)?;
        format!(
            "a program still runs in it, which seems left by the mission: {}",
            program.line()
        )
    };
    Some(Note {
        name: tidy.name.clone(),
        branch: Some(tidy.branch.clone()),
        why,
        ..Note::default()
    })
}

/// Keeps a worktree that now holds ignored files nobody agreed to lose.
fn guard(tidy: &Tidy, now: &Sensitive) -> Option<Note> {
    if tidy.consented {
        // The daemon still keeps one that holds what volee cannot read.
        return None;
    }
    let why = now.lost_words()?;
    Some(Note {
        name: tidy.name.clone(),
        branch: Some(tidy.branch.clone()),
        why,
        consent: tidy
            .path
            .file_name()
            .filter(|_| now.unknown().is_none())
            .map(|f| f.to_string_lossy().into_owned()),
        open: None,
    })
}

pub mod decide;
pub mod finished;
pub mod programs;

#[cfg(test)]
mod tests;
