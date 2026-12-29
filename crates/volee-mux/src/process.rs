//! The parents of the running processes, to walk from an agent up to the
//! shell of a pane. Pane ids are reused after a server restart, so a pane
//! named by a variable is believed only when its shell is an ancestor of the
//! agent.
//!
//! Also the one reader of the process table, for whoever looks for the
//! programs an agent started: [`list`] and [`details`].

use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use crate::exec::{self, TIMEOUT};

/// Gives each process id its parent. A trait so that tests need no processes.
pub trait Processes: Send + Sync + Debug {
    /// Child to parent, for every running process.
    fn parents(&self) -> HashMap<u32, u32>;
}

/// The processes of this machine, as `ps` lists them.
#[derive(Debug, Default)]
pub struct Ps;

impl Processes for Ps {
    fn parents(&self) -> HashMap<u32, u32> {
        let mut command = Command::new("/bin/ps");
        command.args(["-axo", "pid=,ppid="]);
        exec::run(command, "", TIMEOUT)
            .map(|out| parse(&out))
            .unwrap_or_default()
    }
}

/// One running program, as `ps` lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its process id.
    pub pid: u32,
    /// Its parent's process id.
    pub ppid: u32,
    /// How long it has run, in seconds.
    pub age_s: u64,
    /// When it started, as `ps` writes it, for people. On Linux `ps` works it
    /// out at each call and may be a second off the last one: compare `start`.
    pub since: String,
    /// When it started, the same at every reading: with the pid, what tells it
    /// apart from another program that reuses the pid.
    pub start: String,
    /// The path of its program, when [`list`] was asked for names.
    pub path: String,
}

/// `ps` for its columns: dates in plain English, whatever the person's language,
/// and commands with their accents, which a `C` locale would spoil.
fn ps() -> Command {
    let utf8 = if cfg!(target_os = "macos") {
        "en_US.UTF-8"
    } else {
        "C.UTF-8"
    };
    let mut command = Command::new("/bin/ps");
    command
        .env_remove("LC_ALL")
        .env("LC_TIME", "C")
        .env("LC_CTYPE", utf8);
    command
}

/// Every running program. The names cost more to read than all the rest: ask
/// for them only when they are used. `None` when `ps` did not answer, which
/// is not the same as nothing running.
#[must_use]
pub fn list(names: bool) -> Option<Vec<Row>> {
    let mut command = ps();
    command.args(["-axww", "-o"]);
    command.arg(if names {
        "pid=,ppid=,etime=,lstart=,comm="
    } else {
        "pid=,ppid=,etime=,lstart="
    });
    let out = exec::run(command, "", TIMEOUT).ok()?;
    let mut found = rows(&out);
    if cfg!(target_os = "linux") {
        read_proc(&mut found, Path::new("/proc"), names);
    }
    Some(found)
}

/// The command line of every running program, by its pid. `None` when `ps` did
/// not answer.
#[must_use]
pub fn commands() -> Option<HashMap<u32, String>> {
    let mut command = ps();
    command.args(["-axww", "-o", "pid=,command="]);
    let out = exec::run(command, "", TIMEOUT).ok()?;
    let read = |line: &str| {
        let (pid, command) = line.trim().split_once(' ')?;
        Some((pid.parse().ok()?, command.trim().to_owned()))
    };
    Some(out.lines().filter_map(read).collect())
}

/// One running program by its pid, with its age and its start. `None` when it
/// no longer runs, or `ps` did not answer.
#[must_use]
pub fn row_of(pid: u32) -> Option<Row> {
    let mut command = ps();
    command.args(["-ww", "-o", "pid=,ppid=,etime=,lstart=", "-p"]);
    command.arg(pid.to_string());
    let out = exec::run(command, "", TIMEOUT).ok()?;
    let mut found = rows(&out);
    if cfg!(target_os = "linux") {
        read_proc(&mut found, Path::new("/proc"), false);
    }
    found.into_iter().find(|row| row.pid == pid)
}

