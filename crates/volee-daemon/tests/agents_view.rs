//! The agents view end to end: a real daemon, a fake `claude agents` listing,
//! real repositories and worktrees, and hook events in a real SQLite store.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{FakeHarness, git, repository};
use tokio::net::UnixListener;
use volee_core::delivery::{ChecksState, PrState, PullRequest};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::{AgentState, InputRequest};
use volee_daemon::{AgentsViewConfig, Config, Daemon, EvidenceSources, ManualClock};
use volee_git::{
    BaseGuess, BranchHead, DeliveryQuery, DeliveryReport, Fingerprint, Forge, ForgeStatus, Git,
    GitCli, GitError, MergeMethod, MergedPullRequest, RepoInfo, RepoSlug, WorktreeInfo,
};
use volee_harness::Harness;
use volee_proto::client::{Client, ClientError};
use volee_proto::methods::{AgentCard, AgentsView, Empty, ViewAgents, ViewParams};
use volee_proto::paths::Paths;
use volee_proto::ui::UiSubscribe;
use volee_store::{NewHookEvent, Store};

/// The real git, counting the two questions only the agents view asks: how
/// a branch was based (the costly, cached part) and what a tree looks like
/// (the cheap part, asked at every reading).
struct CountingGit {
    inner: GitCli,
    base_of: AtomicUsize,
    fingerprints: AtomicUsize,
    /// The next question breaks the reading, as a defect of volee would.
    breaks: std::sync::atomic::AtomicBool,
}

impl Git for CountingGit {
    fn uncommitted(&self, worktree: &Path) -> Result<BTreeSet<String>, GitError> {
        self.inner.uncommitted(worktree)
    }
    fn undelivered(&self, worktree: &Path, branch: &str) -> Result<BTreeSet<String>, GitError> {
        self.inner.undelivered(worktree, branch)
    }
    fn repo_info(&self, dir: &Path) -> Result<Option<RepoInfo>, GitError> {
        self.inner.repo_info(dir)
    }
    fn worktrees(&self, repo: &Path) -> Result<Vec<WorktreeInfo>, GitError> {
        self.inner.worktrees(repo)
    }
    fn default_branch(&self, repo: &Path) -> Result<Option<String>, GitError> {
        self.inner.default_branch(repo)
    }
    fn remove_worktree(&self, repo: &Path, path: &Path) -> Result<(), GitError> {
        self.inner.remove_worktree(repo, path)
    }
    fn branch_tip(&self, repo: &Path, branch: &str) -> Result<Option<String>, GitError> {
        self.inner.branch_tip(repo, branch)
    }
    fn worktree_created_at(&self, path: &Path) -> Result<Option<i64>, GitError> {
        self.inner.worktree_created_at(path)
    }
    fn branch_created_at(&self, repo: &Path, branch: &str) -> Result<Option<i64>, GitError> {
        self.inner.branch_created_at(repo, branch)
    }
    fn delete_branch(&self, repo: &Path, branch: &str, tip: &str) -> Result<(), GitError> {
        self.inner.delete_branch(repo, branch, tip)
    }
    fn delivery(
        &self,
        worktree: &Path,
        query: &DeliveryQuery<'_>,
    ) -> Result<DeliveryReport, GitError> {
        self.inner.delivery(worktree, query)
    }
    fn merge(&self, repo: &Path, branch: &str, tip: &str, base: &str) -> Result<String, GitError> {
        self.inner.merge(repo, branch, tip, base)
    }
    fn origin(&self, repo: &Path) -> Result<Option<RepoSlug>, GitError> {
        self.inner.origin(repo)
    }
    fn base_of(
        &self,
        repo: &Path,
        branch: Option<&str>,
        configured: Option<&str>,
    ) -> Result<Option<BaseGuess>, GitError> {
        self.base_of.fetch_add(1, Ordering::SeqCst);
        self.inner.base_of(repo, branch, configured)
    }
    fn fingerprint(&self, dir: &Path) -> Result<Option<Fingerprint>, GitError> {
        self.fingerprints.fetch_add(1, Ordering::SeqCst);
        assert!(!self.breaks.load(Ordering::SeqCst), "asked to break");
        self.inner.fingerprint(dir)
    }
}

/// A forge that answers what the test says and counts the questions.
struct FakeForge {
    usable: bool,
    answer: Mutex<Answer>,
    /// The repository directory of each question.
    calls: Mutex<Vec<PathBuf>>,
    /// The pull requests merged from any branch; `None` when it fails.
    merged: Mutex<Option<Vec<MergedPullRequest>>>,
    asked_merged: AtomicUsize,
}

#[derive(Clone, Copy)]
enum Answer {
    NoPullRequest,
    Pull(PrState),
    MergedInto(&'static str),
    Fails,
}

impl FakeForge {
    fn new(usable: bool, answer: Answer) -> Arc<Self> {
        Arc::new(Self {
            usable,
            answer: Mutex::new(answer),
            calls: Mutex::new(Vec::new()),
            merged: Mutex::new(Some(Vec::new())),
            asked_merged: AtomicUsize::new(0),
        })
    }

    /// How many times the agents view asked about `repo`, the repository's
    /// main checkout. (The delivery evidence asks too, from the
    /// worktree's directory: it is not counted.)
    fn calls_in(&self, repo: &Path) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|dir| dir.as_path() == repo)
            .count()
    }
}

impl Forge for FakeForge {
    fn status(&self) -> ForgeStatus {
        ForgeStatus {
            program: "fake-gh".into(),
            available: self.usable,
            version: Some("1.0.0".into()),
            detail: None,
        }
    }

    fn pull_request(
        &self,
        repo: &Path,
        head: &BranchHead<'_>,
    ) -> Result<Option<PullRequest>, GitError> {
        self.calls.lock().unwrap().push(repo.to_path_buf());
        match *self.answer.lock().unwrap() {
            Answer::NoPullRequest => Ok(None),
            Answer::Pull(state) => Ok(Some(PullRequest {
                number: 7,
                url: "https://github.com/acme/alpha/pull/7".into(),
                state,
                checks: ChecksState::Passing,
                head: Some(head.tip.to_owned()),
                base: Some("main".into()),
            })),
            Answer::MergedInto(base) => Ok(Some(PullRequest {
                number: 7,
                url: "https://github.com/acme/alpha/pull/7".into(),
                state: PrState::Merged,
                checks: ChecksState::Passing,
                head: Some(head.tip.to_owned()),
                base: Some(base.into()),
            })),
            Answer::Fails => Err(GitError::Failed {
                command: "gh pr list".into(),
                code: Some(1),
                stderr: "boom".into(),
            }),
        }
    }

