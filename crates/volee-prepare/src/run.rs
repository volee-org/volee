//! One command, bounded and leaving nothing behind.
//!
//! It runs by `/bin/sh -c` in a process group of its own, with its input
//! closed. Its group is stopped when it is cancelled or late, and also when it
//! ends: what it left in the background goes with it.

use std::collections::VecDeque;
use std::io::{self, Read};
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process_group, test_kill_process_group};

/// Between two looks at the command.
const LOOK: Duration = Duration::from_millis(50);

/// What a group gets to end by itself after `SIGTERM`.
const GRACE: Duration = Duration::from_secs(3);

/// What is kept of what the commands print: the end.
const KEPT: usize = 32 * 1024;

/// Asks a running command to stop.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// Stops it, or keeps it from starting.
    pub fn stop(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether it was asked.
    #[must_use]
    pub fn asked(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// How a command ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It succeeded.
    Well,
    /// It failed, and why in a few words.
    Failed(String),
    /// It was stopped on request.
    Stopped,
}

/// What bounds a command.
#[derive(Clone, Debug)]
pub struct Limits {
    /// When it is stopped.
    pub until: Instant,
    /// That moment in words: `after 15 minutes`.
    pub words: String,
}

/// The end of what a command printed.
#[derive(Debug, Default)]
struct Tail(VecDeque<u8>);

impl Tail {
    fn push(&mut self, bytes: &[u8]) {
        self.0.extend(bytes);
        let over = self.0.len().saturating_sub(KEPT);
        self.0.drain(..over);
    }
}

/// Runs `command` in `dir` with only the variables `env`. `started` is told its
/// process id, which is also its group's. Returns how it ended and the end of
/// what it printed, without colors.
pub fn run(
    command: &str,
    dir: &Path,
    env: &[(String, String)],
    limits: &Limits,
    stop: &Stop,
    started: &mut dyn FnMut(u32),
) -> (Ended, String) {
    if stop.asked() {
        return (Ended::Stopped, String::new());
    }
    let mut child = match spawn(command, dir, env) {
        Ok(child) => child,
        Err(error) => return (Ended::Failed(error.to_string()), String::new()),
    };
    started(child.id());
    let tail = Arc::new(Mutex::new(Tail::default()));
    let readers: Vec<_> = [
        child.stdout.take().map(|out| follow(out, &tail)),
        child.stderr.take().map(|out| follow(out, &tail)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let ended = wait(&mut child, limits, stop);
    // What it left in the background too, however it ended.
    end_child(&mut child);
    // A program that left the group may hold the pipe: it is not waited for.
    let patience = Instant::now() + Duration::from_millis(500);
    while readers.iter().any(|reader| !reader.is_finished()) && Instant::now() < patience {
        thread::sleep(Duration::from_millis(5));
    }
    let mut kept = tail.lock().unwrap_or_else(PoisonError::into_inner);
    let printed = plain(&String::from_utf8_lossy(kept.0.make_contiguous()));
    (ended, printed)
}

fn spawn(command: &str, dir: &Path, env: &[(String, String)]) -> io::Result<Child> {
    Command::new("/bin/sh")
        .args(["-c", command])
        .current_dir(dir)
        .env_clear()
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
}

fn follow(mut from: impl Read + Send + 'static, tail: &Arc<Mutex<Tail>>) -> thread::JoinHandle<()> {
    let tail = Arc::clone(tail);
    thread::spawn(move || {
        let mut buffer = [0_u8; 4096];
        while let Ok(read) = from.read(&mut buffer) {
            if read == 0 {
                break;
            }
            tail.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(&buffer[..read]);
        }
    })
}

fn wait(child: &mut Child, limits: &Limits, stop: &Stop) -> Ended {
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ended::Well,
            Ok(Some(status)) => {
                return Ended::Failed(status.code().map_or_else(
                    || "it was stopped by a signal".to_owned(),
                    |code| match code {
                        127 => "the command was not found (exit code 127)".to_owned(),
                        code => format!("exit code {code}"),
                    },
                ));
            }
            Ok(None) => {}
            Err(error) => return Ended::Failed(error.to_string()),
        }
        if stop.asked() {
            return Ended::Stopped;
        }
        if Instant::now() >= limits.until {
            return Ended::Failed(format!("stopped {}", limits.words));
        }
        thread::sleep(LOOK);
    }
}

/// Ends the whole group of `child`, then forgets the child.
fn end_child(child: &mut Child) {
    let id = child.id();
    // A child that ended is only gone once it was waited for.
    end_with(id, &mut || {
        let _ = child.try_wait();
    });
    let _ = child.wait();
}

/// Ends the process group `pid` leads: `SIGTERM`, then `SIGKILL` for what is
/// still there three seconds later.
pub fn end_group(pid: u32) {
    end_with(pid, &mut || {});
}

fn end_with(pid: u32, reap: &mut dyn FnMut()) {
    let Some(group) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
        return;
    };
    if test_kill_process_group(group).is_err() {
        return;
    }
    let _ = kill_process_group(group, Signal::TERM);
    let until = Instant::now() + GRACE;
    while Instant::now() < until {
        reap();
        if test_kill_process_group(group).is_err() {
            return;
        }
        thread::sleep(LOOK / 5);
    }
    let _ = kill_process_group(group, Signal::KILL);
}

