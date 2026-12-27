//! Stopping one agent and starting it again with other options (ADR 0067).
//!
//! Measured on Claude Code 2.1.358. Its background service starts a session it
//! knows with the options it saved, and answers any option given with a copy
//! under another id. So a session launched without `-w` is first taken out of
//! its list (`claude rm`), and goes on under the same id. One launched with
//! `-w` never is, because `claude rm` can remove its worktree: it goes on in a
//! copy, and the first session stays stopped, as the way back.
//!
//! Each step is written down before it is made ([`Stage`]), so that a daemon
//! that starts again finishes it. A change that fails is undone once.
//!
//! Three rules hold everywhere here. What nobody could see is not taken for
//! something that did not happen: the step stays, and is looked at again
//! ([`End::NotYet`], [`End::Beside`]). A session is known by its id, or proven by its process,
//! never by its name. And volee stops only the session of the change, and the
//! one `claude` said it started for it.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use volee_proto::tune::Way;

/// How far a change got, as it is written down before each step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    /// Nothing was touched.
    #[default]
    Untouched,
    /// The session is being stopped, and is not started yet.
    Stopping,
    /// It is being started with the new options.
    Starting,
    /// It is being started with the ones it had.
    Restoring,
}

/// All that a change needs, written down with it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Plan {
    /// The session.
    pub(crate) session: String,
    /// Its name.
    pub(crate) name: String,
    /// Its process, before it was told to stop.
    pub(crate) pid: Option<u32>,
    /// The launch it comes from, which what it runs carries.
    pub(crate) launch: String,
    /// How its conversation goes on.
    pub(crate) way: Way,
    /// Where `claude` is run: the main checkout when `-w` is given.
    pub(crate) from: PathBuf,
    /// Where the agent works.
    pub(crate) folder: PathBuf,
    /// The branch checked out there, when it is known.
    pub(crate) branch: Option<String>,
    /// The options it starts with.
    pub(crate) with: Vec<String>,
    /// The options it had.
    pub(crate) before: Vec<String>,
    /// The files these options name.
    pub(crate) files: Vec<PathBuf>,
    /// It undoes a change: what Claude Code saved is what was wrong.
    pub(crate) undoes: bool,
    /// The sessions listed before it was started: another one can be its copy.
    pub(crate) known: Vec<String>,
    /// The start of the id of the session `claude` said it started last.
    pub(crate) started: Option<String>,
    /// That start was the one that puts it back.
    pub(crate) put_back: bool,
    /// Why it is put back.
    pub(crate) why: Option<String>,
}

/// A session, as Claude Code lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) session: String,
    pub(crate) name: Option<String>,
    pub(crate) cwd: Option<PathBuf>,
    /// Its process, while it runs.
    pub(crate) pid: Option<u32>,
}

impl Row {
    fn runs(&self) -> bool {
        self.pid.is_some()
    }
}

/// Why `claude` says of no session that it started it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NotStarted {
    /// It refused.
    Refused(String),
    /// It did not answer, or not in words volee reads: it may have started one.
    NoAnswer(String),
}

/// What a change does to the world. A trait, so that tests need no Claude Code.
pub(crate) trait Hands {
    /// What is missing to start `plan`: the program, a folder, a file, the
    /// branch.
    fn missing(&self, plan: &Plan) -> Option<String>;
    /// The sessions, stopped ones included.
    fn listed(&self) -> Result<Vec<Row>, String>;
    /// `claude stop`.
    fn stop(&self, session: &str) -> Result<(), String>;
    /// `claude rm`, never forced.
    fn forget(&self, session: &str) -> Result<(), String>;
    /// `claude --bg --resume`, with `options` or none. Returns the start of the
    /// id of the session it started.
    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, NotStarted>;
    /// Whether the folder of `plan` is there.
    fn folder_is_there(&self, plan: &Plan) -> bool;
    /// Whether the session of `row` works in the folder of `plan`, as far as it
    /// can be told.
    fn works_there(&self, row: &Row, plan: &Plan) -> bool;
    /// Whether the process of `row` proves that it goes on with the
    /// conversation of `plan`. A name proves nothing.
    fn goes_on_from(&self, row: &Row, plan: &Plan) -> bool;
    /// Whether `claude` still runs in the process `pid`; `None` when the system
    /// does not say.
    fn lives(&self, pid: u32) -> Option<bool>;
    /// Waits.
    fn pause(&self, how_long: Duration);
}