/// Where a program writes its standard output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writes {
    /// To a file that is still there.
    File(PathBuf),
    /// To a file that has no name left: it was removed.
    Removed,
    /// To another program.
    Pipe,
    /// Nowhere: what it writes is thrown away.
    Nowhere,
    /// To something else, such as a terminal or a socket.
    Other,
}

/// Where `pid` writes its standard output, as the system says now. `None` when
/// it does not say: the program ended, is another user's, or the tool that
/// tells is missing. Only the name is asked for, nothing is opened.
#[must_use]
pub fn writes_to(pid: u32) -> Option<Writes> {
    if cfg!(target_os = "linux") {
        let link = std::fs::read_link(format!("/proc/{pid}/fd/1")).ok()?;
        return Some(writes_in_link(&link.to_string_lossy()));
    }
    let mut command = Command::new("lsof");
    command.args(["-a", "-p", &pid.to_string(), "-d", "1", "-Fnkt"]);
    let out = exec::run(command, "", TIMEOUT).ok()?;
    writes_in_lsof(&out)
}

/// Reads what `/proc/<pid>/fd/1` points to.
fn writes_in_link(target: &str) -> Writes {
    if target == "/dev/null" {
        Writes::Nowhere
    } else if target.starts_with("pipe:") {
        Writes::Pipe
    } else if target.starts_with('/') && target.ends_with(" (deleted)") {
        Writes::Removed
    } else if target.starts_with('/') && !target.starts_with("/dev/") {
        Writes::File(PathBuf::from(target))
    } else {
        Writes::Other
    }
}

/// Reads `lsof -a -p <pid> -d 1 -Fnkt`: the type of the file, how many names it
/// has left and its name. `None` when no descriptor is told.
fn writes_in_lsof(out: &str) -> Option<Writes> {
    let field = |letter: char| out.lines().find_map(|line| line.strip_prefix(letter));
    let kind = field('t')?;
    let name = field('n').unwrap_or_default();
    Some(match kind {
        "REG" if field('k') == Some("0") => Writes::Removed,
        "REG" if name.starts_with('/') => Writes::File(PathBuf::from(name)),
        "PIPE" | "FIFO" => Writes::Pipe,
        "CHR" if name == "/dev/null" => Writes::Nowhere,
        _ => Writes::Other,
    })
}

/// What Linux says better than its `ps`: when a program started, counted by
/// the kernel, and its whole path, of which `ps` gives 15 characters of the
/// name. What cannot be read (the program of another user, or one that ended)
/// stays as it was.
fn read_proc(rows: &mut [Row], proc: &Path, names: bool) {
    for row in rows {
        let folder = proc.join(row.pid.to_string());
        if let Ok(stat) = std::fs::read(folder.join("stat"))
            && let Some(start) = start_in(&String::from_utf8_lossy(&stat))
        {
            start.clone_into(&mut row.start);
        }
        if names && let Ok(path) = std::fs::read_link(folder.join("exe")) {
            // Said of a program whose file was replaced since, by an update.
            let path = path.to_string_lossy();
            path.trim_end_matches(" (deleted)")
                .clone_into(&mut row.path);
        }
    }
}

/// The start of a program in `/proc/<pid>/stat`, the 22nd field. The second
/// is its name in parentheses, which may hold spaces and parentheses.
fn start_in(stat: &str) -> Option<&str> {
    let (_, after_the_name) = stat.rsplit_once(')')?;
    after_the_name.split_whitespace().nth(19)
}

/// Reads `pid=,ppid=,etime=,lstart=` and what follows, one program a line:
/// `lstart` is five words.
#[must_use]
pub fn rows(out: &str) -> Vec<Row> {
    out.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            let parent = words.next()?.parse().ok()?;
            let age_s = elapsed(words.next()?)?;
            let since: Vec<&str> = words.by_ref().take(5).collect();
            let since = (since.len() == 5).then(|| since.join(" "))?;
            Some(Row {
                pid,
                ppid: parent,
                age_s,
                start: since.clone(),
                since,
                path: words.collect::<Vec<_>>().join(" "),
            })
        })
        .collect()
}