    fn merged(&self, _repo: &Path) -> Result<Vec<MergedPullRequest>, GitError> {
        self.asked_merged.fetch_add(1, Ordering::SeqCst);
        self.merged
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| GitError::Failed {
                command: "gh pr list".into(),
                code: Some(1),
                stderr: "boom".into(),
            })
    }

    fn merge(
        &self,
        _repo: &Path,
        _pull_request: &PullRequest,
        _method: Option<MergeMethod>,
    ) -> Result<MergeMethod, GitError> {
        unreachable!("the agents view never merges")
    }
}

struct Running {
    /// The git the daemon uses, counting what the agents view asks.
    counting: Arc<CountingGit>,
    socket: PathBuf,
    harness: Arc<FakeHarness>,
    store: Store,
    repo: PathBuf,
    worktree: PathBuf,
    /// How many sounds the daemon made: finished work rings here.
    rung: Arc<AtomicUsize>,
    _dir: tempfile::TempDir,
}

/// A daemon with the agents view on, a repository `alpha` with a worktree on
/// `feat/invoices`, and a fake listing the test sets.
fn start(view: bool) -> Running {
    start_with(view, None, false)
}

/// The same, with a forge client and, when `remote`, an `origin` on GitHub.
fn start_with(view: bool, forge: Option<Arc<FakeForge>>, remote: bool) -> Running {
    start_configured(view, forge, remote, None)
}

/// The same, with `repos.alpha.base` set to `base` in the configuration.
fn start_configured(
    view: bool,
    forge: Option<Arc<FakeForge>>,
    remote: bool,
    base: Option<&str>,
) -> Running {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("alpha");
    repository(&repo);
    let worktree = root.join("alpha-feat");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feat/invoices",
            worktree.to_str().unwrap(),
            "main",
        ],
    );
    if remote {
        git(
            &repo,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/acme/alpha.git",
            ],
        );
    }
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let store = Store::open(&database).unwrap();
    let socket = paths.socket.clone();
    let listener = UnixListener::bind(&socket).unwrap();
    let harness = Arc::new(FakeHarness::default());
    let counting = Arc::new(CountingGit {
        inner: GitCli::new()
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1"),
        base_of: AtomicUsize::new(0),
        fingerprints: AtomicUsize::new(0),
        breaks: std::sync::atomic::AtomicBool::new(false),
    });
    let mut settings = volee_config::Config::default();
    if let Some(base) = base {
        settings.repos.insert(
            "alpha".to_owned(),
            volee_config::Repo {
                path: repo.clone(),
                base: Some(base.to_owned()),
                merge: None,
                versions: None,
                check: None,
            },
        );
    }
    let rung = Arc::new(AtomicUsize::new(0));
    let rings = Arc::clone(&rung);
    let chime = volee_daemon::Chime::new(
        || {
            let mut sound = volee_config::Sound::default();
            sound.finished.enabled = Some(true);
            volee_sound::Settings::merge(&sound, &sound)
        },
        move |_, _| {
            rings.fetch_add(1, Ordering::SeqCst);
        },
    );
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::clone(&counting) as Arc<dyn Git>),
            forge: forge.map(|forge| forge as Arc<dyn Forge>),
            settings,
            chime: Some(chime),
            callers: common::typed,
            ..EvidenceSources::default()
        },
        hook_server: None,
        agents_view: view.then(|| AgentsViewConfig {
            poll_interval: Duration::from_secs(3_600),
            database,
        }),
    };
    tokio::spawn(Daemon::serve(listener, config));
    Running {
        counting,
        socket,
        harness,
        store,
        repo,
        worktree,
        rung,
        _dir: dir,
    }
}

fn session(id: &str, cwd: &Path, state: AgentState) -> ListedSession {
    ListedSession {
        alive: true,
        pid: Some(4242),
        name: Some("billing".into()),
        ..ListedSession::new(SessionKey::claude(id), cwd, state)
    }
}

/// Stores hook events for `id`, one per `(name, at)`.
fn hooks(store: &Store, id: &str, events: &[(&str, i64)]) {
    for (name, at) in events {
        store
            .append_hook_event(&NewHookEvent {
                received_at: *at,
                event: (*name).to_owned(),
                session_id: Some(id.to_owned()),
                cwd: None,
                payload: format!(r#"{{"hook_event_name":"{name}","session_id":"{id}"}}"#),
            })
            .unwrap();
    }
}

async fn view(daemon: &Running) -> AgentsView {
    let client = Client::connect(&daemon.socket).await.unwrap();
    client
        .call::<ViewAgents>(ViewParams {
            max_age_ms: Some(0),
        })
        .await
        .unwrap()
}

async fn only_card(daemon: &Running) -> AgentCard {
    let mut view = view(daemon).await;
    assert_eq!(view.agents.len(), 1, "{view:?}");
    view.agents.remove(0)
}

fn commit_in_worktree(daemon: &Running) {
    std::fs::write(daemon.worktree.join("invoices.rs"), "pub fn total() {}\n").unwrap();
    git(&daemon.worktree, &["add", "invoices.rs"]);
    git(
        &daemon.worktree,
        &["commit", "--quiet", "-m", "Add invoices"],
    );
}

const ID: &str = "11111111-2222-4333-8444-555555555555";

/// A defect of volee, not of git: it is said, nothing that was read is lost, and the
/// next reading goes on from there.
#[tokio::test]
async fn a_reading_that_breaks_is_said_and_forgets_nothing() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    let of = |state| vec![session(ID, &daemon.worktree, state)];
    daemon.harness.set(of(AgentState::Working));
    // Once git has answered: a reading does not wait for it for ever.
    let mut card = only_card(&daemon).await;
    for _ in 0..common::TRIES {
        if card.git.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        card = only_card(&daemon).await;
    }
    assert_eq!(card.git.unwrap().ahead, 1);
    let based = daemon.counting.base_of.load(Ordering::SeqCst);

    daemon.counting.breaks.store(true, Ordering::SeqCst);
    daemon.harness.set(of(AgentState::Idle));
    // By the reading that met it, or by the next one: a reading waits for git for so
    // long, and on a slow machine what breaks may break after it.
    let mut broken = view(&daemon).await;
    for _ in 0..common::TRIES {
        if broken.error.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        broken = view(&daemon).await;
    }
    let why = broken.error.expect("it is said");
    assert!(why.contains("reading the agents failed"), "{why}");
    assert_eq!(broken.agents[0].git.as_ref().unwrap().ahead, 1);
    // The screen says it too, on the state of now.
    let mut shown = common::snapshot(&daemon.socket).await;
    for _ in 0..common::TRIES {
        if shown.error.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        shown = common::snapshot(&daemon.socket).await;
    }
    assert!(shown.error.is_some());
    assert_eq!(shown.agents[0].state, Some(AgentState::Idle));

    daemon.counting.breaks.store(false, Ordering::SeqCst);
    // What broke after its reading had gone on is said once more, by the next one.
    let mut read = view(&daemon).await;
    for _ in 0..common::TRIES {
        if read.error.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        read = view(&daemon).await;
    }
    assert_eq!(read.error, None);
    assert_eq!(read.agents[0].git.as_ref().unwrap().ahead, 1);
    let again = daemon.counting.base_of.load(Ordering::SeqCst);
    assert_eq!(again, based, "what it knew was lost");
}

