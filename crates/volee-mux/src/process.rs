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
use std::path::Path;
use std::process::Command;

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
    fn a_cycle_or_an_unknown_parent_ends_the_walk() {
        assert_eq!(lineage(&parse("5 6\n6 5"), &[5]), [5, 6]);
        assert_eq!(lineage(&parse(""), &[9]), [9]);
    }
}
