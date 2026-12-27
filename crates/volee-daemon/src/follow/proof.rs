//! What proves that a session goes on in another one (ADR 0063), measured on
//! Claude Code 2.1.358:
//!
//! - `/clear` says `SessionEnd` with the reason `clear`, then `SessionStart`
//!   with the source `clear`, from the same program. `/resume` in a session says
//!   the same two with `resume`.
//! - The left arrow says no end. The new session starts in another program,
//!   while the first one still runs and shows the list of the agents.
//! - The transcript of the new session names the one before it, in a line
//!   `derived-from`, with `clear` or `fork`. After the left arrow the file is
//!   there only once something was said.
//!
//! What a session inherits from its terminal proves nothing: a spare session
//! Claude Code prepares has all of it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;
use volee_store::Store;

use super::{Moved, Via, Ways, go_on};
use crate::digest::Digests;
use crate::transcript::Origin;

/// An end and a start this close to each other are the two halves of one step.
const TOGETHER_MS: i64 = 60_000;
/// A listing made this long after a step shows what came of it.
const LISTED_MS: i64 = 10_000;
/// How long after its start a session that is not listed says something by it.
const STARTS_MS: i64 = 15_000;
/// A program says its session started a moment after it did.
const STARTED_MS: i64 = 2_000;
/// How long the program table is believed.
const TABLE: Duration = Duration::from_secs(5);
/// How long after a transcript was not found it is looked for again.
const AGAIN: Duration = Duration::from_secs(3);
/// More steps than this from one listed session to the one volee knows are not
/// followed.
const STEPS: usize = 50;

fn text<'a>(payload: &'a Value, key: &str) -> Option<&'a str> {
    payload.get(key).and_then(Value::as_str)
}

/// The program that ran the hook of a `SessionStart`.
fn program_in(payload: &Value) -> Option<u32> {
    text(payload.get("volee_pane")?, "PPID")?.parse().ok()
}

/// Whether the hook `event` of `session`, just stored at `at`, is half of a
/// `/clear` or of a `/resume`; the other half may have come first. The agent
/// then goes on in the new session.
pub(crate) fn heard(
    store: &Store,
    digests: &Digests,
    dir: &Path,
    event: &str,
    session: &str,
    at: i64,
) -> Result<Option<Moved>, String> {
    if !matches!(event, "SessionStart" | "SessionEnd") {
        return Ok(None);
    }
    let failed = |error: volee_store::StoreError| error.to_string();
    // The newest start of each program, and the ends, the newest last.
    let mut starts: Vec<(String, String, u32)> = Vec::new();
    let mut ends: Vec<(String, String)> = Vec::new();
    let mut last = None;
    store
        .each_event_since(at - TOGETHER_MS, |event| {
            let starts_one = event.event == "SessionStart";
            if !starts_one && event.event != "SessionEnd" {
                return;
            }
            let payload: Value = serde_json::from_str(&event.payload).unwrap_or(Value::Null);
            let Some(id) = event.session_id else { return };
            let how = text(&payload, if starts_one { "source" } else { "reason" });
            let how = how.unwrap_or_default().to_owned();
            if id == session {
                last = Some(how.clone());
            }
            if !starts_one {
                ends.push((id, how));
            } else if let Some(pid) = program_in(&payload) {
                starts.retain(|(_, _, other)| *other != pid);
                starts.push((id, how, pid));
            }
        })
        .map_err(failed)?;
    let Some(how) = last.filter(|how| how == "clear" || how == "resume") else {
        return Ok(None);
    };
    let digest = |id: &str| digests.of(store, id);
    let Some(pid) = digest(session).program() else {
        return Ok(None);
    };
    let (from, into) = if event == "SessionStart" {
        let ended = ends.iter().rev().find(|(id, reason)| {
            id != session && *reason == how && digest(id).program() == Some(pid)
        });
        (ended.map(|(id, _)| id.clone()), Some(session.to_owned()))
    } else {
        let started = starts.iter().find(|(_, _, other)| *other == pid);
        let started = started.filter(|(id, source, _)| id != session && *source == how);
        (Some(session.to_owned()), started.map(|(id, ..)| id.clone()))
    };
    let (Some(from), Some(into)) = (from, into) else {
        return Ok(None);
    };
    if how == "clear" {
        return go_on(store, dir, &from, &into, Via::Clear, at);
    }
    // Any conversation can be opened with `/resume`: only an earlier one of the
    // same agent is that agent.
    if Ways::read(store).end(&into) != from {
        return Ok(None);
    }
    go_on(store, dir, &from, &into, Via::Resume, at)
}

