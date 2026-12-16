//! Running a program with a deadline.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// The longest any call to a multiplexer may take.
pub const TIMEOUT: Duration = Duration::from_secs(3);

/// Runs `command`, writes `input` on its standard input and returns its
/// standard output. A program still running after `timeout` is killed.
pub fn run(mut command: Command, input: &str, timeout: Duration) -> Result<String, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A command that reads nothing may exit first: not an error.
        let _ = stdin.write_all(input.as_bytes());
    }
    // Both pipes are drained while waiting: a full pipe would block the child.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            let _ = sender.send(bytes);
        });
        receiver
    };
    let stdout = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{program} did not answer within {} s",
                    timeout.as_secs()
                ));
            }
            Err(error) => return Err(format!("cannot run {program}: {error}")),
        }
    };
    // A grandchild could keep a pipe open: the output wait has a limit too.
    let left = timeout.saturating_sub(started.elapsed()) + Duration::from_millis(200);
    let out = stdout.recv_timeout(left).unwrap_or_default();
    if status.success() {
        Ok(String::from_utf8_lossy(&out).into_owned())
    } else {
        let err = stderr.recv_timeout(left).unwrap_or_default();
        Err(String::from_utf8_lossy(&err).trim().to_owned())
    }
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
    fn the_output_and_the_input_go_through() {
        // Not the production deadline: only the data is judged here.
        let out = run(Command::new("cat"), "hello", Duration::from_secs(60)).unwrap();
        assert_eq!(out, "hello");
    }
}