#[tokio::test]
async fn an_agent_that_stopped_after_committing_is_finished_work_with_its_diff_summary() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    hooks(
        &daemon.store,
        ID,
        &[
            ("SessionStart", 100),
            ("UserPromptSubmit", 200),
            ("PreToolUse", 300),
            ("PostToolUse", 400),
            ("Stop", 500),
        ],
    );
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let card = only_card(&daemon).await;
    assert_eq!(card.session_id, ID);
    assert_eq!(card.name.as_deref(), Some("billing"));
    assert_eq!(card.pid, Some(4242));
    let repo = card.repo.unwrap();
    assert_eq!(repo.name, "alpha");
    assert_eq!(repo.root, daemon.repo);
    assert_eq!(repo.worktree.as_ref(), Some(&daemon.worktree));
    assert_eq!(repo.branch.as_deref(), Some("feat/invoices"));
    assert_eq!(repo.base.as_deref(), Some("main"));
    let facts = card.git.unwrap();
    assert_eq!((facts.ahead, facts.unique, facts.behind), (1, 1, 0));
    assert!(!facts.dirty && !facts.merged);
    assert_eq!(
        (
            facts.diff.files,
            facts.diff.insertions,
            facts.diff.deletions
        ),
        (1, 1, 0)
    );
    assert_eq!(card.hooks.events, 5);
    assert_eq!(card.hooks.last_event.as_deref(), Some("Stop"));
    assert_eq!(card.hooks.activity.last_activity_at, Some(400));
    assert_eq!(card.hooks.activity.last_stop_at, Some(500));
    assert!(card.finished_work);
}

/// Claude Code (2.1.357) lists an ended background session in the directory it
/// was launched from, the main checkout, not in the worktree it worked in.
/// Its finished work must stay readable and mergeable all the same.
#[tokio::test]
async fn an_ended_agent_listed_in_the_main_checkout_keeps_the_work_of_its_worktree() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    for (name, at) in [("UserPromptSubmit", 200), ("Stop", 300)] {
        daemon
            .store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: name.to_owned(),
                session_id: Some(ID.to_owned()),
                cwd: Some(daemon.worktree.to_string_lossy().into_owned()),
                payload: format!(r#"{{"hook_event_name":"{name}","session_id":"{ID}"}}"#),
            })
            .unwrap();
    }
    // Resumed later from the main checkout, and nothing was asked there: a
    // start is not work.
    daemon
        .store
        .append_hook_event(&NewHookEvent {
            received_at: 400,
            event: "SessionStart".to_owned(),
            session_id: Some(ID.to_owned()),
            cwd: Some(daemon.repo.to_string_lossy().into_owned()),
            payload: format!(r#"{{"hook_event_name":"SessionStart","session_id":"{ID}"}}"#),
        })
        .unwrap();
    let ended = ListedSession {
        alive: false,
        pid: None,
        ..session(ID, &daemon.repo, AgentState::Stopped)
    };
    daemon.harness.set(vec![ended]);
    let card = only_card(&daemon).await;
    assert_eq!(card.cwd, daemon.worktree);
    assert_eq!(card.repo.unwrap().branch.as_deref(), Some("feat/invoices"));
    assert!(card.finished_work);

    // Once its worktree is gone, the listing's directory is all there is.
    git(
        &daemon.repo,
        &["worktree", "remove", daemon.worktree.to_str().unwrap()],
    );
    let card = only_card(&daemon).await;
    assert_eq!(card.cwd, daemon.repo);
    assert!(!card.finished_work);
}

#[tokio::test]
async fn an_agent_that_acted_again_after_its_stop_is_not_finished() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    hooks(
        &daemon.store,
        ID,
        &[
            ("UserPromptSubmit", 200),
            ("Stop", 300),
            ("UserPromptSubmit", 400),
        ],
    );
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    assert!(!only_card(&daemon).await.finished_work);
}

#[tokio::test]
async fn a_stopped_agent_without_commits_or_with_a_merged_branch_is_not_finished() {
    let daemon = start(true);
    hooks(
        &daemon.store,
        ID,
        &[("UserPromptSubmit", 200), ("Stop", 300)],
    );
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let card = only_card(&daemon).await;
    assert_eq!(card.git.unwrap().ahead, 0);
    assert!(!card.finished_work, "no commits of its own");

    // It commits, the daemon sees it, then the work lands in main.
    commit_in_worktree(&daemon);
    assert!(only_card(&daemon).await.finished_work);
    git(
        &daemon.repo,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge",
            "feat/invoices",
        ],
    );
    let card = only_card(&daemon).await;
    let facts = card.git.unwrap();
    assert!(
        facts.merged,
        "the merge is recognized from the memory of the last reading"
    );
    assert!(!card.finished_work, "nothing left to look at");
}

#[tokio::test]
async fn a_working_agent_is_not_finished_and_a_waiting_one_says_what_it_waits_for() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    hooks(
        &daemon.store,
        ID,
        &[("UserPromptSubmit", 200), ("Stop", 300)],
    );
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Working)]);
    assert!(!only_card(&daemon).await.finished_work);
    daemon.harness.set(vec![session(
        ID,
        &daemon.worktree,
        AgentState::NeedsInput {
            request: InputRequest::Permission { tool: None },
        },
    )]);
    let card = only_card(&daemon).await;
    assert_eq!(card.waiting_for.as_deref(), Some("a permission"));
    assert!(!card.finished_work);
}

#[tokio::test]
async fn a_session_outside_any_repository_still_gets_a_card() {
    let daemon = start(true);
    let elsewhere = tempfile::tempdir().unwrap();
    daemon.harness.set(vec![session(
        ID,
        &elsewhere.path().canonicalize().unwrap(),
        AgentState::Idle,
    )]);
    let card = only_card(&daemon).await;
    assert!(card.repo.is_none() && card.git.is_none() && card.git_error.is_none());
    assert_eq!(card.hooks.events, 0);
}

#[tokio::test]
async fn a_failing_listing_keeps_the_last_agents_and_says_why() {
    let daemon = start(true);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    assert_eq!(view(&daemon).await.agents.len(), 1);
    daemon.harness.fail(true);
    let degraded = view(&daemon).await;
    assert!(degraded.error.is_some(), "{degraded:?}");
    assert_eq!(degraded.agents.len(), 1, "the last reading stays");
    daemon.harness.fail(false);
    let healed = view(&daemon).await;
    assert_eq!(healed.error, None);
    assert_eq!(healed.agents.len(), 1);
    assert!(healed.updated_at.is_some());
}

