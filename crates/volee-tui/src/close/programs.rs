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
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use volee_mux::exec;
use volee_mux::process::{self, Row};
use volee_proto::act::WorktreeRow;
use volee_proto::records::LAUNCH_VARIABLE;

/// A running program, as `ps` and `lsof` give it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// Its process id.
    pub pid: u32,
    /// Its parent's process id.
    pub ppid: u32,
    /// The program's name.
    pub name: String,
    /// When it started, as `ps` writes it, for people.
    pub since: String,
    /// When it started, the same at every reading: with its pid, what tells it
    /// apart from another program that reuses the pid.
    pub start: String,
    /// Its working directory, when known.
    pub cwd: Option<PathBuf>,
    /// The path of its program, as `ps` gives it.
    pub path: String,
    /// Its command line, when it was read.
    pub command: String,
    /// It is proven to be the mission's, and nothing says it may be somebody
    /// else's: closing stops it.
    pub proven: bool,
    /// Why it still runs, when stopping it was tried.
    pub failed: Option<String>,
}

impl Program {
    /// The very same process, not another that reuses its pid.
    pub(super) fn is(&self, other: &Self) -> bool {
        self.pid == other.pid && self.start == other.start
    }

    /// One line, for people.
    #[must_use]
    pub fn line(&self) -> String {
        let cwd = self
            .cwd
            .as_ref()
            .map_or_else(String::new, |c| format!(", in {}", c.display()));
        format!(
            "{} (pid {}, since {}{cwd})",
            self.name, self.pid, self.since
        )
    }
}

fn named(row: Row) -> Option<Program> {
    let name = Path::new(row.path.split(" -").next().unwrap_or(&row.path))
        .file_name()?
        .to_string_lossy()
        .into_owned();
    Some(Program {
        pid: row.pid,
        ppid: row.ppid,
        name,
        since: row.since,
        start: row.start,
        path: row.path,
        ..Program::default()
    })
}

/// Parses `lsof -a -d cwd -Fpn`: a `p<pid>` line, then its `n<path>` line.
#[must_use]
pub fn parse_cwds(text: &str) -> HashMap<u32, PathBuf> {
    let mut found = HashMap::new();
    let mut pid = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix('p') {
            pid = rest.parse::<u32>().ok();
        } else if let (Some(path), Some(pid)) = (line.strip_prefix('n'), pid) {
            found.insert(pid, PathBuf::from(path));
        }
    }
    found
}

/// What the machine runs now, with working directories.
///
/// # Errors
///
/// Why it could not be read, which is not the same as nothing running.
pub fn read_machine() -> Result<Vec<Program>, String> {
    joined(process::list(true), cwds())
}

/// Where each program works. On Linux the system says it, and `lsof` is often
/// missing.
#[cfg(target_os = "linux")]
fn cwds() -> Result<HashMap<u32, PathBuf>, String> {
    let entries = std::fs::read_dir("/proc").map_err(|why| format!("/proc: {why}"))?;
    Ok(entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse().ok()?;
            Some((pid, std::fs::read_link(entry.path().join("cwd")).ok()?))
        })
        .collect())
}

/// Where each program works.
#[cfg(not(target_os = "linux"))]
fn cwds() -> Result<HashMap<u32, PathBuf>, String> {
    // It gives up by itself on a mount that does not answer after fifteen
    // seconds. Its exit code only says that something was not found.
    const LSOF: Duration = Duration::from_secs(20);
    let mut command = Command::new("lsof");
    command.args(["-w", "-a", "-d", "cwd", "-Fpn"]);
    exec::answer(command, "", LSOF).map(|said| parse_cwds(&said.out))
}

