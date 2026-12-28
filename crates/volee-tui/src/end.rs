//! Ending an agent (ADR 0020). The client does it, when the person confirms:
//! it tells the Claude Code process of the session to quit, or `claude stop`s
//! its background session. Nothing is typed anywhere, so Claude Code asks
//! nothing about the worktree: it stays, with its branch.

use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use volee_mux::{How, Multiplexer, Whereabouts, exec};
use volee_proto::blocking::{self, BlockingError};
use volee_proto::records::{EndingParams, RecordsEnding};
use volee_proto::ui::PaneInfo;

/// How long `claude` and `git` have to answer.
const ANSWER: Duration = Duration::from_secs(10);
/// How long the daemon has to say whether something may end: it lists the sessions
/// itself before it says yes, and an earlier one may take 15 seconds for it.
pub(crate) const JUDGED: Duration = Duration::from_secs(40);
/// How long a session has to quit.
const QUIT: Duration = Duration::from_secs(10);

/// The session to end, identified for sure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A process in a pane of this multiplexer.
    Pane {
        /// `Rex`, `tmux`, `tuios` or `herdr`.
        multiplexer: &'static str,
        /// The Claude Code process.
        pid: u32,
    },
    /// A background session of Claude Code.
    Background {
        /// Its short id, as `claude stop` takes it.
        id: String,
        /// Its process, when it has one.
        pid: Option<u32>,
    },
}

impl Target {
    fn pid(&self) -> Option<u32> {
        match self {
            Self::Pane { pid, .. } => Some(*pid),
            Self::Background { pid, .. } => *pid,
        }
    }
}

/// Tells the daemon what is about to be ended, or was not after all. When it
/// does not answer, the end goes on: the worst is a report that starts the
/// session again. Gives why it did not answer, to be said.
pub(crate) fn announce(socket: &Path, params: EndingParams) -> Option<String> {
    let error = blocking::call::<RecordsEnding>(socket, params, ANSWER).err()?;
    tracing::warn!(%error, "the daemon was not told what ends");
    Some(error.to_string())
}

/// What was said of an end, and that the daemon did not hear of it, when it did not.
pub(crate) fn without_word(said: String, unheard: Option<&str>) -> String {
    match unheard {
        Some(why) => {
            format!("{said}\nThe daemon was not told of it: {why}. A report may start it again.")
        }
        None => said,
    }
}

/// Asks the daemon whether something may end, for at most `wait`.
///
/// # Errors
///
/// Its refusal, or why it did not answer: silence is no yes.
pub(crate) fn allowed(socket: &Path, params: EndingParams, wait: Duration) -> Result<(), String> {
    let said = blocking::call::<RecordsEnding>(socket, params, wait);
    said.map(|_| ()).map_err(|error| no_word(&error))
}

/// Why the daemon did not say yes, and the command that brings it back when it gave
/// no answer at all: without it the person could not go on.
pub(crate) fn no_word(error: &BlockingError) -> String {
    let command = match error {
        // It said why itself, or what to do.
        BlockingError::Rpc(_) | BlockingError::OlderDaemon => return error.to_string(),
        BlockingError::Unreachable(_) | BlockingError::Closed => {
            format!(
                "start it with `{} daemon start`",
                volee_proto::command_name()
            )
        }
        BlockingError::Timeout | BlockingError::Io(_) | BlockingError::Protocol(_) => {
            format!("restart it with `{}`", volee_proto::rpc::restart())
        }
    };
    format!("{error}: {command}, then try again (your agents keep running)")
}

/// What `claude agents --json` prints now.
pub(crate) fn listing(claude: &str) -> Result<String, String> {
    let mut command = Command::new(claude);
    command.args(["agents", "--json"]).current_dir("/");
    exec::run(command, "", ANSWER)
}

/// How `session` can be ended, or why it is not. `listed` is
/// [`listing`]'s, `info` the daemon's word on where it runs.
pub(crate) fn find(
    session: &str,
    listed: &str,
    info: &PaneInfo,
    adapters: &[Box<dyn Multiplexer>],
) -> Result<Target, String> {
    let listed: Value = serde_json::from_str(listed)
        .map_err(|_| "Claude Code did not say which sessions run.".to_owned())?;
    let entry = listed
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry.get("sessionId").and_then(Value::as_str) == Some(session))
        .ok_or_else(|| "Claude Code no longer lists it: it has ended.".to_owned())?;
    let pid = entry
        .get("pid")
        .and_then(Value::as_u64)
        .and_then(|pid| u32::try_from(pid).ok())
        // 0 and 1 are never a session, and `kill 0` is the whole group.
        .filter(|pid| *pid > 1);
    if entry.get("kind").and_then(Value::as_str) == Some("background") {
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| "Claude Code gives no id to stop it by.".to_owned())?;
        return Ok(Target::Background {
            id: id.to_owned(),
            pid,
        });
    }
    let pid = pid.ok_or_else(|| "Claude Code does not say its process.".to_owned())?;
    let whereabouts = Whereabouts {
        pid: Some(pid),
        parent_pid: info.parent_pid,
        cwd: info.cwd.clone(),
        env: info.env.clone(),
    };
    let found = volee_mux::locate(adapters, &whereabouts)
        .0
        // A pane guessed from the directory may be another agent's.
        .filter(|(_, found)| found.how != How::Directory);
    let Some((adapter, _)) = found else {
        return Err(
            "volee cannot tell for sure which pane it runs in. End it where it runs, with /exit."
                .to_owned(),
        );
    };
    let multiplexer = match adapter.name() {
        "rex" => "Rex",
        other => other,
    };
    Ok(Target::Pane { multiplexer, pid })
}