/// A session Claude Code lists, with its program.
#[derive(Clone, Debug)]
pub(crate) struct Listed {
    pub(crate) session: String,
    pub(crate) pid: u32,
    pub(crate) cwd: PathBuf,
}

/// What is read outside of the store.
pub(crate) trait Eyes {
    /// What the transcript of `session` says it comes from.
    fn origin(&self, session: &str, cwd: &Path) -> Origin;
    /// The command line of a program.
    fn command(&self, pid: u32) -> Option<String>;
    /// Each program and when it started; `None` when they cannot be read.
    fn programs(&self) -> Option<HashMap<u32, i64>>;
}

/// The machine.
pub(crate) struct Machine<'a> {
    pub(crate) projects: Option<&'a Path>,
}

impl Eyes for Machine<'_> {
    fn origin(&self, session: &str, cwd: &Path) -> Origin {
        self.projects.map_or(Origin::Unread, |projects| {
            crate::transcript::origin(projects, cwd, session)
        })
    }

    fn command(&self, pid: u32) -> Option<String> {
        volee_mux::process::commands()?.remove(&pid)
    }

    fn programs(&self) -> Option<HashMap<u32, i64>> {
        let now = crate::acts::now_ms();
        let rows = volee_mux::process::list(false)?.into_iter();
        let since = |age: u64| now - i64::try_from(age).unwrap_or(0) * 1000;
        Some(rows.map(|row| (row.pid, since(row.age_s))).collect())
    }
}

/// What the listings before this one taught.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    /// Where each session comes from, once that is sure.
    origins: HashMap<String, Origin>,
    /// The transcripts that were not there, and when that was seen.
    missing: HashMap<String, Instant>,
    /// The session whose copy each program was started with.
    copies: HashMap<u32, Option<String>>,
    table: Option<(Instant, Option<HashMap<u32, i64>>)>,
    /// The programs that ended, with their session: their number may be used
    /// again.
    over: HashSet<(String, u32)>,
    /// The sessions that may go on in another one. Nobody starts them again
    /// but the person.
    held: HashSet<String>,
}

impl Memory {
    /// Whether `session` may go on elsewhere, and nothing proves where.
    pub(crate) fn holds(&self, session: &str) -> bool {
        self.held.contains(session)
    }

    fn origin(&mut self, eyes: &dyn Eyes, session: &str, cwd: &Path) -> Origin {
        if let Some(known) = self.origins.get(session) {
            return known.clone();
        }
        let missing = self.missing.get(session);
        if missing.is_some_and(|at| at.elapsed() < AGAIN) {
            return Origin::Unread;
        }
        let origin = eyes.origin(session, cwd);
        if origin == Origin::Unread {
            self.missing.insert(session.to_owned(), Instant::now());
        } else {
            self.missing.remove(session);
            self.origins.insert(session.to_owned(), origin.clone());
        }
        origin
    }

    /// When the program of a session surely ran: at its last start, or, in a
    /// summary volee 0.25 kept, which does not say it, at its last hook.
    fn ran_at(digest: &crate::digest::Digest) -> Option<i64> {
        digest
            .pane_at
            .or_else(|| digest.last.as_ref().map(|last| last.at))
    }

    /// Whether the program `session` started in still runs: `None` when nobody
    /// can tell.
    fn runs(
        &mut self,
        eyes: &dyn Eyes,
        session: &str,
        digest: &crate::digest::Digest,
    ) -> Option<bool> {
        let (pid, at) = (digest.program()?, Self::ran_at(digest)?);
        let key = (session.to_owned(), pid);
        if self.over.contains(&key) {
            return Some(false);
        }
        let old = |(at, _): &(Instant, _)| at.elapsed() >= TABLE;
        if self.table.as_ref().is_none_or(old) {
            self.table = Some((Instant::now(), eyes.programs()));
        }
        let (_, table) = self.table.as_ref()?;
        // Started after the session did, it is another one with its number.
        let there = table.as_ref()?.get(&pid);
        let runs = there.is_some_and(|began| *began <= at + STARTED_MS);
        if !runs {
            self.over.insert(key);
        }
        Some(runs)
    }

