use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;
use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RoleRecord, RoleSource, RolesFile};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Asker};
use volee_store::{NewHookEvent, NewLetter, Store};

use super::proof::{Eyes, Listed, Memory, heard};
use super::*;
use crate::digest::Digests;
use crate::transcript::Origin;

const T: i64 = 1_800_000_000_000;

/// A daemon's state, and the hooks it receives.
struct Desk {
    dir: tempfile::TempDir,
    store: Store,
    digests: Digests,
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("v.db")).unwrap();
        Self {
            dir,
            store,
            digests: Digests::default(),
        }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// A hook the daemon receives.
    fn hook(&self, session: &str, event: &str, payload: &serde_json::Value, at: i64) {
        self.kept(session, event, payload, at);
        heard(&self.store, &self.digests, self.path(), event, session, at).unwrap();
    }

    /// One that is stored and read by nobody.
    fn kept(&self, session: &str, event: &str, payload: &serde_json::Value, at: i64) {
        let new = NewHookEvent {
            received_at: at,
            event: event.to_owned(),
            session_id: Some(session.to_owned()),
            cwd: Some("/repo".to_owned()),
            payload: payload.to_string(),
        };
        self.store.append_hook_event(&new).unwrap();
    }

    fn start(&self, session: &str, source: &str, pid: u32, at: i64) {
        let pane = json!({"PPID": pid.to_string(), "VOLEE_LAUNCH": "boss"});
        let payload = json!({"source": source, "volee_pane": pane});
        self.hook(session, "SessionStart", &payload, at);
    }

    fn end(&self, session: &str, reason: &str, at: i64) {
        self.hook(session, "SessionEnd", &json!({"reason": reason}), at);
    }

    fn turn(&self, session: &str, at: i64) {
        self.hook(session, "UserPromptSubmit", &json!({"prompt": "go"}), at);
        self.hook(
            session,
            "Stop",
            &json!({"last_assistant_message": "done"}),
            at + 1,
        );
    }

    fn clear(&self, from: &str, into: &str, pid: u32, at: i64) {
        self.end(from, "clear", at);
        self.start(into, "clear", pid, at + 100);
    }

    fn launch(&self, id: &str, kind: Place, session: &str, parent: Option<&str>) {
        let record = LaunchRecord {
            id: id.to_owned(),
            kind,
            name: id.to_owned(),
            session_id: Some(session.to_owned()),
            mission: (kind != Place::Lead).then(|| "cart".to_owned()),
            parent: parent.map(str::to_owned),
            ..LaunchRecord::default()
        };
        let body = serde_json::to_string(&record).unwrap();
        self.store.put_launch(id, &body, T).unwrap();
    }

    /// A lead, a coordinator that did a turn in the program 10, and a worker.
    fn mission(&self) {
        self.launch("lead", Place::Lead, "s-lead", None);
        self.launch("boss", Place::Mission, "a", Some("s-lead"));
        self.launch("w1", Place::Worker, "s-w1", Some("a"));
        self.start("a", "startup", 10, T);
        self.turn("a", T + 10);
    }

    fn launched(&self, id: &str) -> LaunchRecord {
        let launches = crate::launches::open(&self.store).unwrap();
        launches.into_iter().find(|r| r.id == id).unwrap()
    }

    /// Who the launch `boss` is now.
    fn boss(&self) -> String {
        self.launched("boss").session_id.unwrap()
    }

    /// A report on the worker, for `parent`.
    fn report(&self, parent: &str) {
        let report = json!({
            "id": "r1", "key": "e:s-w1:4", "parent": parent, "child": "s-w1", "what": "ended",
            "summary": "", "text": "", "created_at": T, "state": "waiting",
        });
        let said = json!([["e:s-w1:4", T], [format!("m:{parent}:7"), T]]);
        let file = json!({"reports": [report], "said": said, "wakes": {parent: T}});
        std::fs::write(self.path().join(crate::reports::FILE), file.to_string()).unwrap();
    }

    fn reports(&self) -> crate::reports::File {
        crate::reports::read(&self.path().join(crate::reports::FILE))
    }

    fn letter(&self, to: &str, sender: Option<&str>) -> i64 {
        let new = NewLetter {
            key: format!("{to}-{sender:?}"),
            session_id: to.to_owned(),
            name: "boss".to_owned(),
            sender: sender.map(|id| (id.to_owned(), "boss".to_owned())),
            text: "words".to_owned(),
            nonce: "n".to_owned(),
            at: T,
        };
        self.store.put_letter(&new).unwrap().id
    }

    fn look(&self, memory: &mut Memory, listed: &[(&str, u32)], eyes: &Fake, at: i64) {
        let listed: Vec<Listed> = listed
            .iter()
            .map(|(session, pid)| Listed {
                session: (*session).to_owned(),
                pid: *pid,
                cwd: PathBuf::from("/repo"),
            })
            .collect();
        let launches = crate::launches::open(&self.store).unwrap();
        let known: Vec<String> = launches.into_iter().filter_map(|r| r.session_id).collect();
        memory
            .look(
                &self.store,
                &self.digests,
                self.path(),
                &listed,
                &known,
                eyes,
                at,
                at,
            )
            .unwrap();
    }
}

