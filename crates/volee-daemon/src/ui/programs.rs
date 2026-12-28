//! The programs an agent launched that still run, found in the process table:
//! the drones of any AI, with or without hooks (ADR 0034).
//!
//! A program belongs to an agent when it descends from the agent's process.
//! A script started detached (`nohup`, `setsid`, reparented to launchd) has no
//! hook and no parent left, but it keeps its environment: the session Claude
//! Code sets in what an agent runs says whose it is, and nothing else then
//! does. Without one, for another AI, the `VOLEE_LAUNCH` volee sets on the
//! agents it launches does.

use std::collections::{HashMap, HashSet};

use volee_mux::process::{self, Row};
use volee_proto::records::LAUNCH_VARIABLE;
use volee_proto::ui::{Drone, DroneSource, Earlier, How};

use crate::digest::lately::Front;
use crate::digest::words;

/// A program younger than this is not shown: the hooks and the wrappers of
/// every tool call would flicker.
const MIN_AGE_S: u64 = 3;
/// A program that started within this many seconds of its agent is part of
/// the agent (its servers and helpers), not something it launched.
const BORN_WITH_S: u64 = 8;
/// Set by Claude Code, to its own session, in what an agent runs.
const SESSION_VARIABLE: &str = "CLAUDE_CODE_SESSION_ID";
/// The longest command kept.
const LINE: usize = 120;
/// What an agent's own tooling runs, never a drone.
const NOISE: &[&str] = &[
    "caffeinate",
    "volee",
    "claude",
    "less",
    "more",
    "ps",
    "lsof",
];

/// How long after a command in front stopped its hook may still come, in milliseconds.
const HOOK_LATE_MS: i64 = 3_000;

/// Puts in `seen` what the agent waits for now, and what it waited for that stopped with
/// `nobody` to say how: the person pressed `esc`. When it stopped is only known when
/// the table was read a moment before, which `lately` says.
pub(crate) fn wait(
    seen: &mut Vec<Drone>,
    mut waited: Vec<Drone>,
    nobody: impl Fn(&str) -> bool,
    lately: bool,
    now_ms: i64,
) {
    for mut before in std::mem::take(seen) {
        if let Some(front) = waited.iter_mut().find(|front| front.id == before.id) {
            // Ages are whole seconds: it would begin at another moment each time.
            front.started_at = before.started_at;
        } else if nobody(&before.id) && (lately || before.ended_at.is_some()) {
            before.ended_at.get_or_insert(now_ms);
            before.how = Some(How::Unknown);
            (before.command, before.shell) = (None, None);
            waited.push(before);
        }
    }
    *seen = waited;
}

/// Whether a command in front is shown: it runs, or it stopped long enough ago for its
/// hook to have come.
pub(crate) fn shows(front: &Drone, now_ms: i64) -> bool {
    front
        .ended_at
        .is_none_or(|end| now_ms - end >= HOOK_LATE_MS)
}

/// One running program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Proc {
    pub(crate) pid: u32,
    pub(crate) ppid: u32,
    /// Seconds since it started.
    pub(crate) age_s: u64,
    pub(crate) command: String,
    /// The launch record it carries, when it does and the system shows it.
    pub(crate) launch: Option<String>,
    /// The Claude Code session that ran it, in the same way.
    pub(crate) session: Option<String>,
}

/// The process table, read again and again. A command line costs more to read
/// than all the rest: it is asked once for each program, once the program is
/// old enough to be shown. By then it has become what it runs (a shell first
/// starts, then runs the command in its place), and the many programs that
/// live a moment cost nothing.
#[derive(Debug, Default)]
pub(crate) struct Table {
    known: HashMap<u32, (String, process::With<2>)>,
    pub(crate) procs: Vec<Proc>,
    /// The launch records seen in an agent their own did not start.
    pub(crate) shared: HashSet<String>,
}

impl Table {
    /// Reads the table again. When it cannot be read the last one stays: no
    /// answer does not mean that everything ended. Says whether it was read.
    pub(crate) fn refresh(&mut self) -> bool {
        let Some(rows) = process::list(false).filter(|rows| !rows.is_empty()) else {
            return false;
        };
        self.known
            .retain(|pid, (start, _)| rows.iter().any(|r| r.pid == *pid && r.start == *start));
        let new: Vec<u32> = rows
            .iter()
            .filter(|row| row.age_s >= MIN_AGE_S && !self.known.contains_key(&row.pid))
            .map(|row| row.pid)
            .collect();
        let mut read = process::details_with(&new, [LAUNCH_VARIABLE, SESSION_VARIABLE]);
        for row in &rows {
            if let Some(details) = read.remove(&row.pid) {
                self.known.insert(row.pid, (row.start.clone(), details));
            }
        }
        self.procs = rows.iter().filter_map(|row| self.proc(row)).collect();
        true
    }

