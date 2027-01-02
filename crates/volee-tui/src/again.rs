//! Starting an agent again where it was, after a restart or a cut session
//! (ADR 0052). The client does it, when the person asks, never the daemon.
//!
//! The daemon first gives the agent to this client alone. Claude Code then
//! says whether its session runs: two processes on one conversation would not
//! see each other's work, and Claude Code itself refuses neither. A session its
//! background service knows goes on with the options it saved: given any
//! option, Claude Code would start a copy of it instead. Any other one gets
//! what its conversation does not keep: its name, its effort, its settings
//! and its instructions. Its model and its permission mode are in the
//! conversation, as the person last set them.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::Value;
use volee_mux::exec;
use volee_proto::act::Acted;
use volee_proto::again::{AgainClaim, AgainDone, ClaimParams, Claimed, DoneParams, Start};
use volee_proto::blocking;
use volee_proto::records::{EndingParams, LAUNCH_VARIABLE, RecordsEnding};
use volee_proto::ui::Place;

use crate::launch::{self, Plan, Setup, Where};

/// How long `claude` has to answer.
const ANSWER: Duration = Duration::from_secs(10);
/// How long the daemon has.
const DAEMON: Duration = Duration::from_secs(20);
/// For about four seconds after a session was cut, Claude Code's background
/// service still takes it for running, and starts a copy of it: nothing is
/// asked of it before this long.
const SETTLED_MS: i64 = 5_000;
/// It may take longer: the pauses before asking again, once the copy is
/// stopped.
const PAUSES: [Duration; 3] = [
    Duration::from_secs(3),
    Duration::from_secs(5),
    Duration::from_secs(8),
];

/// The option that names the model to go on with when the first is not there.
pub(crate) const FALL_BACK: &str = "--fallback-model";

/// What Claude Code does not keep in a conversation, of the words `argv` of a
/// launch without its task: the program, the names, the settings file, the
/// models and the permission mode are left out.
pub(crate) fn options(argv: &[String]) -> Vec<String> {
    let mut kept = Vec::new();
    let mut words = argv.iter().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "-w" | "--name" | "--session-id" | "--settings" | "--model" | FALL_BACK
            | "--permission-mode" => {
                words.next();
            }
            _ => kept.push(word.clone()),
        }
    }
    kept
}

/// The value of `--effort` taken out of `options`.
fn effort_of(options: &mut Vec<String>) -> Option<String> {
    let at = options.iter().position(|word| word == "--effort")?;
    options.remove(at);
    (at < options.len()).then(|| options.remove(at))
}

/// `claude` and its words, but for `--bg`. `alone` is for a session the
/// background service knows.
fn plan(start: &Start, setup: &Setup, alone: bool) -> Plan {
    let agent = &start.agent;
    let mut argv = vec![
        setup.claude.clone(),
        "--resume".to_owned(),
        agent.session_id.clone(),
    ];
    let mut env = launch::forwarded(&setup.env);
    let record = start.record.clone().unwrap_or_default();
    if start.record.is_some() {
        env.push((LAUNCH_VARIABLE.to_owned(), record.id.clone()));
    }
    if !alone {
        argv.extend(["--name".to_owned(), agent.name.clone()]);
        let mut kept = record.options.clone();
        if kept.is_empty() && start.record.is_some() {
            // A launch noted before volee noted its options.
            let brief = setup
                .briefs
                .join(format!("{}-{}.md", record.name, record.id));
            if brief.is_file() {
                kept.extend([
                    "--append-system-prompt-file".to_owned(),
                    brief.display().to_string(),
                ]);
            }
            if record.kind != Place::Worker {
                kept.push(launch::HANDS_OUT.to_owned());
            }
        }
        let asked = effort_of(&mut kept);
        if let Some(effort) = start.effort.clone().or(asked) {
            argv.extend(["--effort".to_owned(), effort]);
        }
        if let Some(settings) = setup.settings.as_ref().filter(|_| start.record.is_some()) {
            argv.extend(["--settings".to_owned(), settings.display().to_string()]);
        }
        argv.extend(kept);
    }
    Plan {
        place: Where::Background,
        cwd: agent.cwd.clone(),
        env,
        argv,
        brief: None,
        fetch: None,
        record,
        opens: volee_proto::subject::OpenParams::default(),
    }
}

/// What `claude agents --json --all` says of `session`.
#[derive(Debug, PartialEq, Eq)]
enum Known {
    /// It runs, in as many processes.
    Runs(usize),
    /// The background service has it, with the options it saved.
    Kept,
    /// Nothing: it ran in a terminal.
    No,
}

fn known(session: &str, listed: &str) -> Result<Known, String> {
    let listed: Value = serde_json::from_str(listed)
        .map_err(|_| "Claude Code did not say which sessions run".to_owned())?;
    let rows: Vec<&Value> = listed
        .as_array()
        .ok_or("Claude Code did not say which sessions run")?
        .iter()
        .filter(|row| row.get("sessionId").and_then(Value::as_str) == Some(session))
        .collect();
    let running = rows
        .iter()
        .filter(|row| row.get("pid").and_then(Value::as_u64).is_some())
        .count();
    let background = |row: &&Value| row.get("kind").and_then(Value::as_str) == Some("background");
    Ok(match running {
        0 if rows.iter().any(background) => Known::Kept,
        0 => Known::No,
        n => Known::Runs(n),
    })
}

