//! Giving a lead a fresh conversation, step by step (ADR 0080, section 3), and
//! the same steps the other way for the key back (section 5).
//!
//! The order is what holds it together. The fresh session is started and proven
//! before anything moves; everything moves through one function; what was kept
//! is counted before and after; and the session that is left is stopped last,
//! with `claude stop`, and never removed. Each step is written down before it is
//! taken ([`Stage`]), so that a daemon that starts again finishes it.
//!
//! What nobody could see is never taken for something that did not happen: the
//! step stays, and is looked at again ([`End::NotYet`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::count::Count;
use crate::tune::change::{Answer, NotStarted, Row};

/// How far it got, as it is written down before each step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    /// The session is held, and nothing else was touched.
    #[default]
    Held,
    /// The other session is being started.
    Starting,
    /// It is proven: what is kept moves to it.
    Moving,
    /// Everything is there: the session that is left is being stopped.
    Stopping,
}

/// All that the steps need, written down with them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Plan {
    /// The session that has the work, and is left.
    pub(crate) session: String,
    /// The name of the lead: the other session bears it too.
    pub(crate) name: String,
    /// Its launch.
    pub(crate) launch: String,
    /// Where it works.
    pub(crate) folder: PathBuf,
    /// The way back: the earlier conversation that is started again. `None` for
    /// a fresh one.
    pub(crate) earlier: Option<String>,
    /// The options of the fresh session; none on the way back, where Claude Code
    /// gives the ones it saved.
    pub(crate) options: Vec<String>,
    /// The options written on its launch once it is done.
    pub(crate) record_options: Vec<String>,
    /// The options its launch had, written again when everything is put back.
    pub(crate) options_before: Vec<String>,
    /// The files written for the fresh lead.
    pub(crate) handover: PathBuf,
    pub(crate) said: PathBuf,
    pub(crate) brief: PathBuf,
    /// When it was begun.
    pub(crate) at: i64,
    /// The sessions listed before the start: only another one is the fresh one.
    pub(crate) known: Vec<String>,
    /// Where `claude` answers the start.
    pub(crate) answer: Option<PathBuf>,
    /// The start of the id of the session `claude` said it started.
    pub(crate) started: Option<String>,
    /// The session the lead goes on in, once it is proven.
    pub(crate) into: Option<String>,
    /// What was kept for the lead before anything moved.
    pub(crate) count: Option<Count>,
    /// How many temporary files the session that is left had; `None` when nobody
    /// could tell.
    pub(crate) temporary: Option<usize>,
}

/// What the steps do to the world. A trait, so that tests need no Claude Code.
pub(crate) trait Hands {
    /// What is kept for `session`.
    fn count(&self, session: &str) -> Result<Count, String>;
    /// How many temporary files the session of `plan` holds.
    fn temporary(&self, plan: &Plan) -> Option<usize>;
    /// Writes the handover and the brief of `plan`.
    fn write(&self, plan: &Plan) -> Result<(), String>;
    /// Whether every condition still holds; else the sentence of the refusal.
    fn still(&self, plan: &Plan) -> Result<(), String>;
    /// The sessions, stopped ones included.
    fn listed(&self) -> Result<Vec<Row>, String>;
    /// A file nobody used, for the answer of `claude` to the start.
    fn answer_file(&self, plan: &Plan) -> PathBuf;
    /// `claude --bg` with the options of `plan`, or `claude --bg --resume` of its
    /// earlier conversation. Returns the start of the id of what it started.
    fn start(&self, plan: &Plan) -> Result<String, NotStarted>;
    /// What `file` says.
    fn answered(&self, file: &Path) -> Answer;
    /// Whether the session of `row` works in the folder of `plan`.
    fn works_there(&self, row: &Row, plan: &Plan) -> Option<bool>;
    /// Whether `session` is the one of another launch than the one of `plan`.
    fn is_of_another(&self, session: &str, plan: &Plan) -> Result<bool, String>;
    /// Holds `into` too, then gives it everything that is kept for the lead.
    fn move_to(&self, plan: &Plan, into: &str) -> Result<(), String>;
    /// Gives it all back to the session of `plan`.
    fn move_back(&self, plan: &Plan, into: &str) -> Result<(), String>;
    /// `claude stop`. Never `claude rm`.
    fn stop(&self, session: &str) -> Result<(), String>;
    /// Waits.
    fn pause(&self, how_long: Duration);
}