/// Without the escape sequences and the other control characters; a line drawn
/// again in place is read as its last state.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('\x40'..='\x7e').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for c in chars.by_ref() {
                        if c == '\x07' || c == '\x1b' {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' if chars.peek() != Some(&'\n') => {
                let line = out.rfind('\n').map_or(0, |at| at + 1);
                out.truncate(line);
            }
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The variables of `from` a preparation gets: not those of an AI's session or
/// of volee, nor what looks like a secret. The folders where package managers
/// install themselves are added to the path: a daemon started by the system has
/// a short one.
#[must_use]
pub fn clean_environment(
    from: impl IntoIterator<Item = (String, String)>,
) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> =
        from.into_iter().filter(|(name, _)| passes(name)).collect();
    let home = env
        .iter()
        .find(|(name, _)| name == "HOME")
        .map(|(_, home)| home.clone());
    let path = match env.iter().position(|(name, _)| name == "PATH") {
        Some(at) => env.remove(at).1,
        None => "/usr/bin:/bin:/usr/sbin:/sbin".to_owned(),
    };
    // One that is not whole is looked for in the project: a commit could put a
    // program there.
    let whole = path.split(':').filter(|folder| folder.starts_with('/'));
    let mut folders: Vec<String> = whole.map(str::to_owned).collect();
    let own = [".local/bin", ".bun/bin", ".cargo/bin"]
        .iter()
        .filter_map(|folder| Some(format!("{}/{folder}", home.as_ref()?)));
    for folder in own.chain(["/opt/homebrew/bin".to_owned(), "/usr/local/bin".to_owned()]) {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    env.push(("PATH".to_owned(), folders.join(":")));
    env.push(("NO_COLOR".to_owned(), "1".to_owned()));
    env
}

