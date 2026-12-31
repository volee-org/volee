//! Whether a session was born of a launch. The start of an id the person's client gave
//! names one only when a single session has it, and that session began since. What an
//! agent, or a program volee cannot tell, said of it needs one proof more: a hook of
//! that launch that ran under the program of the session (ADR 0059). In doubt it stays
//! apart, and the person says what it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use volee_mux::programs::{Program, ReadAgent};
use volee_proto::records::LaunchRecord;
use volee_proto::ui::UiAgent;
use volee_store::Store;

use super::{NO_RECORDS, Sources, roles};
use crate::delegation::Past;
use crate::follow::Ways;
use crate::launches::waits_for_a_hook;
use crate::missions::has_settings_of;
use crate::transcript;

/// What was found of the sessions a launch may have started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Found {
    /// One was there before it, is that of another launch, or was linked.
    taken: bool,
    /// Several have the start of the id.
    several: bool,
    /// One began since, by its conversation or by what volee heard.
    since: bool,
}

/// What may prove a session that nothing proved yet: while it stays the same, the
/// conversations are not read again.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Signs {
    session: String,
    /// When Claude Code says that it started it.
    started: Option<i64>,
    /// When volee first heard of it.
    heard: Option<i64>,
    /// Its conversation is there, where it works or where it was launched.
    written: bool,
    /// The sessions of the launches, and those that were linked.
    others: BTreeSet<String>,
}

/// How long what could not be read is left alone.
pub(super) const AGAIN: Duration = Duration::from_secs(30);

/// How long a program no listed session runs in is remembered. Claude Code lists a
/// session after its first hooks.
const UNLISTED: Duration = Duration::from_secs(120);

/// How long a program that was read is known to be there. Older, it is read again
/// before it proves anything: another one may have its number by then.
const FRESH: Duration = Duration::from_secs(10);

/// How many programs are remembered for one launch: with two, nothing is proven.
const MOST: usize = 8;

/// An AI that ran a hook of a launch.
#[derive(Clone, Debug)]
struct Came {
    program: Program,
    /// When its last hook ran.
    at: Instant,
    /// When it was last read among the programs that run.
    read: Instant,
    /// It would prove its session, once it is read again.
    asks: bool,
    /// When to read it again, after the programs could not be read.
    later: Option<Instant>,
}

/// What came of reading programs again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Read {
    /// Whether one of them is there, or is gone.
    pub(super) known: bool,
    /// Whether one could not be read: that is tried again after [`AGAIN`].
    pub(super) unread: bool,
}

/// The programs that ran the hooks of one launch with no session yet.
#[derive(Debug, Default)]
struct Hooked {
    came: Vec<Came>,
    /// The sessions of two programs were listed: nothing tells which one it is, even
    /// once one of them is gone.
    several: bool,
}

/// What the hooks of each launch said. Nothing writes it down: after a restart of the
/// daemon, the next hook says it again. Held for an instant only: a hook waits for it.
#[derive(Debug, Default)]
pub(super) struct Hooks(BTreeMap<String, Hooked>);

/// The launches whose session is listed and not proven, with what was seen then, and
/// when to look again at what could not be read.
#[derive(Debug, Default)]
pub(super) struct Doubts {
    seen: BTreeMap<String, (Signs, Option<Instant>)>,
    /// How many times the conversations were read for one.
    #[cfg(test)]
    looks: u64,
}

/// The start of the id of the session `record` names, when it gives no whole one.
/// Any other text proves nothing ([`LaunchRecord::is_of`]), and an empty one is the
/// start of every session.
fn start_of(record: &LaunchRecord) -> Option<&str> {
    let short = record.short_id.as_deref();
    short.filter(|short| record.session_id.is_none() && volee_proto::records::is_short(short))
}

