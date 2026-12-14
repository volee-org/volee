//! The parents of the running processes, to walk from an agent up to the
//! shell of a pane. Pane ids are reused after a server restart, so a pane
//! named by a variable is believed only when its shell is an ancestor of the
//! agent.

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
        let table = include_str!("../../../docs/v2/mux-fixtures/tmux/ps-walk.txt");
        assert_eq!(
            lineage(&parse(table), &[25879]),
            [25879, 25878, 25876, 24525, 24524]
        );
    }

    #[test]
    fn a_cycle_or_an_unknown_parent_ends_the_walk() {
        assert_eq!(lineage(&parse("5 6\n6 5"), &[5]), [5, 6]);
        assert_eq!(lineage(&parse(""), &[9]), [9]);
    }
}
