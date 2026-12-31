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
//! ([`End::NotYet`], [`End::Beside`], [`End::Coming`]). A session is known by its
//! id, never by its
//! name, nor by its process: Claude Code runs a copy in a process that says
//! nothing of it, and hands the environment of one agent to the sessions of
//! anybody. And volee stops only the session of the change, and the one
//! `claude` said it started for it.
//!
//! What `claude` answers to a start goes in a file, written down before: a
//! daemon that was killed meanwhile leaves it to the next one ([`Answer`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use volee_proto::tune::{Temporary, Way};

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
    /// The name its session has in Claude Code, when somebody gave it another one.
    pub(crate) renamed: Option<String>,
    /// Its process, before it was told to stop.
    pub(crate) pid: Option<u32>,
    /// When that process started: a pid is used again.
    pub(crate) began: Option<String>,
    /// When the change was asked, or last waited.
    pub(crate) asked_at: i64,
    /// The launch it comes from.
    pub(crate) launch: String,
    /// How its conversation goes on.
    pub(crate) way: Way,
    /// The folder Claude Code gave it for its temporary files, when its last
    /// start said one.
    pub(crate) job_dir: Option<String>,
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
    /// The sessions listed before it was stopped, and before it was started:
    /// only another one can be its copy.
    pub(crate) known: Vec<String>,
    /// Where `claude` answers each start, the last one now: one file for each.
    pub(crate) answers: Vec<PathBuf>,
    /// The start of the id of the session `claude` said it started last.
    pub(crate) started: Option<String>,
    /// That start was the one that puts it back.
    pub(crate) put_back: bool,
    /// Why it is put back.
    pub(crate) why: Option<String>,
}

impl Plan {
    /// What Claude Code calls its session, and goes on calling it.
    pub(crate) fn called(&self) -> &str {
        self.renamed.as_deref().unwrap_or(&self.name)
    }
}

/// A session, as Claude Code lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) session: String,
    pub(crate) name: Option<String>,
    pub(crate) cwd: Option<PathBuf>,
    /// Whether it runs in the background.
    pub(crate) background: bool,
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

/// What the file of a start says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// There is no file: it is made right before `claude` runs, so it never ran.
    NeverRan,
    /// The start of the id of the session `claude` started.
    Started(String),
    /// Nothing, or not that: it can have started one.
    Silent,
}

/// What a change does to the world. A trait, so that tests need no Claude Code.
pub(crate) trait Hands {
    /// What is missing to start `plan`: the program, a folder, a file, the
    /// branch.
    fn missing(&self, plan: &Plan) -> Option<String>;
    /// Why the agent of `plan` is not to run any more: its mission was closed, or it
    /// was released or ended.
    fn let_go(&self, plan: &Plan) -> Result<Option<String>, String>;
    /// The sessions, stopped ones included.
    fn listed(&self) -> Result<Vec<Row>, String>;
    /// `claude stop`.
    fn stop(&self, session: &str) -> Result<(), String>;
    /// `claude rm`, never forced.
    fn forget(&self, session: &str) -> Result<(), String>;
    /// What the session of `plan` holds in its temporary folder, which `claude rm`
    /// removes: counted, never read.
    fn temporary(&self, plan: &Plan) -> Temporary;
    /// A file nobody used, for the answer of `claude` to the next start.
    fn answer_file(&self, plan: &Plan) -> PathBuf;
    /// `claude --bg --resume`, with `options` or none, which answers in the last
    /// file of `plan` and outlives the daemon. Returns the start of the id of the
    /// session it started.
    fn start(&self, plan: &Plan, options: &[String]) -> Result<String, NotStarted>;
    /// What `file` says.
    fn answered(&self, file: &Path) -> Answer;
    /// Why the agent of `plan` cannot come back where it worked: its folder went, or
    /// another branch is there. `Err` when nobody can say.
    fn lost_its_place(&self, plan: &Plan) -> Result<Option<String>, String>;
    /// Whether the session of `row` works in the folder of `plan`; `None` when
    /// that is not said.
    fn works_there(&self, row: &Row, plan: &Plan) -> Option<bool>;
    /// Whether `session` is the one of another launch than the one of `plan`.
    fn is_of_another(&self, session: &str, plan: &Plan) -> Result<bool, String>;
    /// Whether the conversation of `row` says that it is a copy of the one of
    /// `plan`. It does after its first turn only. A name proves nothing.
    fn goes_on_from(&self, row: &Row, plan: &Plan) -> bool;
    /// When the process `pid` started, as the system writes it.
    fn began(&self, pid: u32) -> Option<String>;
    /// Whether the process `pid` is still the one that `began` then; `None` when the
    /// system does not say. With no start written down, one that runs `claude` is
    /// taken for it.
    fn lives(&self, pid: u32, began: Option<&str>) -> Option<bool>;
    /// Whether the person said, since it is looked for, that the agent of `plan` is
    /// gone.
    fn given_up(&self, plan: &Plan) -> bool;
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
    /// The session `claude` said it started runs, and is not listed in the folder
    /// of the agent yet: it is followed once it is.
    Coming(String),
    /// It is not to run any more: nothing is started. It is stopped, unless nothing
    /// was touched.
    LetGo(String),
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

/// A process, and when it started.
type Process<'a> = (u32, Option<&'a str>);

