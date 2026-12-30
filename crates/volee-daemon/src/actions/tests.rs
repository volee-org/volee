use std::sync::atomic::AtomicUsize;

use volee_core::harness::{HarnessKind, SessionKey};
use volee_core::reconcile::{ListedSession, Listing};
use volee_harness::{Capabilities, Harness, HarnessError};
use volee_proto::methods::HookFacts;

use super::*;

/// Actions with no git and no Claude Code: what `resumer` is told is all that
/// leaves.
pub(crate) fn opened(dir: &Path, database: &Path, resumer: Arc<dyn fix::Resumer>) -> Actions {
    let rules = crate::rules::RulesService::new(dir.join("config"));
    let parts = Parts {
        git: None,
        forge: None,
        methods: Vec::new(),
        resumer,
        timing: fix::Timing {
            socket_dir: dir.to_path_buf(),
            settle: Duration::ZERO,
            ..fix::Timing::default()
        },
        assessments: Arc::new(Assessments::open(rules, database).unwrap()),
        agents: Arc::new(Agents::new(
            Arc::new(
                volee_harness::ClaudeCode::new(volee_harness::SystemRunner)
                    .with_program("/nowhere/claude"),
            ),
            None,
            None,
            database,
            None,
            volee_config::Config::default(),
            Arc::new(crate::ignored::Ignored::load(dir.join("ignored"))),
        )),
        projects: None,
    };
    Actions::open(parts, database).unwrap()
}

/// Nobody is started again, nor stopped.
pub(crate) struct Nobody;

impl fix::Resumer for Nobody {
    fn resume(&self, session: &str, _: &Path, _: &str) -> Result<(), fix::ResumeFailure> {
        panic!("{session} was started again");
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        panic!("{session} was stopped");
    }
}

pub(crate) fn agent(cwd: &Path) -> AgentCard {
    AgentCard {
        session_id: "a".to_owned(),
        name: None,
        background: true,
        handle: None,
        alive: true,
        pid: Some(1),
        cwd: cwd.to_path_buf(),
        started_at: None,
        state: AgentState::Idle,
        waiting_for: None,
        repo: None,
        git: None,
        git_error: None,
        git_silence: None,
        hooks: HookFacts::default(),
        waits_for_person: None,
        asks_above: None,
        interrupted: None,
        finished_work: false,
    }
}

/// The person clears a conversation while volee waits to hand it something:
/// nothing is for the one before any more.
#[tokio::test]
async fn what_waits_for_a_session_that_goes_on_meanwhile_is_not_handed_to_it() {
    let handle = tokio::runtime::Handle::current();
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("db");
    let actions = opened(dir.path(), &database, Arc::new(Nobody));
    let (agent, asked) = (agent(dir.path()), std::sync::atomic::AtomicBool::new(false));
    let subject = subject_of(&agent);
    let elsewhere = "goes on in another session (b)";
    std::thread::scope(|scope| {
        let held = actions.handing.take("a");
        let letter = scope.spawn(|| {
            actions.hand(&subject, ("words", true), || {
                asked.store(true, Ordering::Relaxed);
                true
            })
        });
        let report = scope
            .spawn(|| actions.deliver_report(&handle, &subject, false, |_| "a report".to_owned()));
        let fix = scope.spawn(|| actions.ask_fix(&handle, &agent, "Rename it."));
        let role = scope.spawn(|| actions.tell_role(&handle, &agent, "You are a lead."));
        // They are waiting by then. On a slow machine this proves less, and
        // fails no more.
        std::thread::sleep(Duration::from_millis(200));
        actions.lock().go_on("a", "b", "clear", 1).unwrap();
        drop(held);
        assert_eq!(letter.join().unwrap(), None);
        let why = report.join().unwrap().unwrap_err();
        assert!(why.contains(elsewhere), "{why}");
        for done in [fix.join().unwrap(), role.join().unwrap()] {
            assert!(!done.ok && done.message.contains(elsewhere), "{done:?}");
        }
    });
    assert!(!asked.load(Ordering::Relaxed), "the message still waits");
}

