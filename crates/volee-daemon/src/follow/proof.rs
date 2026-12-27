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
//!   there only once something was said. That program is one started as a copy,
//!   whose command names the session, or one that was ready before, whose command
//!   names none. The hook of its start says how long ago the last answer was.
//!
//! A hook is the word of whoever calls: nothing goes anywhere until Claude Code
//! lists the new session, in the program the hooks named, and the old one no
//! more. In doubt, only the person says that both are the same agent, by linking
//! the new one to the role of the old one.
//!
//! What a session inherits from its terminal proves nothing: a spare session
//! Claude Code prepares has all of it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RoleRecord, RolesFile};
use volee_proto::ui::{Doubt, Place};
use volee_store::Store;

use super::{Moved, Via, Ways, go_on};
use crate::digest::{Digest, Digests};
use crate::transcript::Origin;
use crate::ui::roles;

/// An end and a start this close to each other are the two halves of one step.
const TOGETHER_MS: i64 = 60_000;
/// How long after a session began its hooks are read for the one before it:
/// its transcript says it by then.
const RECENT_MS: i64 = 10 * 60_000;
/// A listing made this long after a step shows what came of it.
const LISTED_MS: i64 = 10_000;
/// How long after its start a session that is not listed says something by it.
const STARTS_MS: i64 = 15_000;
/// A program says its session started a moment after it did.
const STARTED_MS: i64 = 2_000;
/// How far from the end of a turn a copy may say that the last answer was: it
/// counts in seconds (63 ms and 15 s, measured once on 2.1.358).
const ANSWERED_MS: i64 = 3_000;
/// How long after a session is listed no more the ones it may have gone on in are
/// all listed, when a copy was there before.
const ALL_LISTED_MS: i64 = 5_000;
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

/// The launches of volee, and what the person linked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Known<'a> {
    pub(crate) launches: &'a [LaunchRecord],
    pub(crate) roles: &'a RolesFile,
}

impl<'a> Known<'a> {
    fn launched(self, session: &str) -> bool {
        let of = |record: &LaunchRecord| record.session_id.as_deref() == Some(session);
        self.launches.iter().any(of)
    }

    fn link(self, session: &str) -> Option<&'a RoleRecord> {
        let mut links = self.roles.roles.iter();
        links.find(|link| link.session_id == session)
    }

    fn has(self, session: &str) -> bool {
        self.launched(session) || self.link(session).is_some()
    }

    fn sessions(self) -> impl Iterator<Item = &'a String> {
        let launched = self.launches.iter();
        let launched = launched.filter_map(|record| record.session_id.as_ref());
        launched.chain(self.roles.roles.iter().map(|link| &link.session_id))
    }

    /// The place, the mission and the agent above of `session`, as a launch.
    fn place(self, session: &str) -> Option<LaunchRecord> {
        if self
            .link(session)
            .is_some_and(|link| link.role == Role::Alone)
        {
            return None;
        }
        let of = |record: &LaunchRecord| record.session_id.as_deref() == Some(session);
        let mut all = roles::over(self.roles, self.launches).into_iter().rev();
        all.find(of)
    }

    /// Whether the person linked `session` to the very role and mission `from`
    /// has: they say that it is the same agent.
    fn same(self, session: &str, from: &str) -> bool {
        if self.link(session).is_none() {
            return false;
        }
        let (Some(was), Some(is)) = (self.place(from), self.place(session)) else {
            return false;
        };
        // A lead may be named by the start of its id.
        let above = match (&was.parent, &is.parent) {
            (Some(was), Some(is)) => was.starts_with(is.as_str()) || is.starts_with(was.as_str()),
            _ => true,
        };
        was.kind != Place::Own
            && was.kind == is.kind
            && was.mission == is.mission
            && (was.kind != Place::Worker || was.mission.is_some() || above)
    }

    /// The same, of a coordinator: a mission has one. Said after `last`, when
    /// `from` was last heard.
    fn same_coordinator(self, session: &str, from: &str, last: i64) -> bool {
        self.link(session).is_some_and(|link| link.at > last)
            && self
                .place(from)
                .is_some_and(|was| was.kind == Place::Mission)
            && self.same(session, from)
    }
}