/// How a change ended, or where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// It runs with the new options, in this session.
    Back(String),
    /// Nothing was touched, and it was seen running.
    Untouched(String),
    /// Nothing was touched, and it was not seen running: to be looked at again
    /// from the start.
    Later(String),
    /// It was told to stop, and was still seen running after a while. It can
    /// stop yet.
    StillRuns(String),
    /// Nothing says what became of it. The step it reached stays, and it is
    /// looked at again from there.
    NotYet(String),
    /// A session runs in its folder that volee cannot tell: it neither stops it
    /// nor starts another beside it.
    Beside(String),
    /// It failed after the stop. The session it runs in with the settings it
    /// had, or `None`: it was seen not running.
    Failed(String, Option<String>),
}

/// How long the background service takes to see that a session is gone: before
/// that, it starts a copy even of a session given no option.
const SETTLE: Duration = Duration::from_secs(5);
/// Between two looks.
const LOOK: Duration = Duration::from_millis(300);
/// How many looks a stop, or a start, is given: about twenty seconds.
const LOOKS: usize = 66;
/// How many listings in a row may give no answer: each can take a minute.
const SILENT: usize = 3;

/// Writes a stage down, with the plan as it is now.
pub(crate) type Note<'a> = &'a mut dyn FnMut(Stage, &Plan) -> Result<(), String>;

/// What is seen of a session. Not to know is not to see it stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    Runs,
    Stopped,
    Unknown(String),
}

/// `pid` is the process `session` had: a listing can miss a session that runs.
fn see(hands: &dyn Hands, session: &str, pid: Option<u32>) -> Seen {
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(why) => return Seen::Unknown(why),
    };
    match (rows.iter().find(|row| row.session == session), pid) {
        (Some(row), _) if row.runs() => Seen::Runs,
        (Some(_), _) | (None, None) => Seen::Stopped,
        (None, Some(pid)) => match hands.lives(pid) {
            Some(false) => Seen::Stopped,
            Some(true) => Seen::Unknown("its process is there, but not listed".to_owned()),
            None => Seen::Unknown("the system does not say which programs run".to_owned()),
        },
    }
}

/// Waits until `session` is seen stopped. Else what was seen of it last.
fn stops(hands: &dyn Hands, session: &str, pid: Option<u32>) -> Seen {
    let mut silent = 0;
    let mut last = Seen::Unknown("nobody looked".to_owned());
    for _ in 0..LOOKS {
        last = see(hands, session, pid);
        match &last {
            Seen::Stopped => break,
            Seen::Runs => silent = 0,
            Seen::Unknown(_) => silent += 1,
        }
        if silent == SILENT {
            break;
        }
        hands.pause(LOOK);
    }
    last
}

/// What was found of the session `plan` was started in.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Found {
    /// It runs, and it is known by its id or proven by its process.
    Runs(String),
    /// Another one runs in its folder under its name, and nothing proves whose
    /// it is: it can be the person's.
    Unsure(String),
    /// The first session of a copy runs again: not by volee.
    First,
    /// None runs.
    None,
    Unknown(String),
}

fn find(hands: &dyn Hands, plan: &Plan) -> Found {
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(why) => return Found::Unknown(why),
    };
    let first = |row: &&Row| row.session == plan.session;
    let new = |row: &&Row| !first(row) && !plan.known.contains(&row.session);
    let runs = || rows.iter().filter(|row| row.runs());
    let said = |row: &&Row| {
        let short = plan.started.as_deref().filter(|short| !short.is_empty());
        short.is_some_and(|short| row.session.starts_with(short))
    };
    if let Some(row) = runs().find(|row| said(row) && (first(row) || new(row))) {
        return Found::Runs(row.session.clone());
    }
    if plan.way == Way::Same {
        return match runs().find(first) {
            Some(row) => Found::Runs(row.session.clone()),
            None => Found::None,
        };
    }
    let near = || {
        runs()
            .filter(new)
            .filter(|row| row.name.as_deref() == Some(&*plan.name) && hands.works_there(row, plan))
    };
    if let Some(row) = near().find(|row| hands.goes_on_from(row, plan)) {
        return Found::Runs(row.session.clone());
    }
    if let Some(row) = near().next() {
        return Found::Unsure(row.session.clone());
    }
    if runs().any(|row| first(&row)) {
        return Found::First;
    }
    Found::None
}

