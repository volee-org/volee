//! Helpers shared by the daemon's integration tests.

// Each test file uses its own subset of these helpers.
#![allow(dead_code)]

use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Value, json};
use volee_core::AgentId;
use volee_core::harness::{HarnessKind, SessionKey, SessionOrigin};
use volee_core::reconcile::{ListedSession, Listing};
use volee_harness::{
    Capabilities, Completion, Harness, HarnessError, SpawnSpec, Spawned, Version, WorktreeRemoval,
};
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::ui::{Snapshot, UiSubscribe};

/// A harness whose listing the test sets, and which records launches and
/// the actions on sessions (`logs`, `stop`, `attach`) with the handle each
/// one received.
#[derive(Debug, Default)]
pub(crate) struct FakeHarness {
    sessions: Mutex<Vec<ListedSession>>,
    failing: Mutex<bool>,
    launches: Mutex<Vec<SpawnSpec>>,
    resumes: Mutex<Vec<(SessionKey, SpawnSpec)>>,
    completions: Mutex<Vec<Completion>>,
    refuse_launches: Mutex<bool>,
    actions: Mutex<Vec<(String, String)>>,
    sessions_gone: Mutex<bool>,
    keep_on_remove: Mutex<bool>,
    listings: Mutex<usize>,
    listing_delay: Mutex<Duration>,
    listing_hold: Mutex<Duration>,
    door: Mutex<Option<Vec<String>>>,
}

impl FakeHarness {
    /// How many times the daemon listed sessions so far.
    pub(crate) fn listings(&self) -> usize {
        *self.listings.lock().unwrap()
    }

    /// Makes each listing take `delay`, like `claude agents` on a loaded
    /// machine.
    pub(crate) fn slow_listings(&self, delay: Duration) {
        *self.listing_delay.lock().unwrap() = delay;
    }

    /// Makes each listing wait `hold` after it read the sessions, before it
    /// answers, like a daemon slow to take a listing in on a loaded machine:
    /// a round then judges the sessions it read while the test moves on.
    pub(crate) fn hold_listings(&self, hold: Duration) {
        *self.listing_hold.lock().unwrap() = hold;
    }

    /// Makes `remove` answer as Claude Code does for a worktree it did not
    /// create: it keeps the session (and leaves the worktree locked).
    pub(crate) fn keep_on_remove(&self, keep: bool) {
        *self.keep_on_remove.lock().unwrap() = keep;
    }

    /// The program that opens a session in a terminal, in place of `claude
    /// attach`: a test that runs the command gives a program of its own.
    /// It gets the session's handle as its last argument.
    #[allow(dead_code)] // Not every test file opens sessions.
    pub(crate) fn set_door(&self, command: &[&str]) {
        *self.door.lock().unwrap() = Some(command.iter().map(|part| (*part).to_owned()).collect());
    }

    /// Every action on a session so far, as `(action, handle)`.
    pub(crate) fn actions(&self) -> Vec<(String, String)> {
        self.actions.lock().unwrap().clone()
    }

    /// Makes the harness forget every session, as `claude rm` would.
    pub(crate) fn forget_sessions(&self) {
        *self.sessions_gone.lock().unwrap() = true;
    }

    /// Records an action on `session` and returns its handle, or the error
    /// Claude Code gives for a session it does not know.
    fn act(&self, action: &str, session: &ListedSession) -> Result<String, HarnessError> {
        let handle = session
            .handle
            .clone()
            .ok_or_else(|| HarnessError::NotControllable {
                session: session.key.clone(),
            })?;
        if *self.sessions_gone.lock().unwrap() {
            return Err(HarnessError::UnknownSession { handle });
        }
        self.actions
            .lock()
            .unwrap()
            .push((action.to_owned(), handle.clone()));
        Ok(handle)
    }
    /// Sets what the next listings return.
    pub(crate) fn set(&self, sessions: Vec<ListedSession>) {
        *self.sessions.lock().unwrap() = sessions;
    }

    /// Makes listings fail, or work again.
    pub(crate) fn fail(&self, failing: bool) {
        *self.failing.lock().unwrap() = failing;
    }

    /// Makes launches fail, or work again.
    pub(crate) fn refuse_launches(&self, refuse: bool) {
        *self.refuse_launches.lock().unwrap() = refuse;
    }

    /// Every one-off question so far.
    pub(crate) fn completions(&self) -> Vec<Completion> {
        self.completions.lock().unwrap().clone()
    }