/// Whether the hooks of `session` say that it began by a `/clear`, in the
/// program `pid`: when it did.
fn begun_by_clear(store: &Store, session: &str, pid: u32) -> Option<i64> {
    let mut first = None;
    let read = store.each_event_from_the_first(session, |event| {
        first = Some(event);
        false
    });
    let first = read.map_or(None, |()| first)?;
    let payload: Value = serde_json::from_str(&first.payload).ok()?;
    let is = first.event == "SessionStart"
        && text(&payload, "source") == Some("clear")
        && program_in(&payload) == Some(pid);
    is.then_some(first.received_at)
}

/// The session whose `/clear`, in the program `pid`, gave `session`, as the
/// hooks say it: its end and the start of the other come together, in any
/// order. The transcript says the same a little later.
///
/// Anybody who can call the daemon can say these two: they count only for the
/// session Claude Code itself lists in that program.
fn cleared_into(
    store: &Store,
    digests: &Digests,
    session: &str,
    pid: u32,
    now: i64,
) -> Option<String> {
    let first_at = digests.of(store, session).first_at?;
    if now - first_at > RECENT_MS {
        return None;
    }
    let began = begun_by_clear(store, session, pid)?;
    let mut ends = Vec::new();
    let read = store.each_event_since(began - TOGETHER_MS, |event| {
        if event.event != "SessionEnd" || event.received_at > began + TOGETHER_MS {
            return;
        }
        let payload: Value = serde_json::from_str(&event.payload).unwrap_or(Value::Null);
        let id = event.session_id.filter(|id| id != session);
        if let Some(id) = id.filter(|_| text(&payload, "reason") == Some("clear")) {
            ends.push(((event.received_at - began).abs(), id));
        }
    });
    read.ok()?;
    // Of several in a row, the nearest: the others are those of other steps.
    ends.sort();
    let mut ends = ends.into_iter().map(|(_, id)| id);
    ends.find(|id| digests.of(store, id).program() == Some(pid))
}

/// The hook that says that `session` was started as a copy in the program `pid`, and
/// when it came.
fn copied_at(store: &Store, session: &str, pid: u32) -> Option<(i64, Value)> {
    let mut first = None;
    let read = store.each_event_from_the_first(session, |event| {
        first = Some(event);
        false
    });
    let first = read.map_or(None, |()| first)?;
    let payload: Value = serde_json::from_str(&first.payload).ok()?;
    let is = first.event == "SessionStart"
        && text(&payload, "source") == Some("fork")
        && program_in(&payload) == Some(pid);
    is.then_some((first.received_at, payload))
}

fn was_in(digest: &Digest, folder: &Path) -> bool {
    let folder = folder.to_string_lossy();
    let started = [
        &digest.started_in,
        &digest.first_started_in,
        &digest.worked_in,
    ];
    let worked = digest.worked_at.as_ref();
    started.into_iter().flatten().any(|at| *at == folder)
        || worked.is_some_and(|all| all.contains(&*folder))
}

/// Whether what volee heard of a session lets `one`, a copy that began at `began`
/// in another program, be it: it was in that folder, and said neither its end nor
/// anything of a turn since.
pub(super) fn may_be_copied(digest: &Digest, one: &Listed, began: i64) -> bool {
    digest.left.is_none()
        && digest.program().is_some_and(|pid| pid != one.pid)
        && was_in(digest, &one.cwd)
        && Memory::ran_at(digest).is_some_and(|at| at <= began)
        && digest.prompted.is_none_or(|at| at <= began)
}

/// When the last answer of the conversation was, as the hook of a copy of it says,
/// one that came at `began`.
fn answered_at(payload: &Value, began: i64) -> Option<i64> {
    let ago = payload.get("seconds_since_last_response")?.as_u64()?;
    began.checked_sub(i64::try_from(ago).ok()?.checked_mul(1000)?)
}

/// When the last turn of a session ended. One the person cut has no end, and its
/// answer has no time.
fn ended_at(digest: &Digest) -> Option<i64> {
    let ended = digest.ended.as_ref().map(|ended| ended.at);
    ended.filter(|at| digest.prompted.is_none_or(|prompt| prompt <= *at))
}