/// The seconds in `ps`'s `[[dd-]hh:]mm:ss`.
fn elapsed(text: &str) -> Option<u64> {
    let (days, clock) = match text.split_once('-') {
        Some((days, clock)) => (days.parse::<u64>().ok()?, clock),
        None => (0, text),
    };
    let mut seconds = 0;
    for part in clock.split(':') {
        seconds = seconds * 60 + part.parse::<u64>().ok()?;
    }
    Some(days * 86_400 + seconds)
}

/// The command line of a program, and one variable of its environment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Details {
    /// Its command line.
    pub command: String,
    /// The value of the variable asked for. `None` also when the system hides
    /// the environment, as macOS does for Apple's own programs (`sh`, `bash`,
    /// `sleep`): its absence proves nothing.
    pub variable: Option<String>,
}

/// The command line of each of `pids` that runs, and the value of `variable`
/// in its environment. No other variable is kept.
#[must_use]
pub fn details(pids: &[u32], variable: &str) -> HashMap<u32, Details> {
    details_with(pids, [variable])
        .into_iter()
        .map(|(pid, (command, [variable]))| (pid, Details { command, variable }))
        .collect()
}

/// The command line of a program, and what each variable asked for holds.
pub type With<const N: usize> = (String, [Option<String>; N]);

/// The same as [`details`] for several variables, read at once.
#[must_use]
pub fn details_with<const N: usize>(pids: &[u32], variables: [&str; N]) -> HashMap<u32, With<N>> {
    if pids.is_empty() {
        return HashMap::new();
    }
    let wanted: Vec<String> = pids.iter().map(u32::to_string).collect();
    let wanted = wanted.join(",");
    let ask = |form: &str| {
        let mut command = ps();
        command.args([form, "-o", "pid=,command=", "-p", &wanted]);
        exec::run(command, "", TIMEOUT).unwrap_or_default()
    };
    // `e` writes the environment after the command line.
    join_details(&ask("-ww"), &ask("eww"), variables)
}

fn join_details<const N: usize>(
    plain: &str,
    with_environment: &str,
    variables: [&str; N],
) -> HashMap<u32, With<N>> {
    let read = |out: &str| -> HashMap<u32, String> {
        out.lines()
            .filter_map(|line| {
                let (pid, rest) = line.trim().split_once(' ')?;
                Some((pid.parse().ok()?, rest.trim().to_owned()))
            })
            .collect()
    };
    let needles = variables.map(|variable| format!(" {variable}="));
    let environments = read(with_environment);
    read(plain)
        .into_iter()
        .map(|(pid, command)| {
            // Only what comes after the command line is the environment: a
            // command that merely names the variable does not carry it.
            let environment = environments
                .get(&pid)
                .and_then(|line| line.strip_prefix(command.as_str()))
                .unwrap_or_default();
            let values = needles.each_ref().map(|needle| {
                let from = environment.find(needle.as_str())? + needle.len();
                let value = environment[from..].split_whitespace().next()?;
                Some(value.to_owned())
            });
            (pid, (command, values))
        })
        .collect()
}

/// Reads lines of `pid ppid`; what follows on a line is ignored.
pub fn parse(out: &str) -> HashMap<u32, u32> {
    out.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
        })
        .collect()
}

/// `starts` and their ancestors, the nearest first, without pid 1.
pub fn lineage<S: BuildHasher>(parents: &HashMap<u32, u32, S>, starts: &[u32]) -> Vec<u32> {
    let mut line: Vec<u32> = Vec::new();
    for start in starts {
        let mut pid = *start;
        // The check on `contains` also ends a cycle.
        while pid > 1 && !line.contains(&pid) {
            line.push(pid);
            match parents.get(&pid) {
                Some(parent) => pid = *parent,
                None => break,
            }
        }
    }
    line
}

