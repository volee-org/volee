//! `volee hook share [<shell> <command>]`: the status line of an agent volee started (ADR
//! 0094, point 6). It hands the daemon two shares and their reset times, then becomes the
//! person's own command, with the same input: what that one prints, how long it takes and
//! how it ends are its own. With none, it prints nothing.

use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use volee_harness::status_line::{Shares, account};
use volee_proto::blocking;
use volee_proto::limit::{LimitSeen, Seen, Window};
use volee_proto::paths::Paths;

/// The longest the person's line waits for the daemon to take the numbers. One that is
/// there takes them in less than a millisecond.
const TOLD_WITHIN: Duration = Duration::from_millis(50);

/// What a pipe holds for sure with nobody reading it yet.
const IN_A_PIPE: usize = 16 * 1024;

/// The shells that are given a command as `<shell> -c <command>`, as Claude Code does.
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];

pub(crate) fn run(own: &[String], input: &[u8]) -> ExitCode {
    tell(input);
    let [shell, command] = own else {
        return ExitCode::SUCCESS;
    };
    become_theirs(shell_of(shell), command, input).unwrap_or(ExitCode::SUCCESS)
}

/// Hands the shares to the daemon, and waits neither for its answer nor for long. With no
/// daemon, nothing: the next answer says it again.
fn tell(input: &[u8]) {
    let (Some(shares), Some(account)) = (Shares::of(input), account(|name| std::env::var_os(name)))
    else {
        return;
    };
    let Ok(paths) = Paths::from_env() else {
        return;
    };
    let window = |it: volee_harness::status_line::Window| Window {
        used: it.used,
        resets_at: it.resets_at,
    };
    let seen = Seen {
        account,
        mark: shares.mark,
        five_hour: shares.five_hour.map(window),
        seven_day: shares.seven_day.map(window),
    };
    let (done, wait) = mpsc::channel();
    // It ends with this process, or when that becomes the person's command.
    std::thread::spawn(move || {
        let _ = blocking::call::<LimitSeen>(&paths.socket, seen, TOLD_WITHIN);
        let _ = done.send(());
    });
    let _ = wait.recv_timeout(TOLD_WITHIN);
}

/// The shell Claude Code runs the line with, when it is one volee knows.
fn shell_of(shell: &str) -> &str {
    let name = Path::new(shell).file_name().and_then(|name| name.to_str());
    if name.is_some_and(|name| SHELLS.contains(&name)) {
        shell
    } else {
        "/bin/sh"
    }
}

fn become_theirs(shell: &str, command: &str, input: &[u8]) -> io::Result<ExitCode> {
    let mut theirs = Command::new(shell);
    theirs.args(["-c", command]);
    if input.len() <= IN_A_PIPE {
        let (from, mut to) = io::pipe()?;
        to.write_all(input)?;
        drop(to);
        // Comes back only when it could not start.
        return Err(theirs.stdin(from).exec());
    }
    let mut child = theirs.stdin(Stdio::piped()).spawn()?;
    if let Some(mut to) = child.stdin.take() {
        // It may end without reading it all.
        let _ = to.write_all(input);
    }
    let code = child
        .wait()?
        .code()
        .and_then(|code| u8::try_from(code).ok());
    Ok(code.map_or(ExitCode::FAILURE, ExitCode::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_volee_does_not_know_is_sh() {
        for shell in ["sh", "/bin/zsh", "/opt/bin/bash"] {
            assert_eq!(shell_of(shell), shell);
        }
        for shell in ["", "fish", "/x/node", "volee"] {
            assert_eq!(shell_of(shell), "/bin/sh", "{shell}");
        }
    }
}
