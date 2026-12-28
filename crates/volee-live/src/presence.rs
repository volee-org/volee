//! Whether keys sent to the pane would reach the agent: its process is alive,
//! on the pane's terminal, and in front of it. A shell, or another program,
//! never gets them.

use std::process::Command;
use std::time::{Duration, Instant};

use volee_mux::exec;

/// What `ps` says of one process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Process {
    pub(crate) group: u32,
    pub(crate) foreground: u32,
    pub(crate) tty: String,
}

/// Asks about processes. A trait so that tests need none.
pub(crate) trait Processes {
    /// The agent's process, `None` when it ended.
    fn agent(&self) -> Option<Process>;
    /// The terminal device of another process.
    fn tty_of(&self, pid: u32) -> Option<String>;
}

/// What is said when the agent's process is not there any more.
pub(crate) const ENDED: &str = "The agent's process ended.";

/// Why the keys would not reach the agent of a pane on `pane_tty`.
pub(crate) fn absence(agent: Option<&Process>, pane_tty: &str) -> Option<&'static str> {
    let Some(agent) = agent else {
        return Some(ENDED);
    };
    let device = |tty: &str| tty.trim_start_matches("/dev/").to_owned();
    if device(&agent.tty) != device(pane_tty) {
        return Some("The agent does not run on this pane's terminal.");
    }
    if agent.group != agent.foreground {
        return Some("Another program is in front of the agent in its pane.");
    }
    None
}

/// The checks of one view: the agent is asked about again only when the last
/// answer is too old for what depends on it.
pub(crate) struct Watch<'a> {
    processes: &'a dyn Processes,
    tty: String,
    checked: Option<Instant>,
}

impl<'a> Watch<'a> {
    pub(crate) fn new(processes: &'a dyn Processes, tty: String) -> Self {
        Self {
            processes,
            tty,
            checked: None,
        }
    }

    /// Makes sure the agent is there, unless that was seen less than `fresh`
    /// ago; whether it asked. `Err` says why keys would not reach it.
    pub(crate) fn check(&mut self, fresh: Duration) -> Result<bool, &'static str> {
        if self.checked.is_some_and(|at| at.elapsed() < fresh) {
            return Ok(false);
        }
        if let Some(why) = absence(self.processes.agent().as_ref(), &self.tty) {
            return Err(why);
        }
        self.checked = Some(Instant::now());
        Ok(true)
    }
}

/// The real `ps`.
#[derive(Debug)]
pub(crate) struct Ps(u32);

impl Ps {
    pub(crate) fn new(agent: u32) -> Self {
        Self(agent)
    }
}

fn ps(columns: &str, pid: u32) -> Option<String> {
    let mut command = Command::new("/bin/ps");
    command.args(["-o", columns, "-p", &pid.to_string()]);
    exec::run(command, "", Duration::from_secs(1)).ok()
}

/// `None` for a process that is ending too: `ps` still lists it for a moment,
/// exiting (`E`, macOS) or dead (`Z`, `X`), often with no terminal any more.
fn parse(line: &str) -> Option<Process> {
    let mut words = line.split_whitespace();
    let process = Process {
        group: words.next()?.parse().ok()?,
        foreground: words.next()?.parse().ok()?,
        tty: words.next()?.to_owned(),
    };
    let ending = words.next()?.contains(['E', 'Z', 'X']);
    (!ending).then_some(process)
}

impl Processes for Ps {
    fn agent(&self) -> Option<Process> {
        parse(&ps("pgid=,tpgid=,tty=,stat=", self.0)?)
    }

    fn tty_of(&self, pid: u32) -> Option<String> {
        let tty = ps("tty=", pid)?.trim().to_owned();
        (!tty.is_empty() && !tty.starts_with('?')).then_some(tty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_program_in_front_of_the_panes_terminal_gets_keys() {
        let agent = parse("  812   812 ttys012 Ss+\n").expect("parsed");
        assert_eq!(absence(Some(&agent), "/dev/ttys012"), None);
        assert!(absence(None, "ttys012").is_some());
        assert!(absence(Some(&agent), "/dev/ttys013").is_some());
        let behind = Process {
            foreground: 900,
            ..agent
        };
        assert!(absence(Some(&behind), "ttys012").is_some());
    }

    #[test]
    fn a_process_that_is_ending_has_ended() {
        // What `ps` of macOS says of a pane's own command while it ends.
        for line in ["812 812 ttys012 ?Es+", "812 812 ?? ?Es+", "812 0 ?? Z"] {
            assert_eq!(absence(parse(line).as_ref(), "ttys012"), Some(ENDED));
        }
        for line in [
            "812 812 ttys012 Rs+",
            "812 812 pts/3 Ssl+",
            "812 812 ttys012 U+",
        ] {
            assert!(parse(line).is_some(), "{line}");
        }
    }
}