/// What the machine shows.
#[derive(Default)]
struct Fake {
    origins: HashMap<String, Origin>,
    commands: HashMap<u32, String>,
    programs: HashMap<u32, i64>,
    asked: Mutex<usize>,
}

impl Fake {
    fn from(mut self, session: &str, origin: Origin) -> Self {
        self.origins.insert(session.to_owned(), origin);
        self
    }

    fn runs(mut self, pid: u32, since: i64) -> Self {
        self.programs.insert(pid, since);
        self
    }
}

impl Eyes for Fake {
    fn origin(&self, session: &str, _: &Path) -> Origin {
        *self.asked.lock().unwrap() += 1;
        self.origins.get(session).cloned().unwrap_or(Origin::Unread)
    }

    fn command(&self, pid: u32) -> Option<String> {
        self.commands.get(&pid).cloned()
    }

    fn programs(&self) -> Option<HashMap<u32, i64>> {
        Some(self.programs.clone())
    }
}

fn cleared(from: &str) -> Origin {
    Origin::Cleared(from.to_owned())
}

fn forked(from: &str) -> Origin {
    Origin::Forked(from.to_owned())
}

#[test]
fn everything_of_a_cleared_coordinator_goes_with_it() {
    let desk = Desk::new();
    desk.mission();
    let asked = Action {
        by: Asker::agent("a", "boss"),
        done_by: Some(Asker::agent("a", "boss")),
        ..Action::default()
    };
    crate::launches::rewrite(&desk.store, "boss", |r| r.actions = vec![asked]).unwrap();
    let roles = desk.path().join(volee_proto::roles::FILE);
    let linked = |session: &str, role: Role| RoleRecord {
        session_id: session.to_owned(),
        name: None,
        role,
        source: RoleSource::Linked,
        at: T,
    };
    let under = Role::Worker {
        mission: None,
        lead: Some("a".to_owned()),
    };
    roles::change(&roles, |file| {
        file.set(linked("a", Role::Lead));
        file.set(linked("s-hand", under));
        true
    })
    .unwrap();
    desk.report("a");
    let (to_it, by_it) = (desk.letter("a", None), desk.letter("s-w1", Some("a")));

    desk.clear("a", "b", 10, T + 1000);

    assert_eq!(desk.boss(), "b");
    assert_eq!(desk.launched("w1").parent.as_deref(), Some("b"));
    let action = desk.launched("boss").actions.remove(0);
    assert_eq!(action.by.session.as_deref(), Some("b"));
    assert_eq!(action.done_by.unwrap().session.as_deref(), Some("b"));
    let file: RolesFile = roles::read(&roles);
    let role_of = |id: &str| {
        let mut found = file.roles.iter().filter(|r| r.session_id == id);
        found.next().map(|r| r.role.clone())
    };
    assert_eq!((role_of("a"), role_of("b")), (None, Some(Role::Lead)));
    assert!(
        matches!(role_of("s-hand"), Some(Role::Worker { lead: Some(lead), .. }) if lead == "b")
    );
    let reports = desk.reports();
    assert_eq!(reports.reports[0].parent, "b");
    assert!(reports.said.iter().any(|(key, _)| key == "m:b:7"));
    assert_eq!(reports.wakes.get("b"), Some(&T));
    let letter = |id| desk.store.letter(id).unwrap().unwrap();
    assert_eq!(letter(to_it).session_id, "b");
    assert_eq!(letter(by_it).sender.unwrap().0, "b");
    // The conversation that knew what it is was cleared: this one is told.
    let notices = desk.path().join(crate::notices::FILE);
    let told = crate::notices::take(&notices, "b", "SessionStart", T + 1200);
    assert!(told.unwrap().1.text.contains("a lead"));
    assert_eq!(desk.store.journal(5).unwrap().len(), 1);
}

