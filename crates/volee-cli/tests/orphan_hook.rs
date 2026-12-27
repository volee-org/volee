//! Claude Code may be killed while a hook of volee holds a question. The hook
//! goes on without it, and must not go on for long: the daemon would give the
//! person's answer to a program that has nobody to give it to. The agent and the
//! daemon are played by a shell and by this test; every directory is a temporary
//! one.

#![allow(clippy::unwrap_used)]

use std::io::{ErrorKind, Read};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Whether the hook at the other end is still there after `wait`.
fn there(stream: &mut TcpStream, wait: Duration) -> bool {
    stream.set_read_timeout(Some(wait)).unwrap();
    match stream.read(&mut [0; 1024]) {
        Ok(read) => read > 0,
        Err(error) => matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
    }
}

#[test]
fn a_hook_ends_with_the_agent_that_ran_it() {
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let daemon = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = daemon.local_addr().unwrap().port();
    std::fs::write(state.join("hook-listening"), port.to_string()).unwrap();
    std::fs::write(state.join("hook-token"), "token").unwrap();
    // The second command keeps the shell from becoming the hook.
    let mut agent = Command::new("/bin/sh")
        .args(["-c", "\"$0\" hook PermissionRequest; exit 0"])
        .arg(env!("CARGO_BIN_EXE_volee"))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", root.path())
        .env("VOLEE_CONFIG_DIR", root.path().join("config"))
        .env("VOLEE_STATE_DIR", &state)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let (mut hook, _) = daemon.accept().unwrap();
    // It came in one or two writes, with an empty payload.
    let mut request = String::new();
    while !request.contains("\r\n\r\n") {
        let mut some = [0; 1024];
        let read = hook.read(&mut some).unwrap();
        assert!(read > 0, "the hook left: {request}");
        request.push_str(&String::from_utf8_lossy(&some[..read]));
    }
    assert!(request.starts_with("POST /hooks/PermissionRequest"));
    assert!(
        there(&mut hook, Duration::from_millis(2_500)),
        "it waits for the person as long as its agent does"
    );
    agent.kill().unwrap();
    agent.wait().unwrap();
    assert!(
        !there(&mut hook, Duration::from_secs(20)),
        "nobody would take the answer"
    );
}
