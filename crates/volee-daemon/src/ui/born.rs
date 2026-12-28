//! Whether a session was born of a launch: the start of an id names one only when
//! a single session has it, and that session began since. In doubt it stays apart,
//! and the person says what it is.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use volee_proto::records::LaunchRecord;
use volee_proto::ui::UiAgent;
use volee_store::Store;

use super::{NO_RECORDS, Sources, roles};
use crate::delegation::Past;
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
const AGAIN: Duration = Duration::from_secs(30);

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
    fn linked(&self) -> BTreeSet<String> {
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

    /// The sessions of `agents` proven to be born of a launch that has the start of
    /// their id, by launch. `linked` are those somebody said something of, and `started`
    /// says when Claude Code started one. One in doubt is looked at again only when what
    /// may prove it changed.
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
        for record in launches {
            let its = listed(record, agents);
            // Two of them: neither is named.
            let [agent] = its.as_slice() else {
                continue;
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
            match self.is_born_of(record, &signs) {
                Ok(true) => {
                    proven.insert(record.id.clone(), signs.session);
                }
                Ok(false) => {
                    doubts.seen.insert(record.id.clone(), (signs, None));
                }
                Err(why) => {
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
        crate::launches::told(&store, launch(None), None, opened).unwrap();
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
        crate::launches::told(&store, launch(Some(short)), None, 2).unwrap();
    }

    /// `session` as the interfaces show it, once listed.
    fn shown(ui: &Ui, session: &str, started: Option<i64>) -> UiAgent {
        let card = AgentCard {
            session_id: session.to_owned(),
            name: Some("till".to_owned()),
            background: true,
            handle: None,
            alive: true,
            pid: None,
            cwd: "/work".into(),
            started_at: started.map(Timestamp::from_millis),
            state: AgentState::Idle,
            waiting_for: None,
            waits_for_person: None,
            repo: None,
            git: None,
            git_error: None,
            hooks: HookFacts::default(),
            finished_work: false,
        };
        let view = AgentsView {
            agents: vec![card],
            ..AgentsView::default()
        };
        let now = (ui.sources).snapshot(&view.into(), Vec::new(), Vec::new(), false, None);
        let mut agents = now.agents.into_iter();
        agents.find(|a| a.session_id == session).unwrap()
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
            crate::launches::told(&ui.sources.store().unwrap(), other, None, 2).unwrap();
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

    #[test]
    fn a_start_said_of_another_launch_or_linked_is_taken() {
        let (_dir, ui) = world(LONG_AGO, &[]);
        let other = LaunchRecord {
            id: "other".to_owned(),
            ..launch(Some("28ea197e"))
        };
        crate::launches::told(&ui.sources.store().unwrap(), other, None, 2).unwrap();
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