#[test]
fn several_clears_in_a_row_lead_to_the_last_one() {
    let desk = Desk::new();
    desk.mission();
    desk.clear("a", "b", 10, T + 1000);
    desk.clear("b", "c", 10, T + 1500);
    desk.clear("c", "d", 10, T + 2000);
    assert_eq!(desk.boss(), "d");
    assert_eq!(desk.launched("w1").parent.as_deref(), Some("d"));
    let ways = Ways::read(&desk.store);
    assert_eq!((ways.end("a"), ways.end("b")), ("d", "d"));
}

#[test]
fn the_two_halves_of_a_clear_may_come_in_any_order() {
    let desk = Desk::new();
    desk.mission();
    desk.start("b", "clear", 10, T + 1000);
    assert_eq!(desk.boss(), "a");
    desk.end("a", "clear", T + 1001);
    assert_eq!(desk.boss(), "b");
    desk.start("c", "clear", 10, T + 2000);
    desk.end("b", "clear", T + 2001);
    assert_eq!(desk.boss(), "c");
}

#[test]
fn a_clear_asked_in_the_middle_of_a_turn_counts_once_the_turn_is_over() {
    let desk = Desk::new();
    desk.mission();
    // Claude Code keeps the command until the turn ends, then says all three.
    desk.hook("a", "UserPromptSubmit", &json!({"prompt": "go"}), T + 1000);
    assert_eq!(desk.boss(), "a");
    desk.hook(
        "a",
        "Stop",
        &json!({"last_assistant_message": "done"}),
        T + 9000,
    );
    desk.clear("a", "b", 10, T + 9001);
    assert_eq!(desk.boss(), "b");
}

#[test]
fn a_report_on_its_way_is_not_said_twice_nor_lost() {
    let desk = Desk::new();
    desk.mission();
    desk.report("a");
    let path = desk.path().join(crate::reports::FILE);
    let ids = ["r1".to_owned()];
    let left = crate::reports::update(&path, |file| (file.depart("a", &ids, T + 900), true));
    assert_eq!(left.unwrap().len(), 1);
    desk.clear("a", "b", 10, T + 1000);
    let report = desk.reports().reports.remove(0);
    assert_eq!(report.parent, "b");
    assert!(report.sending_until.is_some());
    // The wake ends: it arrived, or it goes to the new one.
    let after = |how: fn(&mut crate::reports::File, &[String])| {
        crate::reports::update(&path, |file| {
            how(file, &ids);
            (file.reports[0].clone(), false)
        })
        .unwrap()
    };
    let missed = after(|file, ids| file.missed(ids, "no sign of it"));
    assert_eq!((missed.parent.as_str(), missed.sending_until), ("b", None));
    let arrived = after(|file, ids| file.delivered(ids, "socket", T + 1100));
    assert_eq!(arrived.state, NoticeState::Delivered);
}

#[test]
fn back_to_an_earlier_conversation_the_role_comes_back() {
    let desk = Desk::new();
    desk.mission();
    desk.clear("a", "b", 10, T + 1000);
    desk.turn("b", T + 2000);
    // `/resume` in the same terminal.
    desk.end("b", "resume", T + 3000);
    desk.start("a", "resume", 10, T + 3100);
    assert_eq!(desk.boss(), "a");
    assert_eq!(Ways::read(&desk.store).end("b"), "a");
    // And on again from there.
    desk.clear("a", "c", 10, T + 4000);
    assert_eq!(desk.boss(), "c");
    assert_eq!(Ways::read(&desk.store).end("b"), "c");
}

#[test]
fn another_conversation_opened_in_its_terminal_takes_nothing() {
    let desk = Desk::new();
    desk.mission();
    desk.start("other", "startup", 30, T + 100);
    desk.end("other", "prompt_input_exit", T + 200);
    desk.end("a", "resume", T + 1000);
    desk.start("other", "resume", 10, T + 1100);
    assert_eq!(desk.boss(), "a");
    // Nothing starts it again by itself: the person left it.
    let facts = crate::reports::stop_facts(&desk.digests.of(&desk.store, "a"));
    let left = desk
        .reports()
        .left_ended("a", None, |_| facts.clone(), T + 2000);
    assert_eq!(left, Some(Ended::ByThePerson));
}

