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
//! 3. branches always stay;
//! 4. the daemon records the mission as closed. The workers that stay move
//!    under the lead.
//!
//! [`plan`] decides, from facts, without touching anything: it is what
//! `--dry-run` and the confirmation window show. [`run`] does it.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use volee_mux::Vars;
use volee_proto::act::{TidyWorktree, WorktreeRow, WorktreesList, WorktreesTidy};
use volee_proto::blocking;
use volee_proto::methods::Empty;
use volee_proto::mission::{display_name, refusal};
use volee_proto::records::{CloseMissionParams, RecordsCloseMission};
use volee_proto::ui::{AgentPanes, PaneParams, Place, Snapshot, UiAgent};

use crate::end::{self, Target};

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The agent, or the worker whose worktree it is.
    pub name: String,
    /// The branch, when it is about a worktree.
    pub branch: Option<String>,
    /// Why.
    pub why: String,
}

/// A worktree to remove once its agents are gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tidy {
    /// The workers it holds.
    pub name: String,
    /// The repository's main checkout.
    pub repo: PathBuf,
    /// The worktree.
    pub path: PathBuf,
    /// Its branch, which stays.
    pub branch: String,
}

/// What closing a mission will do, decided before it does anything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The mission.
    pub mission: String,
    /// Agents to stop.
    pub stop: Vec<Stop>,
    /// Agents volee cannot place with certainty: not touched.
    pub untouched: Vec<Note>,
    /// Worktrees to remove.
    pub tidy: Vec<Tidy>,
    /// Worktrees that stay, with the reason.
    pub kept: Vec<Note>,
    /// The workers that stay, which move under the lead.
    pub under_lead: Vec<String>,
}

/// What was done, or what would be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The mission.
    pub mission: String,
    /// Nothing was done: this is what would.
    pub dry_run: bool,
    /// Agents stopped.
    pub stopped: Vec<String>,
    /// Agents left alone, with why.
    pub untouched: Vec<Note>,
    /// Worktrees removed.
    pub tidied: Vec<Tidy>,
    /// Worktrees kept, with why.
    pub kept: Vec<Note>,
}

/// The text Claude Code's listing gives for a session that ended.
const ENDED: &str = "Claude Code no longer lists it";

/// Decides what closing `mission` does. `Err` carries the refusal, one line
/// each. `find` says how an agent is ended, or why it cannot be; `rows` are
/// the worktrees; `caller` is the session that asks, which is never stopped.
///
/// # Errors
///
/// The lines of the refusal, when an agent of the mission works or waits.
pub fn plan(
    snapshot: &Snapshot,
    mission: &str,
    caller: Option<&str>,
    rows: &[WorktreeRow],
    find: &dyn Fn(&UiAgent) -> Result<Target, String>,
) -> Result<Plan, Vec<String>> {
    if let Some(lines) = refusal(snapshot, mission) {
        return Err(lines);
    }
    let mut plan = Plan {
        mission: mission.to_owned(),
        ..Plan::default()
    };
    // A lead is never part of what closing tidies.
    let agents: Vec<&UiAgent> = snapshot
        .agents
        .iter()
        .filter(|a| a.mission.as_deref() == Some(mission) && a.place != Place::Lead)
        .collect();
    let mut unplaced: Vec<&str> = Vec::new();
    for agent in agents.iter().filter(|a| a.alive) {
        let name = display_name(agent);
        if caller == Some(agent.session_id.as_str()) {
            plan.untouched.push(Note {
                name,
                branch: None,
                why: "it is the one that asks".to_owned(),
            });
            unplaced.push(&agent.session_id);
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
            Err(why) if why.starts_with(ENDED) => {}
            Err(why) => {
                plan.untouched.push(Note {
                    name,
                    branch: None,
                    why,
                });
                unplaced.push(&agent.session_id);
            }
        }
    }
    let stopping: Vec<&str> = plan.stop.iter().map(|s| s.name.as_str()).collect();
    let mut seen: Vec<&Path> = Vec::new();
    for agent in &agents {
        let main = rows
            .iter()
            .filter(|r| agent.cwd.starts_with(&r.path))
            .max_by_key(|r| r.path.components().count());
        let Some(row) = main else {
            continue;
        };
        let name = display_name(agent);
        let mut stays = unplaced.contains(&agent.session_id.as_str());
        if row.main {
            if agent.place == Place::Worker {
                plan.kept.push(Note {
                    name,
                    branch: agent.branch.clone(),
                    why: "it works in the main checkout, which is never removed".to_owned(),
                });
                stays = true;
            }
        } else if let Some(why) = still_kept(row, &stopping) {
            plan.kept.push(Note {
                name: names_in(&agents, row),
                branch: row.branch.clone(),
                why,
            });
            stays = true;
        } else if !seen.contains(&row.path.as_path()) {
            seen.push(&row.path);
            plan.tidy.push(Tidy {
                name: names_in(&agents, row),
                repo: row.repo.clone(),
                path: row.path.clone(),
                branch: row.branch.clone().unwrap_or_default(),
            });
        }
        if stays && agent.place == Place::Worker {
            plan.under_lead.push(agent.session_id.clone());
        }
    }
    // The same worktree is told once.
    plan.kept.dedup();
    for agent in agents
        .iter()
        .filter(|a| a.place == Place::Worker && a.alive)
    {
        if unplaced.contains(&agent.session_id.as_str())
            && !plan.under_lead.contains(&agent.session_id)
        {
            plan.under_lead.push(agent.session_id.clone());
        }
    }
    Ok(plan)
}