/// A listed session that is a copy of another, as far as anything says it.
struct Copied<'a> {
    one: &'a Listed,
    /// The session it was when it began: the person may have cleared it since.
    root: String,
    /// Its first hook, and when it came: `None` when no daemon heard it.
    start: Option<(i64, Value)>,
    /// What that one is a copy of, when it is said.
    from: Option<String>,
    /// Nothing was ever heard of it.
    unheard: bool,
}

impl Copied<'_> {
    /// Whether nothing is against `session` having gone on in this one.
    fn may_be(&self, session: &str, digest: &Digest) -> bool {
        if digest.left.is_some() {
            return false;
        }
        match (&self.from, &self.start) {
            // It was told more since: that is not where it went.
            (Some(from), start) => {
                let before = |at: i64| digest.prompted.is_none_or(|prompt| prompt <= at);
                from == session && start.as_ref().is_none_or(|(at, _)| before(*at))
            }
            (None, Some((began, payload))) => {
                may_be_copied(digest, self.one, *began)
                    && answered_at(payload, *began).is_none_or(|answer| {
                        ended_at(digest).map_or_else(
                            // The last answer is not known, but no older one is it.
                            || {
                                digest
                                    .ended
                                    .as_ref()
                                    .is_none_or(|e| answer >= e.at - ANSWERED_MS)
                            },
                            |ended| (ended - answer).abs() <= ANSWERED_MS,
                        )
                    })
            }
            (None, None) => false,
        }
    }

    /// Whether it may be a copy that began while no daemon ran: enough to prove
    /// nothing of the others.
    fn is_unknown(&self, digest: &Digest) -> bool {
        self.unheard && self.from.is_none() && was_in(digest, &self.one.cwd)
    }
}

/// The session that `one` is a copy of, when its program was ready before and names
/// none: the only one volee knows that Claude Code lists no more, that may be it, and
/// whose last turn ended when the copy says that the last answer was. That its own
/// program still runs is asked for later, as of any copy.
fn answered_then(
    store: &Store,
    heard: &dyn Fn(&str) -> Arc<Digest>,
    one: &Listed,
    is_listed: &dyn Fn(&str) -> bool,
    ways: &Ways,
    known: Known<'_>,
) -> Option<String> {
    let (began, payload) = copied_at(store, &one.session, one.pid)?;
    let answered = answered_at(&payload, began)?;
    let is_it = |session: &&String| {
        if is_listed(session) || ways.left(session) {
            return false;
        }
        let digest = heard(session);
        may_be_copied(&digest, one, began)
            && ended_at(&digest)
                .is_some_and(|at| at <= began && (at - answered).abs() <= ANSWERED_MS)
    };
    let all: HashSet<&String> = known.sessions().filter(is_it).collect();
    let mut all = all.into_iter();
    // Of two, nobody knows which one.
    all.next().filter(|_| all.next().is_none()).cloned()
}

/// Whether the program that a session started in still runs, read now by
/// `programs`, while the session itself said no end: when Claude Code does not
/// list it, the person moved it a moment ago, and the listing does not prove where
/// yet. `None` when the programs cannot be read. `follows` tells that it has the
/// work of a session before it: it counts even when nobody spoke to it yet.
pub(crate) fn may_be_moving(
    digest: &Digest,
    follows: bool,
    programs: impl FnOnce() -> Option<HashMap<u32, i64>>,
) -> Option<bool> {
    if digest.left.is_some() || digest.prompted.is_none() && !follows {
        return Some(false);
    }
    let (Some(pid), Some(at)) = (digest.program(), Memory::ran_at(digest)) else {
        return Some(false);
    };
    let began = programs()?.get(&pid).copied();
    Some(began.is_some_and(|began| began <= at + STARTED_MS))
}

/// Each program of this machine and when it started.
pub(crate) fn programs() -> Option<HashMap<u32, i64>> {
    Machine { projects: None }.programs()
}