/// Notes who was started again.
#[derive(Default)]
struct Noted(Mutex<Vec<String>>);

impl fix::Resumer for Noted {
    fn resume(&self, session: &str, _: &Path, _: &str) -> Result<(), fix::ResumeFailure> {
        self.0.lock().unwrap().push(session.to_owned());
        Ok(())
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        panic!("{session} was stopped");
    }
}

/// A `ps` that is broken for good must not keep a session from starting for good.
#[test]
fn a_program_that_cannot_be_read_holds_its_session_for_a_moment_only() {
    let mut unread = HashMap::new();
    let mut may = |session: &str, seen, now| may_move(&mut unread, session, seen, now);
    assert!(may("a", None, 1000));
    assert!(may("a", None, 999 + FOLLOWED_MS));
    assert!(!may("a", None, 1000 + FOLLOWED_MS));
    assert!(!may("a", None, 900_000));
    assert!(may("b", None, 900_000), "each has its own moment");
    // Read again, it is what it is, and the next moment is a new one.
    assert!(!may("a", Some(false), 900_001));
    assert!(may("a", None, 900_002));
    assert!(may("a", Some(true), 9_000_000));
}

/// The left arrow: Claude Code does not list it any more, its hooks say
/// nothing, and its program is still there. Nothing proves yet where it went.
#[tokio::test]
async fn one_that_left_the_list_while_its_program_runs_is_not_started_again() {
    let handle = tokio::runtime::Handle::current();
    let dir = tempfile::tempdir().unwrap();
    let database = dir.path().join("db");
    let resumer = Arc::new(Noted::default());
    let actions = opened(
        dir.path(),
        &database,
        Arc::clone(&resumer) as Arc<dyn fix::Resumer>,
    );
    let hook = |event: &str, payload: serde_json::Value| {
        actions.event(&volee_store::NewHookEvent {
            received_at: crate::acts::now_ms(),
            event: event.to_owned(),
            session_id: Some("a".to_owned()),
            cwd: Some(dir.path().display().to_string()),
            payload: payload.to_string(),
        });
    };
    let mut program = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let pane = serde_json::json!({"PPID": program.id().to_string()});
    hook(
        "SessionStart",
        serde_json::json!({"source": "startup", "volee_pane": pane}),
    );
    hook("UserPromptSubmit", serde_json::json!({"prompt": "go"}));
    let mut agent = agent(dir.path());
    (agent.alive, agent.pid, agent.state) = (false, None, AgentState::Stopped);
    let subject = subject_of(&agent);
    let claimed = std::sync::atomic::AtomicBool::new(false);
    let letter = || {
        actions.hand(&subject, ("words", true), || {
            claimed.store(true, Ordering::Relaxed);
            true
        })
    };
    assert_eq!(letter(), None);
    assert!(!claimed.load(Ordering::Relaxed), "the message still waits");
    let why = "it may go on in another session";
    let report = actions.deliver_report(&handle, &subject, false, |_| "a report".to_owned());
    assert!(report.unwrap_err().contains(why));
    let fix = actions.ask_fix(&handle, &agent, "Rename it.");
    assert!(!fix.ok && fix.message.contains(why), "{fix:?}");
    assert_eq!(*resumer.0.lock().unwrap(), Vec::<String>::new());
    // Its program ended: it is a stopped session, as any other.
    program.kill().unwrap();
    program.wait().unwrap();
    assert_eq!(letter(), Some(fix::Handed::Resumed));
    assert_eq!(*resumer.0.lock().unwrap(), ["a"]);
}