/// Whether `listed` still says of `session` what `target` was found by.
pub(crate) fn still(session: &str, listed: &str, target: &Target) -> bool {
    let Some(entry) = entry_of(session, listed) else {
        return false;
    };
    match target {
        Target::Pane { pid, .. } => entry.get("pid").and_then(Value::as_u64) == Some((*pid).into()),
        Target::Background { id, .. } => entry.get("id").and_then(Value::as_str) == Some(id),
    }
}

/// Whether `listed` says that `session` works, or asks something in the middle of its
/// work. What its process does counts before what it last said of its task.
pub(crate) fn is_in_a_turn(session: &str, listed: &str) -> bool {
    let Some(entry) = entry_of(session, listed) else {
        return false;
    };
    let word = |key: &str| entry.get(key).and_then(Value::as_str).map(str::trim);
    let asks = word("waitingFor").is_some_and(|what| !what.is_empty());
    match (word("state"), word("status")) {
        (Some("done" | "failed" | "stopped"), _) | (_, Some("idle")) => false,
        (Some("blocked"), _) | (_, Some("waiting")) => asks,
        (state, status) => state == Some("working") || status == Some("busy"),
    }
}

fn entry_of(session: &str, listed: &str) -> Option<Value> {
    let Ok(Value::Array(listed)) = serde_json::from_str(listed) else {
        return None;
    };
    let is_it = |entry: &Value| entry.get("sessionId").and_then(Value::as_str) == Some(session);
    listed.into_iter().find(is_it)
}

/// Whether a process is still there; a dead one not yet waited for is not.
///
/// # Errors
///
/// When `ps` did not say, which is not the same as gone.
pub(crate) fn alive(pid: u32) -> Result<bool, String> {
    let mut command = Command::new("/bin/ps");
    command.args(["-o", "stat=", "-p", &pid.to_string()]);
    runs(exec::answer(command, "", ANSWER))
}

/// Reads what `ps -o stat= -p <pid>` answered: a pid that does not exist is an
/// exit code, with nothing printed anywhere.
fn runs(said: Result<exec::Answer, String>) -> Result<bool, String> {
    let said = said?;
    let stat = said.out.trim();
    match (stat.is_empty(), said.code) {
        (false, _) => Ok(!stat.starts_with('Z')),
        (true, Some(1)) if said.err.is_empty() => Ok(false),
        (true, _) => Err(format!("ps did not answer: {}", said.err)),
    }
}

/// Waits until a process told to quit is gone.
fn gone(pid: u32) -> Result<(), String> {
    let asked = Instant::now();
    loop {
        let now = alive(pid);
        if now == Ok(false) {
            return Ok(());
        }
        if asked.elapsed() > QUIT {
            return Err(match now {
                Err(why) => {
                    format!("It was told to quit, and nothing says whether it did ({why}).")
                }
                Ok(_) => format!(
                    "It was told to quit and still runs after {} s: look at its terminal.",
                    QUIT.as_secs()
                ),
            });
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new("git");
    command.arg("-C").arg(dir).args(args);
    exec::run(command, "", ANSWER)
}

/// The worktrees Claude Code locked for the process `pid`, from
/// `git worktree list --porcelain`.
fn locked_by(listed: &str, pid: u32) -> Vec<&str> {
    let held = format!("(pid {pid} ");
    let mut worktree = None;
    let mut found = Vec::new();
    for line in listed.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            worktree = Some(path);
        } else if let Some(reason) = line.strip_prefix("locked ")
            && reason.starts_with("claude ")
            && reason.contains(&held)
        {
            found.extend(worktree);
        }
    }
    found
}

/// Claude Code leaves its lock on the worktree when it is told to quit, and a
/// locked worktree is never removed. Only the lock of the process just ended
/// is taken off.
fn unlock(dir: &Path, pid: u32) {
    let Ok(listed) = git(dir, &["worktree", "list", "--porcelain"]) else {
        return;
    };
    for worktree in locked_by(&listed, pid) {
        if let Err(why) = git(dir, &["worktree", "unlock", "--", worktree]) {
            tracing::warn!(
                why,
                worktree,
                "cannot unlock the worktree of an ended session"
            );
        }
    }
}

/// Ends `target`, whose session works in `cwd`. The lines say what happened;
/// `Err` when it still runs.
pub(crate) fn end(target: &Target, claude: &str, cwd: &Path) -> Result<String, String> {
    match target {
        Target::Pane { pid, .. } => {
            let mut command = Command::new("/bin/kill");
            command.args(["-TERM", &pid.to_string()]);
            exec::run(command, "", ANSWER)?;
        }
        Target::Background { id, .. } => {
            let mut command = Command::new(claude);
            command.args(["stop", id]).current_dir("/");
            exec::run(command, "", ANSWER)?;
        }
    }
    if let Some(pid) = target.pid() {
        gone(pid)?;
        unlock(cwd, pid);
    }
    Ok(match target {
        Target::Pane { .. } => "Its Claude Code process quit.".to_owned(),
        Target::Background { .. } => "Its background session is stopped.".to_owned(),
    })
}

#[cfg(test)]
mod tests;