/// `had` is the process of `session`: a listing can miss a session that runs.
fn see(hands: &dyn Hands, session: &str, had: Option<Process<'_>>) -> Seen {
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(why) => return Seen::Unknown(why),
    };
    match (rows.iter().find(|row| row.session == session), had) {
        (Some(row), _) if row.runs() => Seen::Runs,
        (Some(_), _) | (None, None) => Seen::Stopped,
        (None, Some((pid, began))) => match hands.lives(pid, began) {
            Some(false) => Seen::Stopped,
            Some(true) => Seen::Unknown("its process is there, but not listed".to_owned()),
            None => Seen::Unknown("the system does not say which programs run".to_owned()),
        },
    }
}

/// Waits until `session` is seen stopped. Else what was seen of it last.
fn stops(hands: &dyn Hands, session: &str, had: Option<Process<'_>>) -> Seen {
    let mut silent = 0;
    let mut last = Seen::Unknown("nobody looked".to_owned());
    for _ in 0..LOOKS {
        last = see(hands, session, had);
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
    /// It runs, and nothing contradicts that it is this one.
    Runs(String),
    /// Another one runs, and nothing proves whose it is: it can be the person's.
    Unsure(String),
    /// The one `claude` said it started runs, listed in another folder until now.
    Coming(String),
    /// The one `claude` said it started is in no list, not even stopped. The person
    /// is told where to look; the first session, started again by them, ends the wait.
    Unlisted(String),
    /// The first session of a copy runs again: not by volee.
    First,
    /// None runs.
    None,
    Unknown(String),
}

/// The start of the id of the session `claude` said it started last.
fn named(hands: &dyn Hands, plan: &Plan) -> Option<String> {
    let said = plan
        .started
        .clone()
        .or_else(|| match hands.answered(plan.answers.last()?) {
            Answer::Started(short) => Some(short),
            Answer::NeverRan | Answer::Silent => None,
        });
    said.filter(|short| !short.is_empty())
}

fn find(hands: &dyn Hands, plan: &Plan) -> Found {
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(why) => return Found::Unknown(why),
    };
    let named = named(hands, plan);
    let is_named = |row: &Row| {
        named
            .as_deref()
            .is_some_and(|short| row.session.starts_with(short))
    };
    let runs = || rows.iter().filter(|row| row.runs());
    let first = runs().find(|row| row.session == plan.session);
    if let Some(row) = first.filter(|row| plan.way == Way::Same || is_named(row)) {
        return Found::Runs(row.session.clone());
    }
    // What `claude` answered is a lead, and so is what the conversation says: the
    // session must also be one that only this start can have made.
    let (mut unsure, mut coming) = (None, None);
    for row in runs().filter(|row| row.session != plan.session) {
        let is_new = !plan.known.contains(&row.session);
        let place = hands.works_there(row, plan);
        let fits = is_new && row.background && place == Some(true);
        let comes = is_new && row.background && is_named(row);
        if comes || fits && hands.goes_on_from(row, plan) {
            match hands.is_of_another(&row.session, plan) {
                Ok(false) if fits => return Found::Runs(row.session.clone()),
                Ok(false) => {
                    coming.get_or_insert_with(|| row.session.clone());
                    continue;
                }
                Ok(true) => {}
                Err(why) => return Found::Unknown(why),
            }
        }
        let near = is_new && row.name.as_deref() == Some(plan.called()) && place != Some(false);
        if is_named(row) || near {
            unsure.get_or_insert_with(|| row.session.clone());
        }
    }
    if first.is_some() {
        return Found::First;
    }
    // Not seen, it can run all the same: only one listed as stopped did not start.
    let listed = rows.iter().any(is_named);
    let unlisted = named.filter(|_| !listed).map(Found::Unlisted);
    let coming = coming.map(Found::Coming);
    coming
        .or_else(|| unsure.map(Found::Unsure))
        .or(unlisted)
        .unwrap_or(Found::None)
}