/// The programs of the AIs that run commands, by the name they are started by.
/// Exact, so that a desktop application (`Claude`), whose terminal a person
/// types in, is not one of them.
const AGENTS: &[&str] = &[
    "claude",
    "codex",
    "gemini",
    "cursor-agent",
    "opencode",
    "aider",
    "copilot",
    "qwen",
    "grok",
    "amp",
    "crush",
    "goose",
];
/// Where Claude Code keeps its programs, which may be called by their version.
const CLAUDE_CODE: &[&str] = &["/share/claude/versions/", "/@anthropic-ai/claude-code/"];

/// Whether a program is an AI that runs commands: by its path, or by its
/// command line, whose first word it may have chosen and whose second is the
/// script of an interpreter.
pub(crate) fn is_agent(path: &str, command: &str) -> bool {
    let named = |word: &str| {
        let base = word.rsplit('/').next().unwrap_or(word);
        let stem = [".js", ".mjs", ".cjs", ".py"]
            .iter()
            .find_map(|end| base.strip_suffix(end))
            .unwrap_or(base);
        AGENTS.contains(&stem) || CLAUDE_CODE.iter().any(|at| word.contains(at))
    };
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let base = |word: &str| word.rsplit('/').next().unwrap_or(word).to_owned();
    let interprets = [path, program].iter().any(|word| {
        let base = base(word).to_lowercase();
        ["node", "bun", "deno", "python", "ruby"]
            .iter()
            .any(|name| base.starts_with(name))
    });
    let mut script = || words.find(|word| !word.starts_with('-'));
    named(path) || named(program) || interprets && script().is_some_and(named)
}

/// A process and what runs it, as this machine shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    /// The process, then its ancestors, the nearest first, without pid 1.
    pub pids: Vec<u32>,
    /// One of them is an AI that runs commands.
    pub agent: bool,
    /// The process has a controlling terminal: somebody's shell, a pane, an
    /// interface. What an agent runs with a tool has none.
    pub terminal: bool,
    /// It came by ssh, whose commands have no terminal.
    pub ssh: bool,
}

impl Line {
    /// The line of `pid` alone, in a terminal: what a person types in.
    #[must_use]
    pub fn typed(pid: u32) -> Self {
        Self {
            pids: vec![pid],
            terminal: true,
            ..Self::default()
        }
    }
}

/// Reads the line of a process.
pub type ReadLine = fn(u32) -> Option<Line>;

/// The lines of some processes, read together.
struct Reading {
    /// Right before the first `ps` started.
    since: Instant,
    lines: HashMap<u32, Option<Line>>,
}

/// The processes to read next, and the last reading.
static ASKED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static LAST: Mutex<Option<Reading>> = Mutex::new(None);

/// The line of `pid`. `None` when `ps` did not answer, or no longer lists it:
/// nobody knows who that was.
///
/// One reading at a time: many `ps` at once starve each other until none
/// answers. Who comes meanwhile waits for the next one, which serves them all,
/// and never takes what was read, or began to be, before they came.
#[must_use]
pub fn line_of(pid: u32) -> Option<Line> {
    let came = Instant::now();
    let asked = || ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    asked().push(pid);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(reading) = last.as_ref().filter(|reading| reading.since >= came)
        && let Some(line) = reading.lines.get(&pid)
    {
        return line.clone();
    }
    // Taken before the clock is read: whoever is in it came before.
    let mut pids = std::mem::take(&mut *asked());
    pids.push(pid);
    let since = Instant::now();
    let lines = lines_of(&pids);
    let line = lines.get(&pid).cloned().flatten();
    *last = Some(Reading { since, lines });
    line
}

