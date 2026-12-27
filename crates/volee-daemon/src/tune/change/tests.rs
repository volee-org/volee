use std::cell::{Cell, RefCell};

use super::*;

/// Claude Code's background service, as it was measured.
#[derive(Default)]
struct Fake {
    rows: RefCell<Vec<Row>>,
    did: RefCell<Vec<String>>,
    /// Starting with options fails.
    refuses: bool,
    /// Starting without a problem of its own never runs.
    dead: Cell<bool>,
    missing: Option<String>,
    never_stops: bool,
    /// The listing says it runs this many times more after its stop.
    slow: Cell<usize>,
    /// The listing answers nothing this many times, once something was done.
    silent: Cell<usize>,
    /// Its process is seen alive this many times.
    alive: Cell<usize>,
    /// `claude` starts it, and is cut before it says so.
    cut: bool,
    /// The sessions whose process proves what they go on with.
    proven: Vec<String>,
    loses_the_folder: bool,
}

impl Fake {
    fn with(session: &str, runs: bool) -> Self {
        let fake = Self::default();
        fake.rows.borrow_mut().push(Row {
            session: session.to_owned(),
            name: Some("w".to_owned()),
            cwd: Some("/w".into()),
            pid: runs.then_some(1),
        });
        fake
    }

    /// Another session of the same name, which runs in `cwd`.
    fn and(self, session: &str, cwd: &str) -> Self {
        self.rows.borrow_mut().push(Row {
            session: session.to_owned(),
            name: Some("w".to_owned()),
            cwd: Some(cwd.into()),
            pid: Some(2),
        });
        self
    }

    fn running(&self) -> Vec<String> {
        let rows = self.rows.borrow();
        let runs = rows.iter().filter(|row| row.runs());
        runs.map(|row| row.session.clone()).collect()
    }

    fn did(&self) -> String {
        self.did.borrow().join(", ")
    }

    fn do_it(&self, what: String) {
        self.did.borrow_mut().push(what);
        let rows = self.rows.borrow();
        let here = rows
            .iter()
            .filter(|row| row.runs() && row.cwd == Some("/w".into()));
        assert!(here.count() <= 1, "two sessions in one folder");
    }
}

impl Hands for Fake {
    fn missing(&self, _: &Plan) -> Option<String> {
        self.missing.clone()
    }

    fn listed(&self) -> Result<Vec<Row>, String> {
        if !self.did.borrow().is_empty() && self.silent.get() > 0 {
            self.silent.set(self.silent.get() - 1);
            return Err("no answer".to_owned());
        }
        let mut rows = self.rows.borrow().clone();
        if self.slow.get() > 0 {
            self.slow.set(self.slow.get() - 1);
            rows[0].pid = Some(1);
        }
        Ok(rows)
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        if !self.never_stops {
            for row in self.rows.borrow_mut().iter_mut() {
                if row.session.starts_with(session) {
                    row.pid = None;
                }
            }
        }
        self.do_it(format!("stop {session}"));
        Ok(())
    }

    fn forget(&self, session: &str) -> Result<(), String> {
        self.rows.borrow_mut().retain(|row| row.session != session);
        self.do_it(format!("rm {session}"));
        Ok(())
    }

    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, NotStarted> {
        self.do_it(format!("start {}", options.join(" ")).trim().to_owned());
        if self.refuses && options == plan.with {
            return Err(NotStarted::Refused("claude said no".to_owned()));
        }
        let mut rows = self.rows.borrow_mut();
        let kept = rows.iter().position(|row| row.session == plan.session);
        let session = match kept {
            Some(at) if options.is_empty() => {
                rows[at].pid = Some(1);
                return Ok(plan.session.clone());
            }
            Some(_) => {
                let copies = rows.iter().filter(|row| row.session.starts_with("copy"));
                format!("copy{}", copies.count() + 1)
            }
            None => plan.session.clone(),
        };
        rows.push(Row {
            session: session.clone(),
            name: Some(plan.name.clone()),
            cwd: Some("/w".into()),
            pid: (!self.dead.replace(false)).then_some(3),
        });
        if self.cut {
            return Err(NotStarted::NoAnswer("no answer".to_owned()));
        }
        Ok(session)
    }

    fn folder_is_there(&self, _: &Plan) -> bool {
        !self.loses_the_folder
    }

    fn works_there(&self, row: &Row, plan: &Plan) -> bool {
        row.cwd.as_ref() == Some(&plan.folder)
    }

    fn goes_on_from(&self, row: &Row, _: &Plan) -> bool {
        self.proven.contains(&row.session)
    }

    fn lives(&self, _: u32) -> Option<bool> {
        let left = self.alive.get();
        self.alive.set(left.saturating_sub(1));
        Some(left > 0)
    }

    fn pause(&self, _: Duration) {}
}

fn first() -> Option<String> {
    Some("first000".to_owned())
}

fn plan(way: Way) -> Plan {
    Plan {
        session: "first000".to_owned(),
        name: "w".to_owned(),
        way,
        folder: PathBuf::from("/w"),
        with: vec!["new".to_owned()],
        before: vec!["old".to_owned()],
        ..Plan::default()
    }
}

