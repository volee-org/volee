//! The agents whose session ended without the person asking for it, and that
//! can go on where they were (ADR 0052).
//!
//! The daemon starts none: it says which ones and why, and gives each to one
//! client of the person at a time. What Claude Code says of an end
//! (measured on 2.1.358):
//!
//! - `/exit`, `ctrl+d`, `/clear`, `/resume` and `/logout` have a reason of
//!   their own in the `SessionEnd` hook: the person did it.
//! - A closed terminal, a signal, `claude stop`, `ctrl+x` in `claude agents`
//!   and a machine that shuts down all say `other`. What tells them apart is
//!   around: the machine started again right after, or others ended at the
//!   same moment. How long it had rested tells nothing.
//! - A killed process says nothing, nor do the sessions at rest that Claude
//!   Code stops by itself.
//!
//! When nothing tells, the person is asked, one by one, and "all" leaves the
//! agent out. Everything that decides is pure: [`end_of`] and [`held`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use volee_proto::act::Acted;
use volee_proto::again::{Again, ClaimParams, Claimed, DoneParams, Hold, Start};
use volee_proto::mission::display_name;
use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RolesFile};
use volee_proto::ui::{MissionCard, Place, UiAgent};
use volee_store::NewJournalEntry;

use crate::acts::{caller_of, now_ms};
use crate::delegation::Caller;
use crate::digest::Digest;
use crate::error::DaemonError;
use crate::server::Shared;

/// The file that says until when the daemon ran, in the state directory.
const FILE: &str = "alive.json";
/// How often it is written.
pub(crate) const BEAT: Duration = Duration::from_secs(30);
/// An end this close to the last sign of the machine was its shutdown.
const SHUTDOWN_MS: i64 = 2 * 60_000;
/// Ends this close to each other have one cause.
const TOGETHER_MS: i64 = 3_000;
/// After this long, an agent may simply be forgotten: the person is asked.
const OLD_MS: i64 = 14 * 24 * 60 * 60_000;
/// After this long it is not proposed any more.
const FORGOTTEN_MS: i64 = 30 * 24 * 60 * 60_000;
/// The reasons of a `SessionEnd` that are the person's doing.
const ON_PURPOSE: [&str; 4] = ["prompt_input_exit", "logout", "clear", "resume"];

/// When this machine started and stopped, as far as the daemon knows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Lifetime {
    /// The daemon last ran at.
    at: i64,
    /// It last ran before the machine started again at.
    before_boot: Option<i64>,
    /// When the machine started.
    #[serde(skip)]
    boot: Option<i64>,
    /// When this daemon started.
    #[serde(skip)]
    since: i64,
}

impl Lifetime {
    /// Reads what the daemon before this one left. `boot` is when the machine
    /// started.
    fn follow(before: Self, boot: Option<i64>, now: i64) -> Self {
        let restarted = boot.is_some_and(|boot| before.at > 0 && before.at < boot);
        Self {
            at: now,
            before_boot: if restarted {
                Some(before.at)
            } else {
                before.before_boot
            },
            boot,
            since: now,
        }
    }

