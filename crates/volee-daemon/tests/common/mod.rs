//! Helpers shared by the daemon's integration tests.

// Each test file uses its own subset of these helpers.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use volee_core::harness::HarnessKind;
use volee_core::reconcile::{ListedSession, Listing};
use volee_harness::{Capabilities, Harness, HarnessError, Version};
use volee_proto::client::Client;
use volee_proto::methods::{Empty, Method};
use volee_proto::ui::{Snapshot, UiSubscribe};

/// How many times a test looks, with a pause in between, for what must
/// happen: at least a minute, because a loaded machine is slow and a test
/// that passes never waits longer than it has to.
pub(crate) const TRIES: usize = 1200;

/// The agents whose processes run this one now. Of all the tests of this
/// program: each daemon knows only the numbers its own test listed.
static RUN_BY: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Says that whoever calls the daemon is at a terminal: the person, unless a
/// test lists this process as an agent's, or [`run_by`] one.
#[allow(clippy::unnecessary_wraps)] // What the daemon takes.
pub(crate) fn typed(pid: u32) -> Option<volee_mux::process::Line> {
    let mut line = volee_mux::process::Line::typed(pid);
    line.pids.extend(RUN_BY.lock().unwrap().iter());
    Some(line)
}

/// The number of a process no machine has, and no other test.
pub(crate) fn a_process() -> u32 {
    static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5_000_000);
    LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// While it is kept, what calls the daemon is run by the process `pid`.
pub(crate) fn run_by(pid: u32) -> RunBy {
    RUN_BY.lock().unwrap().push(pid);
    RunBy(pid)
}

pub(crate) struct RunBy(u32);

impl Drop for RunBy {
    fn drop(&mut self) {
        RUN_BY.lock().unwrap().retain(|pid| *pid != self.0);
    }
}

/// A harness whose listing the test sets.
#[derive(Debug, Default)]
pub(crate) struct FakeHarness {
    sessions: Mutex<Vec<ListedSession>>,
    failing: Mutex<bool>,
    listings: Mutex<usize>,
    listing_stall: Mutex<Option<Receiver<()>>>,
    listing_hold: Mutex<Duration>,
}

impl FakeHarness {
    /// How many times the daemon listed sessions so far.
    pub(crate) fn listings(&self) -> usize {
        *self.listings.lock().unwrap()
    }

    /// Makes listings hang, like `claude agents` on a stuck machine, until
    /// the returned sender is dropped.
    pub(crate) fn stall_listings(&self) -> Sender<()> {
        let (release, stalled) = channel();
        *self.listing_stall.lock().unwrap() = Some(stalled);
        release
    }

    /// Makes each listing wait `hold` after it read the sessions, before it
    /// answers, like a daemon slow to take a listing in on a loaded machine:
    /// a round then judges the sessions it read while the test moves on.
    pub(crate) fn hold_listings(&self, hold: Duration) {
        *self.listing_hold.lock().unwrap() = hold;
    }

    /// Sets what the next listings return.
    pub(crate) fn set(&self, sessions: Vec<ListedSession>) {
        *self.sessions.lock().unwrap() = sessions;
    }

    /// Makes listings fail, or work again.
    pub(crate) fn fail(&self, failing: bool) {
        *self.failing.lock().unwrap() = failing;
    }
}

impl Harness for FakeHarness {
    fn kind(&self) -> HarnessKind {
        HarnessKind::ClaudeCode
    }

    fn capabilities(&self) -> Result<Capabilities, HarnessError> {
        Ok(Capabilities {
            version: Version::new(2, 1, 330),
        })
    }

    fn list(&self) -> Result<Listing, HarnessError> {
        *self.listings.lock().unwrap() += 1;
        if let Some(stalled) = self.listing_stall.lock().unwrap().as_ref() {
            let _ = stalled.recv();
        }
        if *self.failing.lock().unwrap() {
            return Err(HarnessError::CommandFailed {
                command: "agents".to_owned(),
                code: Some(1),
                message: "refused by the fake harness".to_owned(),
            });
        }
        let sessions = self.sessions.lock().unwrap().clone();
        std::thread::sleep(*self.listing_hold.lock().unwrap());
        Ok(Listing {
            harness: HarnessKind::ClaudeCode,
            sessions,
            complete: true,
        })
    }
}

/// Runs git in `dir` without the user's or the system's configuration.
pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// A repository with one commit on `main`.
pub(crate) fn repository(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    std::fs::write(dir.join("README.md"), "alpha\n").unwrap();
    git(dir, &["add", "README.md"]);
    git(dir, &["commit", "--quiet", "-m", "Initial commit"]);
}

/// A connection to the daemon, as the terminal interface opens it.
pub(crate) async fn client(socket: &Path) -> Client {
    for _ in 0..TRIES {
        if let Ok(client) = Client::connect(socket).await {
            return client;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no daemon on {}", socket.display());
}

/// Sends a request and leaves at once, as a window that is closed does. The daemon knows
/// the connection by then: it answered a first request there.
pub(crate) async fn ask_and_leave<M: Method>(socket: &Path, params: M::Params) {
    let mut stream = tokio::net::UnixStream::connect(socket).await.unwrap();
    let first = r#"{"jsonrpc":"2.0","id":0,"method":"no.such","params":null}"#;
    stream
        .write_all(format!("{first}\n").as_bytes())
        .await
        .unwrap();
    assert!(stream.read(&mut [0; 1024]).await.unwrap() > 0);
    let request = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": M::NAME, "params": params,
    });
    let line = format!("{request}\n");
    stream.write_all(line.as_bytes()).await.unwrap();
}

/// [`typed`], read as slowly as on a loaded machine: the client that left is gone by then.
pub(crate) fn slowly_typed(pid: u32) -> Option<volee_mux::process::Line> {
    std::thread::sleep(Duration::from_millis(300));
    typed(pid)
}

/// What an interface opening now would show.
pub(crate) async fn snapshot(socket: &Path) -> Snapshot {
    for _ in 0..TRIES {
        if let Ok(snapshot) = client(socket).await.call::<UiSubscribe>(Empty {}).await {
            return snapshot;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no snapshot");
}
