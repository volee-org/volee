//! `volee hook share`, the status line of the agents volee starts (ADR 0094, point 6): the
//! person's own line prints, ends and lasts as if volee were not there.

#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const INPUT: &str = r#"{"session_id": "s", "cwd": "/private/place",
    "rate_limits": {"five_hour": {"used_percentage": 81.2, "resets_at": 1800000000}}}"#;

/// Runs the line `theirs` under volee, as a shell does, with no daemon.
fn line(theirs: Option<&str>, input: &str) -> Output {
    let home = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_volee"));
    command.args(["hook", "share"]);
    command.args(theirs.iter().flat_map(|theirs| ["/bin/sh", theirs]));
    for name in [
        "HOME",
        "VOLEE_STATE_DIR",
        "VOLEE_CONFIG_DIR",
        "CLAUDE_CONFIG_DIR",
    ] {
        command.env(name, home.path());
    }
    command.env("VOLEE_SOCKET", home.path().join("none.sock"));
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

#[test]
fn it_prints_what_their_line_prints_reads_the_same_and_ends_the_same() {
    let said = line(
        Some("printf '\\033[31mred\\033[0m '; cat; echo no >&2; exit 3"),
        INPUT,
    );
    let printed = String::from_utf8(said.stdout).unwrap();
    assert_eq!(printed, format!("\u{1b}[31mred\u{1b}[0m {INPUT}"));
    assert_eq!(said.stderr, b"no\n");
    assert_eq!(said.status.code(), Some(3));
}

#[test]
fn an_input_larger_than_a_pipe_reaches_their_line_whole() {
    let large = format!("{{\"a\": \"{}\"}}", "x".repeat(300_000));
    let said = line(Some("wc -c; exit 4"), &large);
    let printed = String::from_utf8(said.stdout).unwrap();
    assert_eq!(printed.trim(), large.len().to_string());
    assert_eq!(said.status.code(), Some(4));
    // One that reads nothing ends as it would.
    assert_eq!(line(Some("exit 5"), &large).status.code(), Some(5));
}

#[test]
fn with_no_line_of_theirs_it_prints_nothing_and_never_fails() {
    for input in [INPUT, "", "{", "{}"] {
        let said = line(None, input);
        assert!(said.status.success(), "{input}");
        assert!(said.stdout.is_empty() && said.stderr.is_empty(), "{input}");
    }
}

#[test]
fn a_line_that_hangs_is_what_gets_the_signal_that_ends_it() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_volee"))
        .args(["hook", "share", "/bin/sh", "echo on; exec sleep 30"])
        .env("VOLEE_SOCKET", "/nowhere/v.sock")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let mut said = [0; 3];
    std::io::Read::read_exact(&mut out, &mut said).unwrap();
    let at = Instant::now();
    child.kill().unwrap();
    // The end of its output: nothing it started holds it any more.
    let mut rest = Vec::new();
    std::io::Read::read_to_end(&mut out, &mut rest).unwrap();
    child.wait().unwrap();
    assert!(at.elapsed() < Duration::from_secs(10));
}
