//! The end of the daemon: whoever asked for it reads the answer, and a client that
//! does not read holds nothing. The daemon runs on a runtime of its own that goes with
//! it, as its process does.

#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use volee_daemon::{Config, Daemon, EvidenceSources, SystemClock};
use volee_mux::process::{ReadLine, line_of};
use volee_proto::paths::Paths;

/// A daemon, and when it ended.
fn daemon(root: &Path, callers: ReadLine) -> (UnixStream, JoinHandle<Instant>) {
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let socket = paths.socket.clone();
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let runs = std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let listener = tokio::net::UnixListener::from_std(listener).unwrap();
            let config = Config {
                paths,
                clock: Arc::new(SystemClock),
                harnesses: vec![],
                harness: None,
                evidence: EvidenceSources {
                    callers,
                    ..EvidenceSources::default()
                },
                hook_server: None,
                agents_view: None,
            };
            Daemon::serve(listener, config).await.unwrap();
            Instant::now()
        })
    });
    (UnixStream::connect(socket).unwrap(), runs)
}

/// Asks so much without reading that no more answer fits in the socket, then asks
/// the daemon to stop.
fn ask_to_stop(client: &mut UnixStream) {
    let status = r#"{"jsonrpc":"2.0","id":1,"method":"daemon.status","params":{"protocol":0}}"#;
    client
        .write_all(format!("{status}\n").repeat(8_000).as_bytes())
        .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let stop = r#"{"jsonrpc":"2.0","id":2,"method":"daemon.shutdown","params":{}}"#;
    client.write_all(format!("{stop}\n").as_bytes()).unwrap();
}

#[test]
fn whoever_asks_for_the_stop_reads_its_answer() {
    let root = tempfile::tempdir().unwrap();
    let (mut client, runs) = daemon(root.path(), line_of);
    ask_to_stop(&mut client);
    // Long enough for a daemon that does not wait to be gone.
    std::thread::sleep(Duration::from_millis(500));
    let mut said = String::new();
    client.read_to_string(&mut said).unwrap();
    let answers = said.lines().filter(|line| line.contains("\"id\":2"));
    let answers: Vec<_> = answers.collect();
    assert_eq!(answers.len(), 1, "{} bytes read", said.len());
    assert!(answers[0].contains("\"result\""), "{answers:?}");
    runs.join().unwrap();
}

#[test]
fn a_client_that_does_not_read_does_not_hold_the_stop() {
    let root = tempfile::tempdir().unwrap();
    let (mut client, runs) = daemon(root.path(), line_of);
    ask_to_stop(&mut client);
    let asked = Instant::now();
    let ended = runs.join().unwrap();
    assert!(ended - asked < Duration::from_secs(8), "{asked:?}");
}

/// What was asked and takes too long is cut by the stop, whether its client left or not.
#[test]
fn what_is_still_being_done_does_not_hold_the_stop() {
    let root = tempfile::tempdir().unwrap();
    let slow: ReadLine = |_| {
        std::thread::sleep(Duration::from_secs(12));
        None
    };
    let (mut client, runs) = daemon(root.path(), slow);
    let decide = r#"{"jsonrpc":"2.0","id":1,"method":"decisions.decide","params":{"id":"x","decision":{"action":"allow","suggestion":null}}}"#;
    let socket = Paths::rooted(root.path().join("volee")).socket;
    let mut leaves = UnixStream::connect(socket).unwrap();
    for client in [&mut client, &mut leaves] {
        client.write_all(format!("{decide}\n").as_bytes()).unwrap();
    }
    drop(leaves);
    std::thread::sleep(Duration::from_millis(500));
    let asked = Instant::now();
    let stop = r#"{"jsonrpc":"2.0","id":2,"method":"daemon.shutdown","params":{}}"#;
    client.write_all(format!("{stop}\n").as_bytes()).unwrap();
    let ended = runs.join().unwrap();
    assert!(ended - asked < Duration::from_secs(8), "{asked:?}");
}