fn listing(claude: &str) -> Result<String, String> {
    let mut command = Command::new(claude);
    command.args(["agents", "--json", "--all"]).current_dir("/");
    exec::run(command, "", ANSWER)
}

/// Stops the session `short` that this client just started, and no other.
fn stop(claude: &str, short: &str) {
    let mut command = Command::new(claude);
    command.args(["stop", short]).current_dir("/");
    if let Err(why) = exec::run(command, "", ANSWER) {
        tracing::warn!(why, short, "a copy of a session was not stopped");
    }
}

const GOES_ON: &str = "goes on where it was, in Claude Code's background";

/// How long to wait before asking Claude Code for a session that ended at
/// `ended`.
fn settling(ended: i64, now: i64) -> Duration {
    let left = SETTLED_MS - (now - ended);
    Duration::from_millis(u64::try_from(left.min(SETTLED_MS)).unwrap_or_default())
}

/// Starts it: what to say, or why it does not run.
fn begin(start: &Start, setup: &Setup, pauses: &[Duration]) -> Result<String, String> {
    let (agent, claude) = (&start.agent, setup.claude.as_str());
    let session = agent.session_id.as_str();
    if !agent.cwd.is_dir() {
        return Err(format!(
            "its directory {} no longer exists",
            agent.cwd.display()
        ));
    }
    let mut pauses = pauses.iter();
    let mut asked = false;
    let short = loop {
        let alone = match known(session, &listing(claude)?)? {
            // The background service brings back by itself some that it lost.
            Known::Runs(1) if asked => return Ok(GOES_ON.to_owned()),
            Known::Runs(_) => return Err("it runs already".to_owned()),
            Known::Kept => true,
            Known::No => false,
        };
        let mut plan = plan(start, setup, alone);
        if !alone && start.record.is_some() {
            plan.argv = launch::with_own_settings(&plan, setup)?;
        }
        let short = launch::background(&plan.argv, &plan.cwd, &plan.env, &setup.env)?;
        if session.starts_with(&short) {
            break short;
        }
        stop(claude, &short);
        match pauses.next() {
            Some(pause) if alone => std::thread::sleep(*pause),
            _ => {
                return Err(
                    "Claude Code says that it still runs, and started a copy: the copy is \
                     stopped. Try again in a moment"
                        .to_owned(),
                );
            }
        }
        asked = true;
    };
    // Somebody opened it in a terminal at the same moment: theirs stays.
    if let Ok(Known::Runs(2..)) = listing(claude).and_then(|listed| known(session, &listed)) {
        stop(claude, &short);
        return Err("it was opened elsewhere at the same moment: that one stays".to_owned());
    }
    Ok(GOES_ON.to_owned())
}

/// Starts `session` again; `all` when it is one of all of them. `by` is the
/// session a command was typed in: the interface is the person's, and names
/// none, whatever its terminal kept from who opened it.
///
/// # Errors
///
/// Why it does not run.
pub fn resume(setup: &Setup, session: &str, all: bool, by: Option<&str>) -> Result<String, String> {
    let claimed = blocking::call::<AgainClaim>(
        &setup.socket,
        ClaimParams {
            session_id: session.to_owned(),
            all,
            by: by.map(str::to_owned),
        },
        DAEMON,
    )
    .map_err(|error| error.to_string())?;
    let start = match claimed {
        Claimed {
            start: Some(start), ..
        } => start,
        Claimed { refused, .. } => return Err(refused.unwrap_or_default()),
    };
    if let Some(ended) = start.agent.ended_at {
        std::thread::sleep(settling(ended, crate::run::now()));
    }
    let came = begin(&start, setup, &PAUSES);
    let done = DoneParams {
        session_id: session.to_owned(),
        ok: came.is_ok(),
        said: came.clone().unwrap_or_else(|why| why),
        by: by.map(str::to_owned),
    };
    if let Err(error) = blocking::call::<AgainDone>(&setup.socket, done, DAEMON) {
        tracing::warn!(%error, "the daemon was not told how a resume went");
    }
    came
}

/// Starts these again, one after the other, each with its name, and says what
/// came of each.
pub fn resume_all(setup: &Setup, these: &[(String, String)], all: bool, by: Option<&str>) -> Acted {
    let mut lines = Vec::new();
    let mut started = 0;
    for (session, name) in these {
        match resume(setup, session, all, by) {
            Ok(said) => {
                started += 1;
                lines.push(format!("✓ {name} {said}"));
            }
            Err(why) => lines.push(format!("✗ {name}: {}", why.trim())),
        }
    }
    let ok = started == these.len();
    if these.len() > 1 {
        lines.insert(0, format!("{started} of {} resumed.", these.len()));
    }
    if started > 0 {
        lines.push("It rests at its prompt: ↵ opens it, w writes to it.".to_owned());
    }
    Acted {
        ok,
        message: lines.join("\n"),
    }
}

/// The person leaves `session` ended: volee no longer proposes it.
pub(crate) fn leave(socket: &Path, session: &str) -> Acted {
    match blocking::call::<RecordsEnding>(socket, EndingParams::ends(session), DAEMON) {
        Ok(_) => Acted {
            ok: true,
            message: String::new(),
        },
        Err(error) => Acted {
            ok: false,
            message: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests;