    /// Reads a listing made at `at`: finds the agents that go on in another
    /// session and gives them their work, and says which sessions may have gone
    /// on. `known` are the sessions volee keeps something for.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn look(
        &mut self,
        store: &Store,
        digests: &Digests,
        dir: &Path,
        listed: &[Listed],
        known: &[String],
        eyes: &dyn Eyes,
        at: i64,
        now: i64,
    ) -> Result<Vec<Moved>, String> {
        let mut moved = Vec::new();
        let mut held = HashSet::new();
        let is_listed = |id: &str| listed.iter().any(|one| one.session == id);
        for one in listed {
            let ways = Ways::read(store);
            if ways.left(&one.session) {
                // An earlier conversation, opened again by the person: a
                // listing older than the step still shows it.
                let (end, since) = ways.walk(&one.session);
                if !is_listed(end) && at >= since + LISTED_MS {
                    let end = end.to_owned();
                    moved.extend(go_on(store, dir, &end, &one.session, Via::Resume, now)?);
                }
                continue;
            }
            if ways.follows(&one.session) {
                continue;
            }
            for (from, into, fork) in self.steps(eyes, one, &is_listed, &ways) {
                if fork {
                    let digest = digests.of(store, &from);
                    // It said that it ended: the person made a copy of it.
                    if digest.left.is_some() {
                        break;
                    }
                    if self.runs(eyes, &from, &digest) != Some(true) {
                        held.insert(from);
                        break;
                    }
                }
                let via = if fork { Via::Background } else { Via::Clear };
                let Some(step) = go_on(store, dir, &from, &into, via, now)? else {
                    break;
                };
                moved.push(step);
            }
        }
        // Not listed, without a word of its end, and its program is there: the
        // person moved to something else in it, and nothing says yet to what.
        let ways = Ways::read(store);
        for session in known {
            if is_listed(session) || ways.left(session) || held.contains(session) {
                continue;
            }
            let digest = digests.of(store, session);
            let waits = Self::ran_at(&digest).is_none_or(|at| now - at < STARTS_MS);
            if digest.left.is_some() || digest.prompted.is_none() || waits {
                continue;
            }
            if self.runs(eyes, session, &digest) == Some(true) {
                held.insert(session.clone());
            }
        }
        self.held = held;
        Ok(moved)
    }

    /// The steps from a session volee may know to the listed one, the oldest
    /// first, each with whether it is the left arrow's. A session that is
    /// listed itself, or whose work went elsewhere, gives nothing.
    fn steps(
        &mut self,
        eyes: &dyn Eyes,
        one: &Listed,
        is_listed: &dyn Fn(&str) -> bool,
        ways: &Ways,
    ) -> Vec<(String, String, bool)> {
        let mut steps: Vec<(String, String, bool)> = Vec::new();
        let mut into = one.session.clone();
        while steps.len() < STEPS {
            let (from, fork) = match self.origin(eyes, &into, &one.cwd) {
                Origin::Cleared(from) => (from, false),
                Origin::Forked(from) => (from, true),
                // Nothing was said in it yet: the program tells.
                Origin::Unread if into == one.session => {
                    let copy = self.copies.entry(one.pid).or_insert_with(|| {
                        eyes.command(one.pid)
                            .and_then(|line| copied(&line, &one.session))
                    });
                    match copy.clone() {
                        Some(from) => (from, true),
                        None => break,
                    }
                }
                Origin::Unread | Origin::None => break,
            };
            let seen = from == one.session || steps.iter().any(|(_, id, _)| *id == from);
            if seen || is_listed(&from) || ways.left(&from) {
                break;
            }
            let known = ways.follows(&from);
            steps.push((from.clone(), into, fork));
            into = from;
            if known {
                break;
            }
        }
        steps.reverse();
        steps
    }
}

/// The session that the program of `session` was started as a copy of:
/// `claude --session-id <id> --fork-session --resume <its transcript, or it>`.
fn copied(line: &str, session: &str) -> Option<String> {
    if !line.contains(" --fork-session") || !line.contains(&format!(" --session-id {session}")) {
        return None;
    }
    let (_, after) = line.split_once(" --resume ")?;
    // A path may hold spaces.
    let named = match after.split_once(".jsonl") {
        Some((path, _)) => path.rsplit('/').next()?,
        None => after.split_whitespace().next()?,
    };
    let is_id =
        named.len() == session.len() && named.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    is_id.then(|| named.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_started_as_a_copy_names_the_session_it_copies() {
        let (old, new) = (
            "3e3ac6d9-62c4-49c5-ae0c-9c9c2aab1e57",
            "0664e71a-6ca4-4de8-b56b-12e1f1998cc0",
        );
        let of = |line: &str| copied(line, new);
        let path = format!(
            "claude --session-id {new} --fork-session --resume /Users/a b/.claude/projects/-x/{old}.jsonl --name n"
        );
        assert_eq!(of(&path).as_deref(), Some(old));
        let id = format!("claude --session-id {new} --fork-session --resume {old}");
        assert_eq!(of(&id).as_deref(), Some(old));
        // Not a copy, that of another, and a name.
        assert_eq!(
            of(&format!("claude --session-id {new} --resume {old}")),
            None
        );
        assert_eq!(copied(&id, old), None);
        let name = format!("claude --session-id {new} --fork-session --resume boss");
        assert_eq!(of(&name), None);
    }
}