/// The names of the mission's agents that work in `row`.
fn names_in(agents: &[&UiAgent], row: &WorktreeRow) -> String {
    let names: Vec<String> = agents
        .iter()
        .filter(|a| a.cwd.starts_with(&row.path))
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
    /// What would happen, as a report.
    #[must_use]
    pub fn expected(&self) -> Report {
        Report {
            mission: self.mission.clone(),
            dry_run: true,
            stopped: self.stop.iter().map(|s| s.name.clone()).collect(),
            untouched: self.untouched.clone(),
            tidied: self.tidy.clone(),
            kept: self.kept.clone(),
        }
    }
}

impl Report {
    /// The report in words, a line per thing.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let (closed, stopped, tidied) = if self.dry_run {
            ("Would close", "Would stop", "Would remove the worktree of")
        } else {
            ("Closed", "Stopped", "Removed the worktree of")
        };
        let mut lines = vec![format!("{closed} the mission {}.", self.mission)];
        if !self.stopped.is_empty() {
            lines.push(format!("{stopped}: {}.", self.stopped.join(", ")));
        }
        for tidy in &self.tidied {
            lines.push(format!(
                "{tidied}: {} (branch {} stays).",
                tidy.name, tidy.branch
            ));
        }
        for note in &self.kept {
            let branch = note
                .branch
                .as_ref()
                .map_or_else(String::new, |b| format!(" (branch {b})"));
            lines.push(format!(
                "Kept the worktree of {}{branch}: {}.",
                note.name, note.why
            ));
        }
        for note in &self.untouched {
            lines.push(format!("Not touched: {}: {}", note.name, note.why));
        }
        lines
    }

    /// One line for the journal.
    #[must_use]
    pub fn line(&self) -> String {
        let mut parts = Vec::new();
        if !self.stopped.is_empty() {
            parts.push(format!("stopped {}", self.stopped.join(", ")));
        }
        if !self.tidied.is_empty() {
            let names: Vec<&str> = self.tidied.iter().map(|t| t.name.as_str()).collect();
            parts.push(format!("tidied {}", names.join(", ")));
        }
        if !self.kept.is_empty() {
            let names: Vec<&str> = self.kept.iter().map(|n| n.name.as_str()).collect();
            parts.push(format!("kept {}", names.join(", ")));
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
        let note = |n: &Note| json!({"name": n.name, "branch": n.branch, "why": n.why});
        json!({
            "mission": self.mission,
            "dry_run": self.dry_run,
            "stopped": self.stopped,
            "tidied": self.tidied.iter().map(|t| json!({
                "name": t.name, "branch": t.branch, "path": t.path,
            })).collect::<Vec<_>>(),
            "kept": self.kept.iter().map(note).collect::<Vec<_>>(),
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

/// Reads the machine and decides, touching nothing.
///
/// # Errors
///
/// The refusal's lines, or why the machine could not be read.
pub fn plan_for(
    snapshot: &Snapshot,
    mission: &str,
    caller: Option<&str>,
    reach: &Reach,
) -> Result<Plan, Vec<String>> {
    let rows = blocking::call::<WorktreesList>(&reach.socket, Empty {}, Duration::from_secs(180))
        .map_err(|error| vec![format!("Not closed, nothing changed: {error}")])?
        .rows;
    plan(snapshot, mission, caller, &rows, &finder(reach))
}

/// What the person or the agent says when closing.
#[derive(Clone, Debug, Default)]
pub struct Closing {
    /// The line to keep.
    pub summary: String,
    /// The session of the agent that asks.
    pub by: Option<String>,
}

/// How long a stopped agent has to leave the daemon's view before its
/// worktree is judged, and how often it is read again.
const SETTLE: (u32, Duration) = (8, Duration::from_millis(1000));

/// Does what `plan` says, then closes the mission. The sessions are looked up
/// again right before each is ended, and a worktree is judged again by the
/// daemon right before it is removed.
///
/// # Errors
///
/// The daemon's refusal or failure to close the mission, in words.
pub fn run(plan: &Plan, closing: &Closing, reach: &Reach) -> Result<Report, String> {
    let mut report = Report {
        mission: plan.mission.clone(),
        untouched: plan.untouched.clone(),
        kept: plan.kept.clone(),
        ..Report::default()
    };
    let mut under_lead = plan.under_lead.clone();
    for stop in &plan.stop {
        let still = end::listing(&reach.claude)
            .is_ok_and(|listed| end::still(&stop.session, &listed, &stop.target));
        let ended = if still {
            end::end(&stop.target, &reach.claude, &stop.cwd)
        } else {
            // It ended or changed: nothing is signalled.
            Err("it changed since volee looked: nothing was done".to_owned())
        };
        match ended {
            Ok(_) => report.stopped.push(stop.name.clone()),
            Err(why) => {
                report.untouched.push(Note {
                    name: stop.name.clone(),
                    branch: None,
                    why,
                });
                if !under_lead.contains(&stop.session) {
                    under_lead.push(stop.session.clone());
                }
            }
        }
    }
    for tidy in &plan.tidy {
        let params = TidyWorktree {
            repo: tidy.repo.clone(),
            path: tidy.path.clone(),
        };
        let mut said = None;
        for attempt in 0..SETTLE.0 {
            let acted = blocking::call::<WorktreesTidy>(&reach.socket, params.clone(), SLOW)
                .map_err(|error| error.to_string())?;
            if acted.ok {
                said = None;
                report.tidied.push(tidy.clone());
                break;
            }
            // The daemon may still list a stopped agent for a moment.
            let waiting = acted.message.contains(" is in it") && attempt + 1 < SETTLE.0;
            said = Some(acted.message);
            if !waiting {
                break;
            }
            thread::sleep(SETTLE.1);
        }
        if let Some(message) = said {
            report.kept.push(Note {
                name: tidy.name.clone(),
                branch: Some(tidy.branch.clone()),
                why: message.trim_start_matches("Kept: ").to_owned(),
            });
        }
    }
    // A worktree that could not be removed at run time keeps its workers,
    // named as the daemon's records name them.
    for note in report.kept.iter().skip(plan.kept.len()) {
        for name in note.name.split(", ") {
            if !under_lead.iter().any(|kept| kept == name) {
                under_lead.push(name.to_owned());
            }
        }
    }
    let params = CloseMissionParams {
        name: plan.mission.clone(),
        summary: closing.summary.clone(),
        by: closing.by.clone(),
        keep: under_lead,
        report: report.line(),
    };
    blocking::call::<RecordsCloseMission>(&reach.socket, params, SLOW)
        .map_err(|error| error.to_string())?;
    Ok(report)
}

const SLOW: Duration = Duration::from_secs(60);

#[cfg(test)]
mod tests;