/// How it ended, or where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// The lead goes on in this session, and the one it left is stopped.
    /// `temporary`: how many temporary files that one had before and has after,
    /// when the two differ.
    Done {
        into: String,
        temporary: Option<(Option<usize>, Option<usize>)>,
    },
    /// Nothing moved: the lead goes on where it was.
    Untouched(String),
    /// Everything moved, something was missing, and everything moved back.
    PutBack(String),
    /// Nobody can tell now. The step it reached stays.
    NotYet(String),
}

/// Between two looks.
const LOOK: Duration = Duration::from_millis(300);
/// How many looks a start, or a stop, is given: about twenty seconds.
const LOOKS: usize = 66;
/// How many listings in a row may give no answer.
const SILENT: usize = 3;

/// Writes a stage down, with the plan as it is now.
pub(crate) type Note<'a> = &'a mut dyn FnMut(Stage, &Plan) -> Result<(), String>;

/// Makes the steps of `plan`, from `stage` on: [`Stage::Held`] for a new one, or
/// where a daemon that was cut left it. The session of `plan` is held already.
pub(crate) fn make(hands: &dyn Hands, plan: &mut Plan, stage: Stage, note: Note<'_>) -> End {
    match stage {
        Stage::Held => begin(hands, plan, note),
        Stage::Starting => {
            if plan.started.is_none() {
                match plan.answer.as_deref().map(|file| hands.answered(file)) {
                    None | Some(Answer::NeverRan) => {
                        let why = "volee was cut before it started anything";
                        return End::Untouched(why.to_owned());
                    }
                    Some(Answer::Started(short)) => plan.started = Some(short),
                    Some(Answer::Silent) => {}
                }
            }
            prove(hands, plan, note)
        }
        Stage::Moving => match plan.into.clone() {
            Some(into) => carry(hands, plan, &into, note),
            None => End::Untouched("nothing says which session it was to go on in".to_owned()),
        },
        Stage::Stopping => match plan.into.clone() {
            Some(into) => stop(hands, plan, into),
            None => End::Untouched("nothing says which session it went on in".to_owned()),
        },
    }
}

/// Steps 2 to 5: count, write, look again, start.
fn begin(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    match hands.count(&plan.session) {
        Ok(count) => plan.count = Some(count),
        Err(why) => {
            return End::Untouched(format!("volee cannot count what it keeps for it: {why}"));
        }
    }
    plan.temporary = hands.temporary(plan);
    if let Err(why) = hands.write(plan) {
        return End::Untouched(format!("volee could not write its handover: {why}"));
    }
    // The last look: all of it holds, or nothing is touched.
    if let Err(why) = hands.still(plan) {
        return End::Untouched(why);
    }
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(why) => return End::Untouched(why),
    };
    plan.known = rows.into_iter().map(|row| row.session).collect();
    plan.answer = Some(hands.answer_file(plan));
    if let Err(why) = note(Stage::Starting, plan) {
        return End::Untouched(format!("volee could not write it down: {why}"));
    }
    match hands.start(plan) {
        Ok(short) => plan.started = Some(short),
        Err(NotStarted::Refused(why)) => {
            return End::Untouched(format!("claude did not start it: {why}"));
        }
        // It may have started one all the same: it is looked for.
        Err(NotStarted::NoAnswer(why)) => tracing::warn!(why, "a start said nothing"),
    }
    prove(hands, plan, note)
}