#[tokio::test]
async fn a_view_that_is_not_configured_says_so() {
    let daemon = start(false);
    let client = Client::connect(&daemon.socket).await.unwrap();
    let error = client
        .call::<ViewAgents>(ViewParams::default())
        .await
        .unwrap_err();
    match error {
        ClientError::Rpc(error) => {
            assert!(error.message.contains("agents view"), "{}", error.message);
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Measured on Claude Code 2.1.330: the subagent that writes the suggested
/// next prompt stops a few seconds after the turn's `Stop`.
#[tokio::test]
async fn a_subagent_that_stops_after_the_stop_does_not_undo_finished_work() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    hooks(
        &daemon.store,
        ID,
        &[
            ("UserPromptSubmit", 200),
            ("PostToolUse", 300),
            ("Stop", 400),
            ("SubagentStop", 404),
        ],
    );
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let card = only_card(&daemon).await;
    assert_eq!(card.hooks.last_event.as_deref(), Some("SubagentStop"));
    assert!(card.finished_work);
}

#[tokio::test]
async fn the_base_is_the_branch_the_agents_branch_was_created_from_not_the_default() {
    let daemon = start(true);
    // `develop` is two commits ahead of main, and the agent's branch is made
    // from it, then adds one commit of its own.
    git(&daemon.repo, &["branch", "develop"]);
    let develop = daemon.repo.parent().unwrap().join("alpha-develop");
    git(
        &daemon.repo,
        &[
            "worktree",
            "add",
            "--quiet",
            develop.to_str().unwrap(),
            "develop",
        ],
    );
    for file in ["one.rs", "two.rs"] {
        std::fs::write(develop.join(file), "x\n").unwrap();
        git(&develop, &["add", file]);
        git(&develop, &["commit", "--quiet", "-m", file]);
    }
    let sub = daemon.repo.parent().unwrap().join("alpha-sub");
    git(
        &daemon.repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feat/sub",
            sub.to_str().unwrap(),
            "develop",
        ],
    );
    std::fs::write(sub.join("sub.rs"), "sub\n").unwrap();
    git(&sub, &["add", "sub.rs"]);
    git(&sub, &["commit", "--quiet", "-m", "Add sub"]);
    daemon
        .harness
        .set(vec![session(ID, &sub, AgentState::Idle)]);
    let card = only_card(&daemon).await;
    let repo = card.repo.unwrap();
    assert_eq!(repo.base.as_deref(), Some("develop"));
    assert_eq!(repo.base_source.as_deref(), Some("reflog"));
    let facts = card.git.unwrap();
    assert_eq!(
        facts.ahead, 1,
        "one commit against develop, not three against main"
    );
    assert_eq!(facts.diff.files, 1);
}

#[tokio::test]
async fn the_configured_base_is_the_base_of_an_observed_session() {
    // Forked from `main`, with `main` checked out: only the configuration
    // says `develop`.
    let daemon = start_configured(true, None, false, Some("develop"));
    git(&daemon.repo, &["branch", "develop"]);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let repo = only_card(&daemon).await.repo.unwrap();
    assert_eq!(repo.base.as_deref(), Some("develop"));
    assert_eq!(repo.base_source.as_deref(), Some("config"));
}

/// The tip of `feat/invoices`, which the agents view remembers.
fn branch_tip(daemon: &Running) -> String {
    git(&daemon.repo, &["rev-parse", "feat/invoices"])
}

fn merge_into_main(daemon: &Running) {
    git(
        &daemon.repo,
        &[
            "merge",
            "--quiet",
            "--no-ff",
            "-m",
            "Merge",
            "feat/invoices",
        ],
    );
}

#[tokio::test]
async fn what_the_view_saw_of_a_branch_survives_a_restart_and_proves_a_later_merge() {
    // A previous run saw the branch with its commit, and wrote it down.
    let daemon = start(true);
    commit_in_worktree(&daemon);
    let tip = branch_tip(&daemon);
    daemon
        .store
        .set_unmerged_tip(
            &daemon.repo.to_string_lossy(),
            "feat/invoices",
            Some(&tip),
            1,
        )
        .unwrap();
    // The daemon was down while the work landed.
    merge_into_main(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(facts.merged, "{facts:?}");
    assert_eq!(facts.merge_source.as_deref(), Some("history"));
    assert_eq!(facts.merged_commit.as_deref(), Some(&tip[..7]));
}

#[tokio::test]
async fn a_branch_made_again_under_a_merged_name_names_no_merged_commit() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    let tip = branch_tip(&daemon);
    daemon
        .store
        .set_unmerged_tip(
            &daemon.repo.to_string_lossy(),
            "feat/invoices",
            Some(&tip),
            1,
        )
        .unwrap();
    merge_into_main(&daemon);
    // Where a new worktree of that name would start.
    git(&daemon.worktree, &["reset", "--quiet", "--hard", "main"]);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert_eq!(facts.merged_commit, None, "{facts:?}");
}

#[tokio::test]
async fn without_that_memory_a_merge_made_in_the_dark_is_not_recognized() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    merge_into_main(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(!facts.merged, "nothing was ever seen of that branch");
    assert_eq!(facts.ahead, 0);
}

#[tokio::test]
async fn each_reading_writes_down_the_tip_it_saw() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    only_card(&daemon).await;
    let repo = daemon.repo.to_string_lossy().into_owned();
    assert_eq!(
        daemon.store.unmerged_tip(&repo, "feat/invoices").unwrap(),
        Some(branch_tip(&daemon))
    );
}

fn forge_ready(answer: Answer) -> (Running, Arc<FakeForge>) {
    let forge = FakeForge::new(true, answer);
    let daemon = start_with(true, Some(Arc::clone(&forge)), true);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    hooks(
        &daemon.store,
        ID,
        &[("UserPromptSubmit", 200), ("Stop", 300)],
    );
    (daemon, forge)
}

#[tokio::test]
async fn a_squash_merge_is_seen_through_the_pull_request_and_the_answer_is_cached() {
    let (daemon, forge) = forge_ready(Answer::Pull(PrState::Merged));
    // The work landed on main as a different commit: a squash.
    std::fs::write(daemon.repo.join("squashed.rs"), "squashed\n").unwrap();
    git(&daemon.repo, &["add", "squashed.rs"]);
    git(
        &daemon.repo,
        &["commit", "--quiet", "-m", "Squash of feat/invoices (#7)"],
    );
    let card = only_card(&daemon).await;
    let facts = card.git.unwrap();
    assert!(facts.merged, "{facts:?}");
    assert_eq!(facts.merge_source.as_deref(), Some("pull-request"));
    assert_eq!(facts.pull_request.unwrap().number, 7);
    assert!(!card.finished_work, "the work is in main");
    assert_eq!(forge.calls_in(&daemon.repo), 1);
    // Merged for good: asked once, never again.
    only_card(&daemon).await;
    only_card(&daemon).await;
    assert_eq!(forge.calls_in(&daemon.repo), 1, "a merged answer is cached");
}

