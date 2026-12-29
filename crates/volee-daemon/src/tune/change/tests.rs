use std::cell::{Cell, RefCell};

use super::*;

/// Claude Code's background service, as it was measured.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Each is one way it fails.
struct Fake {
    rows: RefCell<Vec<Row>>,
    did: RefCell<Vec<String>>,
    /// Starting with options fails.
    refuses: bool,
    /// Starting without a problem of its own never runs.
    dead: Cell<bool>,
    missing: Option<String>,
    /// It is not to run any more once this many things were done.
    let_go_after: Option<usize>,
    /// It is not to run any more.
    closed: Cell<bool>,
    /// The listing says this many times that it runs, whatever was done.
    slow: Cell<usize>,
    /// The listing answers nothing this many times, once something was done.
    silent: Cell<usize>,
    /// Its process is seen alive this many times.
    alive: Cell<usize>,
    /// `claude` starts it, and is cut before it says so.
    cut: bool,
    /// `claude` does not answer, and starts nothing.
    mute: bool,
    /// The files of its answers, with what they say.
    files: RefCell<Vec<(PathBuf, Answer)>>,
    /// The sessions whose conversation says which one they are a copy of.
    proven: Vec<String>,
    /// The sessions of other launches.
    others: Vec<String>,
    /// Whether what it starts is listed in its folder.
    strays: bool,
    /// Whether what it starts is in no list.
    hides: Cell<bool>,
    /// Its folder is gone once this many things were done.
    loses_the_folder: Option<usize>,
    /// This many times, git does not say where it is.
    mute_git: Cell<usize>,
    /// The person says that it is gone at this look.
    given_up_at: Option<usize>,
    /// How many times it was looked for.
    looks: Cell<usize>,
    /// How many temporary files it wrote since the change was planned.
    wrote: Cell<usize>,
}

impl Fake {
    fn with(session: &str, runs: bool) -> Self {
        let fake = Self::default();
        fake.rows.borrow_mut().push(Row {
            session: session.to_owned(),
            name: Some("w".to_owned()),
            cwd: Some("/w".into()),
            background: true,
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
            background: true,
            pid: Some(2),
        });
        self
    }