    /// Every resume so far, with the session it resumed.
    pub(crate) fn resumes(&self) -> Vec<(SessionKey, SpawnSpec)> {
        self.resumes.lock().unwrap().clone()
    }

    /// Every launch so far.
    pub(crate) fn launches(&self) -> Vec<SpawnSpec> {
        self.launches.lock().unwrap().clone()
    }
}

/// The handle the fake harness gives the session of its `n`th launch, from
/// one: `abcd1234`, then `abcd1235`... Each launch has its own, as each
/// Claude Code session does: the daemon tells the sessions it started apart
/// by their handles.
pub(crate) fn launch_handle(n: usize) -> String {
    format!("abcd{}", 1233 + n)
}

pub(crate) fn unsupported(what: &str) -> HarnessError {
    HarnessError::CommandFailed {
        command: what.to_owned(),
        code: Some(1),
        message: "refused by the fake harness".to_owned(),
    }
}

impl Harness for FakeHarness {
    fn kind(&self) -> HarnessKind {
        HarnessKind::ClaudeCode
    }

    fn capabilities(&self) -> Result<Capabilities, HarnessError> {
        Ok(Capabilities {
            version: Version::new(2, 1, 319),
            list_sessions: true,
            background_sessions: true,
        })
    }

    fn list(&self) -> Result<Listing, HarnessError> {
        *self.listings.lock().unwrap() += 1;
        let delay = *self.listing_delay.lock().unwrap();
        std::thread::sleep(delay);
        if *self.failing.lock().unwrap() {
            return Err(unsupported("agents"));
        }
        let sessions = self.sessions.lock().unwrap().clone();
        std::thread::sleep(*self.listing_hold.lock().unwrap());
        Ok(Listing {
            harness: HarnessKind::ClaudeCode,
            sessions,
            complete: true,
        })
    }

    fn spawn(&self, spec: &SpawnSpec) -> Result<Spawned, HarnessError> {
        if *self.refuse_launches.lock().unwrap() {
            return Err(unsupported("--bg"));
        }
        let mut launches = self.launches.lock().unwrap();
        launches.push(spec.clone());
        Ok(Spawned {
            handle: launch_handle(launches.len()),
            name: Some(spec.name.clone()),
            origin: SessionOrigin::Started,
        })
    }

    fn resume(&self, session: &SessionKey, spec: &SpawnSpec) -> Result<Spawned, HarnessError> {
        if *self.refuse_launches.lock().unwrap() {
            return Err(unsupported("--resume"));
        }
        let mut resumes = self.resumes.lock().unwrap();
        resumes.push((session.clone(), spec.clone()));
        Ok(Spawned {
            handle: format!("resumed{}", resumes.len()),
            name: Some(spec.name.clone()),
            origin: SessionOrigin::Forked,
        })
    }

    fn stop(&self, session: &ListedSession) -> Result<(), HarnessError> {
        self.act("stop", session).map(drop)
    }

    /// Records the removal with the evidence it was given (`remove` or
    /// `remove-delivered`).
    fn remove(
        &self,
        session: &ListedSession,
        worktree: WorktreeRemoval,
    ) -> Result<(), HarnessError> {
        let action = match worktree {
            WorktreeRemoval::Refuse => "remove",
            WorktreeRemoval::Delivered => "remove-delivered",
        };
        let handle = self.act(action, session)?;
        if *self.keep_on_remove.lock().unwrap() {
            return Err(HarnessError::SessionKept {
                handle,
                reason: "its worktree has 1 unpushed commit".to_owned(),
            });
        }
        Ok(())
    }

    /// A screen with a color escape, like `claude logs` prints.
    fn logs(&self, session: &ListedSession) -> Result<Vec<u8>, HarnessError> {
        let handle = self.act("logs", session)?;
        Ok(format!("\u{1b}[2J\u{1b}[1;1H\u{1b}[32mscreen of {handle}\u{1b}[0m").into_bytes())
    }

    fn attach_command(&self, session: &ListedSession) -> Result<Command, HarnessError> {
        let handle = self.act("attach", session)?;
        if let Some(door) = self.door.lock().unwrap().as_deref() {
            let mut command = Command::new(&door[0]);
            command
                .args(&door[1..])
                .arg(handle)
                .env_remove("CLAUDECODE");
            return Ok(command);
        }
        let mut command = Command::new("claude");
        command.arg("attach").arg(handle).env_remove("CLAUDECODE");
        Ok(command)
    }

