//! Waiting for the worktree of a worker to be prepared before its agent starts
//! (ADR 0053).
//!
//! The daemon prepares and never starts an agent. Whoever launches hands the
//! plan to a small `volee launch-prepared` of its own, which waits and then
//! starts the agent: nothing blocks, and closing volee changes nothing. The
//! plan waits in a file, so that the agent can still be started once the person
//! has said what to do about a failure.
//!
//! The same small program waits for the limit of the subscription, when an agent asks for
//! a launch while it is near (ADR 0094, point 6).

use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use volee_mux::Multiplexer;
use volee_proto::blocking::{self, BlockingError};
use volee_proto::limit::{LimitStart, StartParams as Asks, StartSaid};
use volee_proto::prepare::{
    Choice, LaunchRef, LookParams, Phase, Preparation, PrepareLook, PrepareStart, PrepareState,
    PrepareUnstarted, StartParams, UnstartedParams,
};
use volee_proto::records::{LAUNCH_VARIABLE, LaunchRecord};

use super::run::RECORD;
use super::{Plan, Setup, Where, forwarded};

/// The hidden command that waits.
pub const COMMAND: &str = "launch-prepared";
/// How long the daemon has to look at a project.
const LOOK: Duration = Duration::from_secs(30);
/// How often the wait asks where the preparation is.
const AGAIN: Duration = Duration::from_millis(400);
/// How long the daemon may be away before the wait gives up.
const AWAY: Duration = Duration::from_secs(60);
/// How often a launch that waits for the limit asks again, which may be for hours.
const LIMIT_AGAIN: Duration = Duration::from_secs(5);
/// And how long the daemon may be away meanwhile.
const LIMIT_AWAY: Duration = Duration::from_secs(60 * 60);

/// A plan that waits. Without the variables: they may hold secrets, and are
/// those of whoever starts it in the end.
#[derive(Debug, Serialize, Deserialize)]
struct Waiting {
    multiplexer: Option<String>,
    cwd: PathBuf,
    argv: Vec<String>,
    record: LaunchRecord,
    /// It waits for the limit of the subscription first.
    #[serde(default)]
    limit: bool,
}

fn file(setup: &Setup, launch: &str) -> PathBuf {
    setup.briefs.join(format!("{launch}.launch.json"))
}

fn keep(plan: &Plan, setup: &Setup, limit: bool) -> io::Result<()> {
    let path = file(setup, &plan.record.id);
    fs::create_dir_all(&setup.briefs)?;
    let waiting = Waiting {
        multiplexer: match plan.place {
            Where::Tab(name) => Some(name.to_owned()),
            Where::Background => None,
        },
        cwd: plan.cwd.clone(),
        argv: plan.argv.clone(),
        record: plan.record.clone(),
        limit,
    };
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?
        .write_all(&serde_json::to_vec(&waiting)?)
}