fn failed(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn conversation(projects: Option<&Path>, cwd: &Path, session: &str) -> Option<std::path::PathBuf> {
    transcript::locate(projects?, cwd, session)
}

impl Sources {
    /// What `ask` reads in the store, which is held for that only: the conversations
    /// are never read meanwhile.
    fn ask<T>(
        &self,
        ask: impl FnOnce(&Store) -> Result<T, volee_store::StoreError>,
    ) -> Result<T, String> {
        ask(&*self.store().ok_or(NO_RECORDS)?).map_err(failed)
    }

    /// When volee first heard of `session`.
    fn heard(&self, session: &str) -> Result<Option<i64>, String> {
        self.ask(|store| {
            let digest = self.digests.advance(store, session)?;
            Ok(digest.first_at.or(digest.last.as_ref().map(|last| last.at)))
        })
    }

    /// The sessions the person, or a lead, said something of.
    pub(super) fn linked(&self) -> BTreeSet<String> {
        let path = self.files.roles_file.as_deref();
        let file = path.map(roles::read).unwrap_or_default();
        file.roles.into_iter().map(|role| role.session_id).collect()
    }

    /// Judges what `record` says of its session: by its whole id, or by the start of
    /// it, and then `listed` is the one Claude Code lists. The one it had `before` is
    /// not judged again. What cannot be read is an error, never « nothing ».
    fn judge(
        &self,
        record: &LaunchRecord,
        listed: Option<&str>,
        before: Option<&str>,
    ) -> Result<Found, String> {
        let short = start_of(record);
        let (opened, launches, heard) = self.ask(|store| {
            let heard = short.map(|short| store.sessions_starting(short));
            Ok((
                store.launch_opened_at(&record.id)?,
                crate::launches::open(store)?,
                heard.transpose()?.unwrap_or_default(),
            ))
        })?;
        let linked = self.linked();
        let projects = self.files.projects.as_deref();
        let mut named: BTreeSet<String> = record.session_id.iter().cloned().collect();
        if let Some(short) = short {
            named.extend(heard);
            named.extend(launches.iter().filter_map(|l| l.session_id.clone()));
            named.extend(linked.iter().cloned());
            if let Some(projects) = projects {
                let written = transcript::sessions_starting(projects, short);
                named.extend(written.map_err(|error| {
                    format!("the conversations of Claude Code cannot be read: {error}")
                })?);
            }
            named.retain(|session| session.starts_with(short));
            // It is one of them, whatever else says so.
            named.extend(listed.map(str::to_owned));
        }
        let others = || launches.iter().filter(|l| l.id != record.id);
        let mut found = Found {
            // Another launch has the same start: only one of them started it.
            taken: short.is_some() && others().any(|l| l.short_id.as_deref() == short),
            several: named.len() > 1,
            since: false,
        };
        let earlier = |at: i64| opened.is_none_or(|opened| at < opened);
        for session in named.iter().filter(|named| before != Some(named.as_str())) {
            let file = conversation(projects, &record.cwd, session);
            // One whose age cannot be read may be older.
            let begun = file.map(|file| transcript::begun_at(&file).is_none_or(earlier));
            let heard = self.heard(session)?.map(earlier);
            found.since |= begun == Some(false) || heard == Some(false);
            found.taken |= begun == Some(true)
                || heard == Some(true)
                || linked.contains(session)
                || others().any(|l| l.is_of(session));
        }
        Ok(found)
    }

    /// What volee knows of the session `record` names, and of the one it named
    /// `before`.
    pub(super) fn past(&self, record: &LaunchRecord, before: Option<&str>) -> Result<Past, String> {
        let came = before.map(|session| self.heard(session)).transpose()?;
        let found = self.judge(record, None, before)?;
        Ok(Past {
            taken: found.taken,
            several: found.several,
            came: came.flatten().is_some(),
        })
    }

    /// Whether `session`, listed, is the one `record` started, of which it only has
    /// the start of the id. A session that just started has no conversation yet, and
    /// may send no hook: then Claude Code's list, which has it, says when it started.
    /// One started earlier than the launch is no proof against it: Claude Code keeps
    /// some ready for later.
    fn is_born_of(&self, record: &LaunchRecord, signs: &Signs) -> Result<bool, String> {
        let found = self.judge(record, Some(&signs.session), None)?;
        let opened = self.ask(|store| store.launch_opened_at(&record.id))?;
        let started = signs.started.zip(opened);
        let since = found.since || started.is_some_and(|(at, opened)| at >= opened);
        Ok(since && !found.taken && !found.several)
    }

    fn hooks(&self) -> MutexGuard<'_, Hooks> {
        self.hooks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that a hook of the launch `id` was run by the process `pid`, which says that
    /// `parent` is above it. Whether that is new. The programs are read once for each:
    /// not for a launch that has its session, which only a proven step moves (ADR 0063),
    /// nor for a program that said it before.
    pub(super) fn hook_came(
        &self,
        id: &str,
        pid: u32,
        parent: Option<u32>,
        read: ReadAgent,
    ) -> bool {
        let launches = self.ask(crate::launches::open).unwrap_or_default();
        let mut waiting = launches.iter().filter(|l| waits_for_a_hook(l));
        if !waiting.any(|record| record.id == id) {
            return false;
        }
        if let Some(hooked) = self.hooks().0.get_mut(id) {
            let mut known = hooked.came.iter_mut();
            if let Some(known) = known.find(|came| Some(came.program.pid) == parent) {
                known.at = Instant::now();
                return false;
            }
        }
        // Before it is read: that much is sure of it.
        let at = Instant::now();
        // Tried twice while the hook waits: later, nothing says what ran it. Then its
        // next hook does.
        let program = match read(pid).or_else(|_| read(pid)) {
            Ok(Some(program)) if !program.start.is_empty() => program,
            Ok(_) => {
                tracing::debug!(launch = id, pid, "no program of an AI runs this hook");
                return false;
            }
            Err(why) => {
                tracing::debug!(launch = id, pid, why, "cannot tell what runs this hook");
                return false;
            }
        };
        let mut hooks = self.hooks();
        let hooked = hooks.0.entry(id.to_owned()).or_default();
        if let Some(known) = hooked.came.iter_mut().find(|c| c.program.is(&program)) {
            (known.at, known.read, known.later) = (at, at, None);
            return false;
        }
        if hooked.came.len() >= MOST {
            hooked.several = true;
            return false;
        }
        hooked.came.push(Came {
            program,
            at,
            read: at,
            asks: false,
            later: None,
        });
        true
    }

    /// Whether a hook said something of a launch that has no session yet.
    pub(super) fn heard_a_hook(&self) -> bool {
        !self.hooks().0.is_empty()
    }

    /// Whether a program is to be read again before it proves its session.
    pub(super) fn asks_to_read(&self) -> bool {
        let hooks = self.hooks();
        let mut came = hooks.0.values().flat_map(|hooked| &hooked.came);
        came.any(|came| came.asks)
    }

    /// Reads those programs again: this may take seconds, so nothing is held meanwhile.
    /// One that is gone is forgotten until its next hook. When the programs could not be
    /// read, nothing is known of it: it is read again later.
    pub(super) fn read_again(&self, read: ReadAgent) -> Read {
        let mut asked = Vec::new();
        for (id, hooked) in &mut self.hooks().0 {
            for came in hooked.came.iter_mut().filter(|came| came.asks) {
                came.asks = false;
                asked.push((id.clone(), came.program.clone()));
            }
        }
        let mut done = Read::default();
        for (id, program) in &asked {
            let at = Instant::now();
            let now = read(program.pid);
            if let Some(hooked) = self.hooks().0.get_mut(id) {
                hooked.came.retain_mut(|came| {
                    if !came.program.is(program) {
                        return true;
                    }
                    match &now {
                        Ok(Some(now)) if now.is(program) => {
                            (came.read, came.later) = (at, None);
                            true
                        }
                        Ok(_) => false,
                        Err(_) => {
                            came.later = Some(Instant::now() + AGAIN);
                            true
                        }
                    }
                });
            }
            done.known |= now.is_ok();
            done.unread |= now.is_err();
        }
        done
    }

    /// The listed session each launch may have by its hooks, with the program that ran
    /// them: the only one that runs in such a program, called as the launch, and the one
    /// its client said. It is judged as any other before it is given anything.
    fn by_hook<'a>(
        &self,
        launches: &[LaunchRecord],
        agents: &'a [UiAgent],
        linked: &BTreeSet<String>,
    ) -> BTreeMap<String, (&'a UiAgent, Came)> {
        let mut found = BTreeMap::new();
        if !self.heard_a_hook() {
            return found;
        }
        let Ok(ways) = self.ask(|store| Ok(Ways::read(store))) else {
            return found;
        };
        let waiting: Vec<&LaunchRecord> = launches.iter().filter(|l| waits_for_a_hook(l)).collect();
        let mut hooks = self.hooks();
        (hooks.0).retain(|id, _| waiting.iter().any(|record| record.id == *id));
        for record in waiting {
            let Some(hooked) = hooks.0.get_mut(&record.id) else {
                continue;
            };
            let runs = |came: &Came| {
                let its = |a: &&UiAgent| a.preparation.is_none() && a.pid == Some(came.program.pid);
                agents.iter().filter(|a| a.alive).find(its)
            };
            hooked
                .came
                .retain(|came| runs(came).is_some() || came.at.elapsed() < UNLISTED);
            // One that is something else already is never this one, and hides no other.
            let is_known = |session: &str| {
                linked.contains(session) || launches.iter().any(|l| l.is_of(session))
            };
            let listed: Vec<(&UiAgent, &Came)> = (hooked.came.iter())
                .filter_map(|came| Some((runs(came)?, came)))
                .filter(|(agent, _)| !is_known(&agent.session_id))
                .collect();
            hooked.several |= listed.len() > 1;
            let [(agent, came)] = listed.as_slice() else {
                continue;
            };
            // The id volee chose is for a tab, where the words of the program are its own.
            let of_a_tab = record.as_said().session_id.as_ref() == Some(&record.id);
            if !hooked.several
                && agent.name.as_ref() == Some(&record.name)
                && crate::launches::is_said(record, &ways, &agent.session_id)
                && (!of_a_tab || has_settings_of(&came.program.command, &record.id))
            {
                found.insert(record.id.clone(), (*agent, (*came).clone()));
            }
        }
        found
    }

    /// Asks for `program`, which ran a hook of the launch `id`, to be read again.
    fn ask_to_read(&self, id: &str, program: &Program) {
        if let Some(hooked) = self.hooks().0.get_mut(id) {
            let its = hooked.came.iter_mut().filter(|c| c.program.is(program));
            its.for_each(|came| came.asks = true);
        }
    }

    /// Forgets what was said beside the tab of a launch, once that tab came: `agents` show
    /// it, or volee heard of it. One volee cannot tell of is left as it is, and proves
    /// nothing this time.
    pub(super) fn tabs_came(&self, launches: &mut [LaunchRecord], agents: &[UiAgent]) {
        let mut came = BTreeSet::new();
        for record in launches.iter_mut().filter(|l| l.another_was_said()) {
            let heard = self.heard(&record.id);
            let is_listed = agents.iter().any(|a| a.session_id == record.id);
            if is_listed || matches!(heard, Ok(Some(_))) {
                came.insert(record.id.clone());
            } else if heard.is_ok() {
                continue;
            }
            record.said = None;
        }
        if came.is_empty() {
            return;
        }
        if let Err(why) = self.ask(|store| crate::launches::tabs_came(store, &came)) {
            tracing::warn!(why, "cannot write down that the tab of a launch came");
        }
    }

    /// The sessions of `agents` proven to be born of a launch that has the start of
    /// their id, or whose hooks they ran, by launch. `linked` are those somebody said
    /// something of, and `started` says when Claude Code started one. One in doubt is
    /// looked at again only when what may prove it changed.
    pub(super) fn proven(
        &self,
        launches: &[LaunchRecord],
        agents: &[UiAgent],
        linked: &BTreeSet<String>,
        started: &dyn Fn(&str) -> Option<i64>,
    ) -> BTreeMap<String, String> {
        let mut proven = BTreeMap::new();
        let mut doubts = self.doubts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut before = std::mem::take(&mut doubts.seen);
        let by_hook = self.by_hook(launches, agents, linked);
        for record in launches {
            let its = listed(record, agents);
            let hooked = by_hook.get(&record.id);
            let agent = match (hooked, its.as_slice()) {
                (Some((agent, _)), _) | (None, [agent]) => *agent,
                // Two of them: neither is named.
                _ => continue,
            };
            // The whole id is judged as the start of one is.
            let record = &LaunchRecord {
                session_id: hooked.map(|(agent, _)| agent.session_id.clone()),
                ..record.clone()
            };
            let session = agent.session_id.clone();
            let mut others = linked.clone();
            for other in launches.iter().filter(|l| l.id != record.id) {
                others.extend(other.session_id.clone().or(other.short_id.clone()));
            }
            let projects = self.files.projects.as_deref();
            let signs = Signs {
                started: started(&session),
                heard: self.heard(&session).ok().flatten(),
                written: projects.is_some_and(|at| {
                    let folder = record.seat.as_ref().map(|seat| &seat.folder);
                    let mut works = [&agent.cwd, &record.cwd].into_iter().chain(folder);
                    works.any(|cwd| transcript::is_written(at, cwd, &session))
                }),
                others,
                session,
            };
            if let Some((id, (seen, again))) = before.remove_entry(&record.id)
                && seen == signs
                && again.is_none_or(|again| Instant::now() < again)
            {
                doubts.seen.insert(id, (seen, again));
                continue;
            }
            #[cfg(test)]
            {
                doubts.looks += 1;
            }
            match (self.is_born_of(record, &signs), hooked) {
                (Ok(true), Some((_, came))) if came.read.elapsed() >= FRESH => {
                    let later = came.later.filter(|later| Instant::now() < *later);
                    if later.is_some() {
                        doubts.seen.insert(record.id.clone(), (signs, later));
                    } else {
                        // Judged again right after.
                        self.ask_to_read(&record.id, &came.program);
                    }
                }
                (Ok(true), _) => {
                    proven.insert(record.id.clone(), signs.session);
                }
                (Ok(false), _) => {
                    doubts.seen.insert(record.id.clone(), (signs, None));
                }
                (Err(why), _) => {
                    tracing::warn!(launch = record.id, why, "cannot prove its session");
                    let again = Instant::now() + AGAIN;
                    doubts.seen.insert(record.id.clone(), (signs, Some(again)));
                }
            }
        }
        proven
    }
}