    /// What a daemon that was killed left in the file of its start.
    fn left(self, says: Answer) -> Self {
        self.files.borrow_mut().push(("/answers/0".into(), says));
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

    fn let_go(&self, _: &Plan) -> Result<Option<String>, String> {
        let done = self.did.borrow().len();
        let gone = self.closed.get() || self.let_go_after.is_some_and(|after| done >= after);
        Ok(gone.then(|| "its mission is closed".to_owned()))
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
        if self.hides.get() {
            rows.retain(|row| !row.session.starts_with("copy"));
        }
        Ok(rows)
    }

    fn stop(&self, session: &str) -> Result<(), String> {
        for row in self.rows.borrow_mut().iter_mut() {
            if row.session.starts_with(session) {
                row.pid = None;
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

    fn temporary(&self, _: &Plan) -> Temporary {
        match self.wrote.get() {
            0 => Temporary::Empty,
            count => Temporary::Holds {
                count,
                folder: "/jobs/first000/tmp".into(),
            },
        }
    }

    fn answer_file(&self, plan: &Plan) -> PathBuf {
        format!("/answers/{}", plan.answers.len()).into()
    }

    fn answered(&self, file: &Path) -> Answer {
        let files = self.files.borrow();
        let its = files.iter().find(|(name, _)| name == file);
        its.map_or(Answer::NeverRan, |(_, says)| says.clone())
    }

    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, NotStarted> {
        let file = plan.answers.last().unwrap().clone();
        assert_eq!(self.answered(&file), Answer::NeverRan, "used twice");
        self.files.borrow_mut().push((file, Answer::Silent));
        self.do_it(format!("start {}", options.join(" ")).trim().to_owned());
        if self.mute {
            return Err(NotStarted::NoAnswer("no answer".to_owned()));
        }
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
            cwd: Some(if self.strays { "/repo" } else { "/w" }.into()),
            background: true,
            pid: (!self.dead.replace(false)).then_some(3),
        });
        if self.cut {
            return Err(NotStarted::NoAnswer("no answer".to_owned()));
        }
        Ok(session)
    }

    fn lost_its_place(&self, _: &Plan) -> Result<Option<String>, String> {
        if self.mute_git.get() > 0 {
            self.mute_git.set(self.mute_git.get() - 1);
            return Err("git did not answer".to_owned());
        }
        let done = self.did.borrow().len();
        let gone = self.loses_the_folder.is_some_and(|after| done >= after);
        Ok(gone.then(|| "its folder /w is gone".to_owned()))
    }

    fn works_there(&self, row: &Row, plan: &Plan) -> Option<bool> {
        row.cwd.as_ref().map(|cwd| *cwd == plan.folder)
    }

    fn is_of_another(&self, session: &str, _: &Plan) -> Result<bool, String> {
        Ok(self.others.iter().any(|other| other == session))
    }

    fn goes_on_from(&self, row: &Row, _: &Plan) -> bool {
        self.proven.contains(&row.session)
    }

    fn began(&self, _: u32) -> Option<String> {
        Some("then".to_owned())
    }

    fn lives(&self, _: u32, began: Option<&str>) -> Option<bool> {
        assert_eq!(began, Some("then"), "written down before the stop");
        let left = self.alive.get();
        self.alive.set(left.saturating_sub(1));
        Some(left > 0)
    }

    fn given_up(&self, _: &Plan) -> bool {
        self.looks.set(self.looks.get() + 1);
        self.given_up_at.is_some_and(|at| self.looks.get() >= at)
    }

    fn pause(&self, _: Duration) {}
}

fn first() -> String {
    "first000".to_owned()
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
        plan.answers = vec!["/answers/0".into()];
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
    assert_eq!(fake.did(), "");
}

#[test]
fn an_agent_let_go_is_neither_stopped_nor_started_again() {
    let end_of = |after: usize, refuses: bool| {
        let mut fake = Fake::with("first000", true);
        (fake.let_go_after, fake.refuses) = (Some(after), refuses);
        let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
        assert_eq!(end, End::LetGo("its mission is closed".to_owned()));
        fake.did()
    };
    assert_eq!(end_of(0, false), "");
    // While it was stopped, then while it was to be put back.
    assert_eq!(end_of(1, false), "stop first000");
    assert_eq!(end_of(2, true), "stop first000, start new");
}

/// The mission is closed, or the person ends it, while volee gets ready to start it.
#[test]
fn an_agent_let_go_right_before_its_start_is_not_started() {
    let fake = Fake::with("first000", true);
    let end = make(
        &fake,
        &mut plan(Way::Copy),
        Stage::Untouched,
        &mut |stage, _| {
            fake.closed.set(stage == Stage::Starting);
            Ok(())
        },
    );
    assert_eq!(end, End::LetGo("its mission is closed".to_owned()));
    assert_eq!(fake.did(), "stop first000");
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
    let fake = Fake::with("first000", true);
    fake.slow.set(usize::MAX);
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
        began: Some("then".to_owned()),
        ..plan(Way::Same)
    };
    let mut go = || make(&fake, &mut plan, Stage::Stopping, &mut |_, _| Ok(()));
    fake.alive.set(SILENT);
    let end = go();
    assert!(matches!(end, End::NotYet(_)), "{end:?}");
    assert_eq!(fake.did(), "");
    assert_eq!(go(), End::Back("first000".to_owned()));
}

#[test]
fn a_change_that_fails_is_undone_once() {
    let mut same = Fake::with("first000", true);
    same.refuses = true;
    let (end, noted) = run(&same, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), Some(first())));
    assert_eq!(
        same.did(),
        "stop first000, rm first000, start new, start old"
    );
    assert_eq!(noted.last(), Some(&Stage::Restoring));

    let mut copy = Fake::with("first000", true);
    copy.refuses = true;
    let (end, _) = run(&copy, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Failed("claude said no".to_owned(), Some(first())));
    assert_eq!(copy.did(), "stop first000, start new, start");
    assert_eq!(copy.running(), ["first000"]);
}

#[test]
fn one_that_never_comes_up_is_undone_too() {
    let fake = Fake::with("first000", true);
    fake.dead.set(true);
    let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
    assert_eq!(
        end,
        End::Failed("it did not start".to_owned(), Some(first()))
    );
    assert_eq!(fake.running(), ["first000"]);
}