/// Asks the daemon to prepare the worktree of `launch`; `None` when its agent
/// can start.
fn start(setup: &Setup, launch: &str, without: bool) -> Result<Option<Preparation>, String> {
    let params = StartParams {
        launch: launch.to_owned(),
        without,
    };
    match blocking::call::<PrepareStart>(&setup.socket, params, LOOK) {
        Ok(view) => Ok(view.filter(|view| view.phase != Phase::Ready)),
        // A daemon from before this: it prepares nothing.
        Err(BlockingError::OlderDaemon) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Asks the daemon whether the limit of the subscription lets `launch` start. One from
/// before this holds nothing.
fn near_the_limit(setup: &Setup, launch: &str) -> Result<StartSaid, BlockingError> {
    let params = Asks {
        launch: launch.to_owned(),
    };
    match blocking::call::<LimitStart>(&setup.socket, params, LOOK) {
        Err(BlockingError::OlderDaemon) => Ok(StartSaid::default()),
        said => said,
    }
}

/// What the limit of the subscription does of a launch.
pub(super) enum Limit {
    /// It waits for it: what to say.
    Waits(Vec<String>),
    /// It starts, and the person is told this.
    Starts(Option<String>),
}

/// Before anything of `plan` starts: one that an agent asks for waits while the limit is
/// near, and starts by itself after.
pub(super) fn limit(plan: &Plan, setup: &Setup) -> Result<Limit, String> {
    let said = near_the_limit(setup, &plan.record.id)
        .map_err(|error| format!("no agent was started: {error}"))?;
    let Some(why) = said.waits else {
        return Ok(Limit::Starts(
            said.told.map(|told| format!("limit      {told}")),
        ));
    };
    keep(plan, setup, true).map_err(|error| format!("cannot keep the launch: {error}"))?;
    wait_apart(setup, &plan.record.id)?;
    Ok(Limit::Waits(vec![
        format!("✓ waits for the limit: {why}"),
        "Its agent starts by itself then. Do not launch another one for this.".to_owned(),
    ]))
}

/// Before the agent of `plan` starts: what to say when it waits for its
/// worktree, `None` when it can start now.
pub(super) fn before(plan: &Plan, setup: &Setup) -> Result<Option<Vec<String>>, String> {
    if plan.record.kind != volee_proto::ui::Place::Worker {
        return Ok(None);
    }
    let Some(view) = start(setup, &plan.record.id, false)
        .map_err(|why| format!("its worktree is not prepared: {why}"))?
    else {
        return Ok(None);
    };
    keep(plan, setup, false).map_err(|error| format!("cannot keep the launch: {error}"))?;
    wait_apart(setup, &plan.record.id)?;
    Ok(Some(vec![
        format!("✓ preparing {}", view.folder.display()),
        "Its agent starts by itself once that is done. If it fails, its card says why.".to_owned(),
    ]))
}

/// What the agent of `plan` starts without, when the person never said what
/// prepares its project.
pub(super) fn unasked(plan: &Plan, setup: &Setup) -> Option<String> {
    if plan.record.kind != volee_proto::ui::Place::Worker {
        return None;
    }
    let params = LookParams {
        repo: plan.record.cwd.clone(),
        launch: None,
    };
    let shown = match blocking::call::<PrepareLook>(&setup.socket, params, LOOK) {
        Ok(shown) => shown,
        Err(error @ BlockingError::OlderDaemon) => {
            return Some(format!("Its worktree was not prepared: {error}."));
        }
        Err(_) => return None,
    };
    let first = shown.guessed.first()?;
    (shown.choice == Choice::Unasked).then(|| {
        format!(
            "It starts without {first}: volee can do it before each agent of {}, once you agree \
             (`volee prepare show {0}`, or p in Worktrees).",
            shown.name
        )
    })
}

/// Starts the wait, detached: it outlives the interface and the pane.
fn wait_apart(setup: &Setup, launch: &str) -> Result<(), String> {
    let mut command = Command::new(&setup.program);
    command
        .arg(COMMAND)
        .arg(launch)
        .current_dir(&setup.briefs)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0);
    command
        .spawn()
        .map(drop)
        .map_err(|error| format!("cannot wait for the worktree: {error}"))
}

/// Goes on with a launch that waited for the person: prepares again what is
/// not, or starts the agent `without` it.
///
/// # Errors
///
/// Why it cannot, in words for the person.
pub fn resume(setup: &Setup, launch: &str, without: bool) -> Result<String, String> {
    give_back(setup, launch);
    if !file(setup, launch).is_file() {
        return Err("volee no longer has what this launch would run: launch it again".to_owned());
    }
    let view = start(setup, launch, without)?;
    wait_apart(setup, launch)?;
    Ok(match view {
        Some(_) => "Preparing again: its agent starts once that is done.".to_owned(),
        None => "Starting its agent.".to_owned(),
    })
}

/// Forgets what a launch that is given up would have run.
pub fn forget(setup: &Setup, launch: &str) {
    let _ = fs::remove_file(file(setup, launch));
}

/// What the wait learned.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// The agent can start.
    Start,
    /// The person must say what to do, or the launch is over.
    Leave,
}

fn next(said: Result<Option<Preparation>, BlockingError>) -> Option<Next> {
    match said {
        Ok(None) => Some(Next::Start),
        Ok(Some(view)) if view.phase == Phase::Ready => Some(Next::Start),
        Ok(Some(view)) if view.phase.goes_on() => None,
        // It waits for the person, or its launch is over.
        Ok(Some(_)) | Err(BlockingError::Rpc(_) | BlockingError::OlderDaemon) => Some(Next::Leave),
        Err(_) => None,
    }
}