    fn agent_settings(
        &self,
        volee_bin: &Path,
        agent: AgentId,
        _: Duration,
    ) -> Result<Value, HarnessError> {
        Ok(
            json!({ "hooks": { "Stop": format!("{} hook stop --agent {agent}", volee_bin.display()) } }),
        )
    }

    fn complete(&self, request: &Completion) -> Result<String, HarnessError> {
        self.completions.lock().unwrap().push(request.clone());
        Ok("- The invoice model is merged.\n- One question waits for the human.".to_owned())
    }

    fn mcp_config(&self, volee_bin: &Path, agent: AgentId) -> Result<Value, HarnessError> {
        Ok(
            json!({ "mcpServers": { "volee": { "command": volee_bin, "args": ["mcp", "--agent", agent.to_string()] } } }),
        )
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

/// A worker as volee records one it launched, with nothing launched: a real
/// worktree of `repo` on a new `branch` off `main`, and the events that
/// register the agent and link the session of launch number `launch`
/// (`launch_handle`). Put the events in the log a daemon starts on.
#[derive(Debug)]
pub(crate) struct RecordedWorker {
    pub(crate) agent: AgentId,
    pub(crate) worktree: std::path::PathBuf,
    pub(crate) events: Vec<volee_core::Event>,
}

/// Who a recorded worker works for.
#[derive(Debug, Default)]
pub(crate) struct WorkedFor {
    pub(crate) parent: Option<AgentId>,
    pub(crate) mission: Option<volee_core::MissionId>,
}

pub(crate) fn recorded_worker(
    repo: &Path,
    repo_name: &str,
    agent: AgentId,
    name: &str,
    branch: &str,
    launch: usize,
    for_whom: &WorkedFor,
) -> RecordedWorker {
    use volee_core::role::{LaunchedBy, Role};
    use volee_core::time::Timestamp;
    use volee_core::workspace::{Location, Workspace};
    use volee_core::{Event, EventKind};

    let slug: String = branch
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let worktree = repo.join(".claude/worktrees").join(slug);
    git(
        repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            worktree.to_str().unwrap(),
            "main",
        ],
    );
    // Keep the worktrees out of the status of the main checkout, as a launch
    // does.
    let exclude = repo.join(".git/info/exclude");
    let mut rules = std::fs::read_to_string(&exclude).unwrap_or_default();
    if !rules
        .lines()
        .any(|line| line.trim() == ".claude/worktrees/")
    {
        rules.push_str(".claude/worktrees/\n");
        std::fs::write(&exclude, rules).unwrap();
    }
    let start_commit = git(repo, &["rev-parse", "main"]);
    let at = Timestamp::from_millis(2);
    let events = vec![
        Event::new(
            at,
            EventKind::AgentRegistered {
                agent,
                name: name.into(),
                role: Role::Worker,
                harness: HarnessKind::ClaudeCode,
                launched_by: for_whom.parent.map_or(LaunchedBy::Human, LaunchedBy::Agent),
                parent: for_whom.parent,
                mission: for_whom.mission,
                workspace: Workspace {
                    repo: Some(repo_name.into()),
                    repo_root: Some(repo.to_path_buf()),
                    worktree: Some(worktree.clone()),
                    branch: Some(branch.into()),
                    base: Some("main".into()),
                    start_commit: Some(start_commit),
                    ..Workspace::at(&worktree)
                },
                location: Location::Background,
            },
        ),
        Event::new(
            at,
            EventKind::SessionLinked {
                agent,
                session: SessionKey::claude(format!(
                    "{}-5b60-4cdc-8cf3-000000000001",
                    launch_handle(launch)
                )),
                origin: SessionOrigin::Started,
            },
        ),
    ];
    RecordedWorker {
        agent,
        worktree,
        events,
    }
}

/// A connection to the daemon, as the terminal interface opens it.
pub(crate) async fn client(socket: &Path) -> Client {
    for _ in 0..100 {
        if let Ok(client) = Client::connect(socket).await {
            return client;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no daemon on {}", socket.display());
}

/// What an interface opening now would show.
pub(crate) async fn snapshot(socket: &Path) -> Snapshot {
    for _ in 0..100 {
        if let Ok(snapshot) = client(socket).await.call::<UiSubscribe>(Empty {}).await {
            return snapshot;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no snapshot");
}
