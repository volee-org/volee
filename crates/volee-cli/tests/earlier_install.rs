//! Installing this volee over 0.18: the database, the configuration and a
//! daemon that still runs are left exactly as they are. Every directory is a
//! temporary one, and a thread stands in for the 0.18 daemon.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};
use std::thread;

use rusqlite::Connection;
use serde_json::{Value, json};

const CONFIG_TOML: &str = "[agents]\npermission_mode = \"auto\"\n";

/// What volee 0.18 leaves under `home`.
struct Earlier {
    home: tempfile::TempDir,
    /// The methods its daemon was asked for.
    asked: Arc<Mutex<Vec<String>>>,
    database: Vec<u8>,
}

impl Earlier {
    fn new() -> Self {
        // Under /tmp: the path of a socket may not be long.
        let home = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
        let state = home.path().join(".local/state/volee");
        let config = home.path().join(".config/volee");
        fs::create_dir_all(&state).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::write(config.join("config.toml"), CONFIG_TOML).unwrap();
        let connection = Connection::open(state.join("volee.db")).unwrap();
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE events (seq INTEGER PRIMARY KEY, at INTEGER, kind TEXT,
                                      agent TEXT, payload TEXT);
                 CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
                 INSERT INTO events (at, kind, payload) VALUES (1, 'x', '{}');
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        drop(connection);
        let asked = Arc::default();
        serve(&state.join("volee.sock"), Arc::clone(&asked));
        let database = fs::read(state.join("volee.db")).unwrap();
        Self {
            home,
            asked,
            database,
        }
    }

    fn state(&self) -> PathBuf {
        self.home.path().join(".local/state/volee")
    }

    fn volee(&self, env: &[(&str, &Path)], args: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_volee"));
        command
            .args(args)
            .env_clear()
            .env("HOME", self.home.path())
            .env("PATH", "/usr/bin:/bin")
            .current_dir(self.home.path());
        for (name, value) in env {
            command.env(name, value);
        }
        command.output().unwrap()
    }

    /// The database and the configuration of 0.18 are byte for byte as they
    /// were, and nothing was added to its state directory.
    fn assert_untouched(&self, beside: &[&str]) {
        let state = self.state();
        assert_eq!(fs::read(state.join("volee.db")).unwrap(), self.database);
        let config = self.home.path().join(".config/volee/config.toml");
        assert_eq!(fs::read_to_string(config).unwrap(), CONFIG_TOML);
        let mut found: Vec<String> = fs::read_dir(state)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            // What SQLite makes beside a database in WAL mode to read it.
            .filter(|name| name != "volee.db-wal" && name != "volee.db-shm")
            .collect();
        found.sort();
        let mut expected: Vec<&str> = ["volee.db", "volee.sock"]
            .into_iter()
            .chain(beside.iter().copied())
            .collect();
        expected.sort_unstable();
        assert_eq!(found, expected);
    }
}

/// Answers as the daemon of 0.18, protocol 1, to whoever connects.
fn serve(socket: &Path, asked: Arc<Mutex<Vec<String>>>) {
    let listener = UnixListener::bind(socket).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let reader = BufReader::new(stream.try_clone().unwrap());
            for line in reader.lines().map_while(Result::ok) {
                let request: Value = serde_json::from_str(&line).unwrap();
                let method = request["method"].as_str().unwrap().to_owned();
                asked.lock().unwrap().push(method);
                let answer = json!({"jsonrpc": "2.0", "id": request["id"], "result": {
                    "version": "0.18.0", "protocol": 1, "pid": 4242, "started_at": 1,
                    "harnesses": [],
                }});
                if writeln!(stream, "{answer}").is_err() {
                    break;
                }
            }
        }
    });
}

fn said(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn pointed_at_the_state_of_0_18_every_command_refuses_and_says_what_to_do() {
    let earlier = Earlier::new();
    let state = earlier.state();
    for args in [
        &["daemon", "run"][..],
        &["daemon", "start"],
        &["daemon", "stop"],
        &["daemon", "status"],
        &["ls"],
        &["events"],
        &["doctor"],
    ] {
        let output = earlier.volee(&[("VOLEE_STATE_DIR", &state)], args);
        let text = said(&output);
        assert!(!output.status.success(), "{args:?}: {text}");
        assert!(text.contains("volee 0.18 or earlier"), "{args:?}: {text}");
        assert!(text.contains("VOLEE_STATE_DIR"), "{args:?}: {text}");
    }
    assert_eq!(*earlier.asked.lock().unwrap(), Vec::<String>::new());
    earlier.assert_untouched(&[]);
}

#[test]
fn a_socket_that_leads_to_the_daemon_of_0_18_never_stops_it() {
    let earlier = Earlier::new();
    let socket = earlier.state().join("volee.sock");
    let output = earlier.volee(&[("VOLEE_SOCKET", &socket)], &["daemon", "stop"]);
    let text = said(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("it was not stopped"), "{text}");
    assert_eq!(*earlier.asked.lock().unwrap(), ["daemon.status"]);
    earlier.assert_untouched(&[]);
}

/// Stops the daemon a test started, however the test ends.
struct Started<'a>(&'a Earlier);

impl Drop for Started<'_> {
    fn drop(&mut self) {
        let _ = self.0.volee(&[], &["daemon", "stop"]);
    }
}

#[test]
fn installed_over_0_18_it_runs_beside_it_and_touches_nothing_of_it() {
    let earlier = Earlier::new();
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    fs::write(
        earlier.home.path().join(".config/volee/config.lua"),
        format!("return {{ hooks = {{ port = {port} }}, notifications = {{ enabled = false }} }}"),
    )
    .unwrap();

    let stopped = earlier.volee(&[], &["daemon", "stop"]);
    assert!(said(&stopped).contains("not running"), "{}", said(&stopped));

    let guard = Started(&earlier);
    let started = earlier.volee(&[], &["daemon", "start"]);
    assert!(started.status.success(), "{}", said(&started));
    let status = said(&earlier.volee(&[], &["daemon", "status"]));
    assert!(
        status.contains(".local/state/volee/daemon/volee.db"),
        "{status}"
    );
    let doctor = said(&earlier.volee(&[], &["doctor"]));
    assert!(doctor.contains("it is left as it is"), "{doctor}");
    drop(guard);

    assert_eq!(*earlier.asked.lock().unwrap(), Vec::<String>::new());
    earlier.assert_untouched(&["daemon"]);
}