/// The terminal an agent left ends like one that was cut (ADR 0063).
#[test]
fn a_session_whose_terminal_just_ended_is_not_started_again_at_once() {
    assert!(just_ended(Some("other"), 1_000, CUT_MS).is_some());
    assert!(just_ended(None, 1_000, CUT_MS).is_some());
    assert_eq!(just_ended(Some("other"), CUT_MS, CUT_MS), None);
    assert_eq!(just_ended(Some("prompt_input_exit"), 1_000, CUT_MS), None);
    assert!(just_ended(Some("clear"), CUT_MS, CUT_MS).is_some());
    assert_eq!(just_ended(Some("clear"), FOLLOWED_MS, CUT_MS), None);
}

/// A claim whose client said nothing for too long.
fn out_of_time(session: &str, what: For) -> Handing {
    let handing = Handing::default();
    handing.claim(session, what).unwrap();
    let mut held = handing.held.lock().unwrap();
    held.claimed.get_mut(session).unwrap().until = Instant::now();
    drop(held);
    handing
}

#[test]
fn a_change_of_settings_holds_its_agent_until_it_is_over() {
    assert!(
        !out_of_time("a", For::Start).claimed("a"),
        "a client that is gone"
    );
    let handing = out_of_time("a", For::Change);
    assert!(handing.claimed("a") && handing.comes_back("a").is_some());
    assert!(handing.claim("a", For::Start).is_err());
    assert!(handing.keep("a").is_err(), "nor is it released meanwhile");
    assert!(handing.take("a").is_none(), "and nobody waits for it");
    assert!(handing.unless_claimed("a").is_none());
    assert!(!handing.release("a", true), "a client does not end it");
    assert!(handing.claimed("a"));
    assert!(handing.end("a", false, |what| what == For::Change));
    assert!(handing.take("a").is_some());
}

/// Whoever is stopped for a moment comes back in its worktree: given its name when it
/// is gone, Claude Code would make an empty one.
#[test]
fn a_folder_goes_with_nobody_who_comes_back_there() {
    let dir = tempfile::tempdir().unwrap();
    let actions = opened(dir.path(), &dir.path().join("v.db"), Arc::new(Nobody));
    let agents = ["b", "a"].map(|id| (id.to_owned(), format!("agent-{id}")));
    let refused = || actions.go_with_their_folder(&agents).err().unwrap();
    actions.claim_to_change("a").unwrap();
    let said = refused();
    assert!(said.contains("stopped agent-a to change"), "{said}");
    assert!(said.contains("`volee tune agent-a`"), "{said}");
    assert!(!actions.claimed("b"), "nothing goes, and nothing is held");
    actions.change_is_over("a");
    actions.claim_unread("a").unwrap();
    assert!(refused().contains("the Journal says which file"));
    actions.read_again("a");
    actions.claim("a").unwrap();
    assert!(refused().contains("agent-a is being started again"));
    actions.release("a", false);
    let held = actions.handing.take("a");
    assert!(refused().contains("agent-a is being handed a message"));
    drop(held);

    // While it goes, whatever the time it takes, nobody starts one there.
    actions.claim_to_end("a").unwrap();
    let going = actions.go_with_their_folder(&agents).unwrap();
    for id in ["a", "b"] {
        assert!(actions.claimed(id));
        assert_eq!(actions.comes_back(id, id), None);
        for said in [actions.claim(id), actions.claim_to_change(id)] {
            assert!(said.unwrap_err().contains("being removed"));
        }
        assert!(actions.handing.unless_claimed(id).is_none());
        assert!(!actions.release(id, false), "no client ends that");
    }
    drop(going);
    assert!(actions.release("a", false), "its release has it again");
    assert!(!actions.claimed("a") && !actions.claimed("b"));
}

/// The sessions of a machine, as the test says them.
#[derive(Debug, Default)]
struct Sessions {
    listed: Mutex<Vec<ListedSession>>,
    listings: AtomicUsize,
    /// The next listing is cut by the stop of volee, which is told here.
    cut: Mutex<Option<watch::Sender<bool>>>,
}

impl Harness for Sessions {
    fn kind(&self) -> HarnessKind {
        HarnessKind::ClaudeCode
    }