/// Waits until the session `plan` was started in runs. Else what was found last.
fn comes(hands: &dyn Hands, plan: &Plan) -> Found {
    let mut silent = 0;
    let mut last = Found::None;
    for _ in 0..LOOKS {
        last = find(hands, plan);
        match &last {
            Found::Runs(_) => break,
            Found::Unknown(_) => silent += 1,
            _ => silent = 0,
        }
        if silent == SILENT {
            break;
        }
        hands.pause(LOOK);
    }
    last
}

fn unsure(session: &str) -> String {
    let short: String = session.chars().take(8).collect();
    format!("a session {short} runs in its folder, and volee cannot tell whose it is")
}

/// Makes the change of `plan`, from `stage` on: [`Stage::Untouched`] for a new
/// one, or where it was left.
pub(crate) fn make(hands: &dyn Hands, plan: &mut Plan, stage: Stage, note: Note<'_>) -> End {
    match stage {
        Stage::Untouched => {
            let rows = match hands.listed() {
                Ok(rows) => rows,
                Err(why) => return End::Later(why),
            };
            let row = rows.into_iter().find(|row| row.session == plan.session);
            plan.pid = row.and_then(|row| row.pid);
            if plan.pid.is_none() {
                return End::Later("Claude Code does not list it as running now".to_owned());
            }
            // All that can be known is known before anything is touched.
            if let Some(what) = hands.missing(plan) {
                return End::Untouched(what);
            }
            if let Err(why) = note(Stage::Stopping, plan) {
                return End::Untouched(format!("volee could not write it down: {why}"));
            }
            if let Err(why) = hands.stop(&plan.session) {
                tracing::warn!(why, session = plan.session, "claude stop failed");
            }
            stop_and_go_on(hands, plan, note)
        }
        // It was told to stop, or volee was cut right before: it is not told
        // twice, since it can be at work again.
        Stage::Stopping => stop_and_go_on(hands, plan, note),
        Stage::Starting => {
            hands.pause(SETTLE);
            match find(hands, plan) {
                // `claude` was cut before it said what it started.
                Found::None if plan.started.is_none() => start(hands, plan, note),
                found => ended(hands, plan, found, "it did not start".to_owned(), note),
            }
        }
        Stage::Restoring => {
            let why = "volee was cut while it put it back".to_owned();
            let why = plan.why.clone().unwrap_or(why);
            restore(hands, plan, why, note)
        }
    }
}

fn stop_and_go_on(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    match stops(hands, &plan.session, plan.pid) {
        Seen::Stopped => {}
        Seen::Runs => return End::StillRuns("it does not stop".to_owned()),
        Seen::Unknown(why) => return End::NotYet(why),
    }
    match plan.way {
        Way::Same => {
            // Right before: a session that runs is never taken out.
            let known = match hands.listed() {
                Ok(rows) => rows
                    .into_iter()
                    .find(|row| row.session == plan.session)
                    .map(|row| row.runs()),
                Err(why) => return End::NotYet(why),
            };
            if known == Some(true) {
                return End::Failed(STARTED_BY_ANOTHER.to_owned(), Some(plan.session.clone()));
            }
            if known == Some(false)
                && let Err(why) = hands.forget(&plan.session)
            {
                return restore(hands, plan, why, note);
            }
            if !hands.folder_is_there(plan) {
                let why = format!("its folder {} is gone", plan.folder.display());
                return End::Failed(why, None);
            }
        }
        Way::Copy => hands.pause(SETTLE),
    }
    start(hands, plan, note)
}

const STARTED_BY_ANOTHER: &str = "somebody started it meanwhile";

fn start(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    match hands.listed() {
        // One session at a time in a folder.
        Ok(rows) if rows.iter().any(|r| r.session == plan.session && r.runs()) => {
            return End::Failed(STARTED_BY_ANOTHER.to_owned(), Some(plan.session.clone()));
        }
        Ok(rows) => plan.known = rows.into_iter().map(|row| row.session).collect(),
        Err(why) => return End::NotYet(why),
    }
    plan.started = None;
    if let Err(why) = note(Stage::Starting, plan) {
        return restore(hands, plan, why, note);
    }
    let why = match hands.start(plan, &plan.with) {
        Ok(short) => {
            said(plan, short, Stage::Starting, note);
            "it did not start".to_owned()
        }
        Err(NotStarted::Refused(why)) => return restore(hands, plan, why, note),
        Err(NotStarted::NoAnswer(why)) => why,
    };
    let found = comes(hands, plan);
    ended(hands, plan, found, why, note)
}