/// Whether nothing volee knows of `from` is against a `/clear` of it in the
/// program `pid`. When the daemon was down, it did not hear the end.
fn may_be_cleared(from: &Digest, pid: Option<u32>) -> bool {
    let cleared = from
        .left
        .as_ref()
        .map(|l| l.reason.as_deref() == Some("clear"));
    match (from.events, from.program()) {
        (0, _) => true,
        (_, None) => cleared == Some(true),
        (_, ran) => ran == pid && cleared != Some(false),
    }
}

/// A session Claude Code lists, with its program.
#[derive(Clone, Debug)]
pub(crate) struct Listed {
    pub(crate) session: String,
    pub(crate) pid: u32,
    pub(crate) cwd: PathBuf,
}

/// What the end that a session said is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    /// Its own, if it said one.
    Said,
    /// That of the terminal it had left before.
    OfItsTerminal,
    /// One or the other: a copy that may be it had just begun.
    Unsure,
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

/// One step from a session to the one after it.
struct Step {
    from: String,
    into: String,
    /// The left arrow's, or a copy; else a `/clear`.
    fork: bool,
    /// What the hooks said of `from` is against it: the word of the person
    /// makes it.
    unsure: bool,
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
    /// When each session was last listed.
    seen: HashMap<String, i64>,
    /// When each session volee knows was first seen to be listed no more.
    gone: HashMap<String, i64>,
    /// Since when, and until when, each program was listed beside a session: a copy
    /// that lived beside it for a while is not where it went.
    beside: HashMap<(u32, String), (i64, i64)>,
    /// The sessions that may go on in another one. Nobody starts them again
    /// but the person.
    held: HashMap<String, Doubt>,
}

/// The doubt about a session that may be `session`.
fn may_be(session: &str) -> Doubt {
    Doubt {
        session: Some(session.to_owned()),
        pid: None,
    }
}

impl Memory {
    /// That `session` may go on elsewhere, and nothing proves where.
    pub(crate) fn doubt(&self, session: &str) -> Option<Doubt> {
        self.held.get(session).cloned()
    }

