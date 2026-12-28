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
    assert!(just_ended(Some("other"), 1_000).is_some());
    assert!(just_ended(None, 1_000).is_some());
    assert_eq!(just_ended(Some("other"), CUT_MS), None);
    assert_eq!(just_ended(Some("prompt_input_exit"), 1_000), None);
    assert!(just_ended(Some("clear"), CUT_MS).is_some());
    assert_eq!(just_ended(Some("clear"), FOLLOWED_MS), None);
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