    pub(crate) fn start(dir: &Path) -> Self {
        let before = std::fs::read_to_string(dir.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let life = Self::follow(before, boot(), now_ms());
        life.beat(dir);
        life
    }

    /// Writes that the daemon runs.
    pub(crate) fn beat(self, dir: &Path) {
        let life = Self {
            at: now_ms(),
            ..self
        };
        let write = || -> std::io::Result<()> {
            let path = dir.join(FILE);
            let temporary = path.with_extension("json.tmp");
            std::fs::write(&temporary, serde_json::to_string(&life)?)?;
            std::fs::rename(temporary, path)
        };
        if let Err(error) = write() {
            tracing::warn!(%error, "cannot note that the daemon runs");
        }
    }
}

/// When the machine started, in milliseconds since the Unix epoch.
pub(crate) fn boot() -> Option<i64> {
    let seconds = if cfg!(target_os = "macos") {
        // `{ sec = 1795809798, usec = 198813 } Fri Nov 27 21:03:18 2026`
        let mut command = Command::new("/usr/sbin/sysctl");
        command.args(["-n", "kern.boottime"]);
        let said = volee_mux::exec::run(command, "", Duration::from_secs(3)).ok()?;
        said.split_once("sec = ")?.1.split(',').next()?.to_owned()
    } else {
        let said = std::fs::read_to_string("/proc/stat").ok()?;
        let line = said.lines().find_map(|line| line.strip_prefix("btime "))?;
        line.to_owned()
    };
    Some(seconds.trim().parse::<i64>().ok()? * 1000)
}

/// What is known of the end of a session.
#[derive(Clone, Debug, Default)]
struct Facts {
    /// The person ended it through volee, and it did nothing since.
    ended_in_volee: bool,
    /// An older volee read its hooks and kept no word of its end.
    untold: bool,
    /// Its last hook: when.
    last: Option<i64>,
    /// Its `SessionEnd`: when and why.
    left: Option<(i64, Option<String>)>,
    /// When it ended its last turn; `None` when one was running.
    rested: Option<i64>,
    /// Another agent ended at the same moment.
    together: bool,
}

/// How a session ended.
#[derive(Clone, Debug, PartialEq, Eq)]
enum End {
    /// The person ended it: it is not proposed.
    OnPurpose,
    /// Nobody chose it.
    Cut(String),
    /// The person may have.
    Unclear(String),
}

/// Whether the reason of a `SessionEnd` is the person's doing.
pub(crate) fn on_purpose(reason: Option<&str>) -> bool {
    reason.is_some_and(|reason| ON_PURPOSE.contains(&reason))
}

fn end_of(facts: &Facts, life: &Lifetime) -> End {
    if facts.ended_in_volee {
        return End::OnPurpose;
    }
    let Some(last) = facts.last else {
        return End::Unclear("volee received nothing from it".to_owned());
    };
    let Some((at, reason)) = &facts.left else {
        if facts.untold {
            return End::Unclear("an older volee did not note how it ended".to_owned());
        }
        // It never said that it ends.
        return if life.boot.is_some_and(|boot| last < boot) {
            End::Cut("the machine stopped".to_owned())
        } else if last >= life.since {
            End::Cut("Claude Code stopped it, or its process was killed".to_owned())
        } else {
            End::Unclear("it ended while volee did not run".to_owned())
        };
    };
    if on_purpose(reason.as_deref()) {
        return End::OnPurpose;
    }
    let at_shutdown = life.boot.is_some_and(|boot| *at < boot)
        && life
            .before_boot
            .is_some_and(|before| *at >= before - SHUTDOWN_MS);
    if at_shutdown {
        return End::Cut("the machine stopped".to_owned());
    }
    if facts.together {
        return End::Cut("it ended together with others".to_owned());
    }
    // How long it had rested proves nothing: `claude stop` says the same.
    match facts.rested {
        Some(_) => End::Unclear("you or its terminal ended it".to_owned()),
        None => End::Unclear("it ended in the middle of a turn, by you or its terminal".to_owned()),
    }
}

/// What is known of the place a session would go on in.
struct Ground<'a> {
    cwd: &'a Path,
    is_dir: bool,
    /// Its conversation is on disk; `None` when nobody can look.
    conversation: Option<bool>,
    /// A running session has its name, in the same directory.
    taken: bool,
    /// It is a worker in a repository, and git did not say where its work is.
    unread: bool,
    age: Option<i64>,
}

fn held(ground: &Ground, end: &End) -> Option<Hold> {
    if !ground.is_dir {
        let cwd = ground.cwd.display();
        return Some(Hold::Cannot(format!(
            "its directory {cwd} no longer exists"
        )));
    }
    if ground.conversation == Some(false) {
        return Some(Hold::Cannot("its conversation is not found".to_owned()));
    }
    if ground.taken {
        return Some(Hold::Cannot(
            "another session of its name runs there".to_owned(),
        ));
    }
    let ask = match end {
        End::Unclear(why) => why.clone(),
        _ if ground.unread => "git does not say where its work is".to_owned(),
        _ if ground.age.is_some_and(|age| age > OLD_MS) => "it ended long ago".to_owned(),
        _ => return None,
    };
    Some(Hold::Ask(ask))
}