    fn capabilities(&self) -> Result<Capabilities, HarnessError> {
        unreachable!("nobody asks")
    }

    fn list(&self) -> Result<Listing, HarnessError> {
        self.listings.fetch_add(1, Ordering::SeqCst);
        if let Some(stop) = self.cut.lock().unwrap().as_ref() {
            stop.send_replace(true);
            return Err(HarnessError::CommandFailed {
                command: "agents".to_owned(),
                code: None,
                message: "cut".to_owned(),
            });
        }
        Ok(Listing {
            harness: HarnessKind::ClaudeCode,
            sessions: self.listed.lock().unwrap().clone(),
            complete: true,
        })
    }
}

fn git(at: &Path, args: &[&str]) {
    let mut git = std::process::Command::new("git");
    git.arg("-C").arg(at);
    git.args(["-c", "user.name=t", "-c", "user.email=t@t"]);
    git.args(["-c", "commit.gpgsign=false"]).args(args);
    let out = git.output().unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A finished work the rules allow volee to merge by itself.
struct Finished {
    repo: PathBuf,
    worktree: PathBuf,
    sessions: Arc<Sessions>,
    actions: Arc<Actions>,
    card: AgentCard,
    tip: String,
    stop: watch::Sender<bool>,
    _dir: tempfile::TempDir,
}

impl Finished {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (repo, worktree) = (root.join("shop"), root.join("cart"));
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        for (key, value) in [("user.name", "t"), ("user.email", "t@t")] {
            git(&repo, &["config", key, value]);
        }
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "root"]);
        let at = worktree.to_str().unwrap();
        git(&repo, &["worktree", "add", "-q", "-b", "feat/cart", at]);
        std::fs::write(worktree.join("cart.rs"), "pub fn cart() {}\n").unwrap();
        git(&worktree, &["add", "."]);
        git(&worktree, &["commit", "-q", "-m", "cart"]);

        let config = root.join("config");
        std::fs::create_dir(&config).unwrap();
        let rules = format!(
            "return {{ auto_merge_repos = {{ '{}' }}, auto_merge = function() return true, 'any' end }}",
            repo.display()
        );
        std::fs::write(config.join("rules.lua"), rules).unwrap();
        let database = root.join("volee.db");
        let store = Store::open(&database).unwrap();
        for (event, at) in [("UserPromptSubmit", 1), ("Stop", 2)] {
            let event = volee_store::NewHookEvent {
                received_at: at,
                event: event.to_owned(),
                session_id: Some("a".to_owned()),
                cwd: None,
                payload: "{}".to_owned(),
            };
            store.append_hook_event(&event).unwrap();
        }
        let sessions = Arc::new(Sessions::default());
        *sessions.listed.lock().unwrap() = vec![ListedSession {
            alive: true,
            ..ListedSession::new(SessionKey::claude("a"), &worktree, AgentState::Idle)
        }];
        let cli = volee_git::GitCli::new()
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
        let cli: Arc<dyn Git> = Arc::new(cli);
        let agents = Arc::new(Agents::new(
            Arc::clone(&sessions) as Arc<dyn Harness>,
            Some(Arc::clone(&cli)),
            None,
            &database,
            None,
            volee_config::Config::default(),
            Arc::new(crate::ignored::Ignored::load(root.join("ignored"))),
        ));
        let card = agents.get(Duration::ZERO).await.agents.remove(0);
        assert!(card.finished_work, "{card:?}");
        let rules = crate::rules::RulesService::new(config);
        let parts = Parts {
            git: Some(cli),
            forge: None,
            methods: Vec::new(),
            resumer: Arc::new(Nobody),
            timing: fix::Timing::default(),
            assessments: Arc::new(Assessments::open(rules, &database).unwrap()),
            agents,
            projects: None,
        };
        Self {
            tip: Target::of(&card).unwrap().tip().unwrap(),
            actions: Arc::new(Actions::open(parts, &database).unwrap()),
            repo,
            worktree,
            sessions,
            card,
            stop: watch::channel(false).0,
            _dir: dir,
        }
    }

    async fn by_rules(&self) {
        let (actions, card) = (Arc::clone(&self.actions), self.card.clone());
        let (handle, stop) = (tokio::runtime::Handle::current(), self.stop.subscribe());
        let work = move || actions.merge_by_rules(&handle, &[card], &stop);
        tokio::task::spawn_blocking(work).await.unwrap();
    }

    /// Does `merge` on a thread, which waits for its turn, while a commit lands.
    fn meanwhile<T: Send>(&self, merge: impl FnOnce() -> T + Send) -> T {
        let turn = self.actions.turn_in(&self.repo);
        std::thread::scope(|scope| {
            let another_merge = turn.lock().unwrap();
            let merge = scope.spawn(merge);
            // It waits by then. On a slow machine this proves less, and fails no more.
            std::thread::sleep(Duration::from_millis(700));
            git(
                &self.worktree,
                &["commit", "-q", "--allow-empty", "-m", "more"],
            );
            drop(another_merge);
            merge.join().unwrap()
        })
    }

    fn has_landed(&self) -> bool {
        self.repo.join("cart.rs").exists()
    }

    fn journal(&self) -> Vec<String> {
        let entries = self.actions.journal(50).into_iter();
        entries.map(|entry| entry.kind).collect()
    }
}