    /// The program `session` started in, while it runs.
    pub(crate) fn program_of(
        &mut self,
        eyes: &dyn Eyes,
        session: &str,
        digest: &Digest,
    ) -> Option<u32> {
        let runs = self.runs(eyes, session, digest) == Some(true);
        digest.program().filter(|_| runs)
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
    fn ran_at(digest: &Digest) -> Option<i64> {
        digest
            .pane_at
            .or_else(|| digest.last.as_ref().map(|last| last.at))
    }

    /// Notes who is listed beside whom at `at`, and who is no more.
    fn note(&mut self, listed: &[Listed], known: Known<'_>, at: i64) {
        let is_listed = |id: &str| listed.iter().any(|one| one.session == id);
        let there = |pid: u32| listed.iter().any(|one| one.pid == pid);
        self.gone
            .retain(|session, _| !is_listed(session) && known.has(session));
        self.seen
            .retain(|session, _| is_listed(session) || known.has(session));
        self.beside.retain(|(pid, _), _| there(*pid));
        for one in listed {
            self.seen.insert(one.session.clone(), at);
        }
        for session in known.sessions() {
            if !is_listed(session) {
                self.gone.entry(session.clone()).or_insert(at);
                continue;
            }
            for one in listed.iter().filter(|one| one.session != *session) {
                let pair = (one.pid, session.clone());
                self.beside.entry(pair).or_insert((at, at)).1 = at;
            }
        }
    }

    /// The listed copies volee knows nothing of yet.
    #[allow(clippy::too_many_arguments)]
    fn copied<'a>(
        &mut self,
        store: &Store,
        digests: &Digests,
        eyes: &dyn Eyes,
        listed: &'a [Listed],
        ways: &Ways,
        known: Known<'_>,
        now: i64,
    ) -> Vec<Copied<'a>> {
        let mut found = Vec::new();
        for one in listed {
            let session = one.session.as_str();
            if ways.follows(session) || ways.left(session) || known.launched(session) {
                continue;
            }
            let mut root = one.session.clone();
            let mut origin = Origin::None;
            for _ in 0..STEPS {
                let by_hooks = cleared_into(store, digests, &root, one.pid, now);
                origin =
                    by_hooks.map_or_else(|| self.origin(eyes, &root, &one.cwd), Origin::Cleared);
                match &origin {
                    Origin::Cleared(from) => root.clone_from(from),
                    _ => break,
                }
            }
            let from = match origin {
                Origin::Forked(from) => Some(from),
                Origin::Unread => self.copy_in(eyes, one).filter(|_| root == one.session),
                Origin::Cleared(_) | Origin::None => continue,
            };
            found.push(Copied {
                one,
                start: copied_at(store, &root, one.pid),
                from,
                unheard: digests.of(store, &root).events == 0,
                root,
            });
        }
        found
    }

    /// The session that the program of `one` was started as a copy of, as its
    /// command says it.
    fn copy_in(&mut self, eyes: &dyn Eyes, one: &Listed) -> Option<String> {
        if !self.copies.contains_key(&one.pid)
            && let Some(line) = eyes.command(one.pid)
        {
            self.copies.insert(one.pid, copied(&line, &one.session));
        }
        self.copies.get(&one.pid).cloned().flatten()
    }

    /// Whether `one` was listed beside `session` for longer than a step takes.
    fn lived_beside(&self, one: &Listed, session: &str) -> bool {
        let pair = (one.pid, session.to_owned());
        self.beside
            .get(&pair)
            .is_some_and(|(from, to)| to - from >= LISTED_MS)
    }

    /// What was heard of `session`, and what its end is. The end that a terminal says
    /// once it is closed, after the agent left it, is not that of the agent: what is
    /// heard is given without it.
    fn heard(
        &self,
        store: &Store,
        digests: &Digests,
        made: &[Copied<'_>],
        session: &str,
    ) -> (Arc<Digest>, Ending) {
        let digest = digests.of(store, session);
        let Some(left) = &digest.left else {
            return (digest, Ending::Said);
        };
        let reason = left.reason.as_deref();
        // Those two are said when something else begins in its program.
        if matches!(reason, Some("clear" | "resume")) {
            return (digest, Ending::Said);
        }
        let (end, cut) = (left.at, !crate::again::on_purpose(reason));
        let seen = self.seen.get(session);
        let mut open = (*digest).clone();
        open.left = None;
        let mut began = made
            .iter()
            .filter(|copy| copy.may_be(session, &open))
            .filter_map(|copy| copy.start.as_ref().map(|(at, _)| *at))
            .filter(|at| *at <= end);
        // It was listed no more by then, or never beside a copy that had begun.
        let ending = if self.gone.get(session).is_some_and(|gone| *gone < end)
            || seen.is_some_and(|seen| began.clone().any(|at| *seen < at))
        {
            Ending::OfItsTerminal
        } else if cut && began.any(|at| seen.is_none() || end - at < LISTED_MS) {
            // This daemon never saw it: the one before may have been in doubt.
            Ending::Unsure
        } else {
            return (digest, Ending::Said);
        };
        (Arc::new(open), ending)
    }

    /// Whether the person said, since `session` went away, that `one` is it. Said
    /// before, it is of a second one with that role.
    fn is_said(&self, known: Known<'_>, one: &str, session: &str, digest: &Digest) -> bool {
        let last = digest.last.as_ref().map_or(0, |last| last.at);
        let last = self.seen.get(session).map_or(last, |seen| last.max(*seen));
        known.same(one, session) && known.link(one).is_some_and(|link| link.at > last)
    }

    /// The copies `session` may have gone on in, those the person linked to
    /// something else left out.
    fn may_be_in<'c, 'a>(
        &self,
        copied: &'c [Copied<'a>],
        session: &str,
        digest: &Digest,
        ways: &Ways,
        known: Known<'_>,
    ) -> Vec<&'c Copied<'a>> {
        let is_free = |copy: &&Copied<'_>| {
            let one = copy.one.session.as_str();
            !ways.follows(one)
                && (known.link(one).is_none() || self.is_said(known, one, session, digest))
        };
        let fits = |copy: &&Copied<'_>| {
            copy.may_be(session, digest) && !self.lived_beside(copy.one, session)
        };
        copied.iter().filter(is_free).filter(fits).collect()
    }

    /// Whether `session` surely went on in the copy `one`, that it is the origin of:
    /// no other may be it, now or in the listings to come. The word of the person
    /// goes before.
    #[allow(clippy::too_many_arguments)]
    fn only_in(
        &self,
        copied: &[Copied<'_>],
        one: &Listed,
        step: &Step,
        digest: &Digest,
        began: Option<i64>,
        ways: &Ways,
        known: Known<'_>,
        at: i64,
    ) -> bool {
        let session = step.from.as_str();
        if known.link(&one.session).is_some() {
            return self.is_said(known, &one.session, session, digest);
        }
        let mine = copied.iter().find(|copy| copy.one.session == one.session);
        if mine.is_some_and(|copy| copy.root == step.into) {
            let fits = self.may_be_in(copied, session, digest, ways, known);
            let is_it = |copy: &&Copied<'_>| copy.one.session == one.session;
            let others = copied.iter().filter(|copy| !is_it(copy));
            // What names the agent goes before one that says nothing.
            let named = mine.is_some_and(|copy| copy.from.is_some());
            let unknown = |copy: &Copied<'_>| {
                copy.is_unknown(digest)
                    && known.link(&copy.one.session).is_none()
                    && !self.lived_beside(copy.one, session)
            };
            if !fits.iter().any(is_it)
                || fits.len() > 1
                || !named && others.into_iter().any(unknown)
            {
                return false;
            }
        } else if began.is_some_and(|began| digest.prompted.is_some_and(|prompt| prompt > began)) {
            return false;
        }
        // It began once the first one was seen for the last time, or the one that
        // did would be listed by now.
        let seen = self.seen.get(session);
        let gone = self.gone.get(session);
        seen.is_some_and(|seen| began.is_some_and(|began| began > *seen))
            || gone.is_some_and(|gone| at - gone >= ALL_LISTED_MS)
    }

    /// Whether the program `session` started in still runs: `None` when nobody
    /// can tell.
    fn runs(&mut self, eyes: &dyn Eyes, session: &str, digest: &Digest) -> Option<bool> {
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
    /// on.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)] // One doubt at a time.
    pub(crate) fn look(
        &mut self,
        store: &Store,
        digests: &Digests,
        dir: &Path,
        listed: &[Listed],
        known: Known<'_>,
        eyes: &dyn Eyes,
        at: i64,
        now: i64,
    ) -> Result<Vec<Moved>, String> {
        let mut moved = Vec::new();
        let mut held = HashMap::new();
        let is_listed = |id: &str| listed.iter().any(|one| one.session == id);
        let mut ways = Ways::read(store);
        self.note(listed, known, at);
        let made = self.copied(store, digests, eyes, listed, &ways, known, now);
        for one in listed {
            // One volee launched is an agent of its own.
            if ways.left(&one.session) || ways.follows(&one.session) || known.launched(&one.session)
            {
                continue;
            }
            let steps = self.steps(
                store, digests, eyes, one, &made, &is_listed, &ways, &mut held, known, now,
            );
            // What nothing is kept for goes nowhere.
            let kept = |step: &Step| {
                let from = &step.from;
                known.has(from) || ways.follows(from) || store.keeps_for(from).unwrap_or(false)
            };
            let steps: Vec<Step> = steps.into_iter().skip_while(|step| !kept(step)).collect();
            // The person said what this one is: no doubt is left about it.
            let settled = known.link(&one.session).is_some();
            let mut doubt = |from: &str| {
                if !settled {
                    held.insert(from.to_owned(), may_be(&one.session));
                }
            };
            for step in &steps {
                let (digest, ending) = self.heard(store, digests, &made, &step.from);
                // It said that it ended: the person made a copy of it.
                let is_copy = step.fork && digest.left.is_some();
                if step.fork && !is_copy {
                    let began = digests.of(store, &step.into).first_at;
                    if !self.only_in(&made, one, step, &digest, began, &ways, known, at) {
                        break;
                    }
                }
                let proven = if step.fork {
                    !is_copy
                        && match ending {
                            Ending::Said => self.runs(eyes, &step.from, &digest) == Some(true),
                            Ending::OfItsTerminal => true,
                            Ending::Unsure => false,
                        }
                } else {
                    // Else nobody heard of it, not even which program it ran in.
                    !step.unsure && (digest.events > 0 || !known.has(&step.from))
                };
                let last = digest.left.as_ref().map_or(i64::MAX, |left| left.at);
                let same = if is_copy {
                    // Two workers may be copies of one another.
                    known.same_coordinator(&one.session, &step.from, last)
                } else {
                    !proven && known.same(&one.session, &step.from)
                };
                let via = match (proven, step.fork) {
                    (true, true) => Via::Background,
                    (true, false) => Via::Clear,
                    (false, fork) if same => {
                        if fork {
                            Via::Linked
                        } else {
                            Via::Clear
                        }
                    }
                    (false, _) => {
                        if !is_copy {
                            doubt(&step.from);
                        }
                        break;
                    }
                };
                let Some(done) = go_on(store, dir, &step.from, &step.into, via, now)? else {
                    break;
                };
                moved.push(done);
                ways = Ways::read(store);
            }
        }
        // Then the earlier conversations the person opened again: the one after
        // may go on in a copy, which comes first.
        for one in listed {
            let (end, since) = ways.walk(&one.session);
            if end == one.session || is_listed(end) || held.contains_key(end) {
                continue;
            }
            let (digest, _) = self.heard(store, digests, &made, end);
            // A listing older than the step still shows the one before.
            let after = match &digest.left {
                Some(left) => left.reason.as_deref() != Some("clear") && at >= left.at,
                None => at >= since + LISTED_MS && self.runs(eyes, end, &digest) == Some(false),
            };
            // It may be the one that goes on in a copy.
            if after && self.may_be_in(&made, end, &digest, &ways, known).is_empty() {
                let end = end.to_owned();
                moved.extend(go_on(store, dir, &end, &one.session, Via::Resume, now)?);
                ways = Ways::read(store);
            }
        }
        // Not listed, without a word of its end or with that of a `/clear`, and
        // its program is there: the person moved to something else in it, and
        // nothing says yet to what.
        for session in known.sessions() {
            if is_listed(session) || ways.left(session) || held.contains_key(session) {
                continue;
            }
            let (digest, _) = self.heard(store, digests, &made, session);
            let cleared = digest.left.as_ref().map(|left| {
                let cleared = left.reason.as_deref() == Some("clear");
                cleared && now - left.at >= LISTED_MS
            });
            // Since it went away, when that was seen.
            let went = self
                .gone
                .get(session)
                .filter(|_| self.seen.contains_key(session));
            let went = went.copied().or_else(|| Self::ran_at(&digest));
            let early = || went.is_none_or(|at| now - at < STARTS_MS);
            // One nobody spoke to leaves nothing, unless it had the work of another.
            let counts = || digest.prompted.is_some() || ways.follows(session);
            let runs = self.runs(eyes, session, &digest) == Some(true);
            let copies = self.may_be_in(&made, session, &digest, &ways, known);
            // The person may close its terminal before a word is said in the copy:
            // started again, it would run beside it.
            let waits = counts() && if runs { !early() } else { !copies.is_empty() };
            if !cleared.map_or(waits, |cleared| cleared && runs) {
                continue;
            }
            // The one that runs there now, unless it is known as another agent.
            let there = listed
                .iter()
                .find(|one| runs && Some(one.pid) == digest.program())
                .map(|one| one.session.as_str());
            let last = digest.last.as_ref().map_or(i64::MAX, |last| last.at);
            // The person gave the role to one, and no other agent that went away has it.
            let mut others = known.sessions().filter(|other| *other != session);
            let same_copy = copies
                .iter()
                .find(|copy| known.same(&copy.one.session, session))
                .filter(|copy| {
                    !others.any(|other| {
                        !is_listed(other)
                            && !ways.left(other)
                            && known.same(&copy.one.session, other)
                            && copy.may_be(other, &self.heard(store, digests, &made, other).0)
                            && !self.lived_beside(copy.one, other)
                    })
                })
                .map(|copy| copy.one.session.as_str());
            let is_it = |one: &&Listed| {
                let one = one.session.as_str();
                !ways.follows(one)
                    && !known.launched(one)
                    && (there == Some(one) && known.same(one, session)
                        || same_copy == Some(one)
                        || known.same_coordinator(one, session, last))
            };
            if let Some(one) = listed.iter().find(is_it) {
                let via = if cleared.is_some() {
                    Via::Clear
                } else {
                    Via::Linked
                };
                moved.extend(go_on(store, dir, session, &one.session, via, now)?);
                ways = Ways::read(store);
                continue;
            }
            let another = |one: &str| known.launched(one) || ways.follows(one);
            // The person said that it is another one, or it is an agent volee
            // knows, in the place of a conversation that was cleared.
            if there
                .is_some_and(|one| known.link(one).is_some() || cleared.is_some() && another(one))
            {
                continue;
            }
            // They said it of the copies too, since it went away.
            let told = made.iter().any(|copy| {
                let link = known.link(&copy.one.session);
                link.is_some_and(|link| link.at > last && !known.same(&copy.one.session, session))
                    && copy.may_be(session, &digest)
            });
            if copies.is_empty() && told {
                continue;
            }
            // Of several, the last one: that is the most likely.
            let copy = copies
                .iter()
                .max_by_key(|copy| copy.start.as_ref().map(|(at, _)| *at))
                .map(|copy| copy.one.session.as_str());
            let doubt = there.filter(|one| !another(one)).or(copy).map_or_else(
                || Doubt {
                    session: None,
                    pid: digest.program(),
                },
                may_be,
            );
            held.insert(session.clone(), doubt);
        }
        self.held = held;
        Ok(moved)
    }

    /// The steps from a session volee may know to the listed one, the oldest
    /// first. A session that is listed itself, or whose work went elsewhere,
    /// gives nothing; nor one that did not end by a `/clear`, in the program the
    /// next one runs in.
    #[allow(clippy::too_many_arguments)]
    fn steps(
        &mut self,
        store: &Store,
        digests: &Digests,
        eyes: &dyn Eyes,
        one: &Listed,
        made: &[Copied<'_>],
        is_listed: &dyn Fn(&str) -> bool,
        ways: &Ways,
        held: &mut HashMap<String, Doubt>,
        known: Known<'_>,
        now: i64,
    ) -> Vec<Step> {
        let settled = known.link(&one.session).is_some();
        let mut steps: Vec<Step> = Vec::new();
        let mut into = one.session.clone();
        // The program of `into`.
        let mut pid = Some(one.pid);
        while steps.len() < STEPS {
            let by_hooks = pid.and_then(|pid| cleared_into(store, digests, &into, pid, now));
            let origin = match by_hooks {
                Some(from) => Origin::Cleared(from),
                None => self.origin(eyes, &into, &one.cwd),
            };
            let (from, fork) = match origin {
                Origin::Cleared(from) => (from, false),
                Origin::Forked(from) => (from, true),
                // Nothing was said in it yet: the program tells.
                Origin::Unread if into == one.session => {
                    let copy = self.copy_in(eyes, one);
                    let heard = |session: &str| self.heard(store, digests, made, session).0;
                    let then = || answered_then(store, &heard, one, is_listed, ways, known);
                    match copy.or_else(then) {
                        Some(from) => (from, true),
                        None => break,
                    }
                }
                Origin::Unread | Origin::None => break,
            };
            let seen = from == one.session || steps.iter().any(|step| step.from == from);
            if seen || is_listed(&from) || ways.left(&from) {
                break;
            }
            let digest = digests.of(store, &from);
            let unsure = !fork && !may_be_cleared(&digest, pid);
            if fork {
                pid = digest.program();
            } else if unsure && !known.same(&one.session, &from) {
                // One says that it comes from the other, and the rest does not
                // agree: only the person starts it again.
                if !settled {
                    held.insert(from, may_be(&one.session));
                }
                break;
            }
            let followed = ways.follows(&from);
            steps.push(Step {
                from: from.clone(),
                into,
                fork,
                unsure,
            });
            into = from;
            if followed || unsure {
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