/// An agent volee gave a role to.
struct Known {
    session: String,
    name: Option<String>,
    place: Place,
    mission: Option<String>,
    record: Option<LaunchRecord>,
}

/// The agents of the open launches and of the links, the links last: they win.
fn known(launches: &[LaunchRecord], roles: &RolesFile, missions: &[MissionCard]) -> Vec<Known> {
    let mut found: BTreeMap<String, Known> = BTreeMap::new();
    for record in launches {
        let Some(session) = record.session_id.clone() else {
            continue;
        };
        // What a closed mission left waits for the person to tidy it, whatever
        // an earlier launch of the session said.
        if record.left_by.is_some() {
            found.remove(&session);
        } else {
            found.insert(
                session.clone(),
                Known {
                    session,
                    name: Some(record.name.clone()),
                    place: record.kind,
                    mission: record.mission.clone(),
                    record: Some(record.clone()),
                },
            );
        }
    }
    for linked in &roles.roles {
        let (place, mission) = match &linked.role {
            Role::Lead => (Place::Lead, None),
            Role::Coordinator { mission, .. } => (Place::Mission, Some(mission.clone())),
            Role::Worker { mission, .. } => (Place::Worker, mission.clone()),
            Role::Alone => {
                found.remove(&linked.session_id);
                continue;
            }
        };
        let before = found.remove(&linked.session_id);
        let (name, record) = before.map_or((None, None), |known| (known.name, known.record));
        found.insert(
            linked.session_id.clone(),
            Known {
                session: linked.session_id.clone(),
                name: name.or_else(|| linked.name.clone()),
                place,
                mission,
                record,
            },
        );
    }
    // Released, or ended by the person: its place is free (ADR 0050).
    for record in launches.iter().filter(|record| record.done_at.is_some()) {
        found.remove(record.session_id.as_deref().unwrap_or_default());
    }
    let closed = |name: &str| {
        let mut named = missions.iter().filter(|m| m.name == name).peekable();
        named.peek().is_some() && named.all(|m| m.closed_on.is_some())
    };
    found
        .into_values()
        .filter(|known| !known.mission.as_deref().is_some_and(closed))
        .collect()
}

/// What the daemon knows, to say who can be started again.
pub(crate) struct Scene<'a> {
    pub(crate) launches: &'a [LaunchRecord],
    pub(crate) roles: &'a RolesFile,
    pub(crate) missions: &'a [MissionCard],
    pub(crate) agents: &'a [UiAgent],
    /// Whether git was read once since the daemon started.
    pub(crate) whole: bool,
    pub(crate) digest: &'a dyn Fn(&str) -> Arc<Digest>,
    /// The sessions a decision or a message still waits for.
    pub(crate) awaited: &'a dyn Fn(&str) -> bool,
    /// Whether the person ended the session through volee, given the last sign
    /// of it.
    pub(crate) ended: &'a dyn Fn(&str, Option<i64>) -> bool,
    /// Why nobody knows whether a session goes on in another one.
    pub(crate) doubt: &'a dyn Fn(&str) -> Option<String>,
    /// Whether the conversation of a session is on disk; `None` when nobody
    /// can look.
    pub(crate) conversation: &'a dyn Fn(&str, &Path) -> Option<bool>,
    pub(crate) life: Lifetime,
    pub(crate) now: i64,
}