    fn proc(&self, row: &Row) -> Option<Proc> {
        let (_, (command, [launch, session])) = self.known.get(&row.pid)?;
        Some(Proc {
            pid: row.pid,
            ppid: row.ppid,
            age_s: row.age_s,
            command: command.clone(),
            launch: launch.clone(),
            session: session.clone(),
        })
    }
}

fn base(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_shell(program: &str) -> bool {
    matches!(
        base(program),
        "sh" | "bash" | "zsh" | "fish" | "dash" | "ksh"
    )
}

fn shorten(text: &str) -> String {
    let flat: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LINE)
        .collect();
    flat
}

/// What a kept process is called and what it does.
fn describe(command: &str) -> (String, Option<String>) {
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let args: Vec<&str> = words.collect();
    if is_shell(program) {
        // `sh -c "..."` is its text; `bash script.sh` is the script.
        if let Some(at) = args
            .iter()
            .position(|a| a.starts_with('-') && a.ends_with('c'))
        {
            let script = args[at + 1..].join(" ");
            return (
                base(program).to_owned(),
                Some(shorten(script.trim_matches(['"', '\'']))),
            );
        }
        if let Some(script) = args.iter().find(|a| !a.starts_with('-')) {
            return (base(script).to_owned(), None);
        }
    }
    (
        base(program).to_owned(),
        Some(shorten(&args.join(" "))).filter(|rest| !rest.is_empty()),
    )
}

/// An agent whose programs are looked for.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Launcher<'a> {
    /// Its process, while it runs.
    pub(crate) pid: Option<u32>,
    /// Its launch record, when volee launched it.
    pub(crate) launch: Option<&'a str>,
    /// Its session.
    pub(crate) session: &'a str,
    /// Those it had before.
    pub(crate) earlier: &'a [Earlier],
    /// The commands its hooks already told of, listed as drones of their own:
    /// their processes are not listed again.
    pub(crate) told: &'a [&'a str],
}

/// The process table around the agents of one snapshot.
pub(crate) struct Machine<'a> {
    procs: &'a [Proc],
    by_pid: HashMap<u32, &'a Proc>,
    /// The process of every agent that runs.
    agents: HashSet<u32>,
}

fn program_of(p: &Proc) -> &str {
    p.command
        .split_whitespace()
        .next()
        .map(base)
        .unwrap_or_default()
}

/// Whether `p` lost its parent: it went to pid 1, or, in a Linux session, to
/// the service manager of the user.
fn left_alone(p: &Proc, by_pid: &HashMap<u32, &Proc>) -> bool {
    p.ppid == 1 || by_pid.get(&p.ppid).is_some_and(|parent| is_reaper(parent))
}

/// Pid 1, or what takes the programs left alone in its place.
fn is_reaper(p: &Proc) -> bool {
    p.pid == 1 || matches!(program_of(p), "systemd" | "init")
}

/// A shell an agent runs a tool call in.
fn is_wrapper(p: &Proc, agent: Option<u32>) -> bool {
    let mut words = p.command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let runs_text = words.any(|a| a.starts_with('-') && a.ends_with('c'));
    is_shell(program)
        && ((Some(p.ppid) == agent && runs_text) || p.command.contains("/shell-snapshots/"))
}

/// Whether `p` is the git Claude Code runs for itself (it watches the
/// repository) or the shell it runs it in: both carry this setting, which it
/// gives to no command of the agent.
fn is_claudes_own(p: &Proc) -> bool {
    p.command.contains("protocol.ext.allow=never")
}

