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
    /// When it started, as `ps` writes it: with the pid, what tells it apart
    /// from another program that reuses the pid.
    pub since: String,
    /// The path of its program, when [`list`] was asked for names.
    pub path: String,
}

/// Every running program. The names cost more to read than all the rest: ask
/// for them only when they are used. `None` when `ps` did not answer, which
/// is not the same as nothing running.
#[must_use]
pub fn list(names: bool) -> Option<Vec<Row>> {
    let mut command = Command::new("/bin/ps");
    command.env("LC_ALL", "C").args(["-axww", "-o"]);
    command.arg(if names {
        "pid=,ppid=,etime=,lstart=,comm="
    } else {
        "pid=,ppid=,etime=,lstart="
    });
    let out = exec::run(command, "", TIMEOUT).ok()?;
    Some(rows(&out))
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
            (since.len() == 5).then(|| Row {
                pid,
                ppid: parent,
                age_s,
                since: since.join(" "),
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
        let mut command = Command::new("/bin/ps");
        command
            .env("LC_ALL", "C")
            .args([form, "-o", "pid=,command=", "-p", &wanted]);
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