impl Scene<'_> {
    /// The agents that ended, those "all" starts first, then the leads, the
    /// coordinators and the workers; with each, whether it has nothing left to
    /// do and is not proposed.
    pub(crate) fn again(&self) -> Vec<(Start, bool)> {
        let alive = |known: &Known| {
            let mut agents = self.agents.iter();
            agents.any(|a| a.session_id == known.session && a.alive)
        };
        let all = known(self.launches, self.roles, self.missions);
        if all.iter().all(alive) {
            return Vec::new();
        }
        let all: Vec<(Known, Arc<Digest>)> = all
            .into_iter()
            .map(|known| {
                let digest = (self.digest)(&known.session);
                (known, digest)
            })
            .collect();
        // Those that run again tell of the ones that ended with them.
        let ends: Vec<(&str, i64)> = all
            .iter()
            .flat_map(|(known, digest)| {
                let cuts = digest.cuts.iter().copied();
                cuts.map(move |at| (known.session.as_str(), at))
            })
            .filter(|(session, at)| !(self.ended)(session, Some(*at)))
            .collect();
        // One that just ended may have nothing left to do: git says it in a moment, and
        // nobody starts it again before. The first reading is not waited for.
        let not_read = |known: &Known| {
            let mut agents = self.agents.iter();
            self.whole && agents.any(|a| a.session_id == known.session && a.unread)
        };
        let gone = all
            .iter()
            .filter(|(known, _)| !alive(known) && !not_read(known));
        let mut rows: Vec<(Start, bool)> = gone
            .filter_map(|(known, digest)| self.one(known, digest, &ends))
            .collect();
        rows.sort_by_key(|(start, _)| {
            let row = &start.agent;
            let order = match row.place {
                Place::Lead => 0,
                Place::Mission => 1,
                _ => 2,
            };
            let hold = match row.hold {
                None => 0,
                Some(Hold::Ask(_)) => 1,
                Some(Hold::Cannot(_)) => 2,
            };
            (hold, order, row.mission.clone(), row.name.clone())
        });
        rows
    }

    /// Whether nothing is left for this worker: it never committed, its last
    /// turn ended, and nothing waits for it. In doubt, no.
    fn nothing_left(&self, known: &Known, digest: &Digest, seen: Option<&UiAgent>) -> bool {
        // Its changes may be of before its last turn.
        let read = seen.filter(|agent| !agent.unread && agent.git_silence.is_none());
        let Some(agent) = read.filter(|_| known.place == Place::Worker) else {
            return false;
        };
        // With a branch of its own, what it delivered is no longer counted.
        let seat = known.record.as_ref().and_then(|r| r.seat.as_ref());
        let empty = agent
            .changes
            .is_some_and(|c| (c.ahead, c.files, c.dirty) == (0, 0, false));
        let working = digest.active.map_or(0, |(_, at)| at);
        // Said before the last words too: "Which one? I wait."
        let asks = |words: &str| {
            let last = words.trim_end().rsplit("\n\n").next();
            last.is_none_or(|last| last.trim().is_empty() || last.contains(['?', '？']))
        };
        let ended = digest.ended.as_ref().is_some_and(|turn| {
            turn.at >= working
                && turn.at >= digest.prompted.unwrap_or(0)
                && turn.error.is_none()
                && turn.background == 0
                && turn.words.as_deref().is_some_and(|words| !asks(words))
        });
        let runs = digest.drones().iter().any(|drone| drone.ended_at.is_none());
        empty
            && only_there(agent, digest)
            && seat.is_none_or(|seat| !seat.own)
            && ended
            && !runs
            && agent.waiting_for.is_none()
            && !(self.awaited)(&known.session)
    }

    fn one(&self, known: &Known, digest: &Digest, ends: &[(&str, i64)]) -> Option<(Start, bool)> {
        let seen = self.agents.iter().find(|a| a.session_id == known.session);
        let seat = known.record.as_ref().and_then(|r| r.seat.as_ref());
        // Its work is merged and nothing is left in its worktree. A worker on
        // the branch of its mission is of use until somebody says it is done.
        let landed = seen
            .filter(|agent| seat.is_none() && agent.worked_in.is_none())
            .filter(|_| !crate::agents_view::started_elsewhere(digest))
            // It may have done more since.
            .filter(|agent| agent.git_silence.is_none())
            .and_then(|agent| agent.changes)
            .is_some_and(|changes| changes.merged && !changes.dirty);
        if known.place == Place::Worker && landed {
            return None;
        }
        let last = digest.last.as_ref().map(|last| last.at);
        let left = digest.left.as_ref();
        // A session just launched is not listed yet.
        if left.is_none() && seen.is_none() && last.is_none_or(|at| self.now - at < 60_000) {
            return None;
        }
        let ended_at = left.map(|left| left.at).or(last);
        let age = ended_at.map(|at| self.now - at);
        if age.is_some_and(|age| age > FORGOTTEN_MS) {
            return None;
        }
        let working = digest.active.map_or(0, |(_, at)| at);
        let rested = digest.ended.as_ref().map(|turn| turn.at);
        let together = left.is_some_and(|left| {
            ends.iter()
                .any(|(id, at)| *id != known.session && (at - left.at).abs() <= TOGETHER_MS)
        });
        let facts = Facts {
            ended_in_volee: (self.ended)(&known.session, last),
            untold: !digest.tells_ends,
            last,
            left: left.map(|left| (left.at, left.reason.clone())),
            rested: rested.filter(|at| *at >= working),
            together,
        };
        let doubt = (self.doubt)(&known.session);
        // Only the person can tell (ADR 0063).
        let end = end_of(&facts, &self.life);
        // A `/clear` ends the session, not the agent.
        let cleared = left.is_some_and(|left| left.reason.as_deref() == Some("clear"));
        let chosen = end == End::OnPurpose && (facts.ended_in_volee || !cleared);
        let end = match &doubt {
            Some(why) if !chosen => End::Unclear(why.clone()),
            _ => end,
        };
        let how = match &end {
            End::OnPurpose => return None,
            End::Cut(how) | End::Unclear(how) => how.clone(),
        };
        let cwd = seat
            .map(|seat| seat.folder.clone())
            .or_else(|| digest.started_in.clone().map(PathBuf::from))
            .or_else(|| seen.map(|agent| agent.cwd.clone()))
            .or_else(|| digest.worked_in.clone().map(PathBuf::from))
            .or_else(|| known.record.as_ref().map(|record| record.cwd.clone()))?;
        let name = known
            .name
            .clone()
            .or_else(|| seen.map(display_name))
            .unwrap_or_else(|| known.session.chars().take(8).collect());
        let ground = Ground {
            is_dir: cwd.is_dir(),
            conversation: (self.conversation)(&known.session, &cwd),
            taken: self.agents.iter().any(|a| {
                a.alive
                    && a.session_id != known.session
                    && a.name.as_deref() == Some(name.as_str())
                    && a.cwd == cwd
            }),
            unread: known.place == Place::Worker
                && seat.is_none()
                && seen.is_none_or(|agent| agent.changes.is_none() || agent.git_silence.is_some())
                && crate::agents_view::git_root(&cwd).is_some(),
            age,
            cwd: &cwd,
        };
        let row = Again {
            session_id: known.session.clone(),
            name,
            place: known.place,
            mission: known.mission.clone(),
            hold: held(&ground, &end).map(|hold| match (hold, doubt) {
                // That other session may be it.
                (Hold::Cannot(_), Some(why)) if ground.taken => Hold::Cannot(why),
                (hold, _) => hold,
            }),
            cwd,
            ended_at,
            how,
        };
        let start = Start {
            agent: row,
            effort: digest.effort.clone(),
            record: known.record.clone(),
        };
        Some((start, self.nothing_left(known, digest, seen)))
    }
}

