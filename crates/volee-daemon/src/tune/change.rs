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
pub(crate) struct Plan {
    /// The session.
    pub(crate) session: String,
    /// Its name.
    pub(crate) name: String,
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
    /// The sessions listed before it was started: another one is its copy.
    #[serde(default)]
    pub(crate) known: Vec<String>,
}

/// A session, as Claude Code lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) session: String,
    pub(crate) name: Option<String>,
    pub(crate) cwd: Option<PathBuf>,
    pub(crate) runs: bool,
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
    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, String>;
    /// Whether the folder of `plan` is there.
    fn folder_is_there(&self, plan: &Plan) -> bool;
    /// Waits.
    fn pause(&self, how_long: Duration);
}

/// How a change ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// It runs with the new options, in this session.
    Back(String),
    /// Nothing was touched, and it runs as before.
    Untouched(String),
    /// It failed after the stop. Whether it runs as before.
    Failed(String, bool),
}

/// How long the background service takes to see that a session is gone: before
/// that, it starts a copy even of a session given no option.
const SETTLE: Duration = Duration::from_secs(5);
/// Between two looks.
const LOOK: Duration = Duration::from_millis(300);
/// How many looks a stop, or a start, is given: about twenty seconds.
const LOOKS: usize = 66;

/// Writes a stage down, with the plan as it is now.
pub(crate) type Note<'a> = &'a mut dyn FnMut(Stage, &Plan) -> Result<(), String>;

fn row(hands: &dyn Hands, session: &str) -> Result<Option<Row>, String> {
    let rows = hands.listed()?;
    Ok(rows.into_iter().find(|row| row.session == session))
}

fn runs(hands: &dyn Hands, session: &str) -> Result<bool, String> {
    Ok(row(hands, session)?.is_some_and(|row| row.runs))
}

/// Waits until `session` runs, or does not. `false` when it never came to that,
/// or Claude Code never said.
fn becomes(hands: &dyn Hands, session: &str, running: bool) -> bool {
    for _ in 0..LOOKS {
        if runs(hands, session) == Ok(running) {
            return true;
        }
        hands.pause(LOOK);
    }
    false
}

/// The session `plan` was started in, when one runs that was not listed before.
fn started(hands: &dyn Hands, plan: &Plan) -> Result<Option<String>, String> {
    let its = |row: &Row| {
        row.runs
            && row.name.as_deref() == Some(&plan.name)
            && row.cwd.as_ref().is_none_or(|cwd| *cwd == plan.folder)
            && (row.session == plan.session || !plan.known.contains(&row.session))
    };
    Ok(hands.listed()?.into_iter().find(its).map(|row| row.session))
}

/// Makes the change of `plan`, from `stage` on: [`Stage::Untouched`] for a new
/// one, or where the daemon before this one was.
pub(crate) fn make(hands: &dyn Hands, plan: &mut Plan, stage: Stage, note: Note<'_>) -> End {
    match stage {
        Stage::Untouched => {
            // All that can be known is known before anything is touched.
            if let Some(what) = hands.missing(plan) {
                return End::Untouched(what);
            }
            match runs(hands, &plan.session) {
                Ok(true) => {}
                Ok(false) => return End::Untouched("it does not run any more".to_owned()),
                Err(why) => return End::Untouched(why),
            }
            if let Err(why) = note(Stage::Stopping, plan) {
                return End::Untouched(format!("volee could not write it down: {why}"));
            }
            if let Err(why) = hands.stop(&plan.session) {
                tracing::warn!(why, session = plan.session, "claude stop failed");
            }
            stop_and_go_on(hands, plan, note)
        }
        Stage::Stopping => match runs(hands, &plan.session) {
            Ok(true) => End::Untouched("volee was cut before it stopped it".to_owned()),
            _ => stop_and_go_on(hands, plan, note),
        },
        Stage::Starting => {
            hands.pause(SETTLE);
            match started(hands, plan) {
                Ok(Some(session)) => End::Back(session),
                Ok(None) => start(hands, plan, note),
                Err(why) => restore(hands, plan, why, note),
            }
        }
        Stage::Restoring => {
            let why = "volee was cut while it put it back".to_owned();
            if runs(hands, &plan.session) == Ok(true) {
                return End::Failed(why, true);
            }
            restore(hands, plan, why, note)
        }
    }
}