#[test]
fn one_that_claude_started_and_does_not_list_can_run() {
    let fake = Fake::with("first000", true);
    fake.hides.set(true);
    let mut plan = plan(Way::Copy);
    let mut note = |_: Stage, _: &Plan| Ok(());
    let end = make(&fake, &mut plan, Stage::Untouched, &mut note);
    let End::NotYet(why) = end else {
        panic!("{end:?}");
    };
    assert!(why.contains("session copy1, and does not list it"), "{why}");
    // Nothing is started beside it, now or by a daemon that starts.
    for stage in [Stage::Starting, Stage::Restoring] {
        let end = make(&fake, &mut plan.clone(), stage, &mut note);
        assert!(matches!(end, End::NotYet(_)), "{end:?}");
    }
    assert_eq!(fake.did(), "stop first000, start new");
    assert_eq!(fake.running(), ["copy1"]);
    // It never came: the person brings the first one back, and nothing is held any more.
    let lost = Fake::with("first000", true).left(Answer::Started("copy1".to_owned()));
    let mut told = plan.clone();
    told.answers = vec!["/answers/0".into()];
    for stage in [Stage::Starting, Stage::Restoring] {
        let end = make(&lost, &mut told.clone(), stage, &mut note);
        let End::Failed(_, Some(session)) = end else {
            panic!("{end:?}");
        };
        assert_eq!(session, "first000");
    }
    assert_eq!(lost.did(), "");
    fake.hides.set(false);
    let end = make(&fake, &mut plan, Stage::Starting, &mut note);
    assert_eq!(end, End::Back("copy1".to_owned()));
}

#[test]
fn the_search_ends_when_the_person_says_that_it_is_gone() {
    for stage in [Stage::Starting, Stage::Restoring] {
        // Put back already, or a start of its own would come first.
        let mut plan = Plan {
            put_back: stage == Stage::Restoring,
            ..plan(Way::Copy)
        };
        plan.answers = vec!["/answers/0".into()];
        let fake = Fake {
            given_up_at: Some(2),
            ..Fake::with("first000", false).left(Answer::Started("copy1".to_owned()))
        };
        let end = make(&fake, &mut plan, stage, &mut |_, _| Ok(()));
        assert!(matches!(end, End::NotYet(_)), "{end:?}");
        assert_eq!(fake.did(), "", "nothing is stopped nor started for it");
        assert!(fake.looks.get() <= 2, "{}", fake.looks.get());
        // One that runs is found all the same.
        let there = Fake {
            given_up_at: Some(1),
            ..Fake::with("first000", false).left(Answer::Started("copy1".to_owned()))
        };
        let there = there.and("copy1", "/w");
        let end = make(&there, &mut plan, stage, &mut |_, _| Ok(()));
        let session = match end {
            End::Back(session) | End::Failed(_, Some(session)) => session,
            other => panic!("{other:?}"),
        };
        assert_eq!(session, "copy1");
    }
}

#[test]
fn a_folder_that_went_is_said_and_nothing_starts_without_it() {
    let did = |way: Way, after: usize, refuses: bool| {
        let mut fake = Fake::with("first000", true);
        (fake.loses_the_folder, fake.refuses) = (Some(after), refuses);
        let (end, _) = run(&fake, way, Stage::Untouched);
        let End::Failed(why, None) = end else {
            panic!("{end:?}");
        };
        assert!(why.contains("its folder /w is gone"), "{why}");
        assert_eq!(fake.running(), [""; 0]);
        fake.did()
    };
    assert_eq!(did(Way::Same, 0, false), "stop first000, rm first000");
    // Given its name, Claude Code would make an empty worktree for the copy.
    assert_eq!(did(Way::Copy, 0, false), "stop first000");
    assert_eq!(did(Way::Copy, 2, true), "stop first000, start new");
}