fn run(fake: &Fake, way: Way, stage: Stage) -> (End, Vec<Stage>) {
    let mut noted = Vec::new();
    let mut plan = plan(way);
    if stage == Stage::Starting {
        plan.known = vec!["first000".to_owned()];
    }
    let end = make(fake, &mut plan, stage, &mut |stage, _| {
        noted.push(stage);
        Ok(())
    });
    (end, noted)
}

#[test]
fn without_a_worktree_the_session_goes_on_under_its_id() {
    let fake = Fake::with("first000", true);
    let (end, noted) = run(&fake, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Back("first000".to_owned()));
    assert_eq!(fake.did(), "stop first000, rm first000, start new");
    // The second time with the id of the session it was started in.
    let steps = [Stage::Stopping, Stage::Starting, Stage::Starting];
    assert_eq!(noted, steps);
}

#[test]
fn with_a_worktree_it_goes_on_in_a_copy_and_nothing_is_removed() {
    let fake = Fake::with("first000", true);
    let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Back("copy1".to_owned()));
    assert_eq!(fake.did(), "stop first000, start new");
    assert_eq!(fake.running(), ["copy1"]);
}

#[test]
fn nothing_is_stopped_when_it_could_not_start_again() {
    let mut fake = Fake::with("first000", true);
    fake.missing = Some("claude is not there".to_owned());
    let (end, noted) = run(&fake, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Untouched("claude is not there".to_owned()));
    assert!(fake.did().is_empty() && noted.is_empty());
}

#[test]
fn nothing_is_stopped_when_it_cannot_be_written_down() {
    let fake = Fake::with("first000", true);
    let full = &mut |_: Stage, _: &Plan| Err("disk full".to_owned());
    let end = make(&fake, &mut plan(Way::Same), Stage::Untouched, full);
    assert!(matches!(end, End::Untouched(_)), "{end:?}");
    assert!(fake.did().is_empty());
}

#[test]
fn nothing_is_stopped_when_nobody_can_say_that_it_runs() {
    let stopped = Fake::with("first000", false);
    let (end, noted) = run(&stopped, Way::Same, Stage::Untouched);
    assert!(matches!(end, End::Later(_)), "{end:?}");
    assert!(stopped.did().is_empty() && noted.is_empty());
}

#[test]
fn an_agent_that_does_not_stop_is_seen_running_and_told_so_once() {
    let mut fake = Fake::with("first000", true);
    fake.never_stops = true;
    let (end, noted) = run(&fake, Way::Same, Stage::Untouched);
    assert!(matches!(end, End::StillRuns(_)), "{end:?}");
    assert_eq!(noted, [Stage::Stopping], "the step stays");
    let (end, _) = run(&fake, Way::Same, Stage::Stopping);
    assert!(matches!(end, End::StillRuns(_)), "{end:?}");
    assert_eq!(fake.did(), "stop first000", "it can be at work again");
}

#[test]
fn a_listing_that_does_not_answer_after_the_stop_is_not_taken_for_an_agent_that_runs() {
    let fake = Fake::with("first000", true);
    fake.silent.set(66);
    let (end, noted) = run(&fake, Way::Same, Stage::Untouched);
    assert_eq!(end, End::NotYet("no answer".to_owned()));
    assert_eq!(noted, [Stage::Stopping], "the step stays");
    assert!(fake.running().is_empty(), "it is stopped");
    let mut rounds = 1;
    let end = loop {
        match run(&fake, Way::Same, Stage::Stopping).0 {
            End::NotYet(_) if rounds < 66 => rounds += 1,
            end => break end,
        }
    };
    assert_eq!(end, End::Back("first000".to_owned()));
    assert_eq!(fake.did(), "stop first000, rm first000, start new");
}

#[test]
fn one_that_is_not_listed_while_its_process_lives_is_not_taken_for_stopped() {
    let fake = Fake::default();
    let mut plan = Plan {
        pid: Some(1),
        ..plan(Way::Same)
    };
    let mut go = || make(&fake, &mut plan, Stage::Stopping, &mut |_, _| Ok(()));
    fake.alive.set(SILENT);
    let end = go();
    assert!(matches!(end, End::NotYet(_)), "{end:?}");
    assert!(fake.did().is_empty());
    assert_eq!(go(), End::Back("first000".to_owned()));
}

#[test]
fn a_change_that_fails_is_undone_once() {
    let mut same = Fake::with("first000", true);
    same.refuses = true;
    let (end, noted) = run(&same, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), first()));
    assert_eq!(
        same.did(),
        "stop first000, rm first000, start new, start old"
    );
    assert_eq!(noted.last(), Some(&Stage::Restoring));

    let mut copy = Fake::with("first000", true);
    copy.refuses = true;
    let (end, _) = run(&copy, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), first()));
    assert_eq!(copy.did(), "stop first000, start new, start");
    assert_eq!(copy.running(), ["first000"]);
}

