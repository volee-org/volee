//! The programs a mission SEEMS to have left running (ADR 0028).
//!
//! Closing stops the mission's agents and nothing else: no signal goes to any
//! other program. It only says what it saw. A program seems left by the
//! mission in two cases, and no more is claimed:
//!
//! - it descends from one of the mission's agents (its parent chain reaches
//!   the agent's process);
//! - its working directory is inside a worktree volee is about to remove.
//!
//! They are collected BEFORE the agents are stopped, so the link is not lost
//! when a program is reparented to `init`, and read again afterwards: only a
//! program still alive (same pid, same start time) is reported. A worktree
//! where one still runs is kept.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A running program, as `ps` and `lsof` give it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Its process id.
    pub pid: u32,
    /// Its parent's process id.
    pub ppid: u32,
    /// The program's name.
    pub name: String,
    /// When it started, as `ps` writes it: with its pid, what tells it apart
    /// from another program that reuses the pid.
    pub since: String,
    /// Its working directory, when known.
    pub cwd: Option<PathBuf>,
}

impl Program {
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

/// Parses `ps -axww -o pid=,ppid=,lstart=,comm=`: `lstart` is five words.
#[must_use]
pub fn parse_table(text: &str) -> Vec<Program> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            let parent = words.next()?.parse().ok()?;
            let since: Vec<&str> = words.by_ref().take(5).collect();
            if since.len() != 5 {
                return None;
            }
            let command: Vec<&str> = words.collect();
            let command = command.join(" ");
            let name = Path::new(command.split(" -").next().unwrap_or(&command))
                .file_name()?
                .to_string_lossy()
                .into_owned();
            Some(Program {
                pid,
                ppid: parent,
                name,
                since: since.join(" "),
                cwd: None,
            })
        })
        .collect()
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

/// What the machine runs now, with working directories. Empty when `ps`
/// cannot be run.
#[must_use]
pub fn read_machine() -> Vec<Program> {
    let table = Command::new("ps")
        .args(["-axww", "-o", "pid=,ppid=,lstart=,comm="])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let cwds = Command::new("lsof")
        .args(["-a", "-d", "cwd", "-Fpn"])
        .output()
        .map(|o| parse_cwds(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default();
    let mut programs = parse_table(&table);
    for program in &mut programs {
        program.cwd = cwds.get(&program.pid).cloned();
    }
    programs
}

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

/// The programs of `machine` that seem left by the mission: descendants of
/// `roots` (the agents' own processes, not reported themselves) and programs
/// whose directory is inside one of `trees`, except what is in `skip`.
#[must_use]
#[allow(clippy::implicit_hasher)]
pub fn seem_left(
    machine: &[Program],
    roots: &[u32],
    trees: &[PathBuf],
    skip: &HashSet<u32>,
) -> Vec<Program> {
    let children: HashMap<u32, Vec<&Program>> =
        machine.iter().fold(HashMap::new(), |mut by, program| {
            by.entry(program.ppid).or_default().push(program);
            by
        });
    let mut descends: HashSet<u32> = HashSet::new();
    let mut queue: Vec<u32> = roots.to_vec();
    while let Some(pid) = queue.pop() {
        for child in children.get(&pid).into_iter().flatten() {
            if descends.insert(child.pid) {
                queue.push(child.pid);
            }
        }
    }
    let mut found: Vec<Program> = machine
        .iter()
        .filter(|p| !roots.contains(&p.pid) && !skip.contains(&p.pid))
        .filter(|p| {
            descends.contains(&p.pid)
                || p.cwd
                    .as_deref()
                    .is_some_and(|cwd| trees.iter().any(|tree| cwd.starts_with(tree)))
        })
        .cloned()
        .collect();
    found.sort_by_key(|p| p.pid);
    found
}

/// Those of `before` that still run: same pid, same start time.
#[must_use]
pub fn survivors(before: &[Program], now: &[Program]) -> Vec<Program> {
    before
        .iter()
        .filter(|old| now.iter().any(|p| p.pid == old.pid && p.since == old.since))
        .cloned()
        .collect()
}

/// Reads the machine and says which programs seem left by the mission.
#[must_use]
pub fn collect(roots: &[u32], trees: &[PathBuf]) -> Vec<Program> {
    let machine = read_machine();
    let skip = own_line(&machine);
    seem_left(&machine, roots, trees, &skip)
}

#[cfg(test)]
mod tests;