/// Whether the changes of `agent` were read where it works, and it was in no
/// other worktree, where it may have left some.
fn only_there(agent: &UiAgent, digest: &Digest) -> bool {
    let root = crate::agents_view::git_root;
    // As its hooks name it: a link stays one on both sides.
    let there = root(&agent.cwd);
    let places = digest
        .worked_at
        .as_ref()
        .filter(|places| !places.is_empty());
    agent.worked_in.is_none()
        && !agent.place_guessed
        && there.is_some()
        && places.is_some_and(|all| all.iter().all(|place| root(Path::new(place)) == there))
}

fn person_only(caller: &Caller) -> Result<(), String> {
    crate::delegation::person_only(
        caller,
        "starts an agent again: ask them to run it in their own shell, or to press A in volee",
    )
}

/// What a claim says when nothing tells why a session has no row: it ended on purpose, its
/// work landed, it was released, or it is not listed yet. Never that it has nothing left
/// to do: that rule only keeps a row out of what is proposed, and refuses nobody.
const NOT_NOW: &str =
    "it cannot be resumed right now: look at the list again, and try again if it is there";

/// Why there is nothing to start again of the agent that the reading with no row for it
/// shows as `seen`.
fn not_startable(seen: Option<&UiAgent>) -> &'static str {
    match seen {
        Some(agent) if agent.alive => "it runs already",
        Some(agent) if agent.unread => "git is still read for it: try again in a moment",
        _ => NOT_NOW,
    }
}