/// Another merge of the repository takes its time, and the agent goes on meanwhile.
// The test holds its own thread: the listing needs another one.
#[tokio::test(flavor = "multi_thread")]
async fn the_rules_merge_no_commit_that_landed_while_they_waited_for_their_turn() {
    let work = Finished::new().await;
    let handle = tokio::runtime::Handle::current();
    let stop = work.stop.subscribe();
    let cards = [work.card.clone()];
    work.meanwhile(|| work.actions.merge_by_rules(&handle, &cards, &stop));
    assert!(!work.has_landed(), "nobody judged that commit");
    assert_eq!(
        work.journal(),
        Vec::<String>::new(),
        "nor was it an attempt"
    );
}

/// The yes of the person is for the commit they read.
#[tokio::test]
async fn a_merge_that_was_asked_for_takes_no_commit_that_landed_while_it_waited() {
    let work = Finished::new().await;
    let done = work.meanwhile(|| work.actions.merge(&work.card, By::Person, &work.tip, false));
    assert!(!done.ok && done.message.contains(merge::MOVED), "{done:?}");
    assert!(!work.has_landed());
}

/// Another merge of the repository takes its time: only a merge waits for it.
#[tokio::test]
async fn a_refusal_and_a_dry_run_wait_for_no_turn() {
    let work = Finished::new().await;
    let working = AgentCard {
        finished_work: false,
        ..work.card.clone()
    };
    let turn = work.actions.turn_in(&work.repo);
    let another_merge = turn.lock().unwrap();
    std::thread::scope(|scope| {
        let refused = scope.spawn(|| work.actions.merge(&working, By::Person, &work.tip, false));
        let checked = scope.spawn(|| work.actions.merge(&work.card, By::Person, &work.tip, true));
        for _ in 0..1_000 {
            if refused.is_finished() && checked.is_finished() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let waited = !refused.is_finished() || !checked.is_finished();
        drop(another_merge);
        let (refused, checked) = (refused.join().unwrap(), checked.join().unwrap());
        assert!(!waited, "{refused:?} {checked:?}");
        assert!(!refused.ok && refused.message.contains("no finished work"));
        assert!(checked.ok && checked.message.starts_with("Would merge"));
    });
    assert!(!work.has_landed());
}

/// The person asks for the merge that a rule is doing.
#[tokio::test]
async fn a_merge_asked_for_while_a_rule_did_it_says_that_it_is_done() {
    let work = Finished::new().await;
    let target = Target::of(&work.card).unwrap();
    let turn = work.actions.turn_in(&work.repo);
    let by_rule = turn.lock().unwrap();
    std::thread::scope(|scope| {
        let asked = scope.spawn(|| work.actions.merge(&work.card, By::Person, &work.tip, false));
        // It has the turn to wait for: the map, this test and it.
        for _ in 0..1_000 {
            if Arc::strong_count(&turn) > 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let rule = By::Rule("any");
        let done = work
            .actions
            .merge_in_turn(&work.card, &target, rule, &work.tip);
        drop(by_rule);
        assert!(done.ok, "{done:?}");
        let asked = asked.join().unwrap();
        assert!(asked.ok, "{asked:?}");
        let says = "Already merged meanwhile. Merged automatically by your rules (any).";
        assert!(asked.message.starts_with(says), "{asked:?}");
    });
    assert_eq!(work.journal(), ["merge"], "once");
    // Another branch at the same commit is not merged by it.
    let merged = |target: &Target| work.actions.merged_since(target, &work.tip, 0);
    assert!(merged(&target).is_some());
    let mut other = target;
    other.branch = "another".to_owned();
    assert_eq!(merged(&other), None);
}

#[tokio::test]
async fn a_merge_that_is_held_lists_nobody_again_until_it_may_go() {
    let work = Finished::new().await;
    let listings = || work.sessions.listings.load(Ordering::SeqCst);
    let stray = work.worktree.join("notes.txt");
    std::fs::write(&stray, "to sort\n").unwrap();
    let before = listings();
    for _ in 0..3 {
        work.by_rules().await;
        // As if it was a while ago.
        let mut waiting = work.actions.waiting();
        assert_eq!(waiting.len(), 1);
        waiting.values_mut().for_each(|its| {
            its.at = its.at.checked_sub(JUST_LOOKED).unwrap_or(its.at);
        });
    }
    assert_eq!(
        listings(),
        before,
        "each has git read again for every agent"
    );
    assert_eq!(work.journal(), ["held-files"]);
    std::fs::remove_file(stray).unwrap();
    work.by_rules().await;
    assert!(work.has_landed());
    assert_eq!(
        listings(),
        before + 1,
        "the sessions as they are right then"
    );
    assert!(work.actions.waiting().is_empty());
}

/// Whoever watches would wake every few seconds for it, for ever.
#[tokio::test]
async fn a_merge_is_held_only_while_its_work_is_finished() {
    let work = Finished::new().await;
    std::fs::write(work.worktree.join("notes.txt"), "to sort\n").unwrap();
    work.by_rules().await;
    work.actions.forget_held(std::slice::from_ref(&work.card));
    assert!(work.actions.why_not_merged("a", &work.tip).is_some());
    work.actions.forget_held(&[]);
    assert!(work.actions.waiting().is_empty());
}

/// A listing that ends with volee fails: it says nothing of the work.
#[tokio::test]
async fn the_stop_of_volee_holds_no_merge_in_the_journal() {
    let work = Finished::new().await;
    *work.sessions.cut.lock().unwrap() = Some(work.stop.clone());
    work.by_rules().await;
    assert!(*work.stop.borrow(), "it was cut");
    assert!(!work.has_landed());
    assert_eq!(work.journal(), Vec::<String>::new());
    assert!(work.actions.waiting().is_empty());
}

#[tokio::test]
async fn a_wait_that_is_due_stays_until_a_turn_that_looks_at_everything() {
    let work = Finished::new().await;
    let key = (work.repo.to_string_lossy().into_owned(), work.tip.clone());
    let long_ago = Instant::now().checked_sub(LOOK_AGAIN).unwrap();
    work.actions.waits().insert(key.clone(), long_ago);
    // A turn for another repository, or for the merges that are held.
    work.actions.look_again(false);
    assert!(work.actions.waits().contains_key(&key), "nobody looked");
    assert_eq!(work.actions.next_look(), Some(Duration::ZERO), "at once");
    work.actions.look_again(true);
    assert!(work.actions.waits().is_empty());
}
