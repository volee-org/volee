//! The running programs and where each works, to tell what works inside a
//! worktree: removing it would pull the floor from under that program.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::process::{self, Row};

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
    /// The files of its code, real paths: its program and what it loaded, when
    /// they were read.
    pub code: Vec<PathBuf>,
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
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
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

/// The program of a row of `ps`.
#[must_use]
pub fn named(row: Row) -> Option<Program> {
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

/// Parses `lsof -a -d cwd,txt -Fpfn`: a `p<pid>` line, then for each file its
/// `f<descriptor>` line and its `n<path>` line.
#[cfg(not(target_os = "linux"))]
fn parse_open(text: &str) -> Open {
    let mut found = Open::new();
    let (mut pid, mut code) = (None, false);
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix('p') {
            pid = rest.parse::<u32>().ok();
        } else if let Some(descriptor) = line.strip_prefix('f') {
            code = descriptor == "txt";
        } else if let (Some(path), Some(pid)) = (line.strip_prefix('n'), pid) {
            let place: &mut Place = found.entry(pid).or_default();
            if code {
                place.code.push(PathBuf::from(path));
            } else {
                place.cwd = Some(PathBuf::from(path));
            }
        }
    }
    found
}

/// Where a program works, and the files of its code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Place {
    cwd: Option<PathBuf>,
    code: Vec<PathBuf>,
}

type Open = HashMap<u32, Place>;

/// What the machine runs now, with working directories.
///
/// # Errors
///
/// Why it could not be read, which is not the same as nothing running.
pub fn read_machine() -> Result<Vec<Program>, String> {
    joined(process::list(true), open_files())
}

/// Where each program works and from. On Linux the system says it, and `lsof` is
/// often missing.
#[cfg(target_os = "linux")]
fn open_files() -> Result<Open, String> {
    let entries = std::fs::read_dir("/proc").map_err(|why| format!("/proc: {why}"))?;
    Ok(entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let link = |name| std::fs::read_link(entry.path().join(name)).ok();
            let place = Place {
                cwd: link("cwd"),
                code: link("exe").into_iter().collect(),
            };
            place.cwd.is_some().then_some((pid, place))
        })
        .collect())
}

/// Where each program works and from.
#[cfg(not(target_os = "linux"))]
fn open_files() -> Result<Open, String> {
    // It gives up by itself on a mount that does not answer after fifteen
    // seconds. Its exit code only says that something was not found.
    const LSOF: Duration = Duration::from_secs(20);
    let mut command = std::process::Command::new("lsof");
    command.args(["-w", "-a", "-d", "cwd,txt", "-Fpfn"]);
    crate::exec::answer(command, "", LSOF).map(|said| parse_open(&said.out))
}

/// The programs `ps` listed, each with its directory.
fn joined(rows: Option<Vec<Row>>, open: Result<Open, String>) -> Result<Vec<Program>, String> {
    let rows = rows
        .filter(|rows| !rows.is_empty())
        .ok_or("ps did not say which programs run")?;
    let mut open = open?;
    // This very process has one: without it, the rest is not to be believed.
    if open
        .get(&std::process::id())
        .is_none_or(|own| own.cwd.is_none())
    {
        return Err("the system did not say where the programs work".to_owned());
    }
    let mut programs: Vec<Program> = rows.into_iter().filter_map(named).collect();
    for program in &mut programs {
        let place = open.remove(&program.pid).unwrap_or_default();
        (program.cwd, program.code) = (place.cwd, place.code);
    }
    Ok(programs)
}

/// How the machine is read: [`read_machine`], but in tests.
pub type ReadMachine = fn() -> Result<Vec<Program>, String>;

/// How [`agent_at`] is asked, but in tests.
pub type ReadAgent = fn(u32) -> Result<Option<Program>, String>;

/// The AIs that run, and the parent of every process.
struct Agents {
    parents: HashMap<u32, u32>,
    /// With their command lines. Those of the other programs are not kept.
    programs: HashMap<u32, Program>,
}

/// The last answer of something slow to read, and when that began.
type Last<T> = Mutex<Option<(Instant, T)>>;