#[test]
fn an_earlier_conversation_opened_elsewhere_has_the_role_once_the_last_one_is_gone() {
    let desk = Desk::new();
    desk.mission();
    desk.clear("a", "b", 10, T + 1000);
    let (mut memory, eyes) = (Memory::default(), Fake::default());
    // A listing made before the clear came too late.
    desk.look(&mut memory, &[("a", 10)], &eyes, T + 1200);
    assert_eq!(desk.boss(), "b");
    // Both run: the last one keeps it.
    desk.start("a", "resume", 40, T + 60_000);
    desk.look(&mut memory, &[("a", 40), ("b", 10)], &eyes, T + 70_000);
    assert_eq!(desk.boss(), "b");
    desk.end("b", "prompt_input_exit", T + 80_000);
    desk.look(&mut memory, &[("a", 40)], &eyes, T + 90_000);
    assert_eq!(desk.boss(), "a");
}

#[test]
fn of_two_sessions_in_one_folder_only_the_one_that_was_cleared_goes_on() {
    let desk = Desk::new();
    desk.mission();
    desk.launch("other", Place::Mission, "x", None);
    desk.start("x", "startup", 20, T + 5);
    desk.clear("x", "y", 20, T + 1000);
    desk.clear("a", "b", 10, T + 1050);
    let session = |id: &str| desk.launched(id).session_id.unwrap();
    assert_eq!(
        (session("boss"), session("other")),
        ("b".into(), "y".into())
    );
}

#[test]
fn a_daemon_that_was_down_finds_the_last_of_several_clears() {
    let desk = Desk::new();
    desk.mission();
    let eyes = Fake::default()
        .from("c", cleared("b"))
        .from("b", cleared("a"))
        .from("a", Origin::None);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("c", 10)], &eyes, T + 60_000);
    assert_eq!(desk.boss(), "c");
    assert_eq!(Ways::read(&desk.store).end("a"), "c");
    // Known once: the transcripts are not read again.
    let asked = *eyes.asked.lock().unwrap();
    desk.look(&mut memory, &[("c", 10)], &eyes, T + 61_000);
    assert_eq!(*eyes.asked.lock().unwrap(), asked);
}

#[test]
fn what_nothing_proves_yet_waits_and_starts_nobody() {
    let desk = Desk::new();
    desk.mission();
    // Its terminal shows something else, and no hook nor transcript says what.
    let eyes = Fake::default().runs(10, T - 500);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("new", 11)], &eyes, T + 60_000);
    assert_eq!(desk.boss(), "a");
    assert!(memory.holds("a"));
    // Its program ended: it is one that was stopped, as ever.
    let mut memory = Memory::default();
    desk.look(&mut memory, &[], &Fake::default(), T + 60_000);
    assert!(!memory.holds("a"));
    // Its number is that of another program since.
    let eyes = Fake::default().runs(10, T + 30_000);
    desk.look(&mut Memory::default(), &[], &eyes, T + 60_000);
    assert!(!memory.holds("a"));
}

#[test]
fn moved_to_the_background_it_goes_on_there() {
    let desk = Desk::new();
    desk.mission();
    // The spare session Claude Code prepares inherits the terminal of the agent.
    desk.start("spare", "startup", 12, T + 1000);
    desk.start("b", "fork", 11, T + 1000);
    assert_eq!(desk.boss(), "a");
    let eyes = Fake::default().from("b", forked("a")).runs(10, T - 500);
    desk.look(&mut Memory::default(), &[("b", 11)], &eyes, T + 20_000);
    assert_eq!(desk.boss(), "b");
    // It still knows what it is: nothing is said to it.
    assert!(!desk.path().join(crate::notices::FILE).exists());
    // Cleared there, it goes on again.
    desk.clear("b", "c", 11, T + 30_000);
    assert_eq!(desk.boss(), "c");
}

#[test]
fn before_anything_is_said_there_its_program_tells() {
    let (a, b) = (
        "3e3ac6d9-62c4-49c5-ae0c-9c9c2aab1e57",
        "0664e71a-6ca4-4de8-b56b-12e1f1998cc0",
    );
    let desk = Desk::new();
    desk.launch("boss", Place::Mission, a, None);
    desk.start(a, "startup", 10, T);
    desk.turn(a, T + 10);
    desk.start(b, "fork", 11, T + 1000);
    let mut eyes = Fake::default().runs(10, T - 500);
    let line = format!("claude --session-id {b} --fork-session --resume /x/{a}.jsonl");
    eyes.commands.insert(11, line);
    desk.look(&mut Memory::default(), &[(b, 11)], &eyes, T + 20_000);
    assert_eq!(desk.boss(), b);
}