#[tokio::test]
async fn a_pull_request_merged_into_another_base_leaves_the_work_to_merge() {
    let (daemon, _forge) = forge_ready(Answer::MergedInto("develop"));
    let card = only_card(&daemon).await;
    assert!(!card.git.unwrap().merged);
    assert!(card.finished_work, "main does not have it");
}

#[tokio::test]
async fn an_open_pull_request_is_shown_and_does_not_make_the_work_merged() {
    let (daemon, forge) = forge_ready(Answer::Pull(PrState::Open));
    let card = only_card(&daemon).await;
    let facts = card.git.unwrap();
    assert!(!facts.merged);
    assert_eq!(facts.pull_request.unwrap().state, PrState::Open);
    assert_eq!(facts.merge_unknown, None);
    assert!(card.finished_work);
    only_card(&daemon).await;
    assert_eq!(forge.calls_in(&daemon.repo), 1, "cached for a few minutes");
}

#[tokio::test]
async fn a_branch_without_pull_request_is_not_merged_and_not_unknown() {
    let (daemon, _forge) = forge_ready(Answer::NoPullRequest);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(!facts.merged && facts.pull_request.is_none());
    assert_eq!(
        facts.merge_unknown, None,
        "the forge was asked and said none"
    );
}

#[tokio::test]
async fn when_the_forge_cannot_be_asked_the_merge_is_unknown_never_guessed() {
    // No forge client at all.
    let daemon = start_with(true, None, true);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(!facts.merged);
    assert!(
        facts
            .merge_unknown
            .as_deref()
            .unwrap()
            .contains("no forge client"),
        "{facts:?}"
    );

    // gh missing or signed out.
    let forge = FakeForge::new(false, Answer::NoPullRequest);
    let daemon = start_with(true, Some(Arc::clone(&forge)), true);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(
        facts
            .merge_unknown
            .as_deref()
            .unwrap()
            .contains("gh is missing")
    );
    assert_eq!(forge.calls_in(&daemon.repo), 0);

    // No GitHub remote.
    let forge = FakeForge::new(true, Answer::NoPullRequest);
    let daemon = start_with(true, Some(Arc::clone(&forge)), false);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(
        facts
            .merge_unknown
            .as_deref()
            .unwrap()
            .contains("no GitHub remote")
    );
    assert_eq!(forge.calls_in(&daemon.repo), 0);
}

#[tokio::test]
async fn a_forge_that_fails_is_unknown_and_is_not_asked_again_at_once() {
    let (daemon, forge) = forge_ready(Answer::Fails);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(!facts.merged);
    assert!(
        facts
            .merge_unknown
            .as_deref()
            .unwrap()
            .contains("could not be asked"),
        "{facts:?}"
    );
    only_card(&daemon).await;
    assert_eq!(
        forge.calls_in(&daemon.repo),
        1,
        "a failure is cached for a minute"
    );
}

fn costly_readings(daemon: &Running) -> usize {
    daemon.counting.base_of.load(Ordering::SeqCst)
}

fn cheap_readings(daemon: &Running) -> usize {
    daemon.counting.fingerprints.load(Ordering::SeqCst)
}

#[tokio::test]
async fn an_agent_that_did_not_move_costs_one_cheap_reading_not_a_full_one() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let first = only_card(&daemon).await;
    assert_eq!(costly_readings(&daemon), 1);
    for _ in 0..5 {
        let again = only_card(&daemon).await;
        assert_eq!(again.git, first.git, "the cached facts are the same");
        assert_eq!(again.repo, first.repo);
    }
    assert_eq!(
        costly_readings(&daemon),
        1,
        "nothing moved: nothing read again"
    );
    // One cheap reading for each of the six requests (the poller's own first
    // reading may add one if it came after the listing was set).
    assert!(
        (6..=7).contains(&cheap_readings(&daemon)),
        "{}",
        cheap_readings(&daemon)
    );
}

#[tokio::test]
async fn a_commit_or_an_uncommitted_change_makes_the_facts_read_again() {
    let daemon = start(true);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    assert_eq!(only_card(&daemon).await.git.unwrap().ahead, 0);
    assert_eq!(costly_readings(&daemon), 1);

    commit_in_worktree(&daemon);
    let after_commit = only_card(&daemon).await.git.unwrap();
    assert_eq!(after_commit.ahead, 1, "the new commit is seen at once");
    assert_eq!(costly_readings(&daemon), 2);

    std::fs::write(daemon.worktree.join("notes.txt"), "not added\n").unwrap();
    let dirty = only_card(&daemon).await.git.unwrap();
    assert!(dirty.dirty, "an untracked file is seen at once");
    assert_eq!(costly_readings(&daemon), 3);

    std::fs::remove_file(daemon.worktree.join("notes.txt")).unwrap();
    assert!(!only_card(&daemon).await.git.unwrap().dirty);
    assert_eq!(costly_readings(&daemon), 4);
}

#[tokio::test]
async fn a_session_outside_any_repository_starts_no_git_command() {
    let daemon = start(true);
    let elsewhere = tempfile::tempdir().unwrap();
    daemon.harness.set(vec![session(
        ID,
        &elsewhere.path().canonicalize().unwrap(),
        AgentState::Idle,
    )]);
    let card = only_card(&daemon).await;
    assert!(card.repo.is_none() && card.git.is_none() && card.git_error.is_none());
    assert_eq!(cheap_readings(&daemon), 0, "not even the cheap one");
    assert_eq!(costly_readings(&daemon), 0);
}

#[tokio::test]
async fn a_session_in_a_subdirectory_of_a_repository_gets_its_facts() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    let deep = daemon.worktree.join("deep/er");
    std::fs::create_dir_all(&deep).unwrap();
    daemon
        .harness
        .set(vec![session(ID, &deep, AgentState::Idle)]);
    let card = only_card(&daemon).await;
    assert_eq!(card.repo.unwrap().branch.as_deref(), Some("feat/invoices"));
    assert_eq!(card.git.unwrap().ahead, 1);
}