/// Waits until the session `plan` was started in runs. Else what was found last, or
/// nothing that can be known once the person said that it is gone: they do not wait
/// for the end of the search, and nothing is judged on half of one.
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
        if hands.given_up(plan) {
            return Found::Unknown("the person said that it is gone".to_owned());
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
    format!("a session {short} runs, and volee cannot tell whether it is this agent or yours")
}

fn unlisted(short: &str) -> String {
    format!("claude said that it started it, in the session {short}, {NOT_LISTED}")
}

/// The end of what is said of a session that was started and is in no list.
pub(super) const NOT_LISTED: &str = "and does not list it";

/// Why nothing is started again after a start that said nothing.
pub(super) const SAID_NOTHING: &str = "claude was told to start it, and did not say whether it did";

/// Makes the change of `plan`, from `stage` on: [`Stage::Untouched`] for a new
/// one, or where it was left.
pub(crate) fn make(hands: &dyn Hands, plan: &mut Plan, stage: Stage, note: Note<'_>) -> End {
    match stage {
        Stage::Untouched => {
            let rows = match hands.listed() {
                Ok(rows) => rows,
                Err(why) => return End::Later(why),
            };
            let known = rows.iter().map(|row| row.session.clone()).collect();
            let row = rows.into_iter().find(|row| row.session == plan.session);
            plan.pid = row.and_then(|row| row.pid);
            plan.began = plan.pid.and_then(|pid| hands.began(pid));
            plan.known = known;
            if plan.pid.is_none() {
                return End::Later("Claude Code does not list it as running now".to_owned());
            }
            // All that can be known is known before anything is touched.
            if let Some(what) = hands.missing(plan) {
                return End::Untouched(what);
            }
            match hands.let_go(plan) {
                Ok(None) => {}
                Ok(Some(why)) => return End::LetGo(why),
                Err(why) => return End::Later(why),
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
            if plan.started.is_none() && never_ran(hands, plan) {
                return start(hands, plan, note);
            }
            let found = comes(hands, plan);
            ended(hands, plan, found, "it did not start".to_owned(), note)
        }
        Stage::Restoring => {
            let why = "volee was cut while it put it back".to_owned();
            let why = plan.why.clone().unwrap_or(why);
            restore(hands, plan, why, note)
        }
    }
}

/// Whether the daemon was cut before the last start it had written down.
fn never_ran(hands: &dyn Hands, plan: &Plan) -> bool {
    let file = plan.answers.last();
    file.is_none_or(|file| hands.answered(file) == Answer::NeverRan)
}

fn stop_and_go_on(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    let had = plan.pid.map(|pid| (pid, plan.began.as_deref()));
    match stops(hands, &plan.session, had) {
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
            // Right before too: what it wrote since the plan would go with it.
            if known == Some(false) && hands.temporary(plan) != Temporary::Empty {
                return restore(hands, plan, WROTE_SINCE.to_owned(), note);
            }
            if known == Some(false)
                && let Err(why) = hands.forget(&plan.session)
            {
                return restore(hands, plan, why, note);
            }
        }
        Way::Copy => hands.pause(SETTLE),
    }
    start(hands, plan, note)
}

/// Gets `plan` ready for one more start, with what is listed right before it.
fn next_try(hands: &dyn Hands, plan: &mut Plan, rows: Vec<Row>) {
    for row in rows {
        if !plan.known.contains(&row.session) {
            plan.known.push(row.session);
        }
    }
    plan.started = None;
    plan.answers.push(hands.answer_file(plan));
}

const STARTED_BY_ANOTHER: &str = "somebody started it meanwhile";

/// Why a change in the same session is not made after all. Asked again, it goes on
/// in a copy, which removes nothing.
const WROTE_SINCE: &str = "it wrote temporary files since the change was asked, and they \
     would be removed with its session. Nothing was removed. Ask again: it will go on in a copy";

/// Asked right before each start: a mission can be closed while its agent is
/// stopped, and what was let go is never started again.
fn let_go(hands: &dyn Hands, plan: &Plan) -> Option<End> {
    match hands.let_go(plan) {
        Ok(why) => why.map(End::LetGo),
        Err(why) => Some(End::NotYet(why)),
    }
}