/// The listed sessions that have the start of an id `record` was given, while
/// nothing says the whole of it.
pub(super) fn listed<'a>(record: &LaunchRecord, agents: &'a [UiAgent]) -> Vec<&'a UiAgent> {
    let its = |agent: &&UiAgent| start_of(record).is_some() && record.is_of(&agent.session_id);
    agents.iter().filter(its).collect()
}

#[cfg(test)]
mod tests {
    use volee_core::AgentState;
    use volee_core::time::Timestamp;
    use volee_proto::methods::{AgentCard, AgentsView, HookFacts};
    use volee_proto::roles::{Role, RoleRecord, RoleSource, RolesFile};
    use volee_proto::ui::{Place, Snapshot, UiAgent};

    use super::*;
    use crate::delegation::{Caller, is_under, may_answer};
    use crate::launches::{from_client, told};
    use crate::ui::{Ui, UiFiles};

    const CAME: &str = "28ea197e-1111-4222-8333-444455556666";
    const OTHER: &str = "28ea197e-9999-4222-8333-444455556666";
    /// Before any file of the test, and after.
    const LONG_AGO: i64 = 1;
    const LATER: i64 = i64::MAX;

    /// The worker `till`, launched at `opened`, and the conversations of `sessions`.
    fn world(opened: i64, sessions: &[&str]) -> (tempfile::TempDir, Ui) {
        let dir = tempfile::tempdir().unwrap();
        let projects = dir.path().join("projects");
        for (at, session) in sessions.iter().enumerate() {
            let project = projects.join(format!("project-{at}"));
            std::fs::create_dir_all(&project).unwrap();
            std::fs::write(project.join(format!("{session}.jsonl")), "{}\n").unwrap();
        }
        let store = Store::open_in_memory().unwrap();
        told(&store, launch(None), None, opened).unwrap();
        let files = UiFiles {
            projects: Some(projects),
            roles_file: Some(dir.path().join("roles.json")),
            ..UiFiles::default()
        };
        (dir, Ui::late(Snapshot::default(), files, store))
    }