/// The programs `ps` listed, each with its directory.
fn joined(
    rows: Option<Vec<Row>>,
    cwds: Result<HashMap<u32, PathBuf>, String>,
) -> Result<Vec<Program>, String> {
    let rows = rows
        .filter(|rows| !rows.is_empty())
        .ok_or("ps did not say which programs run")?;
    let mut cwds = cwds?;
    // This very process has one: without it, the rest is not to be believed.
    if !cwds.contains_key(&std::process::id()) {
        return Err("the system did not say where the programs work".to_owned());
    }
    let mut programs: Vec<Program> = rows.into_iter().filter_map(named).collect();
    for program in &mut programs {
        program.cwd = cwds.remove(&program.pid);
    }
    Ok(programs)
}

/// How the machine is read: [`read_machine`], but in tests.
pub type ReadMachine = fn() -> Result<Vec<Program>, String>;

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
    const NAMES: [&str; 14] = [
        "claude", "volee", "tmux", "rex", "herdr", "zellij", "tuios", "screen", "dtach", "abduco",
        "wezterm", "kitty", "ghostty", "terminal",
    ];
    let name = program.name.to_lowercase();
    // The name of Claude Code can be its version, or `node`.
    NAMES
        .iter()
        .any(|shared| name.trim_start_matches('-').starts_with(shared))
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

/// Those of `before` that still run: same pid, same start time.
#[must_use]
pub fn survivors(before: &[Program], now: &[Program]) -> Vec<Program> {
    before
        .iter()
        .filter(|old| now.iter().any(|p| p.is(old)))
        .cloned()
        .collect()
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

/// How long after the first look a program must still be there: volee's own
/// git, reading a worktree, works in it for an instant.
const STILL: Duration = Duration::from_millis(300);

/// The programs that work inside one of `trees`, and stay there.
fn working_in(trees: &[&Path], machine: ReadMachine) -> Result<Vec<Program>, String> {
    // The system gives real paths.
    let trees: Vec<PathBuf> = trees
        .iter()
        .map(|tree| tree.canonicalize().unwrap_or_else(|_| tree.to_path_buf()))
        .collect();
    let mut found = machine()?;
    found.retain(|program| {
        let cwd = program.cwd.as_deref();
        cwd.is_some_and(|cwd| trees.iter().any(|tree| cwd.starts_with(tree)))
    });
    if !found.is_empty() {
        thread::sleep(STILL);
        found = survivors(&found, &machine()?);
    }
    Ok(found)
}

/// Says of each worktree of `rows` that could go when a program still works in
/// it: removing it would pull the floor from under that program. When the
/// machine cannot be read nothing is said here: [`why_occupied`] is asked
/// again before anything is removed.
pub(crate) fn keep_occupied(rows: &mut [WorktreeRow], machine: ReadMachine) {
    let mut free: Vec<&mut WorktreeRow> = rows
        .iter_mut()
        .filter(|row| row.kept_because.is_none())
        .collect();
    if free.is_empty() {
        return;
    }
    let trees: Vec<&Path> = free.iter().map(|row| row.path.as_path()).collect();
    let Ok(programs) = working_in(&trees, machine) else {
        return;
    };
    for row in &mut free {
        let real = row.path.canonicalize();
        let real = real.as_deref().unwrap_or(&row.path);
        row.kept_because = programs
            .iter()
            .find(|p| p.cwd.as_deref().is_some_and(|cwd| cwd.starts_with(real)))
            .map(occupant);
    }
}

/// Why the worktree at `path` must stay for a program, read right before it
/// would go. Programs that could not be read keep it too.
#[must_use]
pub fn why_occupied(path: &Path, machine: ReadMachine) -> Option<String> {
    match working_in(&[path], machine) {
        Ok(programs) => programs.first().map(occupant),
        Err(why) => Some(format!(
            "volee could not read which programs run in it: {why}"
        )),
    }
}

fn occupant(program: &Program) -> String {
    // The name of its program is a version number.
    let name = if program.path.contains("/claude/versions/") {
        "Claude Code"
    } else {
        &program.name
    };
    format!("{name} (pid {}) runs in it", program.pid)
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