/// What a listing shows of the session `plan` was started in.
enum Found {
    /// It runs, and everything says that it is the one.
    Proven(String),
    /// The one `claude` named runs, and something contradicts it.
    Wrong(String, &'static str),
    None,
    Unknown(String),
}

fn find(hands: &dyn Hands, plan: &Plan) -> Found {
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(why) => return Found::Unknown(why),
    };
    let runs = rows.iter().filter(|row| row.pid.is_some());
    // The way back: the earlier conversation runs again, under its own id.
    if let Some(earlier) = &plan.earlier {
        let back = runs.clone().find(|row| row.session == *earlier);
        return back.map_or(Found::None, |row| Found::Proven(row.session.clone()));
    }
    let short = plan.started.as_deref().filter(|short| !short.is_empty());
    for row in runs.filter(|row| row.session != plan.session) {
        let named = short.is_some_and(|short| row.session.starts_with(short));
        // With no answer of `claude`, only its name can point at it.
        let by_name = short.is_none() && row.name.as_deref() == Some(plan.name.as_str());
        if !named && !by_name {
            continue;
        }
        let wrong = if plan.known.contains(&row.session) {
            Some("it was listed before the start")
        } else if !row.background {
            Some("it does not run in the background")
        } else if hands.works_there(row, plan) != Some(true) {
            Some("it is not listed in the folder of the lead")
        } else {
            match hands.is_of_another(&row.session, plan) {
                Ok(false) => None,
                Ok(true) => Some("it is the session of another launch"),
                Err(why) => return Found::Unknown(why),
            }
        };
        match wrong {
            None => return Found::Proven(row.session.clone()),
            // Only what `claude` named is known to be volee's to stop.
            Some(why) if named => return Found::Wrong(row.session.clone(), why),
            Some(_) => {}
        }
    }
    Found::None
}

/// Step 6: the session that was started is listed, and is the one.
fn prove(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    let mut silent = 0;
    let mut last = Found::None;
    for _ in 0..LOOKS {
        last = find(hands, plan);
        match &last {
            Found::Proven(_) => break,
            Found::Unknown(_) => silent += 1,
            Found::Wrong(..) | Found::None => silent = 0,
        }
        if silent == SILENT {
            break;
        }
        hands.pause(LOOK);
    }
    match last {
        Found::Proven(into) => {
            plan.into = Some(into.clone());
            if let Err(why) = note(Stage::Moving, plan) {
                give_up(hands, plan, &into);
                return End::Untouched(format!("volee could not write it down: {why}"));
            }
            carry(hands, plan, &into, note)
        }
        Found::Wrong(session, why) => {
            give_up(hands, plan, &session);
            End::Untouched(format!(
                "the session claude started is not proven to be it ({why}): it was stopped"
            ))
        }
        Found::None => End::Untouched("the other conversation did not start".to_owned()),
        Found::Unknown(why) => End::NotYet(why),
    }
}

/// Stops what was started for nothing. Never the session of the lead, nor on the
/// way back the earlier conversation, which was only resumed.
fn give_up(hands: &dyn Hands, plan: &Plan, started: &str) {
    if started == plan.session {
        return;
    }
    if let Err(why) = hands.stop(started) {
        tracing::warn!(
            why,
            started,
            "a session started for nothing was not stopped"
        );
    }
}

/// Steps 7 and 8: everything moves, and is counted again.
fn carry(hands: &dyn Hands, plan: &mut Plan, into: &str, note: Note<'_>) -> End {
    if let Err(why) = hands.move_to(plan, into) {
        return End::NotYet(format!("what is kept for it did not move: {why}"));
    }
    let after = match hands.count(into) {
        Ok(after) => after,
        Err(why) => return End::NotYet(format!("volee cannot count what moved: {why}")),
    };
    if let Some(missing) = plan.count.as_ref().and_then(|before| before.lacks(&after)) {
        if let Err(why) = hands.move_back(plan, into) {
            return End::NotYet(format!(
                "{missing} did not move, and it was not put back: {why}"
            ));
        }
        give_up(hands, plan, into);
        return End::PutBack(format!(
            "put back: {missing} was not found on the fresh one"
        ));
    }
    if let Err(why) = note(Stage::Stopping, plan) {
        return End::NotYet(format!("volee could not write it down: {why}"));
    }
    stop(hands, plan, into.to_owned())
}

