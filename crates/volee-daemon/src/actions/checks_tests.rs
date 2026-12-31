//! What the checks of a pull request let a rule do, from the listing of the agents to
//! the Journal: a real repository, real rules, and a forge that says what it is told.

use std::sync::atomic::AtomicUsize;

use volee_core::delivery::{ChecksState, PrState, PullRequest};
use volee_core::harness::{HarnessKind, SessionKey};
use volee_core::reconcile::{ListedSession, Listing};
use volee_git::{BranchHead, ForgeStatus, GitCli, GitError, MergedPullRequest};
use volee_harness::{Capabilities, Harness, HarnessError, Version};
use volee_store::NewHookEvent;

use super::*;

const ID: &str = "11111111-2222-4333-8444-555555555555";

/// At least a minute, for a loaded machine: a test that passes never waits longer
/// than it has to.
const OTHER: &str = "66666666-7777-4888-8999-000000000000";

const TRIES: usize = 2400;

#[derive(Debug)]
struct Lists(Vec<(&'static str, PathBuf)>);

impl Harness for Lists {
    fn kind(&self) -> HarnessKind {
        HarnessKind::ClaudeCode
    }

    fn capabilities(&self) -> Result<Capabilities, HarnessError> {
        Ok(Capabilities {
            version: Version::new(2, 1, 330),
        })
    }

    fn list(&self) -> Result<Listing, HarnessError> {
        Ok(Listing {
            harness: HarnessKind::ClaudeCode,
            sessions: (self.0.iter())
                .map(|(id, at)| ListedSession {
                    alive: true,
                    pid: Some(1),
                    ..ListedSession::new(SessionKey::claude(*id), at, AgentState::Done)
                })
                .collect(),
            complete: true,
        })
    }
}

/// One pull request, at whatever tip is asked about.
struct Says {
    checks: Mutex<ChecksState>,
    state: Mutex<PrState>,
    asked: AtomicUsize,
    merges: AtomicUsize,
}

impl Says {
    fn new(checks: ChecksState) -> Self {
        Self {
            checks: Mutex::new(checks),
            state: Mutex::new(PrState::Open),
            asked: AtomicUsize::new(0),
            merges: AtomicUsize::new(0),
        }
    }

    fn now(&self, checks: ChecksState) {
        *self.checks.lock().unwrap() = checks;
    }

    fn merges(&self) -> usize {
        self.merges.load(Ordering::SeqCst)
    }
}

impl Forge for Says {
    fn status(&self) -> ForgeStatus {
        ForgeStatus {
            program: "fake".into(),
            available: true,
            version: None,
            detail: None,
        }
    }

    fn pull_request(
        &self,
        _: &Path,
        head: &BranchHead<'_>,
    ) -> Result<Option<PullRequest>, GitError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Some(PullRequest {
            number: 7,
            url: "https://github.com/acme/alpha/pull/7".into(),
            state: *self.state.lock().unwrap(),
            checks: *self.checks.lock().unwrap(),
            head: Some(head.tip.to_owned()),
            base: Some("main".into()),
        }))
    }

    fn merged(&self, _: &Path) -> Result<Vec<MergedPullRequest>, GitError> {
        Ok(Vec::new())
    }

    fn merge(
        &self,
        _: &Path,
        _: &PullRequest,
        _: Option<MergeMethod>,
    ) -> Result<MergeMethod, GitError> {
        self.merges.fetch_add(1, Ordering::SeqCst);
        *self.state.lock().unwrap() = PrState::Merged;
        Ok(MergeMethod::Merge)
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository on a forge, and a worktree of it with one commit on `feat`.
fn finished() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("alpha");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("a.txt"), "one\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    let origin = "git@github.com:acme/alpha.git";
    git(&repo, &["remote", "add", "origin", origin]);
    let tree = root.join("alpha-feat");
    let at = tree.to_str().unwrap();
    git(&repo, &["worktree", "add", "-q", "-b", "feat", at]);
    std::fs::write(tree.join("b.txt"), "two\n").unwrap();
    git(&tree, &["add", "."]);
    git(&tree, &["commit", "-q", "-m", "feat: add b"]);
    (dir, repo, tree)
}

/// Another repository, `beta`, beside the one of [`finished`], and its finished work.
fn finished_beside(root: &Path) -> PathBuf {
    let beta = root.join("beta");
    std::fs::create_dir_all(&beta).unwrap();
    git(&beta, &["init", "-q", "-b", "main"]);
    git(&beta, &["commit", "-q", "--allow-empty", "-m", "init"]);
    let tree = root.join("beta-feat");
    let at = tree.to_str().unwrap();
    git(&beta, &["worktree", "add", "-q", "-b", "feat", at]);
    std::fs::write(tree.join("c.txt"), "three\n").unwrap();
    git(&tree, &["add", "."]);
    git(&tree, &["commit", "-q", "-m", "feat: add c"]);
    tree
}

/// A finished work on `feat`, in a repository whose rules merge everything, and
/// what merges by the rules running as in the daemon.
struct Running {
    actions: Arc<Actions>,
    forge: Arc<Says>,
    stop: watch::Sender<bool>,
    _dir: tempfile::TempDir,
}

impl Running {
    fn start(checks: ChecksState) -> Self {
        Self::with(checks, Duration::from_millis(100), false, true)
    }

    /// With `another` repository whose work is finished, which no rule merges, with
    /// `look_again` as the time a merge waits for its checks, and with no rule at all
    /// unless `written`.
    fn with(checks: ChecksState, look_again: Duration, another: bool, written: bool) -> Self {
        let (dir, repo, tree) = finished();
        let root = dir.path().canonicalize().unwrap();
        let mut listed = vec![(ID, tree)];
        if another {
            listed.push((OTHER, finished_beside(&root)));
        }
        let config = root.join("config");
        std::fs::create_dir_all(&config).unwrap();
        let rules = format!(
            "return {{ auto_merge_repos = {{ '{}' }}, auto_merge = true }}",
            repo.display()
        );
        if written {
            std::fs::write(config.join("rules.lua"), rules).unwrap();
        }
        let database = root.join("volee.db");
        let store = Store::open(&database).unwrap();
        for (id, _) in &listed {
            for (name, at) in [("UserPromptSubmit", 200), ("Stop", 300)] {
                let event = NewHookEvent {
                    received_at: at,
                    event: name.to_owned(),
                    session_id: Some((*id).to_owned()),
                    cwd: None,
                    payload: format!(r#"{{"hook_event_name":"{name}","session_id":"{id}"}}"#),
                };
                store.append_hook_event(&event).unwrap();
            }
        }
        let mut settings = volee_config::Config::default();
        settings.review.enabled = false;
        settings.repos.insert(
            "alpha".to_owned(),
            volee_config::Repo {
                path: repo,
                base: Some("main".to_owned()),
                merge: None,
                versions: None,
                check: None,
            },
        );
        if another {
            settings.repos.insert(
                "beta".to_owned(),
                volee_config::Repo {
                    path: root.join("beta"),
                    base: Some("main".to_owned()),
                    merge: None,
                    versions: None,
                    check: None,
                },
            );
        }
        let forge = Arc::new(Says::new(checks));
        let client = GitCli::new()
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        let client: Arc<dyn Git> = Arc::new(client);
        let rules = crate::rules::RulesService::new(config);
        let agents = Arc::new(Agents::new(
            Arc::new(Lists(listed)),
            Some(Arc::clone(&client)),
            // Only a merge asks this forge: the count is that of the looks.
            None,
            &database,
            Some(Arc::clone(&rules)),
            settings,
            Arc::new(crate::ignored::Ignored::load(root.join("ignored"))),
        ));
        let parts = Parts {
            git: Some(client),
            forge: Some(Arc::clone(&forge) as _),
            methods: Vec::new(),
            resumer: Arc::new(tests::Nobody),
            timing: fix::Timing::default(),
            assessments: Arc::new(Assessments::open(rules, &database).unwrap()),
            agents: Arc::clone(&agents),
            projects: None,
        };
        let mut actions = Actions::open(parts, &database).unwrap();
        actions.look_again = look_again;
        let actions = Arc::new(actions);
        let (stop, stopping) = watch::channel(false);
        let every = Duration::from_millis(50);
        tokio::spawn(crate::agents_view::poll(
            Arc::clone(&agents),
            every,
            stopping.clone(),
        ));
        tokio::spawn(watch_auto_merge(Arc::clone(&actions), agents, stopping));
        Self {
            actions,
            forge,
            stop,
            _dir: dir,
        }
    }

    async fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
        for _ in 0..TRIES {
            if done(self) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{what}: {:?}", self.actions.journal(10));
    }

    /// Proves that the rules are asked about finished work no more once nothing changes,
    /// but for what was asked before: each time asks git.
    async fn rests(&self) {
        let looks = || self.actions.looks.load(Ordering::SeqCst);
        let before = looks();
        tokio::time::sleep(Duration::from_secs(3)).await;
        let more = looks() - before;
        assert!(more <= 4, "asked {more} times while nothing changed");
    }

    /// The first line of the Journal, once there is one.
    async fn said(&self) -> JournalEntry {
        self.until("nothing in the Journal", |now| {
            !now.actions.journal(1).is_empty()
        })
        .await;
        self.actions.journal(1).remove(0)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

const EVERY: [ChecksState; 7] = [
    ChecksState::PassingOnce,
    ChecksState::Passing,
    ChecksState::None,
    ChecksState::Failing,
    ChecksState::Pending,
    ChecksState::Unknown,
    ChecksState::Unread,
];

/// What a merge says of each state of the checks, for a lead or a rule when
/// `checks_passed`, else for the person.
fn merges(checks: ChecksState, checks_passed: bool) -> Result<(), merge::NotMerged> {
    let (_dir, repo, tree) = finished();
    let target = Target {
        repo_name: "alpha".into(),
        repo_root: repo,
        cwd: tree,
        branch: "feat".into(),
        base: "main".into(),
        guessed: false,
    };
    let forge = Says::new(checks);
    let git = GitCli::new();
    let tip = target.tip().unwrap();
    for dry_run in [true, false] {
        let ask = merge::Ask {
            checks_passed,
            dry_run,
            ..merge::Ask::default()
        };
        let said = merge::merge(&git, Some(&forge), None, &target, &tip, ask);
        let count = usize::from(said.is_ok() && !dry_run);
        assert_eq!(forge.merges(), count, "{checks:?}: {said:?}");
        said?;
    }
    Ok(())
}

#[test]
fn the_person_merges_whatever_the_checks_say() {
    for checks in EVERY {
        assert_eq!(merges(checks, false), Ok(()), "{checks:?}");
    }
}

#[test]
fn a_lead_merges_only_with_checks_that_pass_or_that_do_not_exist() {
    use merge::NotMerged::{Refused, Waits};
    for checks in EVERY {
        let said = merges(checks, true);
        let as_expected = match (checks, &said) {
            (ChecksState::Passing | ChecksState::PassingOnce | ChecksState::None, Ok(())) => true,
            (ChecksState::Failing, Err(Refused(why))) => why.contains("#7 fail"),
            (ChecksState::Unread, Err(Refused(why))) => why.contains("could not be read"),
            (ChecksState::Pending, Err(Waits(why))) => why.contains("still run"),
            (ChecksState::Unknown, Err(Waits(why))) => why.contains("not known yet"),
            _ => false,
        };
        assert!(as_expected, "{checks:?}: {said:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_merges_at_once_with_checks_that_pass_or_that_do_not_exist() {
    for checks in [ChecksState::Passing, ChecksState::None] {
        let daemon = Running::start(checks);
        let line = daemon.said().await;
        assert!(line.ok && line.automatic, "{checks:?}: {line:?}");
        assert_eq!(daemon.forge.merges(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_refuses_checks_that_fail_or_were_not_read_and_says_it_once() {
    for (checks, why) in [
        (ChecksState::Failing, "#7 fail"),
        (ChecksState::Unread, "could not be read"),
    ] {
        let daemon = Running::start(checks);
        let line = daemon.said().await;
        assert!(!line.ok && line.automatic, "{line:?}");
        assert!(line.message.contains(why), "{line:?}");
        // The one try of this tip: checks that pass later are the person's to judge.
        daemon.forge.now(ChecksState::Passing);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(daemon.forge.merges(), 0);
        assert_eq!(daemon.actions.journal(10).len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_waits_for_the_checks_without_a_word_then_merges_once() {
    for checks in [ChecksState::Pending, ChecksState::Unknown] {
        let daemon = Running::start(checks);
        // Nothing else moves: only the wait makes it look again.
        daemon
            .until("did not look again", |now| {
                now.forge.asked.load(Ordering::SeqCst) >= 4
            })
            .await;
        assert_eq!(daemon.forge.merges(), 0, "{checks:?}");
        let said = daemon.actions.journal(10);
        assert!(said.is_empty(), "{checks:?}: {said:?}");
        daemon.forge.now(ChecksState::Passing);
        let line = daemon.said().await;
        assert!(line.ok && line.automatic, "{checks:?}: {line:?}");
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(daemon.forge.merges(), 1, "{checks:?}");
        assert_eq!(daemon.actions.journal(10).len(), 1, "{checks:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_says_once_that_it_reads_passing_checks_again_then_merges() {
    let daemon = Running::start(ChecksState::PassingOnce);
    daemon
        .until("did not look again", |now| {
            now.forge.asked.load(Ordering::SeqCst) >= 4
        })
        .await;
    assert_eq!(daemon.forge.merges(), 0);
    let said = daemon.actions.journal(10);
    assert_eq!(said.len(), 1, "one line, however often it looks: {said:?}");
    assert_eq!(said[0].kind, "wait");
    assert!(said[0].ok && said[0].automatic, "{said:?}");
    assert!(
        said[0].message.contains("once more in a minute"),
        "{said:?}"
    );
    // That line is not the one try.
    daemon.forge.now(ChecksState::Passing);
    daemon
        .until("did not merge", |now| now.forge.merges() == 1)
        .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(daemon.forge.merges(), 1);
    let kinds: Vec<_> = daemon
        .actions
        .journal(10)
        .into_iter()
        .map(|l| l.kind)
        .collect();
    assert_eq!(kinds, ["merge", "wait"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rule_that_waited_refuses_checks_that_end_up_failing() {
    // Those that ran, or one that was not listed when the others passed.
    for checks in [ChecksState::Pending, ChecksState::PassingOnce] {
        let daemon = Running::start(checks);
        daemon
            .until("never looked", |now| {
                now.forge.asked.load(Ordering::SeqCst) > 0
            })
            .await;
        daemon.forge.now(ChecksState::Failing);
        // Checks that passed once left a line of their own before.
        daemon
            .until("did not say it", |now| {
                now.actions
                    .journal(1)
                    .iter()
                    .any(|line| line.kind == "merge")
            })
            .await;
        let line = daemon.said().await;
        assert!(!line.ok && line.message.contains("#7 fail"), "{line:?}");
        assert_eq!(daemon.forge.merges(), 0);
    }
}

/// The agents change all the time: that is no reason to ask the forge each time.
#[tokio::test(flavor = "multi_thread")]
async fn a_merge_that_waits_is_not_looked_at_before_its_time() {
    let mut daemon = Running::start(ChecksState::Pending);
    daemon
        .until("never looked", |now| {
            now.forge.asked.load(Ordering::SeqCst) > 0
        })
        .await;
    let _ = daemon.stop.send(true);
    for _ in 0..TRIES {
        if Arc::get_mut(&mut daemon.actions).is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let actions = Arc::get_mut(&mut daemon.actions).expect("nobody else has it");
    actions.look_again = LOOK_AGAIN;
    let cards = actions.agents.peek().unwrap().agents;
    let (_keep, going) = watch::channel(false);
    let actions = Arc::clone(&daemon.actions);
    let handle = tokio::runtime::Handle::current();
    let before = daemon.forge.asked.load(Ordering::SeqCst);
    tokio::task::spawn_blocking(move || {
        actions.waits().clear();
        for _ in 0..3 {
            actions.look_again(true);
            actions.merge_by_rules(&handle, &cards, &going);
        }
        assert!(actions.next_look().is_some());
    })
    .await
    .unwrap();
    assert_eq!(daemon.forge.asked.load(Ordering::SeqCst), before + 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_repositories_with_finished_work_and_no_rule_are_not_asked_in_turn_for_ever() {
    let daemon = Running::with(ChecksState::None, Duration::from_secs(60), true, false);
    daemon
        .until("never looked", |now| {
            now.actions.looks.load(Ordering::SeqCst) >= 2
        })
        .await;
    // Something changes while they are at it, at any moment of it.
    for _ in 0..40 {
        daemon.actions.assessments.rules().notify();
        tokio::time::sleep(Duration::from_millis(7)).await;
    }
    daemon.rests().await;
    assert_eq!(daemon.forge.asked.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merge_that_waits_beside_other_finished_work_asks_git_no_more_until_its_time() {
    let daemon = Running::with(ChecksState::Pending, Duration::from_secs(60), true, true);
    daemon
        .until("never looked", |now| !now.actions.waits().is_empty())
        .await;
    daemon.rests().await;
    assert_eq!(daemon.forge.asked.load(Ordering::SeqCst), 1);
    assert_eq!(daemon.forge.merges(), 0);
}
