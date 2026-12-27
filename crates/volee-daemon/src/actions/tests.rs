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
struct Nobody;

impl fix::Resumer for Nobody {
    fn resume(&self, session: &str, _: &Path, _: &str) -> Result<(), fix::ResumeFailure> {
        panic!("{session} was started again");
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        panic!("{session} was stopped");
    }
}

fn agent(cwd: &Path) -> AgentCard {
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
        hooks: HookFacts::default(),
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
