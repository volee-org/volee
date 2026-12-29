//! Helpers shared by the daemon's integration tests.

// Each test file uses its own subset of these helpers.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::runtime::{Handle, Id};
use volee_core::harness::HarnessKind;
use volee_core::reconcile::{ListedSession, Listing};
use volee_harness::{Capabilities, Harness, HarnessError, Version};
use volee_mux::programs::Program;
use volee_proto::client::Client;
use volee_proto::methods::{Empty, Method};
use volee_proto::records::{CameParams, FirstWords, LaunchCame, LaunchRecord};
use volee_proto::ui::{Snapshot, UiSubscribe};
use volee_store::Store;

/// Changes the open launch `id` beside the daemon, which gives its colours to a new one
/// by itself: what is written at that moment may be lost, and is written again. `change`
/// does the same however often it is done.
pub(crate) async fn rewrite(store: &Store, id: &str, change: impl Fn(&mut LaunchRecord)) {
    for _ in 0..TRIES {
        let all = store.open_launches().unwrap();
        let mut all = all
            .iter()
            .map(|body| (body, serde_json::from_str::<LaunchRecord>(body).unwrap()));
        let (known, mut record) = all.find(|(_, record)| record.id == id).unwrap();
        // It gives them once.
        let settled = record.plumage.is_some();
        change(&mut record);
        let body = serde_json::to_string(&record).unwrap();
        let held = *known == body;
        if held || store.swap_launch(id, known, &body).unwrap() && settled {
            return;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    panic!("{id} is changed all the time");
}

/// How many times a test looks, with a pause in between, for what must
/// happen: at least a minute, because a loaded machine is slow and a test
/// that passes never waits longer than it has to.
pub(crate) const TRIES: usize = 1200;

/// The agents whose processes run this one now. Of all the tests of this
/// program: each daemon knows only the numbers its own test listed.
static RUN_BY: Mutex<Vec<(Id, u32)>> = Mutex::new(Vec::new());

/// The test that runs this: each has a runtime of its own, and its daemons run there.
fn this_test() -> Option<Id> {
    Some(Handle::try_current().ok()?.id())
}

/// Says that whoever calls the daemon is at a terminal: the person, unless a
/// test lists this process as an agent's, or [`run_by`] one: then an AI is above it,
/// whether volee lists that agent yet or not.
#[allow(clippy::unnecessary_wraps)] // What the daemon takes.
pub(crate) fn typed(pid: u32) -> Option<volee_mux::process::Line> {
    let mut line = volee_mux::process::Line::typed(pid);
    let here = this_test();
    let run_by = RUN_BY.lock().unwrap();
    let its = run_by.iter().filter(|(test, _)| Some(*test) == here);
    let own = line.pids.len();
    line.pids.extend(its.map(|(_, pid)| pid));
    line.agent = line.pids.len() > own;
    Some(line)
}

/// Whether what calls the daemon of [`detached`] has nothing above it now.
static ALONE: AtomicBool = AtomicBool::new(false);

/// The same as [`typed`], but while [`from_nowhere`] is kept: then the caller has no
/// terminal, and volee cannot tell who it is. For the daemon of one test only.
pub(crate) fn detached(pid: u32) -> Option<volee_mux::process::Line> {
    let line = typed(pid)?;
    Some(volee_mux::process::Line {
        terminal: !ALONE.load(SeqCst),
        ..line
    })
}

pub(crate) fn from_nowhere() -> FromNowhere {
    ALONE.store(true, SeqCst);
    FromNowhere
}

pub(crate) struct FromNowhere;

impl Drop for FromNowhere {
    fn drop(&mut self) {
        ALONE.store(false, SeqCst);
    }
}

/// The number of a process no machine has, and no other test.
pub(crate) fn a_process() -> u32 {
    static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5_000_000);
    LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// While it is kept, what calls the daemon is run by the process `pid`.
pub(crate) fn run_by(pid: u32) -> RunBy {
    let test = this_test().expect("a test of tokio");
    RUN_BY.lock().unwrap().push((test, pid));
    RunBy(pid)
}

pub(crate) struct RunBy(u32);

impl Drop for RunBy {
    fn drop(&mut self) {
        RUN_BY.lock().unwrap().retain(|(_, pid)| *pid != self.0);
    }
}

/// The programs of agents that do not exist, and the one that runs the hook being
/// called.
static AGENTS: Mutex<(Vec<Program>, Option<u32>)> = Mutex::new((Vec::new(), None));
/// One hook at a time: which program runs it is said for all the tests.
static HOOKS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Whether the programs do not answer yet, and how many times they were asked.
static HELD: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicUsize = AtomicUsize::new(0);

/// The AI that runs the process `pid`, as a daemon of a test reads it.
#[allow(clippy::unnecessary_wraps)] // What the daemon takes.
pub(crate) fn agent_at(pid: u32) -> Result<Option<Program>, String> {
    let found = {
        let agents = AGENTS.lock().unwrap();
        let pid = match agents.1 {
            Some(caller) if pid == std::process::id() => caller,
            _ => pid,
        };
        agents.0.iter().rfind(|agent| agent.pid == pid).cloned()
    };
    ASKED.fetch_add(1, SeqCst);
    while HELD.load(SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(found)
}

/// The same as [`hook_came`], by a client that is gone before its answer: a hook does
/// not wait for long.
pub(crate) async fn hook_left(socket: &Path, launch: &str, pid: u32, command: &str) {
    let _one = HOOKS.lock().await;
    runs_the_hook(pid, command);
    HELD.store(true, SeqCst);
    let before = ASKED.load(SeqCst);
    {
        let client = Client::connect(socket).await.unwrap();
        let params = CameParams {
            id: launch.to_owned(),
            parent: None,
            words: None,
        };
        let reads = async {
            while ASKED.load(SeqCst) == before {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::select! {
            said = client.call::<LaunchCame>(params) => panic!("answered: {said:?}"),
            () = reads => {}
        }
    }
    AGENTS.lock().unwrap().1 = None;
    // Time for the daemon to see that it is gone: too short, this proves less, and
    // fails nothing.
    tokio::time::sleep(Duration::from_millis(300)).await;
    HELD.store(false, SeqCst);
}

fn runs_the_hook(pid: u32, command: &str) {
    let mut agents = AGENTS.lock().unwrap();
    agents.0.push(Program {
        pid,
        start: "1".to_owned(),
        command: command.to_owned(),
        ..Program::default()
    });
    agents.1 = Some(pid);
}

/// The hook of the launch `launch` runs under the program `pid`, whose words are
/// `command`.
pub(crate) async fn hook_came(client: &Client, launch: &str, pid: u32, command: &str) {
    let _one = HOOKS.lock().await;
    runs_the_hook(pid, command);
    let params = CameParams {
        id: launch.to_owned(),
        parent: None,
        words: None,
    };
    let said = client.call::<LaunchCame>(params).await;
    AGENTS.lock().unwrap().1 = None;
    said.unwrap();
}

/// The same, from the agent that was launched: its words name its own settings.
pub(crate) async fn came(client: &Client, launch: &str, pid: u32) {
    let command = format!("claude --settings /briefs/{launch}-{launch}.json");
    hook_came(client, launch, pid, &command).await;
}

/// The hook of the launch `launch` runs before `session` reads `prompt`: what it is told.
#[allow(dead_code)] // Not every test that shares this file has launches.
pub(crate) async fn reads(
    client: &Client,
    launch: &str,
    session: &str,
    prompt: &str,
) -> Option<String> {
    let params = CameParams {
        id: launch.to_owned(),
        parent: None,
        words: Some(FirstWords {
            session: session.to_owned(),
            prompt: prompt.to_owned(),
        }),
    };
    client.call::<LaunchCame>(params).await.unwrap().tell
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

    /// What the listings return.
    pub(crate) fn listed(&self) -> Vec<ListedSession> {
        self.sessions.lock().unwrap().clone()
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