/// What a claim says when volee has read nothing yet: nothing of what the agent has left.
pub(crate) fn nothing_read() -> &'static str {
    tracing::debug!(
        why = NOT_NOW,
        "no reading for a claim to start an agent again"
    );
    NOT_NOW
}

/// What starts `session` again by one reading, `rows` being what [`Scene::again`] says of
/// `agents`: its row, or why it has none. Both are of that reading: a reason taken from an
/// earlier one tells of an agent as it no longer is.
pub(crate) fn at_the_act(
    rows: Vec<(Start, bool)>,
    agents: &[UiAgent],
    session: &str,
) -> Result<Start, &'static str> {
    let mut starts = rows.into_iter().map(|(start, _)| start);
    if let Some(start) = starts.find(|start| start.agent.session_id == session) {
        return Ok(start);
    }
    let seen = agents.iter().find(|agent| agent.session_id == session);
    let why = not_startable(seen);
    tracing::debug!(
        why,
        listed = seen.is_some(),
        alive = seen.is_some_and(|agent| agent.alive),
        git_being_read = seen.is_some_and(|agent| agent.unread),
        "a claim to start an agent again finds no row for it"
    );
    Err(why)
}

/// `again.claim`.
pub(crate) async fn claim(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: ClaimParams,
) -> Result<Claimed, DaemonError> {
    let refused = |why: String| Claimed {
        start: None,
        refused: Some(why),
    };
    let (caller, _) = caller_of(shared, peer, params.by).await;
    if let Err(why) = person_only(&caller) {
        return Ok(refused(why));
    }
    let actions = actions(shared)?;
    // Held first, then read: nothing can start it in between.
    if let Err(why) = actions.claim(&params.session_id) {
        return Ok(refused(why));
    }
    let start = crate::ui::startable(shared, params.session_id.clone()).await;
    let mission = start.as_ref().ok();
    let mission = mission.and_then(|start| start.agent.mission.clone());
    let closing = match (mission, crate::ui::launch_store(shared)) {
        (Some(mission), Ok(store)) => crate::missions::not_closing(&store, &mission).err(),
        _ => None,
    };
    let answer = match start {
        Ok(_) if closing.is_some() => refused(closing.unwrap_or_default()),
        Err(why) => refused(why.to_owned()),
        Ok(start) => match &start.agent.hold {
            Some(Hold::Cannot(why)) => refused(why.clone()),
            Some(Hold::Ask(why)) if params.all => refused(why.clone()),
            _ => Claimed {
                start: Some(start),
                refused: None,
            },
        },
    };
    if answer.start.is_none() {
        actions.release(&params.session_id, false);
    }
    Ok(answer)
}

/// `again.done`.
pub(crate) async fn done(
    shared: &Arc<Shared>,
    peer: Option<u32>,
    params: DoneParams,
) -> Result<Acted, DaemonError> {
    let (caller, seen) = caller_of(shared, peer, params.by).await;
    let answer = |ok: bool, message: String| Acted { ok, message };
    if let Err(why) = person_only(&caller) {
        return Ok(answer(false, why));
    }
    let actions = actions(shared)?;
    if !actions.release(&params.session_id, params.ok) {
        return Ok(answer(false, "nobody was starting it".to_owned()));
    }
    let name = seen
        .again
        .iter()
        .find(|row| row.session_id == params.session_id)
        .map_or_else(
            || params.session_id.chars().take(8).collect(),
            |row| row.name.clone(),
        );
    actions.note(&NewJournalEntry {
        at: now_ms(),
        repo: "",
        branch: &name,
        tip: "",
        kind: "resume",
        ok: params.ok,
        automatic: false,
        message: &format!("resume {name}: {}", params.said),
    });
    if let Some(ui) = shared.ui.get() {
        ui.look_again();
    }
    Ok(answer(true, String::new()))
}

fn actions(shared: &Arc<Shared>) -> Result<Arc<crate::actions::Actions>, DaemonError> {
    shared
        .services
        .get()
        .and_then(|services| services.actions.clone())
        .ok_or_else(|| DaemonError::Unavailable("this daemon starts nothing again".to_owned()))
}

#[cfg(test)]
mod tests;
