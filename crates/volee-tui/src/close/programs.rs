//! The programs a mission left running, and stopping them (ADR 0035).
//!
//! A program is tied to the mission in three ways:
//!
//! - it descends from one of the agents being stopped, read before they are;
//! - it carries the launch of one of its agents (`VOLEE_LAUNCH`) and the
//!   session of one of them (`CLAUDE_CODE_SESSION_ID`), which even a program
//!   detached from its agent keeps, and works in a worktree of the mission;
//! - it works inside a worktree volee is about to remove.
//!
//! Both marks, elsewhere, prove nothing: a command of an agent can start a
//! service of the person's on demand (`gpg-agent`, `adb`, a build daemon), or
//! open their browser, which keeps them. The launch alone proves nothing: Claude Code's background service hands the
//! one it was started with to sessions a person starts by hand (measured).
//!
//! The first two are proofs and the program is stopped, unless something says
//! that it may be somebody else's: Claude Code, volee and the servers of the
//! multiplexers are shared, and so is what runs under them; so is what another
//! living agent runs under, or runs. The last one proves nothing (a person's
//! shell can be there): such a program is only shown.
//!
//! Stopping is `SIGTERM` to that one process, never to a group, never
//! `SIGKILL`, with its pid and start time read again right before.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use volee_mux::exec;
use volee_mux::process;
pub use volee_mux::programs::{
    Program, ReadMachine, named, parse_cwds, read_machine, survivors, why_occupied,
};
use volee_proto::records::LAUNCH_VARIABLE;

/// The process ids of this process and of every ancestor: the caller and what
/// runs it are never reported.
#[must_use]
pub fn own_line(machine: &[Program]) -> HashSet<u32> {
    let parents: HashMap<u32, u32> = machine.iter().map(|p| (p.pid, p.ppid)).collect();
    let mut line = HashSet::new();
    let mut pid = std::process::id();
    while line.insert(pid) {
        match parents.get(&pid) {
            Some(parent) if *parent > 1 => pid = *parent,
            _ => break,
        }
    }
    line
}

/// Set by Claude Code, to its own session, in what an agent starts. Its
/// background service does not carry it.
const SESSION_VARIABLE: &str = "CLAUDE_CODE_SESSION_ID";

/// What ties a program to a mission, and what unties it.
#[derive(Clone, Debug, Default)]
pub struct Ties {
    /// The processes of the agents being stopped.
    pub roots: Vec<u32>,
    /// The launches of the mission's agents that are stopped or ended.
    pub launches: Vec<String>,
    /// The sessions of those agents.
    pub sessions: Vec<String>,
    /// The worktrees about to be removed.
    pub trees: Vec<PathBuf>,
    /// The worktrees of the mission's agents, those that stay too.
    pub places: Vec<PathBuf>,
    /// The processes of every other living agent.
    pub others: Vec<u32>,
}

/// Programs that serve several sessions: Claude Code itself (its background
/// service carries the mark of whoever started it first), volee, and the
/// servers of the multiplexers and the terminals, where a person may have
/// opened a shell since. What looks like one is counted in.
fn shared(program: &Program) -> bool {
    const NAMES: [&str; 13] = [
        "volee", "tmux", "rex", "herdr", "zellij", "tuios", "screen", "dtach", "abduco", "wezterm",
        "kitty", "ghostty", "terminal",
    ];
    let name = program.name.to_lowercase();
    claude_code(program)
        || NAMES
            .iter()
            .any(|shared| name.trim_start_matches('-').starts_with(shared))
}

/// Whether this is Claude Code itself: a session, or one of the services it
/// keeps for all of them. Its name can be its version, or `node`.
pub(super) fn claude_code(program: &Program) -> bool {
    let name = program.name.to_lowercase();
    // `2.1.358`
    let version = name.split('.').count() == 3
        && name
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    name.starts_with("claude")
        || version
        || program.command.contains("/@anthropic-ai/claude-code/")
        || program.path.contains("/claude/versions/")
        || program.command.split_whitespace().take(3).any(|word| {
            word.contains("claude-code")
                || word.contains("/claude/versions/")
                || word.ends_with("/claude")
        })
}

/// The descendants of `roots` in `machine`, without them.
fn under(machine: &[Program], roots: &[u32]) -> HashSet<u32> {
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for program in machine {
        children.entry(program.ppid).or_default().push(program.pid);
    }
    let mut found = HashSet::new();
    let mut queue: Vec<u32> = roots.to_vec();
    while let Some(pid) = queue.pop() {
        for child in children.get(&pid).into_iter().flatten() {
            if !roots.contains(child) && found.insert(*child) {
                queue.push(*child);
            }
        }
    }
    found
}

/// The processes that living agents other than the mission's run under, are,
/// or run.
fn of_others(machine: &[Program], others: &[u32]) -> HashSet<u32> {
    let parents: HashMap<u32, u32> = machine.iter().map(|p| (p.pid, p.ppid)).collect();
    let mut found = under(machine, others);
    found.extend(process::lineage(&parents, others));
    found
}