/// Asked right before each start: given the name of a worktree that went, Claude Code
/// makes an empty one, and the agent would seem well there, without its work.
fn misplaced(hands: &dyn Hands, plan: &Plan) -> Option<End> {
    match hands.lost_its_place(plan) {
        Ok(lost) => lost.map(|lost| {
            End::Failed(
                format!(
                    "{lost}, and nothing is started there. What was committed is still in git. \
                     Put its folder right first"
                ),
                None,
            )
        }),
        Err(why) => Some(End::NotYet(why)),
    }
}

fn start(hands: &dyn Hands, plan: &mut Plan, note: Note<'_>) -> End {
    if let Some(end) = let_go(hands, plan) {
        return end;
    }
    match hands.listed() {
        // One session at a time in a folder.
        Ok(rows) if rows.iter().any(|r| r.session == plan.session && r.runs()) => {
            return End::Failed(STARTED_BY_ANOTHER.to_owned(), Some(plan.session.clone()));
        }
        Ok(rows) => next_try(hands, plan, rows),
        Err(why) => return End::NotYet(why),
    }
    if let Err(why) = note(Stage::Starting, plan) {
        return restore(hands, plan, why, note);
    }
    // Again: Claude Code took a while to list them.
    if let Some(end) = let_go(hands, plan).or_else(|| misplaced(hands, plan)) {
        return end;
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

/// Writes down the session `claude` said it started. Lost, it is still in the file
/// of its answer.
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
        Found::Coming(session) => End::Coming(session),
        Found::Unknown(why) => End::NotYet(why),
        Found::Unlisted(short) => End::NotYet(unlisted(&short)),
        Found::First => End::Failed(STARTED_BY_ANOTHER.to_owned(), Some(plan.session.clone())),
        // Whether it started one is not known: none is started beside it.
        Found::None if named(hands, plan).is_none() => End::NotYet(SAID_NOTHING.to_owned()),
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
            if !named(hands, plan).is_some_and(|short| copy.starts_with(&short)) {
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
        Found::Coming(session) => return End::Coming(session),
        Found::Unknown(silent) => return End::NotYet(format!("{why}; {silent}")),
        Found::Unlisted(short) => return End::NotYet(format!("{why}; {}", unlisted(&short))),
        Found::None if plan.put_back && named(hands, plan).is_some() => {
            return End::Failed(format!("{why}; put back, it did not start"), None);
        }
        Found::None if plan.put_back && !never_ran(hands, plan) => {
            return End::NotYet(format!("{why}; {SAID_NOTHING}"));
        }
        Found::None => {}
    }
    hands.pause(SETTLE);
    if let Some(end) = let_go(hands, plan) {
        return end;
    }
    let rows = match hands.listed() {
        Ok(rows) => rows,
        Err(silent) => return End::NotYet(format!("{why}; {silent}")),
    };
    // Known to the service, it wakes with the options that were saved, and any
    // option would start a copy. When these are the wrong ones, a copy it is.
    let saved = rows.iter().any(|row| row.session == plan.session) && !plan.undoes;
    let options = if saved {
        Vec::new()
    } else {
        plan.before.clone()
    };
    next_try(hands, plan, rows);
    plan.put_back = true;
    // Started without a word on disk, the next daemon would start another.
    if let Err(error) = note(Stage::Restoring, plan) {
        return End::NotYet(format!("{why}; {error}"));
    }
    let mut silent = None;
    if let Some(end) = let_go(hands, plan) {
        return end;
    }
    match misplaced(hands, plan) {
        Some(End::Failed(lost, _)) => return End::Failed(format!("{why}; {lost}"), None),
        Some(end) => return end,
        None => {}
    }
    match hands.start(plan, &options) {
        Ok(short) => said(plan, short, Stage::Restoring, note),
        Err(NotStarted::Refused(error)) => {
            return End::Failed(
                format!("{why}; and it could not be put back: {error}"),
                None,
            );
        }
        Err(NotStarted::NoAnswer(error)) => silent = Some(error),
    }
    match comes(hands, plan) {
        Found::Runs(session) => End::Failed(why, Some(session)),
        Found::First => End::Failed(why, Some(plan.session.clone())),
        Found::Unsure(session) => End::Beside(format!("{why}; {}", unsure(&session))),
        Found::Coming(session) => End::Coming(session),
        Found::Unknown(silent) => End::NotYet(format!("{why}; {silent}")),
        Found::Unlisted(short) => End::NotYet(format!("{why}; {}", unlisted(&short))),
        Found::None => match silent.filter(|_| named(hands, plan).is_none()) {
            Some(silent) => End::NotYet(format!("{why}; {silent}")),
            None => End::Failed(format!("{why}; put back, it did not start"), None),
        },
    }
}

#[cfg(test)]
mod tests;