/// Reads the line of each of `asked`.
fn lines_of(asked: &[u32]) -> HashMap<u32, Option<Line>> {
    let none = || asked.iter().map(|pid| (*pid, None)).collect();
    let read = |columns: &str, only: &str| {
        let mut command = ps();
        if only.is_empty() {
            command.args(["-axo", columns]);
        } else {
            command.args(["-ww", "-o", columns, "-p", only]);
        }
        exec::run(command, "", TIMEOUT)
            .ok()
            .filter(|out| !out.trim().is_empty())
    };
    let table = || read("pid=,ppid=", "");
    let Some(mut out) = table().or_else(table) else {
        return none();
    };
    // An ancestor that ended while `ps` wrote: read once more, its child has
    // another parent by now. One still missing is another user's, which some
    // systems hide.
    let cut = |out: &str| {
        let parents = parse(out);
        let mut here = asked.iter().filter(|pid| parents.contains_key(pid));
        here.any(|pid| {
            lineage(&parents, &[*pid])
                .iter()
                .any(|one| !parents.contains_key(one))
        })
    };
    if cut(&out)
        && let Some(again) = table()
    {
        out = again;
    }
    let parents = parse(&out);
    let here: Vec<u32> = asked
        .iter()
        .filter(|pid| parents.contains_key(pid))
        .copied()
        .collect();
    if here.is_empty() {
        return none();
    }
    let only: Vec<String> = lineage(&parents, &here)
        .iter()
        .filter(|pid| parents.contains_key(pid))
        .map(u32::to_string)
        .collect();
    let only = only.join(",");
    let twice = |columns: &str| read(columns, &only).or_else(|| read(columns, &only));
    // Each takes tens of milliseconds, and somebody waits: at the same time.
    let (paths, commands) = std::thread::scope(|scope| {
        let commands = scope.spawn(|| twice("pid=,command="));
        (twice("pid=,tty=,comm="), commands.join().ok().flatten())
    });
    let (Some(paths), Some(commands)) = (paths, commands) else {
        return none();
    };
    asked
        .iter()
        .map(|pid| (*pid, line_from(*pid, &out, &paths, &commands)))
        .collect()
}