/// Writes down the session `claude` said it started. Lost, the session is still
/// looked for by its process.
fn said(plan: &mut Plan, short: String, stage: Stage, note: Note<'_>) {
    plan.started = Some(short);
    if let Err(error) = note(stage, plan) {
        tracing::warn!(error, "cannot write down the session that was started");
    }
}

/// How a start with the new options ended, from what was `found` of it.
fn ended(hands: &dyn Hands, plan: &mut Plan, found: Found, why: String, note: Note<'_>) -> End {
    match found {
        Found::Runs(session) if plan.way == Way::Same && session != plan.session => {
            let why = "Claude Code started a copy of it".to_owned();
            restore(hands, plan, why, note)
        }
        Found::Runs(session) => End::Back(session),
        Found::Unsure(session) => End::Beside(unsure(&session)),
        Found::Unknown(why) => End::NotYet(why),
        Found::First => End::Failed(STARTED_BY_ANOTHER.to_owned(), Some(plan.session.clone())),
        Found::None => restore(hands, plan, why, note),
    }
}

/// Starts it again as it was, once. `why` is what failed.
fn restore(hands: &dyn Hands, plan: &mut Plan, why: String, note: Note<'_>) -> End {
    plan.why = Some(why.clone());
    if let Err(error) = note(Stage::Restoring, plan) {
        tracing::warn!(error, "cannot write down that an agent is put back");
    }
    // Whatever was started of it goes first: never two sessions in a folder.
    match find(hands, plan) {
        Found::Runs(session) if plan.put_back || session == plan.session => {
            return End::Failed(why, Some(session));
        }
        Found::First => return End::Failed(why, Some(plan.session.clone())),
        Found::Runs(copy) => {
            // Only the one `claude` named: volee stops no session of the person.
            let named = plan.started.as_ref();
            if !named.is_some_and(|short| copy.starts_with(short.as_str())) {
                return End::Failed(why, Some(copy));
            }
            if let Err(error) = hands.stop(&copy) {
                tracing::warn!(error, copy, "a copy was not stopped");
            }
            match stops(hands, &copy, None) {
                Seen::Stopped => {}
                Seen::Runs => return End::NotYet(format!("{why}, and its copy does not stop")),
                Seen::Unknown(silent) => return End::NotYet(format!("{why}; {silent}")),
            }
        }
        Found::Unsure(session) => return End::Beside(format!("{why}; {}", unsure(&session))),
        Found::Unknown(silent) => return End::NotYet(format!("{why}; {silent}")),
        Found::None if plan.put_back && plan.started.is_some() => {
            return End::Failed(format!("{why}; put back, it did not start"), None);
        }
        Found::None => {}
    }
    hands.pause(SETTLE);
    match hands.listed() {
        Ok(rows) => plan.known = rows.into_iter().map(|row| row.session).collect(),
        Err(silent) => return End::NotYet(format!("{why}; {silent}")),
    }
    // Known to the service, it wakes with the options that were saved, and any
    // option would start a copy. When these are the wrong ones, a copy it is.
    let saved = plan.known.contains(&plan.session) && !plan.undoes;
    let options = if saved {
        Vec::new()
    } else {
        plan.before.clone()
    };
    plan.started = None;
    plan.put_back = true;
    if let Err(error) = note(Stage::Restoring, plan) {
        tracing::warn!(error, "cannot write down that an agent is put back");
    }
    let mut not = "it did not start".to_owned();
    match hands.start(plan, &options) {
        Ok(short) => said(plan, short, Stage::Restoring, note),
        Err(NotStarted::Refused(error)) => {
            return End::Failed(
                format!("{why}; and it could not be put back: {error}"),
                None,
            );
        }
        Err(NotStarted::NoAnswer(error)) => not = error,
    }
    match comes(hands, plan) {
        Found::Runs(session) => End::Failed(why, Some(session)),
        Found::First => End::Failed(why, Some(plan.session.clone())),
        Found::Unsure(session) => End::Beside(format!("{why}; {}", unsure(&session))),
        Found::Unknown(silent) => End::NotYet(format!("{why}; {silent}")),
        Found::None => End::Failed(format!("{why}; put back, {not}"), None),
    }
}

#[cfg(test)]
mod tests;