/// `volee launch-prepared`: waits for the worktree of `launch`, then starts its
/// agent. One of several started for the same launch does it.
///
/// # Errors
///
/// Why the agent did not start; its card says it too.
pub fn wait(setup: &Setup, launch: &str, adapters: &[Box<dyn Multiplexer>]) -> Result<(), String> {
    if waits_for_the_limit(&file(setup, launch)) && !wait_for_the_limit(setup, launch)? {
        return Ok(());
    }
    let mut heard = Instant::now();
    loop {
        let params = LaunchRef {
            launch: launch.to_owned(),
        };
        let said = blocking::call::<PrepareState>(&setup.socket, params, RECORD);
        if said.is_ok() {
            heard = Instant::now();
        }
        match next(said) {
            Some(Next::Start) => break,
            Some(Next::Leave) => return Ok(()),
            None if heard.elapsed() > AWAY => return Err("the daemon is gone".to_owned()),
            None => thread::sleep(AGAIN),
        }
    }
    let Some(taken) = take(&file(setup, launch)) else {
        return Ok(()); // Another one starts it.
    };
    let started = read(&taken, setup, adapters).and_then(|plan| {
        super::run::place(&plan, setup, adapters)
            .map(drop)
            .map_err(String::from)
    });
    if let Err(why) = started {
        let params = UnstartedParams {
            launch: launch.to_owned(),
            why: why.clone(),
        };
        let said = blocking::call::<PrepareUnstarted>(&setup.socket, params, RECORD);
        if matches!(said, Err(BlockingError::Rpc(_))) {
            // The launch is over: nothing is left to try again.
            let _ = fs::remove_file(taken);
        } else {
            let _ = fs::rename(&taken, file(setup, launch));
        }
        return Err(why);
    }
    let _ = fs::remove_file(taken);
    Ok(())
}

/// Whether the plan at `path` waits for the limit first.
fn waits_for_the_limit(path: &Path) -> bool {
    let waiting = fs::read(path).ok();
    let waiting = waiting.and_then(|text| serde_json::from_slice::<Waiting>(&text).ok());
    waiting.is_some_and(|waiting| waiting.limit)
}

/// Waits until the limit lets `launch` go, then has its worktree prepared. `false` when the
/// launch is over.
fn wait_for_the_limit(setup: &Setup, launch: &str) -> Result<bool, String> {
    let mut heard = Instant::now();
    loop {
        match near_the_limit(setup, launch) {
            Ok(said) if said.waits.is_none() => break,
            Ok(_) => heard = Instant::now(),
            Err(BlockingError::Rpc(_)) => {
                forget(setup, launch);
                return Ok(false);
            }
            Err(_) if heard.elapsed() > LIMIT_AWAY => return Err("the daemon is gone".to_owned()),
            Err(_) => {}
        }
        thread::sleep(LIMIT_AGAIN);
    }
    // Only a worker has one: for another the daemon says that nothing is to be done.
    if let Err(why) = start(setup, launch, false) {
        tracing::warn!(why, "the worktree of a launch that waited is not prepared");
    }
    Ok(true)
}

/// Gives back the plan that a process took and that ended before it was done:
/// killed, it can say nothing.
fn give_back(setup: &Setup, launch: &str) {
    let path = file(setup, launch);
    let start = format!("{launch}.launch.");
    let taken = path.parent().and_then(|folder| fs::read_dir(folder).ok());
    for entry in taken.into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let pid = name
            .strip_prefix(&start)
            .and_then(|rest| rest.strip_suffix(".taken"))
            .and_then(|pid| pid.parse().ok());
        if pid.is_some_and(|pid| crate::end::alive(pid) == Ok(false)) && !path.exists() {
            let _ = fs::rename(entry.path(), &path);
        }
    }
}

/// Takes the plan for this process alone: a rename succeeds once.
fn take(path: &Path) -> Option<PathBuf> {
    let taken = path.with_extension(format!("{}.taken", std::process::id()));
    fs::rename(path, &taken).ok()?;
    Some(taken)
}