#[tokio::test]
async fn a_base_that_moves_is_seen_at_once_though_the_worktree_did_not_move() {
    let daemon = start(true);
    commit_in_worktree(&daemon);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    assert_eq!(only_card(&daemon).await.git.unwrap().behind, 0);
    assert_eq!(costly_readings(&daemon), 1);
    // Someone commits on main, in the main checkout: the agent's worktree,
    // index and branch are untouched.
    std::fs::write(daemon.repo.join("theirs.rs"), "theirs\n").unwrap();
    git(&daemon.repo, &["add", "theirs.rs"]);
    git(&daemon.repo, &["commit", "--quiet", "-m", "Add theirs"]);
    assert_eq!(only_card(&daemon).await.git.unwrap().behind, 1);
    assert_eq!(costly_readings(&daemon), 2);
}

#[tokio::test]
async fn an_ignored_project_has_no_card_in_its_worktrees_either_until_it_is_restored() {
    use volee_proto::act::{IgnoreProject, ProjectRef, ProjectsIgnore, ProjectsRestore};
    let daemon = start(true);
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    assert_eq!(view(&daemon).await.agents.len(), 1);
    // The person ignores the project from its linked worktree: its main
    // checkout is what is ignored.
    let client = Client::connect(&daemon.socket).await.unwrap();
    let done = client
        .call::<ProjectsIgnore>(IgnoreProject {
            path: daemon.worktree.clone(),
            reason: None,
        })
        .await
        .unwrap();
    assert!(done.ok, "{}", done.message);
    assert_eq!(view(&daemon).await.agents.len(), 0);
    let done = client
        .call::<ProjectsRestore>(ProjectRef {
            path: daemon.repo.canonicalize().unwrap(),
        })
        .await
        .unwrap();
    assert!(done.ok, "{}", done.message);
    assert_eq!(view(&daemon).await.agents.len(), 1);
}

/// The session, ended, still listed where it worked.
fn ended(daemon: &Running) -> ListedSession {
    ListedSession {
        alive: false,
        pid: None,
        ..session(ID, &daemon.worktree, AgentState::Stopped)
    }
}

/// Commits `text` as `file` in the main checkout, and returns the commit.
fn commit_in_repo(daemon: &Running, file: &str, text: &str) -> String {
    std::fs::write(daemon.repo.join(file), text).unwrap();
    git(&daemon.repo, &["add", file]);
    git(&daemon.repo, &["commit", "--quiet", "-m", file]);
    git(&daemon.repo, &["rev-parse", "HEAD"])
}

/// An ended worker of two commits, and a `release` branch that took it in as
/// `take` does, squashed into `main` on the forge as pull request 13. `main`
/// then changed the same file, so that its files alone prove nothing.
fn released(take: impl Fn(&Running)) -> (Running, Arc<FakeForge>) {
    let (daemon, forge) = forge_ready(Answer::NoPullRequest);
    std::fs::write(daemon.worktree.join("taxes.rs"), "pub fn taxes() {}\n").unwrap();
    git(&daemon.worktree, &["add", "taxes.rs"]);
    git(&daemon.worktree, &["commit", "--quiet", "-m", "Add taxes"]);
    git(&daemon.repo, &["switch", "--quiet", "-c", "release"]);
    commit_in_repo(&daemon, "version", "2\n");
    take(&daemon);
    let head = git(&daemon.repo, &["rev-parse", "HEAD"]);
    git(&daemon.repo, &["switch", "--quiet", "main"]);
    git(&daemon.repo, &["merge", "--quiet", "--squash", "release"]);
    let merge_commit = commit_in_repo(&daemon, "changelog", "2\n");
    commit_in_repo(&daemon, "invoices.rs", "pub fn grand_total() {}\n");
    git(
        &daemon.repo,
        &["update-ref", "refs/remotes/origin/main", "main"],
    );
    *forge.merged.lock().unwrap() = Some(vec![MergedPullRequest {
        number: 13,
        state: PrState::Merged,
        head,
        base: "main".into(),
        merge_commit,
    }]);
    daemon.harness.set(vec![ended(&daemon)]);
    (daemon, forge)
}