/// Gives `take` what `read` says. One reading at a time, which serves all who came
/// before it began, one that failed included: several agents that start together would
/// starve each other's `ps`.
fn at_one_reading<T, R>(last: &Last<T>, read: impl FnOnce() -> T, take: impl FnOnce(&T) -> R) -> R {
    let came = Instant::now();
    let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
    let known = last.take().filter(|(since, _)| *since >= came);
    let (_, answer) = last.insert(known.unwrap_or_else(|| (Instant::now(), read())));
    take(answer)
}

/// The AI that runs the process `pid`: itself, or the nearest one above it, with its
/// command line. `None` when there is none.
///
/// # Errors
///
/// Why the programs could not be read, which is not the same as no AI there.
pub fn agent_at(pid: u32) -> Result<Option<Program>, String> {
    static LAST: Last<Option<Agents>> = Mutex::new(None);
    let read = || {
        let rows = process::list(true).filter(|rows| !rows.is_empty())?;
        Some(agents_of(rows, process::commands()?))
    };
    at_one_reading(&LAST, read, |agents| {
        let agents = agents.as_ref().ok_or("ps did not say which programs run")?;
        Ok(nearest_agent(agents, pid))
    })
}

fn agents_of(rows: Vec<Row>, mut commands: HashMap<u32, String>) -> Agents {
    let parents = rows.iter().map(|row| (row.pid, row.ppid)).collect();
    let programs = rows.into_iter().filter_map(|row| {
        let command = commands.remove(&row.pid).unwrap_or_default();
        let is_agent = process::is_agent(&row.path, &command);
        let program = Program {
            command,
            ..named(row).filter(|_| is_agent)?
        };
        Some((program.pid, program))
    });
    Agents {
        parents,
        programs: programs.collect(),
    }
}

fn nearest_agent(agents: &Agents, pid: u32) -> Option<Program> {
    let line = process::lineage(&agents.parents, &[pid]);
    line.iter()
        .find_map(|pid| agents.programs.get(pid))
        .cloned()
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
    found.retain(|program| trees.iter().any(|tree| works_in(program, tree)));
    if !found.is_empty() {
        thread::sleep(STILL);
        found = survivors(&found, &machine()?);
    }
    Ok(found)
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

/// Whether the program works in `tree`, a real path, or runs from it: a server
/// built there and started from another folder. The git this very process runs
/// to read a worktree does not count.
fn works_in(program: &Program, tree: &Path) -> bool {
    let own_git = program.ppid == std::process::id() && program.name == "git";
    !own_git
        && (program.cwd.iter())
            .chain(&program.code)
            .any(|path| path.starts_with(tree))
}

/// The programs in many worktrees, for a list: the machine is read twice at
/// most, however many there are. Only what is said on a screen comes from
/// here: [`why_occupied`] is asked again before anything is removed.
#[derive(Debug)]
pub struct Occupants {
    machine: ReadMachine,
    first: OnceLock<Vec<Program>>,
    then: OnceLock<Vec<Program>>,
}

impl Occupants {
    /// Nothing is read before it is asked for.
    #[must_use]
    pub fn new(machine: ReadMachine) -> Self {
        Self {
            machine,
            first: OnceLock::new(),
            then: OnceLock::new(),
        }
    }

    /// Whether the process `pid` is gone, for sure: not when the machine could
    /// not be read, nor when another process has this number now.
    #[must_use]
    pub fn gone(&self, pid: u32) -> bool {
        let read = || (self.machine)().unwrap_or_default();
        let first = self.first.get_or_init(read);
        !first.is_empty() && !first.iter().any(|program| program.pid == pid)
    }

    /// The program that works in `path`, in words. Nothing is said when the
    /// machine could not be read.
    #[must_use]
    pub fn of(&self, path: &Path) -> Option<String> {
        let tree = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let read = || (self.machine)().unwrap_or_default();
        let first = self.first.get_or_init(read);
        let mut inside = first.iter().filter(|p| works_in(p, &tree)).peekable();
        inside.peek()?;
        let then = self.then.get_or_init(|| {
            thread::sleep(STILL);
            read()
        });
        inside
            .find(|p| then.iter().any(|now| now.is(p)))
            .map(occupant)
    }
}

#[cfg(test)]
mod tests;