    fn launch(short: Option<&str>) -> LaunchRecord {
        LaunchRecord {
            id: "till".to_owned(),
            name: "till".to_owned(),
            kind: Place::Worker,
            mission: Some("cart".to_owned()),
            cwd: "/work".into(),
            short_id: short.map(str::to_owned),
            ..LaunchRecord::default()
        }
    }

    fn says(ui: &Ui, short: &str) {
        let store = ui.sources.store().unwrap();
        told(&store, launch(Some(short)), None, 2).unwrap();
    }

    /// `session` as the interfaces show it, once listed.
    fn shown(ui: &Ui, session: &str, started: Option<i64>) -> UiAgent {
        let mut agents = seen(ui, &[(session, "till", None)], started)
            .agents
            .into_iter();
        agents.find(|a| a.session_id == session).unwrap()
    }

    /// What the interfaces show with those sessions listed: their id, their name and
    /// their process.
    fn seen(ui: &Ui, listed: &[(&str, &str, Option<u32>)], started: Option<i64>) -> Snapshot {
        let card = |(session, name, pid): &(&str, &str, Option<u32>)| AgentCard {
            session_id: (*session).to_owned(),
            name: Some((*name).to_owned()),
            background: true,
            handle: None,
            alive: true,
            pid: *pid,
            cwd: "/work".into(),
            started_at: started.map(Timestamp::from_millis),
            state: AgentState::Idle,
            waiting_for: None,
            waits_for_person: None,
            asks_above: None,
            interrupted: None,
            repo: None,
            git: None,
            git_error: None,
            git_silence: None,
            hooks: HookFacts::default(),
            finished_work: false,
        };
        let view = AgentsView {
            agents: listed.iter().map(card).collect(),
            ..AgentsView::default()
        };
        (ui.sources).snapshot(&view.into(), Vec::new(), Vec::new(), false, None)
    }

    fn is_apart(agent: &UiAgent) -> bool {
        agent.place == Place::Own && agent.mission.is_none() && agent.launch.is_none()
    }

    fn is_its(agent: &UiAgent) -> bool {
        agent.place == Place::Worker
            && agent.mission.as_deref() == Some("cart")
            && agent.launch.as_deref() == Some("till")
    }

    /// How many times the conversations were read for a listed session.
    fn looks(ui: &Ui) -> u64 {
        ui.sources.doubts.lock().unwrap().looks
    }

    fn written(ui: &Ui) -> Option<String> {
        let store = ui.sources.store().unwrap();
        crate::launches::open(&store).unwrap().remove(0).session_id
    }

    #[test]
    fn a_session_that_began_before_the_launch_stays_apart() {
        let (_dir, ui) = world(LATER, &[CAME]);
        let past = ui.sources.past(&launch(Some("28ea197e")), None).unwrap();
        assert!(past.taken);
        says(&ui, "28ea197e");
        let agent = shown(&ui, CAME, Some(LATER));
        assert!(is_apart(&agent), "{agent:?}");
        // The person still says what it is.
        assert_eq!(agent.may_be.unwrap().launch, "till");
        assert_eq!(written(&ui), None);
        let store = ui.sources.store().unwrap();
        assert!(crate::launches::is_it(&store, "till", CAME).unwrap());
    }