fn read(path: &Path, setup: &Setup, adapters: &[Box<dyn Multiplexer>]) -> Result<Plan, String> {
    let text = fs::read(path).map_err(|error| error.to_string())?;
    let mut waiting: Waiting = serde_json::from_slice(&text).map_err(|error| error.to_string())?;
    // Where the launch was asked, unless that multiplexer is gone.
    let place = waiting
        .multiplexer
        .and_then(|name| adapters.iter().find(|adapter| adapter.name() == name))
        .map_or(Where::Background, |adapter| Where::Tab(adapter.name()));
    if place == Where::Background {
        // A background session picks its own id.
        if let Some(at) = waiting.argv.iter().position(|word| word == "--session-id") {
            waiting.argv.drain(at..(at + 2).min(waiting.argv.len()));
            waiting.record.session_id = None;
        }
    }
    let mut env = forwarded(&setup.env);
    env.push((LAUNCH_VARIABLE.to_owned(), waiting.record.id.clone()));
    Ok(Plan {
        place,
        cwd: waiting.cwd,
        env,
        argv: waiting.argv,
        brief: None,
        fetch: None,
        record: waiting.record,
        opens: volee_proto::subject::OpenParams::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(dir: &Path) -> Setup {
        Setup {
            briefs: dir.to_owned(),
            env: [
                ("PATH".to_owned(), "/bin".to_owned()),
                ("VOLEE_TOKEN".to_owned(), "secret".to_owned()),
            ]
            .into(),
            ..Setup::default()
        }
    }

    fn plan(setup: &Setup) -> Plan {
        let words = ["claude", "-w", "fix", "--session-id", "l1", "--", "do it"];
        Plan {
            place: Where::Tab("tmux"),
            cwd: "/work/app".into(),
            env: forwarded(&setup.env),
            argv: words.map(str::to_owned).to_vec(),
            brief: None,
            fetch: None,
            opens: volee_proto::subject::OpenParams::default(),
            record: LaunchRecord {
                id: "l1".to_owned(),
                session_id: Some("l1".to_owned()),
                ..LaunchRecord::default()
            },
        }
    }

    #[test]
    fn a_plan_waits_without_the_variables_and_only_one_takes_it() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let setup = setup(dir.path());
        keep(&plan(&setup), &setup, false).unwrap();
        let path = file(&setup, "l1");
        assert!(!fs::read_to_string(&path).unwrap().contains("secret"));
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let taken = take(&path).unwrap();
        assert_eq!(take(&path), None);
        // tmux is gone: it starts in the background, which picks its own id.
        let read = read(&taken, &setup, &[]).unwrap();
        assert_eq!(read.place, Where::Background);
        assert_eq!(read.argv, ["claude", "-w", "fix", "--", "do it"]);
        assert_eq!(read.record.session_id, None);
        assert!(
            read.env
                .iter()
                .any(|(name, id)| name == LAUNCH_VARIABLE && id == "l1")
        );
    }

    #[test]
    fn an_agent_starts_only_when_its_worktree_is_ready() {
        let at = |phase| {
            next(Ok(Some(Preparation {
                phase,
                ..Preparation::default()
            })))
        };
        assert_eq!(next(Ok(None)), Some(Next::Start));
        assert_eq!(at(Phase::Ready), Some(Next::Start));
        assert_eq!(at(Phase::Queued), None);
        assert_eq!(at(Phase::Running), None);
        for phase in [Phase::Asks, Phase::Failed, Phase::Cancelled] {
            assert_eq!(at(phase), Some(Next::Leave));
        }
        let over = volee_proto::rpc::RpcError::new(-1, "over");
        assert_eq!(next(Err(BlockingError::Rpc(over))), Some(Next::Leave));
        assert_eq!(next(Err(BlockingError::Timeout)), None);
    }

    #[test]
    fn the_plan_of_a_process_that_was_killed_is_given_back() {
        let dir = tempfile::tempdir().unwrap();
        let setup = setup(dir.path());
        keep(&plan(&setup), &setup, false).unwrap();
        let path = file(&setup, "l1");
        let mine = take(&path).unwrap();
        give_back(&setup, "l1");
        assert!(!path.exists(), "this one still runs");
        let mut child = Command::new("true").spawn().unwrap();
        child.wait().unwrap();
        let dead = path.with_extension(format!("{}.taken", child.id()));
        fs::rename(mine, dead).unwrap();
        give_back(&setup, "l1");
        assert!(path.is_file());
    }

    #[test]
    fn what_is_given_up_cannot_go_on() {
        let dir = tempfile::tempdir().unwrap();
        let setup = setup(dir.path());
        keep(&plan(&setup), &setup, false).unwrap();
        forget(&setup, "l1");
        assert!(
            resume(&setup, "l1", false)
                .unwrap_err()
                .contains("launch it again")
        );
    }
}