fn stop_and_go_on(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    if !becomes(hands, &plan.session, false) {
        return End::Untouched("it did not stop".to_owned());
    }
    match plan.way {
        Way::Same => {
            let listed = row(hands, &plan.session);
            // Right before: a session that runs is never taken out.
            let known = matches!(&listed, Ok(Some(row)) if !row.runs);
            if known && let Err(why) = hands.forget(&plan.session) {
                return restore(hands, plan, why, note);
            }
            if !hands.folder_is_there(plan) {
                let why = format!("its folder {} is gone", plan.folder.display());
                return End::Failed(why, false);
            }
        }
        Way::Copy => hands.pause(SETTLE),
    }
    start(hands, plan, note)
}

fn start(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    match hands.listed() {
        // One session at a time in a folder.
        Ok(rows) if rows.iter().any(|r| r.session == plan.session && r.runs) => {
            return End::Failed("somebody started it meanwhile".to_owned(), true);
        }
        Ok(rows) => plan.known = rows.into_iter().map(|row| row.session).collect(),
        Err(why) => return restore(hands, plan, why, note),
    }
    if let Err(why) = note(Stage::Starting, plan) {
        return restore(hands, plan, why, note);
    }
    let short = match hands.start(plan, &plan.with) {
        Ok(short) => short,
        Err(why) => return restore(hands, plan, why, note),
    };
    for _ in 0..LOOKS {
        if let Ok(rows) = hands.listed()
            && let Some(row) = rows
                .iter()
                .find(|r| r.runs && r.session.starts_with(&short))
        {
            if plan.way == Way::Same && row.session != plan.session {
                let why = "Claude Code started a copy of it".to_owned();
                return restore(hands, plan, why, note);
            }
            return End::Back(row.session.clone());
        }
        hands.pause(LOOK);
    }
    restore(hands, plan, "it did not start".to_owned(), note)
}

/// Starts it again as it was, once. `why` is what failed.
fn restore(hands: &dyn Hands, plan: &Plan, why: String, note: Note<'_>) -> End {
    if let Err(error) = note(Stage::Restoring, plan) {
        tracing::warn!(error, "cannot write down that an agent is put back");
    }
    // Whatever was started of it goes first: never two sessions in a folder.
    if let Ok(Some(copy)) = started(hands, plan) {
        if copy == plan.session {
            return End::Failed(why, true);
        }
        if let Err(error) = hands.stop(&copy) {
            tracing::warn!(error, copy, "a copy was not stopped");
        }
        if !becomes(hands, &copy, false) {
            let why = format!("{why}, and its copy {copy} does not stop");
            return End::Failed(why, false);
        }
    }
    hands.pause(SETTLE);
    // Known to the service, it wakes with the options that were saved, and any
    // option would start a copy.
    let known = matches!(row(hands, &plan.session), Ok(Some(_)));
    let options: &[String] = if known { &[] } else { &plan.before };
    match hands.start(plan, options) {
        Ok(short) if plan.session.starts_with(&short) => {
            let back = becomes(hands, &plan.session, true);
            End::Failed(why, back)
        }
        Ok(copy) => {
            if let Err(error) = hands.stop(&copy) {
                tracing::warn!(error, copy, "a copy was not stopped");
            }
            End::Failed(format!("{why}; put back, it became a copy"), false)
        }
        Err(error) => End::Failed(
            format!("{why}; and it could not be put back: {error}"),
            false,
        ),
    }
}

#[cfg(test)]
mod tests;