/// The line of `pid`, from what `ps` wrote: the parents of all programs, then
/// the terminals and paths, and the commands, of those of the line.
fn line_from(pid: u32, table: &str, paths: &str, commands: &str) -> Option<Line> {
    let parents = parse(table);
    if !parents.contains_key(&pid) {
        return None;
    }
    let texts = |out: &str| -> HashMap<u32, String> {
        out.lines()
            .filter_map(|line| {
                let (pid, text) = line.trim().split_once(' ')?;
                Some((pid.parse().ok()?, text.trim().to_owned()))
            })
            .collect()
    };
    let (seen, commands) = (texts(paths), texts(commands));
    // It ended since.
    let (tty, _) = seen.get(&pid)?.split_once(' ')?;
    let terminal = !matches!(tty, "?" | "??" | "-");
    let pids = lineage(&parents, &[pid]);
    // One above it ended before its program was read: it may have been an AI.
    if pids.iter().any(|one| {
        parents.contains_key(one) && !(seen.contains_key(one) && commands.contains_key(one))
    }) {
        return None;
    }
    let of = |all: &HashMap<u32, String>, pid: &u32| all.get(pid).cloned().unwrap_or_default();
    let path = |pid: &u32| {
        of(&seen, pid)
            .split_once(' ')
            .map_or_else(String::new, |(_, path)| path.trim().to_owned())
    };
    Some(Line {
        agent: pids
            .iter()
            .any(|pid| is_agent(&path(pid), &of(&commands, pid))),
        // `sshd: jeff@notty` in its command line, `sshd-session` in its path.
        ssh: pids.iter().any(|pid| {
            let path = path(pid);
            path.rsplit('/').next().unwrap_or(&path).starts_with("sshd")
        }),
        terminal,
        pids,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[derive(Debug)]
    pub(crate) struct Table(pub(crate) &'static str);

    impl Processes for Table {
        fn parents(&self) -> HashMap<u32, u32> {
            parse(self.0)
        }
    }

    #[test]
    fn the_recorded_walk_reaches_the_shell_of_the_pane() {
        let table = include_str!("../tests/fixtures/tmux/ps-walk.txt");
        assert_eq!(
            lineage(&parse(table), &[25879]),
            [25879, 25878, 25876, 24525, 24524]
        );
    }

    #[test]
    fn where_a_program_writes_is_read_from_lsof() {
        let file = "p10\nf1\ntREG\nk1\nn/tmp/run/tasks/b1.output\n";
        let expected = Writes::File(PathBuf::from("/tmp/run/tasks/b1.output"));
        assert_eq!(writes_in_lsof(file), Some(expected));
        let removed = "p10\nf1\ntREG\nk0\nn/tmp/run/tasks/b1.output\n";
        assert_eq!(writes_in_lsof(removed), Some(Writes::Removed));
        let pipe = "p10\nf1\ntPIPE\nn->0x81500d89e2e1a834\n";
        assert_eq!(writes_in_lsof(pipe), Some(Writes::Pipe));
        let null = "p10\nf1\ntCHR\nk1\nn/dev/null\n";
        assert_eq!(writes_in_lsof(null), Some(Writes::Nowhere));
        let terminal = "p10\nf1\ntCHR\nk1\nn/dev/ttys004\n";
        assert_eq!(writes_in_lsof(terminal), Some(Writes::Other));
        assert_eq!(writes_in_lsof(""), None);
        assert_eq!(writes_in_lsof("p10\n"), None);
    }

    #[test]
    fn where_a_program_writes_is_read_from_proc() {
        let file = Writes::File(PathBuf::from("/tmp/run/b1.output"));
        assert_eq!(writes_in_link("/tmp/run/b1.output"), file);
        assert_eq!(
            writes_in_link("/tmp/run/b1.output (deleted)"),
            Writes::Removed
        );
        assert_eq!(writes_in_link("pipe:[4242]"), Writes::Pipe);
        assert_eq!(writes_in_link("/dev/null"), Writes::Nowhere);
        assert_eq!(writes_in_link("/dev/pts/3"), Writes::Other);
        assert_eq!(writes_in_link("socket:[77]"), Writes::Other);
    }

    #[test]
    fn this_very_program_has_a_row_and_one_start() {
        let me = std::process::id();
        let row = row_of(me).expect("ps lists the test");
        assert_eq!(row.pid, me);
        assert_eq!(row_of(me).map(|again| again.start), Some(row.start));
    }

    #[test]
    fn a_listing_is_read_with_ages_start_times_and_names() {
        let read = rows(
            "  101     1 1-02:03:04 Sat Dec 20 10:11:12 2026 /usr/bin/sleep\n\
             5 4 00:07 Mon Jan  1 00:00:00 2027 /Applications/Some App.app/Contents/MacOS/app\n\
             junk\n6 5 03:00 Mon Jan  1 00:00:00 2027    \n",
        );
        assert_eq!(read.len(), 3);
        assert_eq!((read[0].pid, read[0].ppid, read[0].age_s), (101, 1, 93_784));
        assert_eq!(read[0].since, "Sat Dec 20 10:11:12 2026");
        assert_eq!(read[1].age_s, 7);
        assert_eq!(
            read[1].path,
            "/Applications/Some App.app/Contents/MacOS/app"
        );
        assert_eq!(read[2].path, "");
    }

    #[test]
    fn on_linux_the_start_never_moves_and_the_path_is_whole() {
        let dir = tempfile::tempdir().unwrap();
        let program = "/home/me/.local/share/claude/versions/2.1.353";
        let folder = dir.path().join("70");
        std::fs::create_dir(&folder).unwrap();
        let stat = "70 (tmux: a) b) S 1 70 70 0 -1 4194304 9 0 0 0 1 2 0 0 20 0 1 0 8765432 9 9";
        std::fs::write(folder.join("stat"), stat).unwrap();
        std::os::unix::fs::symlink(program, folder.join("exe")).unwrap();
        // The same two programs, read twice: `ps` moves by a second.
        let read = |second: &str, names: bool| {
            let mut read = rows(&format!(
                "70 1 00:09 Thu Dec 24 10:11:{second} 2026 2.1.353\n\
                 71 1 00:09 Thu Dec 24 10:11:12 2026 other-user\n"
            ));
            read_proc(&mut read, dir.path(), names);
            read
        };
        let (first, again) = (read("12", true), read("13", true));
        assert_ne!(first[0].since, again[0].since);
        assert_eq!(first[0].start, "8765432");
        assert_eq!(first[0].start, again[0].start);
        assert_eq!(first[0].path, program);
        assert_eq!(read("12", false)[0].path, "2.1.353");
        // What /proc does not say stays what `ps` said.
        assert_eq!(first[1].path, "other-user");
        assert_eq!(first[1].start, first[1].since);
    }

    #[test]
    fn a_command_is_read_with_its_accents_and_the_start_in_plain_words() {
        // It waits for an input that never comes, and ends with this test.
        let mut child = Command::new("sh")
            .args(["-c", "read line; echo réparé"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id();
        let read = details(&[pid], "VOLEE_LAUNCH");
        let listed = list(true).unwrap_or_default();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(read[&pid].command.contains("réparé"), "{read:?}");
        let row = listed.iter().find(|row| row.pid == pid).unwrap();
        let day = row.since.split(' ').next().unwrap();
        assert!(
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].contains(&day),
            "{}",
            row.since
        );
    }

    #[test]
    fn this_very_program_is_listed_with_its_path_and_one_start() {
        let me = |rows: Vec<Row>| {
            let own = std::process::id();
            rows.into_iter().find(|row| row.pid == own).unwrap()
        };
        let first = me(list(true).unwrap());
        assert!(first.path.starts_with('/'), "{}", first.path);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert_eq!(me(list(true).unwrap()).start, first.start);
    }

    #[test]
    fn a_variable_is_read_from_the_environment_never_from_the_command() {
        let plain = " 10 /bin/claude --x\n11 sh -c VOLEE_LAUNCH=no true\n12 sleep 9\n";
        let full = " 10 /bin/claude --x HOME=/h VOLEE_LAUNCH=ab-12 S=s-1 PATH=/b\n\
                    11 sh -c VOLEE_LAUNCH=no true\n12 sleep 9 OLD_VOLEE_LAUNCH=x\n";
        let read = join_details(plain, full, ["VOLEE_LAUNCH", "S"]);
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            read[&10],
            ("/bin/claude --x".to_owned(), [some("ab-12"), some("s-1")])
        );
        assert_eq!(read[&11].1, [None, None]);
        assert_eq!(read[&12].1, [None, None]);
    }

    #[test]
    fn an_ai_is_known_by_its_program_whatever_runs_it() {
        for (path, command) in [
            ("claude", "claude bg-spare --bg-spare /tmp/x.sock"),
            ("/Users/me/.local/bin/claude", "2.1.358"),
            ("/h/.local/share/claude/versions/2.1.358", "worker"),
            (
                "node",
                "node /usr/lib/node_modules/@anthropic-ai/claude-code/cli.js -p x",
            ),
            (
                "/opt/homebrew/bin/node",
                "node --no-warnings /opt/homebrew/bin/codex exec",
            ),
            ("python3.12", "/usr/bin/python3 /h/.local/bin/aider --yes"),
            ("/opt/homebrew/bin/opencode", "opencode run x"),
            (
                "node",
                "node /usr/lib/node_modules/@google/gemini-cli/bundle/gemini.js",
            ),
        ] {
            assert!(is_agent(path, command), "{path} {command}");
        }
        for (path, command) in [
            ("-zsh", "-zsh"),
            ("vim", "vim notes/claude"),
            ("/bin/sh", "sh -c claude-notes"),
            ("/usr/bin/python3", "python3 /work/journeys/run.py claude"),
            (
                "/Applications/Claude.app/Contents/MacOS/Claude",
                "/Applications/Claude.app/Contents/MacOS/Claude",
            ),
            ("volee", "volee"),
            ("node", "node server.js --agent claude"),
            // A folder of that name is no program.
            ("/bin/zsh", "/bin/zsh -l /Users/me/claude"),
            ("/Users/me/claude/versions/bin/tool", "tool"),
            ("/Users/me/claude-code/tool", "/Users/me/claude-code/tool"),
            ("/usr/bin/python3", "python3 /Users/me/claude/notes.py"),
            ("less", "less /h/.local/share/claude/versions/2.1.358"),
        ] {
            assert!(!is_agent(path, command), "{path} {command}");
        }
    }

    #[test]
    fn the_line_of_a_caller_is_read_with_its_terminal() {
        // Measured on macOS with Claude Code 2.1.358 and tmux.
        let table = "1 0\n10 1\n20 10\n30 20\n31 30\n40 10\n41 40\n50 1\n";
        let seen = "10 ??      tmux\n20 ttys025 claude\n30 ??      /bin/zsh\n31 ??  volee\n\
                    40 ttys030 sh\n41 ttys030 volee\n50 ??      volee\n";
        let commands =
            "10 tmux\n20 claude\n30 /bin/zsh -c x\n31 volee\n40 sh\n41 volee\n50 volee\n";
        let read = |pid| line_from(pid, table, seen, commands);
        let tool = read(31).unwrap();
        assert_eq!(tool.pids, [31, 30, 20, 10]);
        assert!(tool.agent && !tool.terminal && !tool.ssh);
        let shell = read(41).unwrap();
        assert!(!shell.agent && shell.terminal);
        // Detached, with its ancestors gone.
        let alone = read(50).unwrap();
        assert!(!alone.agent && !alone.terminal);
        // It ended before it was looked at, or one above it did.
        assert_eq!(read(99), None);
        assert_eq!(line_from(31, table, "31 ?? volee", "31 volee"), None);

        // By ssh, on Linux: with a terminal, then `ssh machine volee ...`.
        let table = "1 0\n5 1\n6 5\n7 6\n8 7\n9 5\n11 9\n";
        let seen = "5 ? sshd\n6 ? sshd-session\n7 pts/1 bash\n8 pts/1 volee\n\
                    9 ? sshd-session\n11 ? volee\n";
        let commands = "5 sshd\n6 sshd: me\n7 -bash\n8 volee\n9 sshd: me@notty\n11 volee\n";
        let read = |pid| line_from(pid, table, seen, commands).unwrap();
        assert!(read(8).terminal && read(8).ssh);
        assert!(!read(11).terminal && read(11).ssh && !read(11).agent);
    }

    #[test]
    fn the_line_of_this_very_program_is_read() {
        let line = line_of(std::process::id()).unwrap();
        assert_eq!(line.pids[0], std::process::id());
        assert!(line.pids.len() > 1);
        assert_eq!(line_of(u32::MAX - 1), None);
    }

    #[test]
    fn many_callers_at_once_are_all_read() {
        let me = std::process::id();
        let read = || {
            std::thread::scope(|scope| {
                let all: Vec<_> = (0..60).map(|_| scope.spawn(|| line_of(me))).collect();
                all.into_iter()
                    .map(|one| one.join().unwrap())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(read().iter().filter(|line| line.is_none()).count(), 0);
    }

    #[test]
    fn a_cycle_or_an_unknown_parent_ends_the_walk() {
        assert_eq!(lineage(&parse("5 6\n6 5"), &[5]), [5, 6]);
        assert_eq!(lineage(&parse(""), &[9]), [9]);
    }
}