fn passes(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    let about = [
        "CLAUDE",
        "VOLEE",
        "ANTHROPIC",
        "TMUX",
        "REX_",
        "HERDR_",
        "TUIOS_",
    ];
    let secret = [
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "PASSPHRASE",
        "CREDENTIAL",
        "API_KEY",
        "APIKEY",
        "PRIVATE_KEY",
        "ACCESS_KEY",
    ];
    // `NO_COLOR` is set again below, and `GIT_DIR` would name another
    // repository.
    let other = ["NO_COLOR", "GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];
    !about.iter().any(|start| upper.starts_with(start))
        && !secret.iter().any(|word| upper.contains(word))
        && !upper.ends_with("_AUTH")
        && !upper.ends_with("_DSN")
        && upper != "DATABASE_URL"
        && !other.contains(&upper.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(ms: u64) -> Limits {
        Limits {
            until: Instant::now() + Duration::from_millis(ms),
            words: "after a moment".to_owned(),
        }
    }

    fn sh(command: &str, ms: u64, stop: &Stop) -> (Ended, String, u32) {
        let dir = tempfile::tempdir().unwrap();
        let env = [("PATH".to_owned(), "/usr/bin:/bin".to_owned())];
        let mut pid = 0;
        let (ended, said) = run(command, dir.path(), &env, &limits(ms), stop, &mut |p| {
            pid = p;
        });
        (ended, said, pid)
    }

    fn group_is_gone(pid: u32) -> bool {
        let group = Pid::from_raw(i32::try_from(pid).unwrap()).unwrap();
        test_kill_process_group(group).is_err()
    }

    #[test]
    fn a_success_and_a_failure_say_what_they_printed() {
        let stop = Stop::default();
        let (ended, said, _) = sh("echo one; echo two >&2", 10_000, &stop);
        assert_eq!(ended, Ended::Well);
        assert!(said.contains("one") && said.contains("two"), "{said}");
        let (ended, said, _) = sh("echo why; exit 3", 10_000, &stop);
        assert_eq!(ended, Ended::Failed("exit code 3".to_owned()));
        assert_eq!(said, "why\n");
        let (ended, _, _) = sh("no-such-command-volee", 10_000, &stop);
        assert!(matches!(ended, Ended::Failed(why) if why.contains("not found")));
    }

    #[test]
    fn a_late_command_is_stopped_with_all_it_started() {
        let (ended, _, pid) = sh("sleep 60 & sleep 60", 300, &Stop::default());
        assert_eq!(ended, Ended::Failed("stopped after a moment".to_owned()));
        assert!(group_is_gone(pid));
    }

    #[test]
    fn a_command_that_ignores_the_request_is_stopped_all_the_same() {
        let (ended, _, pid) = sh(
            "trap '' TERM; while :; do sleep 1; done",
            200,
            &Stop::default(),
        );
        assert!(matches!(ended, Ended::Failed(_)));
        assert!(group_is_gone(pid));
    }

    #[test]
    fn a_cancelled_command_stops_and_one_not_started_never_does() {
        let stop = Stop::default();
        let later = stop.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            later.stop();
        });
        let (ended, _, pid) = sh("sleep 60", 30_000, &stop);
        assert_eq!(ended, Ended::Stopped);
        assert!(group_is_gone(pid));
        assert_eq!(sh("exit 0", 1000, &stop).0, Ended::Stopped);
    }

    #[test]
    fn what_it_leaves_in_the_background_goes_with_it() {
        let (ended, _, pid) = sh("sleep 60 & exit 0", 10_000, &Stop::default());
        assert_eq!(ended, Ended::Well);
        assert!(group_is_gone(pid));
    }

    #[test]
    fn only_the_end_is_kept() {
        let (_, said, _) = sh(
            "i=0; while [ $i -lt 9000 ]; do echo line $i; i=$((i+1)); done",
            30_000,
            &Stop::default(),
        );
        assert!(said.len() <= KEPT && said.ends_with("line 8999\n"));
    }

    #[test]
    fn escapes_are_taken_out_and_a_line_drawn_again_is_read_once() {
        assert_eq!(plain("\x1b[31mred\x1b[0m\r\n1%\r2%\r100%\n"), "red\n100%\n");
        assert_eq!(plain("\x1b]0;title\x07x\x07"), "x");
    }

    #[test]
    fn no_session_and_no_secret_reaches_a_command() {
        let env = clean_environment(
            [
                "HOME",
                "PATH",
                "LANG",
                "CLAUDE_CODE_SESSION_ID",
                "CLAUDECODE",
                "VOLEE_LAUNCH",
                "ANTHROPIC_API_KEY",
                "NPM_TOKEN",
                "GH_TOKEN",
                "AWS_SECRET_ACCESS_KEY",
                "npm_config__auth",
                "SSH_AUTH_SOCK",
            ]
            .map(|name| (name.to_owned(), "/x".to_owned())),
        );
        let names: Vec<&str> = env.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["HOME", "LANG", "SSH_AUTH_SOCK", "PATH", "NO_COLOR"]);
        assert!(env[3].1.contains("/x/.bun/bin"));
    }
}