/// The card once a proof was found: it is looked for beside the readings.
async fn landed_card(daemon: &Running) -> AgentCard {
    for _ in 0..common::TRIES {
        let card = only_card(daemon).await;
        if card.git.as_ref().is_some_and(|git| git.merged) {
            return card;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no proof was found");
}

/// The card once the search for a proof had the time to end.
async fn unproven_card(daemon: &Running, forge: &FakeForge) -> AgentCard {
    for _ in 0..common::TRIES {
        only_card(daemon).await;
        // The last thing asked before the pull requests are compared.
        if forge.asked_merged.load(Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(forge.asked_merged.load(Ordering::SeqCst) > 0);
    tokio::time::sleep(Duration::from_secs(1)).await;
    only_card(daemon).await
}

/// The card once a search that must not start would have found its proof.
async fn settled_card(daemon: &Running) -> AgentCard {
    only_card(daemon).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    only_card(daemon).await
}

fn pick(daemon: &Running, commit: &str) {
    git(&daemon.repo, &["cherry-pick", commit]);
}

fn pick_both(daemon: &Running) {
    pick(daemon, "feat/invoices~1");
    pick(daemon, "feat/invoices");
}

/// Seen on the person's machine: a dozen workers of released missions stayed
/// "finished" for weeks, since their commits went in through a release branch.
#[tokio::test]
async fn an_ended_agent_whose_commits_were_released_by_another_branch_is_not_to_read() {
    let merge = |daemon: &Running| {
        git(
            &daemon.repo,
            &[
                "merge",
                "--quiet",
                "--no-ff",
                "-m",
                "Take it",
                "feat/invoices",
            ],
        );
    };
    for take in [&pick_both as &dyn Fn(&Running), &merge] {
        let (daemon, _forge) = released(take);
        let tip = branch_tip(&daemon);
        let card = landed_card(&daemon).await;
        let facts = card.git.unwrap();
        assert_eq!(facts.merged_commit.as_deref(), Some(&tip[..7]));
        assert_eq!(facts.merge_source.as_deref(), Some("proof"));
        assert!(!card.finished_work);
    }
}

#[tokio::test]
async fn an_ended_agent_keeps_its_work_to_read_unless_all_of_it_is_released() {
    let nothing = |_: &Running| {};
    let one = |daemon: &Running| pick(daemon, "feat/invoices~1");
    let taken_back = |daemon: &Running| {
        pick_both(daemon);
        git(&daemon.repo, &["revert", "--no-edit", "HEAD"]);
    };
    for take in [&nothing as &dyn Fn(&Running), &one, &taken_back] {
        let (daemon, forge) = released(take);
        let card = unproven_card(&daemon, &forge).await;
        assert!(card.finished_work, "{card:?}");
        assert!(!card.git.unwrap().merged);
    }
}

#[tokio::test]
async fn an_ended_agent_with_uncommitted_changes_stays_to_read() {
    let (daemon, _forge) = released(pick_both);
    std::fs::write(daemon.worktree.join("draft.rs"), "// not said\n").unwrap();
    assert!(settled_card(&daemon).await.finished_work);
}

#[tokio::test]
async fn an_unknown_release_leaves_the_work_to_read() {
    // The forge fails.
    let (daemon, forge) = released(pick_both);
    *forge.merged.lock().unwrap() = None;
    assert!(unproven_card(&daemon, &forge).await.finished_work);

    // The base is a guess: nothing says what the branch was made from.
    let (daemon, _forge) = released(pick_both);
    std::fs::remove_file(daemon.repo.join(".git/logs/refs/heads/feat/invoices")).unwrap();
    git(&daemon.repo, &["switch", "--quiet", "--detach"]);
    let card = settled_card(&daemon).await;
    let source = card.repo.as_ref().unwrap().base_source.as_deref();
    assert_eq!(source, Some("guess"), "{card:?}");
    assert!(card.finished_work);
}

/// It would come back to read, and ring, each time the network is away.
#[tokio::test]
async fn a_proof_outlives_the_forge_and_a_base_that_goes_on_but_not_a_new_commit() {
    let (daemon, forge) = released(pick_both);
    assert!(!landed_card(&daemon).await.finished_work);
    *forge.merged.lock().unwrap() = None;
    // The base goes on, and even undoes it: it landed all the same.
    commit_in_repo(&daemon, "taxes.rs", "// none\n");
    git(
        &daemon.repo,
        &["update-ref", "refs/remotes/origin/main", "main"],
    );
    assert!(!only_card(&daemon).await.finished_work);

    std::fs::write(daemon.worktree.join("more.rs"), "pub fn more() {}\n").unwrap();
    git(&daemon.worktree, &["add", "more.rs"]);
    git(&daemon.worktree, &["commit", "--quiet", "-m", "Add more"]);
    let card = only_card(&daemon).await;
    assert!(card.finished_work, "{card:?}");
}

/// A base written again without the work no longer has it.
#[tokio::test]
async fn a_proof_does_not_outlive_a_base_that_goes_back() {
    let (daemon, forge) = forge_ready(Answer::NoPullRequest);
    git(
        &daemon.repo,
        &["update-ref", "refs/remotes/origin/main", "main"],
    );
    daemon.harness.set(vec![ended(&daemon)]);
    merge_into_main(&daemon);
    assert!(!landed_card(&daemon).await.finished_work);
    *forge.merged.lock().unwrap() = None;
    git(&daemon.repo, &["update-ref", "refs/heads/main", "main~1"]);
    let card = only_card(&daemon).await;
    assert!(card.finished_work, "{card:?}");
}

/// Its branch is the main checkout's there, and the commits somebody else's.
#[tokio::test]
async fn an_ended_agent_whose_worktree_is_gone_takes_no_work_of_the_main_checkout() {
    let daemon = start(true);
    git(&daemon.repo, &["switch", "--quiet", "-c", "draft"]);
    commit_in_repo(&daemon, "draft.rs", "pub fn draft() {}\n");
    let gone = daemon.repo.join(".claude/worktrees/billing/src");
    for (name, at) in [("UserPromptSubmit", 200), ("Stop", 300)] {
        daemon
            .store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: name.to_owned(),
                session_id: Some(ID.to_owned()),
                cwd: Some(gone.to_string_lossy().into_owned()),
                payload: format!(r#"{{"hook_event_name":"{name}","session_id":"{ID}"}}"#),
            })
            .unwrap();
    }
    let ended = ListedSession {
        alive: false,
        pid: None,
        ..session(ID, &daemon.repo, AgentState::Stopped)
    };
    daemon.harness.set(vec![ended]);
    let card = only_card(&daemon).await;
    assert!(!card.finished_work && card.git.is_none(), "{card:?}");
    let repo = card.repo.unwrap();
    assert_eq!((repo.name.as_str(), repo.branch), ("alpha", None));

    // Only a directory inside its worktree is gone: its work is still there.
    let worktree = daemon.repo.join(".claude/worktrees/billing");
    git(
        &daemon.repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "worktree-billing",
            worktree.to_str().unwrap(),
            "main",
        ],
    );
    std::fs::write(worktree.join("billing.rs"), "pub fn bill() {}\n").unwrap();
    git(&worktree, &["add", "billing.rs"]);
    git(&worktree, &["commit", "--quiet", "-m", "Add billing"]);
    let card = only_card(&daemon).await;
    assert!(card.finished_work, "{card:?}");
    assert_eq!(card.cwd, worktree);
}

/// An ended agent whose branch was made from `old-release`, and a pull request
/// that ends at `head` of its worktree, squashed into the default branch.
fn released_alone(head: impl Fn(&Running) -> String) -> Running {
    let forge = FakeForge::new(true, Answer::NoPullRequest);
    let daemon = start_configured(true, Some(Arc::clone(&forge)), true, Some("old-release"));
    git(&daemon.repo, &["branch", "old-release"]);
    commit_in_worktree(&daemon);
    let events = [("UserPromptSubmit", 200), ("Stop", 300)];
    hooks(&daemon.store, ID, &events);
    let head = head(&daemon);
    commit_in_repo(&daemon, "other", "x\n");
    git(&daemon.repo, &["merge", "--quiet", "--squash", &head]);
    let merge_commit = commit_in_repo(&daemon, "changelog", "2\n");
    git(
        &daemon.repo,
        &["update-ref", "refs/remotes/origin/main", "main"],
    );
    git(
        &daemon.repo,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/main",
        ],
    );
    *forge.merged.lock().unwrap() = Some(vec![MergedPullRequest {
        number: 13,
        state: PrState::Merged,
        head,
        base: "main".into(),
        merge_commit,
    }]);
    daemon.harness.set(vec![ended(&daemon)]);
    daemon
}

fn commit_more(daemon: &Running) {
    std::fs::write(daemon.worktree.join("more.rs"), "pub fn more() {}\n").unwrap();
    git(&daemon.worktree, &["add", "more.rs"]);
    git(&daemon.worktree, &["commit", "--quiet", "-m", "Add more"]);
}

/// Seen on the person's machine: a branch made from an old release branch, and
/// merged into main by a pull request of its own.
#[tokio::test]
async fn work_released_by_its_own_pull_request_is_not_to_read_whatever_its_base() {
    let daemon = released_alone(branch_tip);
    let card = landed_card(&daemon).await;
    assert_eq!(card.repo.unwrap().base.as_deref(), Some("old-release"));
    assert_eq!(card.git.unwrap().merged_into.as_deref(), Some("main"));
    assert!(!card.finished_work);
    // One more commit: that one was not released.
    commit_more(&daemon);
    assert!(settled_card(&daemon).await.finished_work);

    // A pull request that went on after these commits released them too, though
    // their base does not have them.
    let daemon = released_alone(|daemon| {
        git(&daemon.worktree, &["switch", "--quiet", "-c", "further"]);
        commit_more(daemon);
        let head = git(&daemon.worktree, &["rev-parse", "HEAD"]);
        git(&daemon.worktree, &["switch", "--quiet", "feat/invoices"]);
        head
    });
    let card = landed_card(&daemon).await;
    assert_eq!(card.git.unwrap().merged_into.as_deref(), Some("main"));
    assert!(!card.finished_work);
}

/// The sessions are listed before git is read, which can take seconds, and the
/// first listing may fail: what finished before the daemon started is not news
/// when it is read at last.
#[tokio::test]
async fn work_finished_before_the_daemon_started_does_not_ring_once_git_is_read() {
    for fails in [false, true] {
        let daemon = start(true);
        commit_in_worktree(&daemon);
        let events = [("UserPromptSubmit", 200), ("Stop", 300)];
        hooks(&daemon.store, ID, &events);
        let old = session(ID, &daemon.worktree, AgentState::Idle);
        daemon.harness.set(vec![old.clone()]);
        daemon.harness.fail(fails);
        let mut client = Client::connect(&daemon.socket).await.unwrap();
        let mut updates = client.take_notifications().unwrap();
        // What is there already is in the answer: only a change comes after it.
        let mut snapshot = client.call::<UiSubscribe>(Empty {}).await.unwrap();
        daemon.harness.fail(false);
        view(&daemon).await;
        let mut finished = async |id: &str| {
            let done = |a: &volee_proto::ui::UiAgent| a.session_id == id && a.finished;
            while !snapshot.agents.iter().any(done) {
                let update = updates.recv().await.unwrap();
                snapshot = serde_json::from_value(update.params).unwrap();
            }
        };
        finished(ID).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(daemon.rung.load(Ordering::SeqCst), 0, "fails: {fails}");
        // One that finishes now rings.
        let new = "22222222-2222-4333-8444-555555555555";
        // Listed before git is read for it, it rings for what it did since the daemon
        // started: its hooks say now, not in 1970.
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let at = i64::try_from(since.unwrap().as_millis()).unwrap();
        let events = [("UserPromptSubmit", at), ("Stop", at + 1)];
        hooks(&daemon.store, new, &events);
        let new_one = session(new, &daemon.worktree, AgentState::Idle);
        daemon.harness.set(vec![old, new_one]);
        view(&daemon).await;
        finished(new).await;
        for _ in 0..common::TRIES {
            if daemon.rung.load(Ordering::SeqCst) > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(daemon.rung.load(Ordering::SeqCst), 1, "fails: {fails}");
    }
}

/// The hooks of a session follow its `cd`: one of the main checkout that ended
/// in a worktree, tidied since, still left its commits in the main checkout.
#[tokio::test]
async fn a_session_of_the_main_checkout_keeps_its_work_when_a_worktree_it_visited_is_gone() {
    let daemon = start(true);
    git(&daemon.repo, &["switch", "--quiet", "-c", "draft"]);
    commit_in_repo(&daemon, "draft.rs", "pub fn draft() {}\n");
    let gone = daemon.repo.join(".claude/worktrees/billing");
    for (event, at, cwd) in [
        ("UserPromptSubmit", 200, &daemon.repo),
        ("PostToolUse", 250, &gone),
        ("Stop", 300, &gone),
    ] {
        daemon
            .store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: event.to_owned(),
                session_id: Some(ID.to_owned()),
                cwd: Some(cwd.to_string_lossy().into_owned()),
                payload: format!(r#"{{"hook_event_name":"{event}","session_id":"{ID}"}}"#),
            })
            .unwrap();
    }
    daemon.harness.set(vec![ListedSession {
        alive: false,
        pid: None,
        ..session(ID, &daemon.repo, AgentState::Stopped)
    }]);
    let card = only_card(&daemon).await;
    assert!(card.finished_work, "{card:?}");
    assert_eq!(card.repo.unwrap().branch.as_deref(), Some("draft"));
}

/// It is judged against the branch it landed in, which is not its base there.
#[tokio::test]
async fn work_released_into_the_default_branch_comes_back_when_that_branch_is_written_again() {
    let daemon = released_alone(branch_tip);
    assert!(!landed_card(&daemon).await.finished_work);
    // Kept for the next daemon, with the branch it landed in.
    let state = Paths::rooted(daemon.repo.parent().unwrap().join("volee")).state_dir;
    let mut kept = String::new();
    for _ in 0..common::TRIES {
        // Written just after the proof is known.
        kept = std::fs::read_to_string(state.join("landed.json")).unwrap_or_default();
        if !kept.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(kept.contains(r#""into": "main""#), "{kept}");
    git(
        &daemon.repo,
        &["update-ref", "refs/remotes/origin/main", "main~2"],
    );
    git(&daemon.repo, &["update-ref", "refs/heads/main", "main~2"]);
    assert!(settled_card(&daemon).await.finished_work);
}

/// What the forge said once is stored: no need of a `gh` that works now.
#[tokio::test]
async fn a_stored_merge_is_known_while_the_forge_client_does_not_answer() {
    let forge = FakeForge::new(false, Answer::Fails);
    let daemon = start_with(true, Some(Arc::clone(&forge)), true);
    commit_in_worktree(&daemon);
    let merged = volee_store::CachedPullRequest {
        state: "merged".to_owned(),
        number: Some(7),
        url: Some("https://github.com/acme/alpha/pull/7".to_owned()),
        checked_at: 1,
    };
    let (repo, tip) = (daemon.repo.to_string_lossy(), branch_tip(&daemon));
    daemon
        .store
        .cache_pull_request(&repo, "feat/invoices", &tip, &merged)
        .unwrap();
    daemon
        .harness
        .set(vec![session(ID, &daemon.worktree, AgentState::Idle)]);
    let facts = only_card(&daemon).await.git.unwrap();
    assert!(facts.merged, "{facts:?}");
    assert_eq!(facts.merge_source.as_deref(), Some("pull-request"));
}

/// A session that starts again and asks something while the listing is read is not the
/// one it says ended: the listing is as old as the moment it was asked for (ADR 0065).
#[tokio::test]
async fn a_reading_is_as_old_as_the_moment_its_listing_was_asked_for() {
    let daemon = start(true);
    daemon.harness.hold_listings(Duration::from_millis(400));
    let read = view(&daemon).await.updated_at.unwrap().as_millis();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let age = i64::try_from(now.as_millis()).unwrap() - read;
    assert!(age >= 400, "{age} ms");
}