/// The letters and digits of a command: what is left the same however a shell
/// quotes it. The process table writes a line break as `\\012`.
fn bare(command: &str) -> String {
    command
        .replace("\\012", "")
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Whether `p` is the shell Claude Code runs `command` in.
fn is_shell_of(p: &Proc, command: &str) -> bool {
    p.command.contains("/shell-snapshots/")
        && p.command
            .split_once("&& eval ")
            .is_some_and(|(_, text)| bare(text).starts_with(&bare(command)))
}

fn started(p: &Proc, now_ms: i64) -> i64 {
    now_ms - i64::try_from(p.age_s).unwrap_or(0) * 1000
}

impl<'a> Machine<'a> {
    pub(crate) fn new(procs: &'a [Proc], agents: impl IntoIterator<Item = u32>) -> Self {
        Self {
            procs,
            by_pid: procs.iter().map(|p| (p.pid, p)).collect(),
            agents: agents.into_iter().collect(),
        }
    }

    /// The commands of `open` that the agent of process `agent` waits for, each with the
    /// shell it runs in: a shell of this agent that nothing else explains. Two calls
    /// of the same command have a shell each.
    pub(crate) fn in_front<'b>(
        &self,
        agent: Option<u32>,
        open: impl Iterator<Item = &'b Front>,
        now_ms: i64,
    ) -> Vec<Drone> {
        let Some(agent) = agent else {
            return Vec::new();
        };
        let mut open: Vec<(&Front, &str)> = open
            .filter_map(|front| Some((front, front.command.as_deref()?)))
            .collect();
        // The beginning of a command is found in it too: the longest choose first.
        open.sort_by_key(|(_, command)| std::cmp::Reverse(command.len()));
        let mut taken = HashSet::new();
        let mut found = Vec::new();
        for (front, command) in open {
            let shells = self.procs.iter().filter(|p| {
                !taken.contains(&p.pid)
                    && self.agent_above(p) == Some(agent)
                    // Ages are whole seconds, read at another moment.
                    && started(p, now_ms) + 3000 >= front.at
                    && is_shell_of(p, command)
            });
            // An older one may run the same command in the background.
            if let Some(shell) = shells.min_by_key(|p| p.age_s) {
                taken.insert(shell.pid);
                found.push(Drone {
                    started_at: started(shell, now_ms),
                    command: Some(command.to_owned()),
                    shell: Some(shell.pid),
                    ..front.drone()
                });
            }
        }
        found
    }

    /// The parents of a program, the nearest first.
    fn above(&self, p: &Proc) -> impl Iterator<Item = &'a Proc> {
        let mut at = p.ppid;
        std::iter::from_fn(move || {
            let parent = *self.by_pid.get(&at)?;
            at = parent.ppid;
            Some(parent)
        })
        // Deeper than any real tree: ends a cycle.
        .take(64)
    }

    /// The nearest agent a program runs under.
    fn agent_above(&self, p: &Proc) -> Option<u32> {
        self.above(p)
            .map(|parent| parent.pid)
            .find(|pid| self.agents.contains(pid))
    }

    /// Whether the launch record of an agent says who started a program.
    /// Claude Code's background service hands its own environment down: a
    /// session of the person could carry the record of the agent whose launch
    /// started the service. Once another agent that this one did not start
    /// carries the record, it proves nothing.
    fn trusted(&self, agent: Launcher<'_>) -> bool {
        self.agents
            .iter()
            .filter(|pid| Some(**pid) != agent.pid)
            .filter_map(|pid| self.by_pid.get(pid))
            .filter(|other| agent.launch.is_some() && other.launch.as_deref() == agent.launch)
            .all(|other| {
                self.above(other)
                    .any(|parent| Some(parent.pid) == agent.pid)
            })
    }

    /// `agent` without its launch record when that proves nothing, now or
    /// before: what another agent detached keeps the record after that agent
    /// ended, when nothing contradicts it any more.
    pub(crate) fn proven<'b>(
        &self,
        agent: Launcher<'b>,
        shared: &mut HashSet<String>,
    ) -> Launcher<'b> {
        if let Some(launch) = agent.launch
            && !self.trusted(agent)
        {
            shared.insert(launch.to_owned());
        }
        Launcher {
            launch: agent.launch.filter(|launch| !shared.contains(*launch)),
            ..agent
        }
    }

    /// The program an agent detached, from one below it that shows the
    /// agent's launch record: the table hides the environment of Apple's own
    /// programs (`sh`, `bash`, `sleep`), so a script is often recognised only
    /// by what it runs. What is older than the agent is not its doing (a
    /// multiplexer the program runs in); once the agent is gone, only shells
    /// are climbed.
    fn detached_root(&self, p: &'a Proc, agent_age: Option<u64>, earlier: &[Earlier]) -> u32 {
        self.above(p)
            .take_while(|parent| {
                !is_reaper(parent)
                    && !earlier.iter().any(|one| one.pid == Some(parent.pid))
                    && agent_age.map_or_else(
                        || is_shell(parent.command.split_whitespace().next().unwrap_or("")),
                        |age| parent.age_s <= age,
                    )
            })
            .last()
            .unwrap_or(p)
            .pid
    }

    /// The programs `agent` launched that run, the oldest first: the top-most
    /// of its descendants, of those that carry its session or, when they say
    /// none, its launch record, and of
    /// `kept`, the detached ones found before (process id and start).
    pub(crate) fn launched_by(
        &self,
        agent: Launcher<'_>,
        kept: &[(u32, i64)],
        now_ms: i64,
    ) -> Vec<Drone> {
        let agent_age = agent
            .pid
            .and_then(|pid| self.by_pid.get(&pid))
            .map(|p| p.age_s);
        let started = |p: &Proc| started(p, now_ms);
        let launch = agent.launch.filter(|_| self.trusted(agent));
        // What an earlier session of it started was born under another program,
        // after the left arrow.
        let before = |p: &Proc| {
            let session = p.session.as_deref()?;
            agent.earlier.iter().find(|one| one.session == session)
        };
        let age_above = |p: &Proc| match before(p) {
            Some(one) => Some(self.by_pid.get(&one.pid?)?.age_s),
            None => agent_age,
        };
        let carries = |p: &Proc| match p.session.as_deref() {
            Some(session) => session == agent.session || before(p).is_some(),
            None => launch.is_some() && p.launch.as_deref() == launch,
        };
        let tagged: HashSet<u32> = self
            .procs
            .iter()
            .filter(|p| carries(p))
            .filter(|p| !self.agents.contains(&p.pid) && self.agent_above(p).is_none())
            .map(|p| self.detached_root(p, age_above(p), agent.earlier))
            .collect();
        // Ages are whole seconds, read at different moments.
        let was_kept = |p: &Proc| {
            kept.iter()
                .any(|(pid, at)| *pid == p.pid && (started(p) - at).abs() <= 3000)
        };
        // What starts with the agent (its MCP servers, its helpers) is not a
        // drone; a script that left its parent was detached on purpose,
        // however quick the agent was to start it.
        let born_later = |p: &Proc| age_above(p).is_none_or(|age| p.age_s + BORN_WITH_S < age);
        let ours = |p: &Proc| {
            let its_own = agent.earlier.iter().any(|one| one.pid == Some(p.pid));
            if self.agents.contains(&p.pid) || its_own {
                return false;
            }
            match self.agent_above(p) {
                Some(above) => Some(above) == agent.pid && born_later(p),
                None => {
                    (tagged.contains(&p.pid) || was_kept(p))
                        && (left_alone(p, &self.by_pid) || born_later(p))
                }
            }
        };
        let told = |p: &Proc| {
            self.above(p)
                .any(|parent| agent.told.iter().any(|said| is_shell_of(parent, said)))
        };
        let shown: HashSet<u32> = self
            .procs
            .iter()
            .filter(|p| ours(p))
            .filter(|p| {
                p.age_s >= MIN_AGE_S
                    && !is_wrapper(p, agent.pid)
                    && !NOISE.contains(&program_of(p))
                    && !is_claudes_own(p)
                    && !self.above(p).any(is_claudes_own)
                    && !told(p)
            })
            .map(|p| p.pid)
            .collect();
        let mut drones: Vec<Drone> = self
            .procs
            .iter()
            .filter(|p| shown.contains(&p.pid))
            // Top-most only: a program's own children are it.
            .filter(|p| !self.above(p).any(|parent| shown.contains(&parent.pid)))
            .map(|p| {
                let (kind, task) = describe(&p.command);
                Drone {
                    id: p.pid.to_string(),
                    kind,
                    task,
                    name: Some(words::of_process(&p.command)),
                    source: DroneSource::Program,
                    uncertain: self.agent_above(p).is_none(),
                    started_at: started(p),
                    ..Drone::default()
                }
            })
            .collect();
        drones.sort_by_key(|drone| drone.started_at);
        drones
    }
}

/// How long a program that ended stays remembered.
const REMEMBERED_MS: i64 = 10 * 60 * 1000;

/// Merges what runs now into what was seen before: a program that no longer
/// runs ended (its exit code is not known: the process table does not keep
/// it), and an old end is forgotten.
pub(crate) fn follow(before: &mut Vec<Drone>, running: Vec<Drone>, now_ms: i64) {
    for drone in before.iter_mut() {
        if drone.ended_at.is_none() && !running.iter().any(|r| r.id == drone.id) {
            (drone.ended_at, drone.how) = (Some(now_ms), Some(How::Unknown));
        }
    }
    for drone in running {
        match before.iter_mut().find(|d| d.id == drone.id) {
            // Once seen under its agent, it stays its own after it left it.
            Some(known) if known.ended_at.is_none() => {
                (known.task, known.name) = (drone.task, drone.name);
                known.uncertain &= drone.uncertain;
            }
            // A new program that reuses a process id.
            Some(known) => *known = drone,
            None => before.push(drone),
        }
    }
    before.retain(|d| d.ended_at.is_none_or(|end| now_ms - end < REMEMBERED_MS));
}

#[cfg(test)]
mod tests;