/// Step 9: the session that is left is stopped, last, and stays listed.
fn stop(hands: &dyn Hands, plan: &Plan, into: String) -> End {
    if let Err(why) = hands.stop(&plan.session) {
        tracing::warn!(why, session = plan.session, "claude stop failed");
    }
    let mut silent = 0;
    for _ in 0..LOOKS {
        match hands.listed() {
            Ok(rows) => {
                silent = 0;
                let runs = |row: &Row| row.session == plan.session && row.pid.is_some();
                if !rows.iter().any(runs) {
                    let after = hands.temporary(plan);
                    let temporary = (after != plan.temporary).then_some((plan.temporary, after));
                    return End::Done { into, temporary };
                }
            }
            Err(_) => silent += 1,
        }
        if silent == SILENT {
            break;
        }
        hands.pause(LOOK);
    }
    End::NotYet("the conversation it left was told to stop, and is still seen running".to_owned())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;

    /// A machine with a lead `old`, where `claude` starts `new` when asked.
    struct World {
        rows: RefCell<Vec<Row>>,
        /// What happened, in order.
        log: RefCell<Vec<String>>,
        still: RefCell<Result<(), String>>,
        refuses: Cell<bool>,
        /// The folder the session that starts is listed in.
        starts_in: RefCell<PathBuf>,
        of_another: Cell<bool>,
        /// What the fresh session is found to hold after the move.
        after: Cell<Option<Count>>,
        /// The session that has the work.
        has: RefCell<String>,
        listing_fails: Cell<bool>,
        stop_fails: Cell<bool>,
    }

    fn row(session: &str, runs: bool) -> Row {
        Row {
            session: session.to_owned(),
            name: Some("chief".to_owned()),
            cwd: Some(PathBuf::from("/home/work")),
            background: true,
            pid: runs.then_some(7),
        }
    }

    const KEPT: Count = Count {
        launches: 1,
        under: 2,
        actions: 3,
        roles: 1,
        reports: 1,
        notices: 0,
        asides: 0,
        letters: 1,
        choices: 1,
    };

    impl World {
        fn new() -> Self {
            Self {
                rows: RefCell::new(vec![row("old-1111", true), row("else-2222", true)]),
                log: RefCell::default(),
                still: RefCell::new(Ok(())),
                refuses: Cell::new(false),
                starts_in: RefCell::new(PathBuf::from("/home/work")),
                of_another: Cell::new(false),
                after: Cell::new(None),
                has: RefCell::new("old-1111".to_owned()),
                listing_fails: Cell::new(false),
                stop_fails: Cell::new(false),
            }
        }

        fn did(&self, what: impl Into<String>) {
            self.log.borrow_mut().push(what.into());
        }

        fn log(&self) -> Vec<String> {
            self.log.borrow().clone()
        }

        fn runs(&self, session: &str) -> bool {
            let rows = self.rows.borrow();
            rows.iter()
                .any(|row| row.session == session && row.pid.is_some())
        }
    }

    impl Hands for World {
        fn count(&self, session: &str) -> Result<Count, String> {
            self.did(format!("count {session}"));
            if *self.has.borrow() != session {
                return Ok(Count::default());
            }
            Ok(self
                .after
                .get()
                .filter(|_| session != "old-1111")
                .unwrap_or(KEPT))
        }

        fn temporary(&self, _: &Plan) -> Option<usize> {
            Some(2)
        }

        fn write(&self, _: &Plan) -> Result<(), String> {
            self.did("write");
            Ok(())
        }

        fn still(&self, _: &Plan) -> Result<(), String> {
            self.still.borrow().clone()
        }

        fn listed(&self) -> Result<Vec<Row>, String> {
            if self.listing_fails.get() {
                return Err("claude does not answer".to_owned());
            }
            Ok(self.rows.borrow().clone())
        }

        fn answer_file(&self, _: &Plan) -> PathBuf {
            PathBuf::from("/answers/1")
        }

        fn start(&self, plan: &Plan) -> Result<String, NotStarted> {
            if self.refuses.get() {
                return Err(NotStarted::Refused("no".to_owned()));
            }
            let mut rows = self.rows.borrow_mut();
            if let Some(earlier) = &plan.earlier {
                self.did(format!("resume {earlier}"));
                let row = rows.iter_mut().find(|row| row.session == *earlier);
                row.unwrap().pid = Some(9);
                return Ok(earlier.chars().take(8).collect());
            }
            self.did("start");
            let mut new = row("new-3333", true);
            new.cwd = Some(self.starts_in.borrow().clone());
            rows.push(new);
            Ok("new-3333".to_owned())
        }

        fn answered(&self, _: &Path) -> Answer {
            Answer::NeverRan
        }

        fn works_there(&self, row: &Row, plan: &Plan) -> Option<bool> {
            Some(row.cwd.as_deref()? == plan.folder)
        }

        fn is_of_another(&self, _: &str, _: &Plan) -> Result<bool, String> {
            Ok(self.of_another.get())
        }

        fn move_to(&self, plan: &Plan, into: &str) -> Result<(), String> {
            self.did(format!("move {} -> {into}", plan.session));
            into.clone_into(&mut self.has.borrow_mut());
            Ok(())
        }

        fn move_back(&self, plan: &Plan, into: &str) -> Result<(), String> {
            self.did(format!("back {into} -> {}", plan.session));
            plan.session.clone_into(&mut self.has.borrow_mut());
            Ok(())
        }

        fn stop(&self, session: &str) -> Result<(), String> {
            self.did(format!("stop {session}"));
            if self.stop_fails.get() {
                return Err("no".to_owned());
            }
            let mut rows = self.rows.borrow_mut();
            for row in rows.iter_mut().filter(|row| row.session == session) {
                row.pid = None;
            }
            Ok(())
        }

        fn pause(&self, _: Duration) {}
    }

    fn plan() -> Plan {
        Plan {
            session: "old-1111".to_owned(),
            name: "chief".to_owned(),
            launch: "L".to_owned(),
            folder: PathBuf::from("/home/work"),
            ..Plan::default()
        }
    }

    /// Makes `plan` from `stage`, and returns the stages that were written down.
    fn made(world: &World, plan: &mut Plan, stage: Stage) -> (End, Vec<Stage>) {
        let mut noted = Vec::new();
        let end = make(world, plan, stage, &mut |stage, _| {
            noted.push(stage);
            Ok(())
        });
        (end, noted)
    }

    #[test]
    fn the_old_conversation_is_stopped_last_and_never_removed() {
        let world = World::new();
        let mut plan = plan();
        let (end, noted) = made(&world, &mut plan, Stage::Held);
        let into = "new-3333".to_owned();
        assert_eq!(
            end,
            End::Done {
                into,
                temporary: None
            }
        );
        assert_eq!(noted, [Stage::Starting, Stage::Moving, Stage::Stopping]);
        assert_eq!(
            world.log(),
            [
                "count old-1111",
                "write",
                "start",
                "move old-1111 -> new-3333",
                "count new-3333",
                "stop old-1111",
            ]
        );
        // It stays listed, stopped; the fresh one runs; nobody else was touched.
        assert!(!world.runs("old-1111") && world.runs("new-3333") && world.runs("else-2222"));
        assert_eq!(world.rows.borrow().len(), 3);
        assert_eq!(plan.known, ["old-1111", "else-2222"]);
        assert_eq!(plan.count, Some(KEPT));
    }

    #[test]
    fn a_condition_that_no_longer_holds_ends_it_before_anything_is_started() {
        let world = World::new();
        *world.still.borrow_mut() = Err("not replaced: you are writing to it".to_owned());
        let (end, noted) = made(&world, &mut plan(), Stage::Held);
        assert_eq!(
            end,
            End::Untouched("not replaced: you are writing to it".to_owned())
        );
        assert_eq!(noted, []);
        assert_eq!(world.log(), ["count old-1111", "write"]);
        assert!(world.runs("old-1111"));
    }

    #[test]
    fn a_start_that_fails_costs_nothing() {
        let world = World::new();
        world.refuses.set(true);
        let (end, _) = made(&world, &mut plan(), Stage::Held);
        assert_eq!(
            end,
            End::Untouched("claude did not start it: no".to_owned())
        );
        assert!(world.runs("old-1111"));
        assert!(
            !world
                .log()
                .iter()
                .any(|did| did.starts_with("stop") || did.starts_with("move"))
        );
    }

    #[test]
    fn a_session_that_is_not_proven_is_stopped_and_nothing_moves() {
        for case in 0..2 {
            let world = World::new();
            if case == 0 {
                *world.starts_in.borrow_mut() = PathBuf::from("/elsewhere");
            } else {
                world.of_another.set(true);
            }
            let (end, noted) = made(&world, &mut plan(), Stage::Held);
            assert!(
                matches!(&end, End::Untouched(why) if why.contains("not proven")),
                "{end:?}"
            );
            assert_eq!(noted, [Stage::Starting]);
            assert!(world.runs("old-1111") && !world.runs("new-3333"));
            assert!(!world.log().iter().any(|did| did.starts_with("move")));
        }
    }

    #[test]
    fn what_is_missing_on_the_fresh_one_puts_everything_back() {
        let world = World::new();
        world.after.set(Some(Count { letters: 0, ..KEPT }));
        let (end, noted) = made(&world, &mut plan(), Stage::Held);
        assert_eq!(
            end,
            End::PutBack(
                "put back: the messages that waited for it (0 of 1) was not found on the fresh one"
                    .to_owned()
            )
        );
        assert_eq!(noted, [Stage::Starting, Stage::Moving]);
        assert_eq!(*world.has.borrow(), "old-1111");
        // The old one was never stopped; the fresh one is.
        assert!(world.runs("old-1111") && !world.runs("new-3333"));
        let log = world.log();
        assert_eq!(
            log[log.len() - 2..],
            ["back new-3333 -> old-1111", "stop new-3333"]
        );
    }

    #[test]
    fn a_daemon_that_was_cut_finishes_from_the_step_it_wrote_down() {
        // Cut before `claude` ran: nothing was touched.
        let world = World::new();
        let mut cut = Plan {
            answer: Some(PathBuf::from("/answers/1")),
            ..plan()
        };
        let (end, _) = made(&world, &mut cut, Stage::Starting);
        assert!(matches!(end, End::Untouched(_)));
        assert_eq!(world.log(), Vec::<String>::new());

        // Cut once the fresh one was proven: it moves, counts and stops.
        let world = World::new();
        world.rows.borrow_mut().push(row("new-3333", true));
        let mut moving = Plan {
            into: Some("new-3333".to_owned()),
            count: Some(KEPT),
            ..plan()
        };
        let (end, noted) = made(&world, &mut moving, Stage::Moving);
        assert!(matches!(end, End::Done { .. }));
        assert_eq!(noted, [Stage::Stopping]);
        assert_eq!(
            world.log(),
            [
                "move old-1111 -> new-3333",
                "count new-3333",
                "stop old-1111"
            ]
        );

        // Cut before the stop: only the stop is left.
        let world = World::new();
        world.rows.borrow_mut().push(row("new-3333", true));
        let (end, noted) = made(&world, &mut moving, Stage::Stopping);
        assert!(matches!(end, End::Done { .. }));
        assert_eq!(noted, []);
        assert_eq!(world.log(), ["stop old-1111"]);
    }

    #[test]
    fn what_nobody_can_see_is_looked_at_again() {
        let world = World::new();
        world.rows.borrow_mut().push(row("new-3333", true));
        world.stop_fails.set(true);
        let mut moving = Plan {
            into: Some("new-3333".to_owned()),
            count: Some(KEPT),
            ..plan()
        };
        let (end, _) = made(&world, &mut moving, Stage::Stopping);
        assert!(matches!(&end, End::NotYet(why) if why.contains("still seen running")));

        let world = World::new();
        world.listing_fails.set(true);
        let mut started = Plan {
            started: Some("new-3333".to_owned()),
            ..plan()
        };
        let (end, _) = made(&world, &mut started, Stage::Starting);
        assert_eq!(end, End::NotYet("claude does not answer".to_owned()));
    }

    #[test]
    fn the_way_back_resumes_the_earlier_conversation_and_stops_the_fresh_one() {
        let world = World::new();
        *world.rows.borrow_mut() = vec![row("old-1111", false), row("new-3333", true)];
        *world.has.borrow_mut() = "new-3333".to_owned();
        let mut back = Plan {
            session: "new-3333".to_owned(),
            earlier: Some("old-1111".to_owned()),
            ..plan()
        };
        let (end, _) = made(&world, &mut back, Stage::Held);
        let into = "old-1111".to_owned();
        assert_eq!(
            end,
            End::Done {
                into,
                temporary: None
            }
        );
        let log = world.log();
        assert!(log.contains(&"resume old-1111".to_owned()), "{log:?}");
        assert!(
            log.contains(&"move new-3333 -> old-1111".to_owned()),
            "{log:?}"
        );
        assert_eq!(log.last().map(String::as_str), Some("stop new-3333"));
        assert!(world.runs("old-1111") && !world.runs("new-3333"));
    }
}
