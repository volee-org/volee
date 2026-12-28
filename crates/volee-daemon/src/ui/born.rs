//! Whether a session was born of a launch: the start of an id names one only when
//! a single session has it, and that session began since. In doubt it stays apart,
//! and the person says what it is.

use std::collections::BTreeSet;

use volee_proto::records::LaunchRecord;
use volee_store::{Store, StoreError};

use super::{NO_RECORDS, Sources, roles};
use crate::delegation::Past;
use crate::transcript;

/// When a session began, against a launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Began {
    Before,
    Since,
    /// Nothing says it yet.
    Unknown,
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

impl Sources {
    /// When volee first heard of `session`.
    fn heard(&self, store: &Store, session: &str) -> Result<Option<i64>, StoreError> {
        let digest = self.digests.advance(store, session)?;
        Ok(digest.first_at.or(digest.last.as_ref().map(|last| last.at)))
    }

    /// When `session` began, from its conversation and from what volee heard.
    fn began(&self, store: &Store, record: &LaunchRecord, session: &str) -> Result<Began, String> {
        let opened = store.launch_opened_at(&record.id).map_err(failed)?;
        let before = |at: i64| opened.is_none_or(|opened| at < opened);
        let projects = self.files.projects.as_deref();
        let file = projects.and_then(|at| transcript::locate(at, &record.cwd, session));
        // One whose age cannot be read may be older.
        let begun = file.map(|file| transcript::begun_at(&file).is_none_or(before));
        let heard = self.heard(store, session).map_err(failed)?.map(before);
        Ok(match (begun, heard) {
            (Some(true), _) | (_, Some(true)) => Began::Before,
            (None, None) => Began::Unknown,
            _ => Began::Since,
        })
    }

    /// Every session that has the start `short` of an id: two at least when there
    /// are several.
    fn starting(&self, store: &Store, short: &str) -> Result<BTreeSet<String>, String> {
        let heard = store.sessions_starting(short).map_err(failed)?;
        let mut found: BTreeSet<String> = heard.into_iter().collect();
        if let Some(projects) = self.files.projects.as_deref() {
            let said = transcript::sessions_starting(projects, short).map_err(|error| {
                format!("the conversations of Claude Code cannot be read: {error}")
            })?;
            found.extend(said);
        }
        let launches = crate::launches::open(store).map_err(failed)?;
        found.extend(launches.into_iter().filter_map(|l| l.session_id));
        if let Some(path) = self.files.roles_file.as_deref() {
            found.extend(roles::read(path).roles.into_iter().map(|r| r.session_id));
        }
        found.retain(|session| session.starts_with(short));
        Ok(found)
    }

    /// What volee knows of the session `record` names, and of the one it named
    /// `before`.
    pub(super) fn past(&self, record: &LaunchRecord, before: Option<&str>) -> Result<Past, String> {
        let store = self.store().ok_or(NO_RECORDS)?;
        let heard = before.map(|session| self.heard(&store, session));
        let came = heard.transpose().map_err(failed)?.flatten().is_some();
        let short = start_of(record);
        let named = match (&record.session_id, short) {
            (Some(named), _) => BTreeSet::from([named.clone()]),
            (None, Some(short)) => self.starting(&store, short)?,
            (None, None) => BTreeSet::new(),
        };
        let launches = crate::launches::open(&store).map_err(failed)?;
        let others = || launches.iter().filter(|l| l.id != record.id);
        let mut past = Past {
            // Another launch has the same start: only one of them started it.
            taken: short.is_some() && others().any(|l| l.short_id.as_deref() == short),
            several: named.len() > 1,
            came,
        };
        let linked = self.files.roles_file.as_deref().map(roles::read);
        let linked = linked.unwrap_or_default().roles;
        for session in named.iter().filter(|named| before != Some(named.as_str())) {
            past.taken |= self.began(&store, record, session)? == Began::Before
                || others().any(|l| l.is_of(session))
                || linked.iter().any(|role| role.session_id == *session);
        }
        Ok(past)
    }

    /// Whether `session`, listed, is the one `record` started, of which it only has
    /// the start of the id. `started`: when Claude Code started it.
    pub(super) fn is_born_of(
        &self,
        store: &Store,
        record: &LaunchRecord,
        session: &str,
        started: Option<i64>,
    ) -> bool {
        let judge = || {
            let since = match self.began(store, record, session)? {
                Began::Before => false,
                Began::Since => true,
                Began::Unknown => {
                    let opened = store.launch_opened_at(&record.id).map_err(failed)?;
                    started.zip(opened).is_some_and(|(at, opened)| at >= opened)
                }
            };
            let alone = |found: BTreeSet<String>| found.iter().all(|one| one == session);
            let Some(short) = start_of(record).filter(|_| since) else {
                return Ok(false);
            };
            Ok::<_, String>(alone(self.starting(store, short)?))
        };
        judge().unwrap_or_else(|why| {
            tracing::warn!(
                launch = record.id,
                why,
                "cannot prove the session of a launch"
            );
            false
        })
    }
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
        let now = (ui.sources).snapshot(&view, Vec::new(), Vec::new(), false, None);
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
        assert!(is_apart(&shown(&ui, CAME, Some(LATER))));
        std::fs::remove_file(around).unwrap();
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
        let linked = RoleRecord {
            session_id: "38ea197e-1".to_owned(),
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
