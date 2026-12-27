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
    loses_the_folder: bool,
}

impl Fake {
    fn with(session: &str, runs: bool) -> Self {
        let fake = Self::default();
        fake.rows.borrow_mut().push(Row {
            session: session.to_owned(),
            name: Some("w".to_owned()),
            cwd: Some(PathBuf::from("/w")),
            runs,
        });
        fake
    }

    fn running(&self) -> Vec<String> {
        let rows = self.rows.borrow();
        let runs = rows.iter().filter(|row| row.runs);
        runs.map(|row| row.session.clone()).collect()
    }

    fn did(&self) -> String {
        self.did.borrow().join(", ")
    }

    fn do_it(&self, what: String) {
        self.did.borrow_mut().push(what);
        assert!(self.running().len() <= 1, "two sessions in one folder");
    }
}

impl Hands for Fake {
    fn missing(&self, _: &Plan) -> Option<String> {
        self.missing.clone()
    }

    fn listed(&self) -> Result<Vec<Row>, String> {
        Ok(self.rows.borrow().clone())
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        if !self.never_stops {
            for row in self.rows.borrow_mut().iter_mut() {
                row.runs &= !row.session.starts_with(session);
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

    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, String> {
        self.do_it(format!("start {}", options.join(" ")).trim().to_owned());
        if self.refuses && options == plan.with {
            return Err("claude said no".to_owned());
        }
        let mut rows = self.rows.borrow_mut();
        let kept = rows.iter().position(|row| row.session == plan.session);
        let session = match kept {
            Some(at) if options.is_empty() => {
                rows[at].runs = true;
                return Ok(plan.session.clone());
            }
            Some(_) => "copy1111".to_owned(),
            None => plan.session.clone(),
        };
        rows.push(Row {
            session: session.clone(),
            name: Some(plan.name.clone()),
            cwd: Some(plan.folder.clone()),
            runs: !self.dead.replace(false),
        });
        Ok(session)
    }

    fn folder_is_there(&self, _: &Plan) -> bool {
        !self.loses_the_folder
    }

    fn pause(&self, _: Duration) {}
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
    assert_eq!(noted, [Stage::Stopping, Stage::Starting]);
}

#[test]
fn with_a_worktree_it_goes_on_in_a_copy_and_nothing_is_removed() {
    let fake = Fake::with("first000", true);
    let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Back("copy1111".to_owned()));
    assert_eq!(fake.did(), "stop first000, start new");
    assert_eq!(fake.running(), ["copy1111"]);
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
fn an_agent_that_does_not_stop_is_left_alone() {
    let mut fake = Fake::with("first000", true);
    fake.never_stops = true;
    let (end, _) = run(&fake, Way::Same, Stage::Untouched);
    assert!(matches!(end, End::Untouched(_)), "{end:?}");
    assert_eq!(fake.did(), "stop first000");
}

#[test]
fn a_change_that_fails_is_undone_once() {
    let mut same = Fake::with("first000", true);
    same.refuses = true;
    let (end, noted) = run(&same, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), true));
    assert_eq!(
        same.did(),
        "stop first000, rm first000, start new, start old"
    );
    assert_eq!(noted.last(), Some(&Stage::Restoring));

    let mut copy = Fake::with("first000", true);
    copy.refuses = true;
    let (end, _) = run(&copy, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), true));
    assert_eq!(copy.did(), "stop first000, start new, start");
    assert_eq!(copy.running(), ["first000"]);
}

#[test]
fn one_that_never_comes_up_is_undone_too() {
    let fake = Fake::with("first000", true);
    fake.dead.set(true);
    let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Failed("it did not start".to_owned(), true));
    assert_eq!(fake.running(), ["first000"]);
}

#[test]
fn a_folder_that_went_is_said_and_nothing_starts_without_it() {
    let mut fake = Fake::with("first000", true);
    fake.loses_the_folder = true;
    let (end, _) = run(&fake, Way::Same, Stage::Untouched);
    assert!(matches!(end, End::Failed(_, false)), "{end:?}");
    assert!(fake.running().is_empty());
}

#[test]
fn a_daemon_cut_after_the_stop_finishes_the_change() {
    let fake = Fake::with("first000", false);
    let (end, _) = run(&fake, Way::Same, Stage::Stopping);
    assert_eq!(end, End::Back("first000".to_owned()));

    let before = Fake::with("first000", true);
    let (end, _) = run(&before, Way::Same, Stage::Stopping);
    assert!(matches!(end, End::Untouched(_)), "{end:?}");
    assert!(before.did().is_empty());
}

#[test]
fn a_daemon_cut_after_the_start_makes_no_second_copy() {
    let fake = Fake::with("first000", false);
    fake.rows.borrow_mut().push(Row {
        session: "copy1111".to_owned(),
        name: Some("w".to_owned()),
        cwd: Some(PathBuf::from("/w")),
        runs: true,
    });
    let (end, _) = run(&fake, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1111".to_owned()));
    assert!(fake.did().is_empty());

    let not_yet = Fake::with("first000", false);
    let (end, _) = run(&not_yet, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1111".to_owned()));
}

#[test]
fn a_daemon_cut_while_it_put_it_back_does_not_try_the_change_again() {
    let fake = Fake::with("first000", false);
    let (end, _) = run(&fake, Way::Copy, Stage::Restoring);
    assert!(matches!(end, End::Failed(_, true)), "{end:?}");
    assert_eq!(fake.did(), "start");
}