#[test]
fn a_copy_takes_nothing_from_the_one_it_copies() {
    // The first one runs.
    let desk = Desk::new();
    desk.mission();
    let eyes = Fake::default().from("b", forked("a")).runs(10, T - 500);
    desk.look(
        &mut Memory::default(),
        &[("a", 10), ("b", 11)],
        &eyes,
        T + 20_000,
    );
    assert_eq!(desk.boss(), "a");
    // It ended, and said so.
    desk.end("a", "other", T + 21_000);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("b", 11)], &eyes, T + 30_000);
    assert_eq!(desk.boss(), "a");
    assert!(!memory.holds("a"));
    // It was killed: nobody can tell, and only the person starts it again.
    let desk = Desk::new();
    desk.mission();
    let eyes = Fake::default().from("b", forked("a"));
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("b", 11)], &eyes, T + 20_000);
    assert_eq!(desk.boss(), "a");
    assert!(memory.holds("a"));
}

#[test]
fn what_comes_late_for_the_session_before_goes_to_the_one_after() {
    let desk = Desk::new();
    desk.mission();
    let mut late = desk.launched("w1");
    desk.clear("a", "b", 10, T + 1000);
    // A client says its launch with the parent it was given.
    late.id = "w2".to_owned();
    late.session_id = Some("s-w2".to_owned());
    assert!(crate::launches::told(&desk.store, late, None, T + 2000).unwrap());
    assert_eq!(desk.launched("w2").parent.as_deref(), Some("b"));
    // One written by a copy read before is seen, and carried.
    crate::launches::rewrite(&desk.store, "boss", |r| r.session_id = Some("a".into())).unwrap();
    let launches = crate::launches::open(&desk.store).unwrap();
    let ways = Ways::read(&desk.store);
    assert!(ways.names_the_past(&launches, &RolesFile::default()));
    assert!(carry(&desk.store, desk.path()).unwrap());
    assert_eq!(desk.boss(), "b");
    assert!(!carry(&desk.store, desk.path()).unwrap());
}

#[test]
fn a_snapshot_made_before_shows_the_session_that_has_the_work() {
    let desk = Desk::new();
    desk.mission();
    desk.clear("a", "b", 10, T + 1000);
    let agent = |session: &str, parent: Option<&str>| UiAgent {
        session_id: session.to_owned(),
        parent: parent.map(str::to_owned),
        ..UiAgent::default()
    };
    let mut snapshot = Snapshot {
        agents: vec![agent("a", None), agent("s-w1", Some("a"))],
        ..Snapshot::default()
    };
    let ways = Ways::read(&desk.store);
    ways.on(&mut snapshot);
    assert_eq!(
        snapshot.agents,
        [agent("b", None), agent("s-w1", Some("b"))]
    );
    // Both there: neither takes the place of the other.
    snapshot.agents.push(agent("a", None));
    ways.on(&mut snapshot);
    assert_eq!(snapshot.agents[2].session_id, "a");
}

#[test]
fn settings_changed_twice_lead_to_the_last_copy() {
    let desk = Desk::new();
    desk.mission();
    let to_it = desk.letter("a", None);
    let go = |from: &str, into: &str, at: i64| {
        go_on(&desk.store, desk.path(), from, into, Via::Settings, at).unwrap()
    };
    assert!(go("a", "b", T + 1000).is_some());
    assert!(go("b", "c", T + 2000).is_some());
    assert_eq!(desk.boss(), "c");
    assert_eq!(desk.launched("w1").parent.as_deref(), Some("c"));
    assert_eq!(desk.store.letter(to_it).unwrap().unwrap().session_id, "c");
    let ways = Ways::read(&desk.store);
    assert_eq!((ways.end("a"), ways.end("b")), ("c", "c"));
    // It knows what it is: nothing is said to it.
    assert!(!desk.path().join(crate::notices::FILE).exists());
}

/// Lost, the general choice would count: a lead could answer for an agent the
/// person kept for themself.
#[test]
fn what_the_person_chose_for_one_agent_follows_a_clear() {
    let desk = Desk::new();
    desk.mission();
    let file = desk.path().join(crate::tune::FILE);
    crate::tune::choose(&file, "a", Some(false));
    desk.clear("a", "b", 10, T + 1000);
    assert_eq!(crate::tune::chosen(&file), [("b".to_owned(), Some(false))]);
}