#[test]
fn one_that_never_comes_up_is_undone_too() {
    let fake = Fake::with("first000", true);
    fake.dead.set(true);
    let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Failed("it did not start".to_owned(), first()));
    assert_eq!(fake.running(), ["first000"]);
}

#[test]
fn a_folder_that_went_is_said_and_nothing_starts_without_it() {
    let mut fake = Fake::with("first000", true);
    fake.loses_the_folder = true;
    let (end, _) = run(&fake, Way::Same, Stage::Untouched);
    assert!(matches!(end, End::Failed(_, None)), "{end:?}");
    assert!(fake.running().is_empty());
}

#[test]
fn a_daemon_cut_after_the_stop_finishes_the_change() {
    let fake = Fake::with("first000", false);
    let (end, _) = run(&fake, Way::Same, Stage::Stopping);
    assert_eq!(end, End::Back("first000".to_owned()));

    // Its stop was under way when the daemon was cut.
    let slow = Fake::with("first000", false);
    slow.slow.set(1);
    let (end, _) = run(&slow, Way::Same, Stage::Stopping);
    assert_eq!(end, End::Back("first000".to_owned()));
    assert_eq!(slow.did(), "rm first000, start new");
}

#[test]
fn a_daemon_cut_after_the_start_makes_no_second_copy() {
    let mut fake = Fake::with("first000", false).and("copy1", "/w");
    fake.proven = vec!["copy1".to_owned()];
    let (end, _) = run(&fake, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
    assert!(fake.did().is_empty());

    let not_yet = Fake::with("first000", false);
    let (end, _) = run(&not_yet, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
}

#[test]
fn a_start_that_did_not_answer_is_looked_for() {
    let mut same = Fake::with("first000", true);
    same.cut = true;
    let (end, _) = run(&same, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Back("first000".to_owned()));

    let mut copy = Fake::with("first000", true);
    copy.cut = true;
    copy.proven = vec!["copy1".to_owned()];
    let (end, _) = run(&copy, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Back("copy1".to_owned()));
}

#[test]
fn a_session_of_the_person_is_neither_taken_nor_stopped() {
    // Same name, same folder, and nothing proves whose it is.
    let near = Fake::with("first000", false).and("person00", "/w");
    for stage in [Stage::Starting, Stage::Restoring] {
        let (end, _) = run(&near, Way::Copy, stage);
        assert!(
            matches!(&end, End::Beside(why) if why.contains("person00")),
            "{end:?}"
        );
    }
    assert!(near.did().is_empty(), "nor is one started beside it");

    // Same name, elsewhere: it is nothing to the change.
    let far = Fake::with("first000", false).and("person00", "/home");
    let (end, _) = run(&far, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
    let mut refuses = Fake::with("first000", true).and("person00", "/home");
    refuses.refuses = true;
    let (end, _) = run(&refuses, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), first()));
    assert_eq!(refuses.did(), "stop first000, start new, start");

    // Without a worktree, only its own id is.
    let same = Fake::with("first000", false).and("person00", "/w");
    same.rows.borrow_mut()[1].cwd = Some("/home".into());
    let (end, _) = run(&same, Way::Same, Stage::Starting);
    assert_ne!(end, End::Back("person00".to_owned()));
}

#[test]
fn a_change_that_is_undone_never_wakes_what_was_wrong() {
    let mut fake = Fake::with("first000", true);
    fake.refuses = true;
    let mut plan = Plan {
        undoes: true,
        with: vec!["old".to_owned(), "message".to_owned()],
        ..plan(Way::Copy)
    };
    let end = make(&fake, &mut plan, Stage::Untouched, &mut |_, _| Ok(()));
    assert_eq!(
        end,
        End::Failed("claude said no".to_owned(), Some("copy1".to_owned()))
    );
    assert_eq!(
        fake.did(),
        "stop first000, start old message, start old",
        "with no option it would wake with the ones it saved"
    );
}

#[test]
fn a_daemon_cut_while_it_put_it_back_does_not_try_the_change_again() {
    let fake = Fake::with("first000", false);
    let (end, _) = run(&fake, Way::Copy, Stage::Restoring);
    assert!(matches!(end, End::Failed(_, Some(_))), "{end:?}");
    assert_eq!(fake.did(), "start");
}

#[test]
fn a_put_back_that_nobody_saw_is_looked_at_again_and_not_made_twice() {
    let mut fake = Fake::with("first000", true);
    fake.refuses = true;
    let mut plan = plan(Way::Copy);
    let mut from = |stage| make(&fake, &mut plan, stage, &mut |_, _| Ok(()));
    let put_back = End::Failed("claude said no".to_owned(), first());
    assert_eq!(from(Stage::Untouched), put_back);
    // The plan says that it was put back: had nobody seen it, it is looked for.
    fake.silent.set(1);
    let silent = End::NotYet("claude said no; no answer".to_owned());
    assert_eq!(from(Stage::Restoring), silent);
    assert_eq!(from(Stage::Restoring), put_back);
    assert_eq!(fake.did(), "stop first000, start new, start");
}
