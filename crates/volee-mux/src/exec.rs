//! Running a program with a deadline.

use std::io::{ErrorKind, Read, Write};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

/// The longest any call to a multiplexer may take.
pub const TIMEOUT: Duration = Duration::from_secs(3);

/// How long a pipe is still read once its program ended: a process it left
/// behind may hold the pipe open for ever.
const TAIL: Duration = Duration::from_secs(2);

/// What a program that ran to its end said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// Its exit code; `None` when a signal ended it.
    pub code: Option<i32>,
    /// Its standard output.
    pub out: String,
    /// Its standard error, without the blanks around it.
    pub err: String,
}

/// Runs `command`, writes `input` on its standard input and returns its
/// standard output. A program still running after `timeout` is killed.
pub fn run(command: Command, input: &str, timeout: Duration) -> Result<String, String> {
    let output = output(command, input, timeout)?;
    let words = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    if output.status.success() {
        Ok(words(&output.stdout))
    } else {
        Err(words(&output.stderr).trim().to_owned())
    }
}

/// Why a program gave no answer.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoAnswer {
    /// It was never started.
    #[error("{0}")]
    NotStarted(String),
    /// It was started, and nothing says what it did.
    #[error("{0}")]
    Unsaid(String),
}

/// The same, with all it said and how it ended. `Err` when it could not run or
/// did not end in time.
pub fn output(command: Command, input: &str, timeout: Duration) -> Result<Output, String> {
    attempt(command, input, timeout).map_err(|error| error.to_string())
}

/// The same, for whom it matters whether the program was started at all.
pub fn attempt(mut command: Command, input: &str, timeout: Duration) -> Result<Output, NoAnswer> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| NoAnswer::NotStarted(format!("cannot run {program}: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A command that reads nothing may exit first: not an error.
        let _ = stdin.write_all(input.as_bytes());
    }
    // Both pipes are drained while waiting: a full pipe would block the child.
    let stdout = Drained::from(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = Drained::from(child.stderr.take().map(|p| Box::new(p) as _));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(NoAnswer::Unsaid(format!(
                    "{program} did not answer within {} s",
                    timeout.as_secs()
                )));
            }
            Err(error) => {
                return Err(NoAnswer::Unsaid(format!("cannot run {program}: {error}")));
            }
        }
    };
    let until = Instant::now() + TAIL;
    Ok(Output {
        status,
        stdout: stdout.read(until),
        stderr: stderr.read(until),
    })
}

/// What a pipe says, read on a thread of its own.
struct Drained {
    bytes: Arc<Mutex<Vec<u8>>>,
    over: mpsc::Receiver<()>,
}

impl Drained {
    fn from(pipe: Option<Box<dyn Read + Send>>) -> Self {
        let (sender, over) = mpsc::channel();
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&bytes);
        thread::spawn(move || {
            let mut pipe = pipe;
            let mut chunk = [0; 8192];
            while let Some(pipe) = pipe.as_mut() {
                match pipe.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => into
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .extend_from_slice(&chunk[..n]),
                    Err(error) if error.kind() == ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
            let _ = sender.send(());
        });
        Self { bytes, over }
    }

    /// Everything, or what came until `until`.
    fn read(&self, until: Instant) -> Vec<u8> {
        let _ = self
            .over
            .recv_timeout(until.saturating_duration_since(Instant::now()));
        std::mem::take(&mut *self.bytes.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The same as [`run`] for a program whose exit code is an answer too: `Err`
/// only when it could not be run or did not end in time.
pub fn answer(command: Command, input: &str, timeout: Duration) -> Result<Answer, String> {
    let said = output(command, input, timeout)?;
    let words = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok(Answer {
        code: said.status.code(),
        out: words(&said.stdout),
        err: words(&said.stderr).trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_hangs_is_stopped() {
        let mut command = Command::new("sleep");
        command.arg("5");
        let error = run(command, "", Duration::from_millis(100)).unwrap_err();
        assert!(error.contains("did not answer"), "{error}");
    }

    #[test]
    fn one_that_was_never_started_is_told_from_one_that_said_nothing() {
        let missing = Command::new("/nowhere/volee-has-no-such-program");
        let error = attempt(missing, "", Duration::from_secs(60)).unwrap_err();
        assert!(matches!(error, NoAnswer::NotStarted(_)), "{error:?}");
        let mut slow = Command::new("sleep");
        slow.arg("5");
        let error = attempt(slow, "", Duration::from_millis(100)).unwrap_err();
        assert!(matches!(error, NoAnswer::Unsaid(_)), "{error:?}");
    }

    #[test]
    fn the_output_and_the_input_go_through() {
        // Not the production deadline: only the data is judged here.
        let out = run(Command::new("cat"), "hello", Duration::from_secs(60)).unwrap();
        assert_eq!(out, "hello");
    }

    #[test]
    fn a_process_left_behind_that_holds_the_pipe_does_not_hide_what_was_said() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 20 & echo started"]);
        let start = Instant::now();
        let out = run(command, "", Duration::from_secs(60)).unwrap();
        assert_eq!(out, "started\n");
        assert!(start.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn a_program_that_fails_still_says_what_it_printed() {
        let mut command = Command::new("sh");
        command.args(["-c", "echo out; echo err >&2; exit 3"]);
        let said = answer(command, "", Duration::from_secs(60)).unwrap();
        assert_eq!(
            (said.code, said.out.as_str(), said.err.as_str()),
            (Some(3), "out\n", "err")
        );
    }
}