    #[test]
    fn its_own_session_is_tied_before_its_conversation_is_written() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        let past = ui.sources.past(&launch(Some("28ea197e")), None).unwrap();
        assert!(!past.taken && !past.several);
        says(&ui, "28ea197e");
        assert!(is_its(&shown(&ui, CAME, Some(LONG_AGO))));
        assert_eq!(written(&ui).as_deref(), Some(CAME));
    }

    #[test]
    fn one_in_doubt_is_looked_at_again_only_when_something_changed() {
        let (dir, ui) = world(LONG_AGO, &[]);
        // Not listed: nothing is read for it.
        says(&ui, "28ea197e");
        shown(&ui, "38ea197e-1", None);
        assert_eq!(looks(&ui), 0);
        for _ in 0..3 {
            assert!(is_apart(&shown(&ui, CAME, None)));
        }
        assert_eq!(looks(&ui), 1);
        for _ in 0..2 {
            assert!(is_apart(&shown(&ui, CAME, Some(LONG_AGO - 1))));
        }
        assert_eq!(looks(&ui), 2);
        let project = dir.path().join("projects/-work");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{CAME}.jsonl")), "{}\n").unwrap();
        for _ in 0..3 {
            assert!(is_its(&shown(&ui, CAME, Some(LONG_AGO - 1))));
        }
        // Tied: nothing is read for it any more.
        assert_eq!(looks(&ui), 3);
    }

    #[test]
    fn its_conversation_is_seen_where_it_was_launched_too() {
        let (dir, ui) = world(LONG_AGO, &[]);
        let elsewhere = LaunchRecord {
            cwd: "/launched".into(),
            ..launch(Some("28ea197e"))
        };
        let body = serde_json::to_string(&elsewhere).unwrap();
        let store = ui.sources.store().unwrap();
        store.put_launch("till", &body, LONG_AGO).unwrap();
        drop(store);
        // Listed in `/work`, and nothing else says when it began.
        assert!(is_apart(&shown(&ui, CAME, None)));
        let project = dir.path().join("projects/-launched");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{CAME}.jsonl")), "{}\n").unwrap();
        assert!(is_its(&shown(&ui, CAME, None)));
    }

    /// The same is asked of a session when a client says it and when it is listed.
    #[test]
    fn a_session_of_another_launch_or_linked_is_not_taken_once_listed() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        let other = |session: Option<&str>, short: Option<&str>| {
            let other = LaunchRecord {
                id: "other".to_owned(),
                name: "other".to_owned(),
                mission: None,
                session_id: session.map(str::to_owned),
                ..launch(short)
            };
            told(&ui.sources.store().unwrap(), other, None, 2).unwrap();
        };
        let judged = || {
            let past = ui.sources.past(&launch(Some("28ea197e")), None).unwrap();
            let its = shown(&ui, CAME, Some(LONG_AGO)).launch;
            (past.taken, its)
        };
        says(&ui, "28ea197e");
        // Both have the same start.
        other(None, Some("28ea197e"));
        assert_eq!(judged(), (true, None));
        other(Some(CAME), None);
        assert_eq!(judged(), (true, Some("other".to_owned())));

        let (_dir, ui) = world(LONG_AGO, &[]);
        says(&ui, "28ea197e");
        link(&ui, CAME);
        let past = ui.sources.past(&launch(Some("28ea197e")), None).unwrap();
        let agent = shown(&ui, CAME, Some(LONG_AGO));
        assert!(past.taken && agent.launch.is_none() && agent.place == Place::Lead);
        assert_eq!(written(&ui), None);
    }

    fn link(ui: &Ui, session: &str) {
        let linked = RoleRecord {
            session_id: session.to_owned(),
            name: None,
            role: Role::Lead,
            source: RoleSource::Linked,
            at: 1,
        };
        let path = ui.sources.files.roles_file.clone().unwrap();
        roles::change(&path, |file: &mut RolesFile| {
            file.roles.push(linked);
            true
        })
        .unwrap();
    }

    #[test]
    fn its_own_session_is_tied_as_soon_as_something_says_when_it_began() {
        let (dir, ui) = world(LONG_AGO, &[]);
        says(&ui, "28ea197e");
        for started in [None, Some(LONG_AGO - 1)] {
            assert!(is_apart(&shown(&ui, CAME, started)), "{started:?}");
        }
        let project = dir.path().join("projects/-work");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join(format!("{CAME}.jsonl")), "{}\n").unwrap();
        let past = ui.sources.past(&launch(Some("28ea197e")), None).unwrap();
        assert!(!past.taken && !past.several);
        assert!(is_its(&shown(&ui, CAME, None)));
        assert_eq!(written(&ui).as_deref(), Some(CAME));
    }

    #[test]
    fn a_start_that_two_sessions_have_names_neither() {
        let (_dir, ui) = world(LONG_AGO, &[CAME, OTHER]);
        let past = ui.sources.past(&launch(Some("28ea197e")), None).unwrap();
        assert!(past.several);
        says(&ui, "28ea197e");
        for session in [CAME, OTHER] {
            assert!(is_apart(&shown(&ui, session, Some(LATER))), "{session}");
        }
        assert_eq!(written(&ui), None);
        // The whole id names one of them.
        let whole = LaunchRecord {
            session_id: Some(CAME.to_owned()),
            ..launch(Some("28ea197e"))
        };
        let past = ui.sources.past(&whole, None).unwrap();
        assert!(!past.taken && !past.several);
    }

    #[test]
    fn conversations_that_cannot_be_read_prove_nothing() {
        let (dir, ui) = world(LONG_AGO, &[CAME]);
        let projects = dir.path().join("projects");
        // A file beside the projects is none of them.
        std::fs::write(projects.join("notes"), "").unwrap();
        assert!(ui.sources.past(&launch(Some("28ea197e")), None).is_ok());
        // A link to itself: whoever reads it, that fails.
        let around = projects.join("around");
        std::os::unix::fs::symlink(&around, &around).unwrap();
        let why = ui.sources.past(&launch(Some("28ea197e")), None);
        assert!(why.unwrap_err().contains("cannot be read"));
        says(&ui, "28ea197e");
        for _ in 0..3 {
            assert!(is_apart(&shown(&ui, CAME, Some(LATER))));
        }
        assert_eq!(looks(&ui), 1);
        // Nothing says that it can be read again: it is tried once in a while.
        std::fs::remove_file(around).unwrap();
        for (_, again) in ui.sources.doubts.lock().unwrap().seen.values_mut() {
            *again = Some(Instant::now());
        }
        assert!(is_its(&shown(&ui, CAME, Some(LATER))));
    }

    // What an agent says of a session, and the hooks that prove it (ADR 0059).

    /// The process of the agent that was launched, and one of somebody else.
    const ITS: u32 = 5_000_010;
    const THEIRS: u32 = 5_000_020;

    /// A program started with the settings of the launch `till` alone, as in a tab.
    fn with_settings(pid: u32) -> Result<Option<Program>, String> {
        Ok(in_background(pid)?.map(|program| Program {
            command: "claude --name till --settings /b/till-till.json".to_owned(),
            ..program
        }))
    }

    /// One in the background.
    #[allow(clippy::unnecessary_wraps)] // What is asked of the machine.
    fn in_background(pid: u32) -> Result<Option<Program>, String> {
        Ok(Some(Program {
            pid,
            start: "1".to_owned(),
            command: "claude bg-spare".to_owned(),
            ..Program::default()
        }))
    }

    /// The programs cannot be read.
    fn unreadable(_: u32) -> Result<Option<Program>, String> {
        Err("ps did not answer".to_owned())
    }

    /// Writes what the agent `boss` says of the session of the launch `till`.
    fn an_agent_says(ui: &Ui, session: Option<&str>, short: Option<&str>) {
        let mut said = LaunchRecord {
            session_id: session.map(str::to_owned),
            parent: Some("boss".to_owned()),
            ..launch(short)
        };
        from_client(&mut said, false);
        // Launched by the agent from the start.
        let body = serde_json::to_string(&said).unwrap();
        let store = ui.sources.store().unwrap();
        store.put_launch("till", &body, LONG_AGO).unwrap();
    }

    fn find<'a>(now: &'a Snapshot, session: &str) -> &'a UiAgent {
        let mut agents = now.agents.iter();
        agents.find(|a| a.session_id == session).unwrap()
    }

    /// Nothing an agent has over those under it is had over `session`.
    fn is_out_of_reach(ui: &Ui, now: &Snapshot, session: &str) {
        let agent = find(now, session);
        assert!(is_apart(agent), "{agent:?}");
        // The close stops and tidies the agents of the mission only.
        assert!(now.agents.iter().all(|a| a.mission.is_none()));
        let boss = Caller::Agent("boss".to_owned());
        assert!(!is_under(now, "boss", session, None));
        // Its questions are for the person, even when they let the lead answer.
        assert!(may_answer(now, &boss, session, true).is_err());
        let launches = crate::launches::open(&ui.sources.store().unwrap()).unwrap();
        // It is released, or its settings changed, by its launch only: it has none.
        assert!(crate::trees::launch_of(&launches, now, session).is_none());
        assert!(crate::letters::may_write(now, &boss, agent, "Stop").is_err());
    }

    #[test]
    fn what_an_agent_says_of_a_session_gives_it_nothing() {
        // The whole id, the start of it, and a launch that has the id of the session.
        for said in [
            (Some(CAME), None),
            (None, Some("28ea197e")),
            (Some("till"), None),
        ] {
            let (_dir, ui) = world(LONG_AGO, &[]);
            link(&ui, "boss");
            an_agent_says(&ui, said.0, said.1);
            let session = said.0.unwrap_or(CAME);
            for _ in 0..2 {
                let listed = [("boss", "boss", None), (session, "till", Some(THEIRS))];
                let now = seen(&ui, &listed, Some(LATER));
                is_out_of_reach(&ui, &now, session);
                assert_eq!(written(&ui), None, "{said:?}");
            }
            // The person says that it is this one.
            let store = ui.sources.store().unwrap();
            assert!(crate::launches::is_it(&store, "till", session).unwrap());
        }
    }

    #[test]
    fn the_hook_of_its_launch_proves_a_session_in_a_tab_and_in_the_background() {
        let cases: [(&str, _, ReadAgent); 2] = [
            ("till", (Some("till"), None), with_settings),
            (CAME, (None, Some("28ea197e")), in_background),
        ];
        for (session, said, read) in cases {
            let (_dir, ui) = world(LONG_AGO, &[]);
            link(&ui, "boss");
            an_agent_says(&ui, said.0, said.1);
            // Its first hook comes before Claude Code lists it.
            assert!(ui.sources.hook_came("till", ITS, None, read));
            assert!(!ui.sources.hook_came("till", ITS, None, read), "said once");
            seen(&ui, &[("boss", "boss", None)], Some(LATER));
            assert_eq!(written(&ui), None);
            let listed = [("boss", "boss", None), (session, "till", Some(ITS))];
            let now = seen(&ui, &listed, Some(LATER));
            assert!(is_its(find(&now, session)), "{:?}", now.agents);
            assert_eq!(written(&ui).as_deref(), Some(session));
            // What an agent has over those under it is there.
            let boss = Caller::Agent("boss".to_owned());
            assert!(is_under(&now, "boss", session, None));
            assert!(may_answer(&now, &boss, session, true).is_ok());
            // From then on a hook of that launch says nothing more, whoever runs it.
            assert!(!ui.sources.hook_came("till", THEIRS, None, read));
            let other = [(session, "till", Some(ITS)), (OTHER, "till", Some(THEIRS))];
            let now = seen(&ui, &other, Some(LATER));
            assert!(is_its(find(&now, session)) && is_apart(find(&now, OTHER)));
            assert!(!ui.sources.heard_a_hook(), "nothing is kept of them");
        }
    }

    #[test]
    fn a_hook_proves_only_the_session_that_was_said_under_the_name_of_the_launch() {
        // Nothing was said yet, then the start of the id.
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, None);
        ui.sources.hook_came("till", ITS, None, in_background);
        let till = [(CAME, "till", Some(ITS))];
        assert!(is_apart(find(&seen(&ui, &till, Some(LATER)), CAME)));
        let mut said = launch(Some("28ea197e"));
        from_client(&mut said, false);
        told(&ui.sources.store().unwrap(), said, None, 2).unwrap();
        assert!(is_its(find(&seen(&ui, &till, Some(LATER)), CAME)));

        // Another id, or another name: the session the person opened from the screen of
        // the agent has its hook, and a name of its own.
        for listed in [
            ("38ea197e-1", "till", Some(ITS)),
            (CAME, "28ea197e", Some(ITS)),
        ] {
            let (_dir, ui) = world(LONG_AGO, &[]);
            an_agent_says(&ui, None, Some("28ea197e"));
            ui.sources.hook_came("till", ITS, None, in_background);
            let now = seen(&ui, &[listed], Some(LATER));
            assert!(is_apart(find(&now, listed.0)), "{listed:?}");
            assert_eq!(written(&ui), None);
        }
    }

    /// The words of a program in a tab name the settings of its launch: a command that
    /// calls the hook from another one proves nothing.
    #[test]
    fn a_hook_called_from_a_program_of_another_launch_proves_nothing_in_a_tab() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, Some("till"), None);
        ui.sources.hook_came("till", THEIRS, None, in_background);
        let now = seen(&ui, &[("till", "till", Some(THEIRS))], Some(LATER));
        assert!(is_apart(find(&now, "till")));
        assert_eq!(written(&ui), None);
    }

    #[test]
    fn two_sessions_that_ran_the_hooks_of_a_launch_leave_it_in_doubt() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, Some("28ea197e"));
        ui.sources.hook_came("till", ITS, None, in_background);
        ui.sources.hook_came("till", THEIRS, None, in_background);
        let both = [
            (CAME, "till", Some(ITS)),
            ("38ea197e-1", "shop", Some(THEIRS)),
        ];
        assert!(is_apart(find(&seen(&ui, &both, Some(LATER)), CAME)));
        // Not even once the other one is gone.
        assert!(is_apart(find(&seen(&ui, &both[..1], Some(LATER)), CAME)));
        let store = ui.sources.store().unwrap();
        assert!(crate::launches::is_it(&store, "till", CAME).unwrap());
        drop(store);
        assert!(is_its(find(&seen(&ui, &both[..1], Some(LATER)), CAME)));
    }

    /// An agent that has a launch, or that the person linked, may call the hook of
    /// another one: it changes nothing, for it nor for the one that comes.
    #[test]
    fn who_is_something_already_neither_takes_a_launch_nor_hides_its_agent() {
        for is_linked in [false, true] {
            let (_dir, ui) = world(LONG_AGO, &[]);
            an_agent_says(&ui, None, Some("28ea197e"));
            if is_linked {
                link(&ui, "other");
            } else {
                let other = LaunchRecord {
                    id: "other".to_owned(),
                    name: "other".to_owned(),
                    session_id: Some("other".to_owned()),
                    mission: None,
                    ..launch(None)
                };
                told(&ui.sources.store().unwrap(), other, None, 2).unwrap();
            }
            ui.sources.hook_came("till", THEIRS, None, in_background);
            let other = ("other", "till", Some(THEIRS));
            let now = seen(&ui, &[other], Some(LATER));
            assert_ne!(find(&now, "other").launch.as_deref(), Some("till"));
            ui.sources.hook_came("till", ITS, None, in_background);
            let now = seen(&ui, &[other, (CAME, "till", Some(ITS))], Some(LATER));
            assert!(is_its(find(&now, CAME)), "{is_linked}");
        }
    }

    /// Its session is listed long after its hook ran: another program may have its number.
    #[test]
    fn a_program_read_long_ago_is_read_again_before_it_proves_anything() {
        fn another(pid: u32) -> Result<Option<Program>, String> {
            Ok(in_background(pid)?.map(|program| Program {
                start: "2".to_owned(),
                ..program
            }))
        }
        let till = [(CAME, "till", Some(ITS))];
        let known = Read {
            known: true,
            ..Read::default()
        };
        let cases: [(ReadAgent, bool); 3] = [
            (in_background, true),
            (another, false),
            (|_| Ok(None), false),
        ];
        for (read, is_there) in cases {
            let (_dir, ui) = world(LONG_AGO, &[]);
            an_agent_says(&ui, None, Some("28ea197e"));
            ui.sources.hook_came("till", ITS, None, in_background);
            for came in &mut ui.sources.hooks().0.get_mut("till").unwrap().came {
                came.read = Instant::now().checked_sub(FRESH).unwrap();
            }
            assert!(!ui.sources.asks_to_read() && ui.sources.read_again(read) == Read::default());
            // The snapshot reads no program itself.
            assert!(is_apart(find(&seen(&ui, &till, Some(LATER)), CAME)));
            assert!(ui.sources.asks_to_read());
            assert_eq!(ui.sources.read_again(read), known);
            assert!(!ui.sources.asks_to_read());
            let now = seen(&ui, &till, Some(LATER));
            assert_eq!(is_its(find(&now, CAME)), is_there);
            assert!(!ui.sources.asks_to_read(), "asked once");
            // Its next hook says it again.
            ui.sources.hook_came("till", ITS, Some(ITS), in_background);
            assert!(is_its(find(&seen(&ui, &till, Some(LATER)), CAME)));
        }
    }

    /// Nothing says that a program is gone when the programs cannot be read.
    #[test]
    fn a_program_that_could_not_be_read_again_is_asked_for_later() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, Some("28ea197e"));
        ui.sources.hook_came("till", ITS, None, in_background);
        let change = |change: &dyn Fn(&mut Came)| {
            change(&mut ui.sources.hooks().0.get_mut("till").unwrap().came[0]);
        };
        change(&|came| came.read = Instant::now().checked_sub(FRESH).unwrap());
        let till = [(CAME, "till", Some(ITS))];
        seen(&ui, &till, Some(LATER));
        let unread = Read {
            unread: true,
            ..Read::default()
        };
        assert_eq!(ui.sources.read_again(unreadable), unread);
        // Not at each snapshot.
        for _ in 0..3 {
            assert!(is_apart(find(&seen(&ui, &till, Some(LATER)), CAME)));
            assert!(!ui.sources.asks_to_read());
        }
        // Its time came. No hook has to say it again.
        change(&|came| came.later = None);
        ui.sources.doubts.lock().unwrap().seen.clear();
        seen(&ui, &till, Some(LATER));
        assert!(ui.sources.read_again(in_background).known);
        assert!(is_its(find(&seen(&ui, &till, Some(LATER)), CAME)));
    }

    /// The person said the start of the id. Another word does not hide that session.
    #[test]
    fn the_start_the_person_gave_goes_before_the_word_of_anybody_else() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        says(&ui, "28ea197e");
        let mut other = launch(Some("38ea197e"));
        from_client(&mut other, false);
        told(&ui.sources.store().unwrap(), other, None, 3).unwrap();
        let both = [
            ("38ea197e-1", "till", Some(THEIRS)),
            (CAME, "till", Some(ITS)),
        ];
        let now = seen(&ui, &both, Some(LATER));
        assert!(is_its(find(&now, CAME)) && is_apart(find(&now, "38ea197e-1")));
        assert_eq!(written(&ui).as_deref(), Some(CAME));
    }

    /// The person launched in a tab, and it came. Whatever anybody says of another
    /// session, before or after, the launch is of that tab.
    #[test]
    fn what_is_said_beside_a_tab_that_came_is_forgotten() {
        for with_hooks in [false, true] {
            let (_dir, ui) = world(LONG_AGO, &[]);
            let mut chosen = launch(None);
            chosen.session_id = Some("till".to_owned());
            told(&ui.sources.store().unwrap(), chosen, None, 2).unwrap();
            let mut beside = launch(Some("28ea197e"));
            from_client(&mut beside, false);
            told(&ui.sources.store().unwrap(), beside.clone(), None, 3).unwrap();
            ui.sources.hook_came("till", ITS, None, in_background);
            let its = (CAME, "till", Some(ITS));
            if with_hooks {
                // Heard of, and gone before Claude Code listed it.
                let event = volee_store::NewHookEvent {
                    received_at: 4,
                    event: "SessionStart".to_owned(),
                    session_id: Some("till".to_owned()),
                    cwd: Some("/work".to_owned()),
                    payload: "{}".to_owned(),
                };
                let store = ui.sources.store().unwrap();
                store.append_hook_event(&event).unwrap();
            } else {
                // Listed, with the hooks of Claude Code switched off.
                let now = seen(&ui, &[("till", "till", None), its], Some(LATER));
                assert!(is_its(find(&now, "till")) && is_apart(find(&now, CAME)));
            }
            assert!(is_apart(find(&seen(&ui, &[its], Some(LATER)), CAME)));
            assert_eq!(written(&ui).as_deref(), Some("till"), "{with_hooks}");
            let kept = crate::launches::open(&ui.sources.store().unwrap()).unwrap();
            assert_eq!(kept[0].said, None);
        }
    }

    /// A hook runs at each prompt and at the end of each turn.
    #[test]
    fn the_programs_are_read_once_for_each_that_says_it() {
        fn counted(pid: u32) -> Result<Option<Program>, String> {
            READS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            in_background(pid)
        }
        static READS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let reads = || READS.load(std::sync::atomic::Ordering::Relaxed);
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, Some("28ea197e"));
        assert!(ui.sources.hook_came("till", ITS, Some(ITS), counted));
        for _ in 0..5 {
            assert!(!ui.sources.hook_came("till", ITS, Some(ITS), counted));
        }
        assert_eq!(reads(), 1, "in doubt for ever, it is not read again");
        // Whatever a hook says is above it, the program is the one the system shows.
        assert!(ui.sources.hook_came("till", THEIRS, Some(7), counted));
        assert_eq!(reads(), 2);
        let pids: Vec<u32> = (ui.sources.hooks().0["till"].came.iter())
            .map(|came| came.program.pid)
            .collect();
        assert_eq!(pids, [ITS, THEIRS]);
        // Once it has its session, nothing is read.
        let store = ui.sources.store().unwrap();
        assert!(crate::launches::is_it(&store, "till", CAME).unwrap());
        drop(store);
        assert!(!ui.sources.hook_came("till", THEIRS + 1, None, counted));
        assert_eq!(reads(), 2);
        // One that could not be read, or whose start is not known, proves nothing.
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, Some("28ea197e"));
        let no_start: ReadAgent = |pid| {
            Ok(Some(Program {
                pid,
                ..Program::default()
            }))
        };
        for read in [unreadable, |_| Ok(None), no_start] {
            assert!(!ui.sources.hook_came("till", THEIRS, None, read));
        }
    }

    /// The hook says which session, never since when: the rest is asked all the same.
    #[test]
    fn a_hook_does_not_stand_for_what_is_asked_of_every_session() {
        // Its conversation began before the launch.
        let (_dir, ui) = world(LATER, &[CAME]);
        an_agent_says(&ui, None, Some("28ea197e"));
        ui.sources.hook_came("till", ITS, None, in_background);
        let now = seen(&ui, &[(CAME, "till", Some(ITS))], Some(LATER));
        assert!(is_apart(find(&now, CAME)));
        assert_eq!(written(&ui), None);
    }

    #[test]
    fn a_program_no_session_runs_in_is_forgotten() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, Some("28ea197e"));
        ui.sources.hook_came("till", ITS, None, in_background);
        {
            let mut hooks = ui.sources.hooks();
            let came = &mut hooks.0.get_mut("till").unwrap().came[0];
            came.at = Instant::now().checked_sub(UNLISTED).unwrap();
        }
        seen(&ui, &[], None);
        let till = [(CAME, "till", Some(ITS))];
        assert!(is_apart(find(&seen(&ui, &till, Some(LATER)), CAME)));
        // Its next hook says it again, as after a restart of the daemon.
        assert!(ui.sources.hook_came("till", ITS, None, in_background));
        assert!(is_its(find(&seen(&ui, &till, Some(LATER)), CAME)));
        // No more programs are kept than there can be.
        let (_dir, ui) = world(LONG_AGO, &[]);
        an_agent_says(&ui, None, Some("28ea197e"));
        for pid in 0..20 {
            ui.sources
                .hook_came("till", THEIRS + pid, None, in_background);
        }
        assert_eq!(ui.sources.hooks().0["till"].came.len(), MOST);
        // One nobody launched is not noted.
        assert!(!ui.sources.hook_came("nobody", ITS, None, in_background));
    }

    #[test]
    fn a_start_said_of_another_launch_or_linked_is_taken() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        let other = LaunchRecord {
            id: "other".to_owned(),
            ..launch(Some("28ea197e"))
        };
        told(&ui.sources.store().unwrap(), other, None, 2).unwrap();
        let past = |short: &str| ui.sources.past(&launch(Some(short)), None).unwrap();
        assert!(past("28ea197e").taken && !past("38ea197e").taken);
        link(&ui, "38ea197e-1");
        assert!(past("38ea197e").taken);
    }

    #[test]
    fn only_a_short_id_names_a_session_by_its_start() {
        let of = |short: &str, session: Option<&str>| {
            let record = LaunchRecord {
                session_id: session.map(str::to_owned),
                ..launch(Some(short))
            };
            start_of(&record).map(str::to_owned)
        };
        assert_eq!(of("28ea197e", None).as_deref(), Some("28ea197e"));
        for other in ["", "2", "28ea197e-1111", "zzzzzzzz"] {
            assert_eq!(of(other, None), None, "{other}");
        }
        assert_eq!(of("28ea197e", Some("whole")), None);
    }
}
