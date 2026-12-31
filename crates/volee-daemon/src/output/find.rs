//! Which file a command writes to (ADR 0074, point 8).
//!
//! The client says an id that volee lists. For a command in the background the file is
//! the one the hook event gave for this id. For a command the agent waits for and for
//! a program left on its own, it is the one the system says their process has open
//! now, believed only when that process is still the one volee listed: a pid is used
//! again. A path is never built.

use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use volee_mux::process::{Row, Writes};
use volee_proto::output::NoOutput;
use volee_proto::ui::{Drone, DroneSource, Snapshot};

/// How long what the system said of a process is believed without asking again whether
/// it is still the same process.
const BELIEVED: Duration = Duration::from_secs(5);
/// How long a process nobody asks about is remembered.
const REMEMBERED: Duration = Duration::from_secs(60);
/// How far the age the system says may be from the one volee listed, in milliseconds:
/// ages are whole seconds, read at two moments.
const SAME_AGE_MS: i64 = 10_000;

/// Where the output of what an agent launched is to be looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The file a hook event gave.
    Given(PathBuf),
    /// What this process has open, when it is the one that started then.
    Process { pid: u32, started_at: i64 },
    /// Nowhere, and why.
    None(NoOutput),
}

/// What an agent launched, as the newest snapshot lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Launched {
    /// Its whole command, when it has one.
    pub(super) command: Option<String>,
    pub(super) place: Place,
}

impl Launched {
    fn none(why: NoOutput) -> Self {
        Self {
            command: None,
            place: Place::None(why),
        }
    }
}

/// Whether `path` is one Claude Code may have given for the command `id`: whole, and
/// ending with the name of that id.
fn given(path: &str, id: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let plain = path
        .components()
        .all(|part| matches!(part, Component::RootDir | Component::Normal(_)));
    let named = path.file_name().and_then(|name| name.to_str()) == Some(&format!("{id}.output"));
    (path.is_absolute() && plain && named && !id.is_empty()).then(|| path.to_owned())
}

fn place_of(drone: &Drone) -> Place {
    let process = |pid: Option<u32>| match pid {
        Some(pid) if drone.ended_at.is_none() => Place::Process {
            pid,
            started_at: drone.started_at,
        },
        // Claude Code removes the file of a command the agent waited for.
        _ if drone.front => Place::None(NoOutput::Gone),
        _ => Place::None(NoOutput::Unknown),
    };
    match drone.source {
        DroneSource::Subagent => Place::None(NoOutput::Subagent),
        DroneSource::Monitor => Place::None(NoOutput::Monitor),
        DroneSource::Command if drone.front => process(drone.shell),
        DroneSource::Command => match drone.output.as_deref() {
            Some(path) => {
                given(path, &drone.id).map_or(Place::None(NoOutput::Refused), Place::Given)
            }
            None => Place::None(NoOutput::NoPath),
        },
        DroneSource::Program => process(drone.id.parse().ok()),
    }
}

/// Finds what the agent of `session` launched under `id`.
pub(super) fn locate(snapshot: &Snapshot, session: &str, id: &str) -> Launched {
    let agent = snapshot.agents.iter().find(|a| a.session_id == session);
    let Some(drone) = agent.and_then(|agent| agent.drones.iter().find(|d| d.id == id)) else {
        return Launched::none(NoOutput::Unlisted);
    };
    Launched {
        command: drone.command.clone(),
        place: place_of(drone),
    }
}

/// What the system says of the processes, asked through here so that tests need none.
pub(super) struct System<'a> {
    pub(super) row_of: &'a dyn Fn(u32) -> Option<Row>,
    pub(super) writes_to: &'a dyn Fn(u32) -> Option<Writes>,
}

/// What was found for one process, and when it was last proven to be that process.
struct Known {
    session: String,
    id: String,
    pid: u32,
    start: String,
    to: Result<PathBuf, NoOutput>,
    checked: Instant,
    used: Instant,
}

/// Where the processes asked about lately write. Only paths, never what is written.
#[derive(Default)]
pub(super) struct Paths {
    known: Vec<Known>,
}

fn file_of(writes: Option<Writes>) -> Result<PathBuf, NoOutput> {
    match writes {
        Some(Writes::File(path)) => Ok(path),
        Some(Writes::Removed) => Err(NoOutput::Removed),
        Some(Writes::Pipe) => Err(NoOutput::Pipe),
        Some(Writes::Nowhere) => Err(NoOutput::ThrownAway),
        Some(Writes::Other) => Err(NoOutput::NotAFile),
        None => Err(NoOutput::Unknown),
    }
}

impl Paths {
    /// The file the process `pid` of (`session`, `id`) writes to, and whether it was
    /// seen running. `started_at` is when volee listed it as started, `now` the same
    /// clock now, both in milliseconds.
    pub(super) fn of(
        &mut self,
        (session, id): (&str, &str),
        (pid, started_at): (u32, i64),
        now: i64,
        system: &System<'_>,
    ) -> (Result<PathBuf, NoOutput>, bool) {
        self.known.retain(|one| one.used.elapsed() < REMEMBERED);
        let at = self
            .known
            .iter()
            .position(|one| one.session == session && one.id == id && one.pid == pid);
        if let Some(at) = at {
            let one = &mut self.known[at];
            let same = one.checked.elapsed() < BELIEVED
                || (system.row_of)(pid).is_some_and(|row| row.start == one.start);
            if same {
                if one.checked.elapsed() >= BELIEVED {
                    one.checked = Instant::now();
                }
                one.used = Instant::now();
                return (one.to.clone(), true);
            }
            self.known.remove(at);
        }
        let Some(before) = (system.row_of)(pid) else {
            return (Err(NoOutput::Unknown), false);
        };
        let age = i64::try_from(before.age_s)
            .unwrap_or(i64::MAX)
            .saturating_mul(1000);
        if (now.saturating_sub(started_at) - age).abs() > SAME_AGE_MS {
            // Another program took the pid.
            return (Err(NoOutput::Unknown), false);
        }
        let to = file_of((system.writes_to)(pid));
        // The answer is about the process that was there before and after it.
        if (system.row_of)(pid).is_none_or(|after| after.start != before.start) {
            return (Err(NoOutput::Unknown), false);
        }
        self.known.push(Known {
            session: session.to_owned(),
            id: id.to_owned(),
            pid,
            start: before.start,
            to: to.clone(),
            checked: Instant::now(),
            used: Instant::now(),
        });
        (to, true)
    }
}

#[cfg(test)]
mod tests;