/// Not to know is no reason to give up, nor to start: it is asked again.
#[test]
fn nothing_starts_while_git_does_not_say_where_it_is() {
    let fake = Fake::with("first000", true);
    fake.mute_git.set(1);
    let mut plan = plan(Way::Copy);
    let mut note = |_: Stage, _: &Plan| Ok(());
    let end = make(&fake, &mut plan, Stage::Untouched, &mut note);
    assert_eq!(end, End::NotYet("git did not answer".to_owned()));
    assert_eq!(fake.did(), "stop first000");
    let end = make(&fake, &mut plan, Stage::Starting, &mut note);
    assert_eq!(end, End::Back("copy1".to_owned()));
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

fn started(short: &str) -> Answer {
    Answer::Started(short.to_owned())
}

#[test]
fn a_daemon_cut_after_the_start_finds_the_copy_in_the_answer_it_left() {
    let fake = Fake::with("first000", false)
        .and("copy1", "/w")
        .left(started("copy1"));
    let (end, _) = run(&fake, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
    assert_eq!(fake.did(), "");

    // Cut before `claude` ran: there is no file.
    let not_yet = Fake::with("first000", false);
    let (end, _) = run(&not_yet, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
    assert_eq!(not_yet.did(), "start new");
}

#[test]
fn an_answer_that_was_cut_does_not_say_that_nothing_started() {
    for way in [Way::Copy, Way::Same] {
        let fake = Fake::with("first000", false).left(Answer::Silent);
        let (end, _) = run(&fake, way, Stage::Starting);
        assert_eq!(end, End::NotYet(SAID_NOTHING.to_owned()));
        assert_eq!(fake.did(), "", "nothing is started beside what may run");
    }
    // The conversation says it, once it had a turn.
    let mut fake = Fake::with("first000", false)
        .and("copy1", "/w")
        .left(Answer::Silent);
    let (end, _) = run(&fake, Way::Copy, Stage::Starting);
    assert!(matches!(end, End::Beside(_)), "{end:?}");
    fake.proven = vec!["copy1".to_owned()];
    let (end, _) = run(&fake, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
    // The person brought it back themselves.
    let back = Fake::with("first000", true).left(Answer::Silent);
    let (end, _) = run(&back, Way::Copy, Stage::Starting);
    assert!(
        matches!(&end, End::Failed(_, Some(at)) if *at == first()),
        "{end:?}"
    );
}

#[test]
fn what_was_answered_is_followed_only_when_nothing_contradicts_it() {
    let scene = || {
        let mut fake = Fake::with("first000", false)
            .and("copy1", "/w")
            .left(started("copy1"));
        // Even with both, it takes the four others.
        fake.proven = vec!["copy1".to_owned()];
        fake
    };
    // Named, and not in its folder: it can come there, so it is waited for.
    let waited = |fake: &Fake, what: &str| {
        let (end, _) = run(fake, Way::Copy, Stage::Starting);
        assert_eq!(end, End::Coming("copy1".to_owned()), "{what}");
        assert_eq!(fake.did(), "", "{what}");
    };
    let refused = |fake: &Fake, what: &str| {
        let (end, _) = run(fake, Way::Copy, Stage::Starting);
        assert!(matches!(end, End::Beside(_)), "{what}: {end:?}");
        assert_eq!(fake.did(), "", "{what}");
    };
    let elsewhere = scene();
    elsewhere.rows.borrow_mut()[1].cwd = Some("/home".into());
    waited(&elsewhere, "in another folder");
    let nowhere = scene();
    nowhere.rows.borrow_mut()[1].cwd = None;
    waited(&nowhere, "its folder is not said");
    // It came.
    elsewhere.rows.borrow_mut()[1].cwd = Some("/w".into());
    let (end, _) = run(&elsewhere, Way::Copy, Stage::Starting);
    assert_eq!(end, End::Back("copy1".to_owned()));
    let shown = scene();
    shown.rows.borrow_mut()[1].background = false;
    refused(&shown, "in a terminal");
    let mut held = scene();
    held.others = vec!["copy1".to_owned()];
    refused(&held, "of another launch");

    // Listed before the stop, it is nobody's copy.
    let old = scene();
    let mut plan = Plan {
        known: vec!["first000".to_owned(), "copy1".to_owned()],
        answers: vec!["/answers/0".into()],
        ..plan(Way::Copy)
    };
    let end = make(&old, &mut plan, Stage::Starting, &mut |_, _| Ok(()));
    assert!(matches!(end, End::Beside(_)), "{end:?}");
    assert_eq!(old.did(), "");
}

#[test]
fn what_runs_before_the_stop_is_written_down_with_it() {
    let fake = Fake::with("first000", true).and("person00", "/home");
    let mut known = Vec::new();
    let mut plan = plan(Way::Copy);
    let end = make(&fake, &mut plan, Stage::Untouched, &mut |stage, plan| {
        if stage == Stage::Stopping {
            known.clone_from(&plan.known);
        }
        Ok(())
    });
    assert_eq!(end, End::Back("copy1".to_owned()));
    assert_eq!(known, ["first000", "person00"]);
}

#[test]
fn a_start_is_written_down_with_its_file_before_it_is_made() {
    let mut fake = Fake::with("first000", true);
    fake.refuses = true;
    let mut noted: Vec<(Stage, usize, usize)> = Vec::new();
    let mut plan = plan(Way::Copy);
    let end = make(&fake, &mut plan, Stage::Untouched, &mut |stage, plan| {
        noted.push((stage, plan.answers.len(), fake.files.borrow().len()));
        Ok(())
    });
    assert_eq!(end, End::Failed("claude said no".to_owned(), Some(first())));
    assert_eq!(
        noted,
        [
            (Stage::Stopping, 0, 0),
            (Stage::Starting, 1, 0),
            (Stage::Restoring, 1, 1),
            (Stage::Restoring, 2, 1),
            (Stage::Restoring, 2, 2),
        ],
        "one file for each try"
    );
}

#[test]
fn a_start_that_did_not_answer_is_looked_for_and_not_made_again() {
    let mut same = Fake::with("first000", true);
    same.cut = true;
    let (end, _) = run(&same, Way::Same, Stage::Untouched);
    assert_eq!(end, End::Back("first000".to_owned()));

    let mut copy = Fake::with("first000", true);
    copy.cut = true;
    copy.proven = vec!["copy1".to_owned()];
    let (end, _) = run(&copy, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Back("copy1".to_owned()));

    let mut mute = Fake::with("first000", true);
    mute.mute = true;
    let mut plan = plan(Way::Copy);
    let mut from = |stage| make(&mute, &mut plan, stage, &mut |_, _| Ok(()));
    assert!(matches!(from(Stage::Untouched), End::NotYet(_)));
    assert!(matches!(from(Stage::Starting), End::NotYet(_)));
    assert_eq!(mute.did(), "stop first000, start new");
}

#[test]
fn a_put_back_that_did_not_answer_is_not_made_again() {
    let fake = Fake::with("first000", false).left(Answer::Silent);
    let mut plan = Plan {
        put_back: true,
        why: Some("claude said no".to_owned()),
        answers: vec!["/answers/0".into()],
        ..plan(Way::Copy)
    };
    let mut from = |fake: &Fake| make(fake, &mut plan, Stage::Restoring, &mut |_, _| Ok(()));
    let end = from(&fake);
    assert!(
        matches!(&end, End::NotYet(why) if why.starts_with("claude said no; ")),
        "{end:?}"
    );
    assert_eq!(fake.did(), "");
    // Cut before it was made: it is made, once.
    let never = Fake::with("first000", false);
    assert_eq!(
        from(&never),
        End::Failed("claude said no".to_owned(), Some(first()))
    );
    assert_eq!(never.did(), "start");
}

#[test]
fn a_copy_listed_elsewhere_is_neither_followed_nor_doubled() {
    let mut fake = Fake::with("first000", true);
    fake.strays = true;
    let (end, _) = run(&fake, Way::Copy, Stage::Untouched);
    assert_eq!(end, End::Coming("copy1".to_owned()));
    assert_eq!(fake.did(), "stop first000, start new");
}

#[test]
fn a_session_of_the_person_is_neither_taken_nor_stopped() {
    // Same name, same folder, and nothing proves whose it is.
    let near = Fake::with("first000", false)
        .and("person00", "/w")
        .left(Answer::Silent);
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
    assert_eq!(end, End::Failed("claude said no".to_owned(), Some(first())));
    assert_eq!(refuses.did(), "stop first000, start new, start");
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
    let put_back = End::Failed("claude said no".to_owned(), Some(first()));
    assert_eq!(from(Stage::Untouched), put_back);
    // The plan says that it was put back: had nobody seen it, it is looked for.
    fake.silent.set(1);
    let silent = End::NotYet("claude said no; no answer".to_owned());
    assert_eq!(from(Stage::Restoring), silent);
    assert_eq!(from(Stage::Restoring), put_back);
    assert_eq!(fake.did(), "stop first000, start new, start");
}

/// `claude rm` removes the temporary files of a session with it.
#[test]
fn a_session_that_wrote_temporary_files_since_is_never_taken_out_of_the_list() {
    let fake = Fake::with("first000", true);
    fake.wrote.set(1);
    let (end, noted) = run(&fake, Way::Same, Stage::Untouched);
    // Stopped, never removed, and started again as it was, under its own id.
    assert!(!fake.did().contains("rm "), "{}", fake.did());
    assert_eq!(fake.did(), "stop first000, start");
    assert_eq!(fake.running(), ["first000"]);
    let End::Failed(why, at) = end else {
        panic!("{end:?}");
    };
    assert!(why.contains("temporary files"), "{why}");
    assert!(why.contains("Nothing was removed"), "{why}");
    assert_eq!(at.as_deref(), Some("first000"));
    assert!(noted.contains(&Stage::Restoring), "{noted:?}");
}