/// The programs of `machine` tied to the mission, except what is in `skip`,
/// each with whether that is proven. `marks` is the launch each carries, and
/// `sessions` the session that started it, when they could be read.
#[must_use]
#[allow(clippy::implicit_hasher)]
pub fn tied(
    machine: &[Program],
    marks: &HashMap<u32, String>,
    sessions: &HashMap<u32, String>,
    ties: &Ties,
    skip: &HashSet<u32>,
) -> Vec<Program> {
    let by_pid: HashMap<u32, &Program> = machine.iter().map(|p| (p.pid, p)).collect();
    let descends = under(machine, &ties.roots);
    let others = of_others(machine, &ties.others);
    let has = |read: &HashMap<u32, String>, pid: u32, ours: &[String]| {
        read.get(&pid).is_some_and(|value| ours.contains(value))
    };
    // From the program up to its agent, or to nobody: nothing shared between.
    let own = |program: &Program| {
        let mut seen = HashSet::new();
        let mut at = Some(program);
        while let Some(here) = at {
            if ties.roots.contains(&here.pid) {
                return true;
            }
            if shared(here) || !seen.insert(here.pid) {
                return false;
            }
            at = by_pid.get(&here.ppid).copied().filter(|p| p.pid > 1);
        }
        true
    };
    let mut found: Vec<Program> = machine
        .iter()
        .filter(|p| p.pid > 1 && !ties.roots.contains(&p.pid) && !skip.contains(&p.pid))
        .filter_map(|p| {
            let under_agent = descends.contains(&p.pid);
            let launch = has(marks, p.pid, &ties.launches);
            let session = has(sessions, p.pid, &ties.sessions);
            let works_in = |dirs: &[PathBuf]| {
                p.cwd
                    .as_deref()
                    .is_some_and(|cwd| dirs.iter().any(|dir| cwd.starts_with(dir)))
            };
            let inside = works_in(&ties.trees);
            // Elsewhere, it can be a service of the person's that a command
            // of the agent started on demand.
            let marked = launch && session && works_in(&ties.places);
            (under_agent || launch || session || inside).then(|| Program {
                proven: (under_agent || marked) && own(p) && !others.contains(&p.pid),
                ..p.clone()
            })
        })
        .collect();
    found.sort_by_key(|p| p.pid);
    found
}

/// Reads the machine and says which programs are tied to the mission.
///
/// # Errors
///
/// Why the machine could not be read.
pub fn collect(ties: &Ties, machine: ReadMachine) -> Result<Vec<Program>, String> {
    if ties.roots.is_empty() && ties.launches.is_empty() && ties.trees.is_empty() {
        return Ok(Vec::new());
    }
    let mut machine = machine()?;
    let pids: Vec<u32> = machine.iter().map(|p| p.pid).collect();
    let mut read = process::details(&pids, LAUNCH_VARIABLE);
    let sessions = process::details(&pids, SESSION_VARIABLE)
        .into_iter()
        .filter_map(|(pid, details)| Some((pid, details.variable?)))
        .collect();
    let mut marks = HashMap::new();
    for program in &mut machine {
        if let Some(details) = read.remove(&program.pid) {
            program.command = details.command;
            if let Some(mark) = details.variable {
                marks.insert(program.pid, mark);
            }
        }
    }
    let skip = own_line(&machine);
    Ok(tied(&machine, &marks, &sessions, ties, &skip))
}

/// How long a program has to quit once it was told to.
const QUIT: Duration = Duration::from_secs(5);

/// Tells `program` to quit, and waits. `others` are the living agents right
/// now.
///
/// # Errors
///
/// Why it still runs, or why nothing was sent.
pub fn stop(program: &Program, others: &[u32]) -> Result<(), String> {
    let table = || -> Result<Vec<Program>, String> {
        let rows = process::list(true).ok_or("ps did not answer")?;
        Ok(rows.into_iter().filter_map(named).collect())
    };
    let now = table().map_err(|why| format!("{why}: nothing was done"))?;
    if !now.iter().any(|p| p.is(program)) {
        return Ok(());
    }
    if program.pid <= 1 || own_line(&now).contains(&program.pid) {
        return Err("it runs this very command: nothing was done".to_owned());
    }
    if of_others(&now, others).contains(&program.pid) {
        return Err("another agent needs it now: nothing was done".to_owned());
    }
    // One process by its number, never a group.
    let mut command = Command::new("/bin/kill");
    command.args(["-TERM", &program.pid.to_string()]);
    exec::run(command, "", QUIT).map_err(|why| format!("it could not be told to quit: {why}"))?;
    let asked = Instant::now();
    loop {
        // Dead but not waited for by its parent is gone too.
        let runs = match crate::end::alive(program.pid) {
            Ok(false) => return Ok(()),
            Ok(true) => table().map(|now| now.iter().any(|p| p.is(program))),
            Err(why) => Err(why),
        };
        if runs == Ok(false) {
            return Ok(());
        }
        if asked.elapsed() > QUIT {
            if let Err(why) = runs {
                return Err(format!(
                    "it was told to quit, and nothing says whether it did ({why})"
                ));
            }
            return Err(format!(
                "it was told to quit and still runs after {} s; volee forces nothing",
                QUIT.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests;
