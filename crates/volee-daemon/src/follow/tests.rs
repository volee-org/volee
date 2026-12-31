use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::json;
use volee_proto::records::LaunchRecord;
use volee_proto::roles::{Role, RoleRecord, RoleSource, RolesFile};
use volee_proto::ui::{Place, Snapshot, UiAgent};
use volee_proto::work::{Action, Asker};
use volee_store::{NewHookEvent, NewLetter, Store};

use super::proof::{Eyes, Known, Listed, Memory};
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

    /// The two hooks of a `/clear`, then the listing they bring.
    fn clear(&self, from: &str, into: &str, pid: u32, at: i64) {
        self.cleared(from, into, pid, at);
        self.lists(&[(into, pid)], at + 200);
    }

    fn cleared(&self, from: &str, into: &str, pid: u32, at: i64) {
        self.end(from, "clear", at);
        self.start(into, "clear", pid, at + 100);
    }

    /// Claude Code lists these, and nothing else says anything.
    fn lists(&self, listed: &[(&str, u32)], at: i64) {
        self.look(&mut Memory::default(), listed, &Fake::default(), at);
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

    /// What the person says of a session, `volee link`.
    fn link(&self, session: &str, role: Role, at: i64) {
        let record = RoleRecord {
            session_id: session.to_owned(),
            name: None,
            role,
            source: RoleSource::Linked,
            at,
        };
        let file = self.path().join(volee_proto::roles::FILE);
        roles::change(&file, |file| {
            file.set(record);
            true
        })
        .unwrap();
    }

    /// Two listings: what may be a copy among others waits for the second one.
    fn looks(&self, memory: &mut Memory, listed: &[(&str, u32)], eyes: &Fake, at: i64) {
        self.look(memory, listed, eyes, at - 6000);
        self.look(memory, listed, eyes, at);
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
        let roles = roles::read(&self.path().join(volee_proto::roles::FILE));
        let known = Known {
            launches: &launches,
            roles: &roles,
        };
        memory
            .look(
                &self.store,
                &self.digests,
                self.path(),
                &listed,
                known,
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
fn a_message_stored_for_the_earlier_session_after_the_step_goes_on_too() {
    let desk = Desk::new();
    desk.mission();
    // Nothing went on yet: nothing to carry, and nothing is touched.
    let before = desk.letter("a", None);
    assert!(!carry_late(&desk.store).unwrap());
    desk.clear("a", "b", 10, T + 1000);
    assert_eq!(desk.boss(), "b");
    // An interface that still showed the earlier session: written after the step.
    let (late, by_it) = (
        desk.letter("a", Some("s-w1")),
        desk.letter("s-w1", Some("a")),
    );
    let letter = |id| desk.store.letter(id).unwrap().unwrap();
    assert_eq!(letter(late).session_id, "a");
    assert!(carry_late(&desk.store).unwrap());
    assert_eq!(letter(before).session_id, "b");
    assert_eq!(letter(late).session_id, "b");
    assert_eq!(letter(by_it).sender.unwrap().0, "b");
    // Once: there is nothing left to move.
    assert!(!carry_late(&desk.store).unwrap());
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
    // Faster than Claude Code is asked: only the last one is ever listed.
    desk.cleared("d", "e", 10, T + 3000);
    desk.cleared("e", "f", 10, T + 3300);
    desk.cleared("f", "g", 10, T + 3600);
    assert_eq!(desk.boss(), "d");
    desk.lists(&[("g", 10)], T + 5000);
    assert_eq!(desk.boss(), "g");
    assert_eq!(Ways::read(&desk.store).end("a"), "g");
}

/// Any agent can call the daemon: what it says of another one is not enough.
#[test]
fn nobody_takes_the_role_of_another_with_hooks_it_made_up() {
    let desk = Desk::new();
    desk.mission();
    desk.start("s-w1", "startup", 20, T + 5);
    desk.start("mine", "startup", 30, T + 6);
    let all = [("a", 10), ("s-w1", 20), ("mine", 30)];
    desk.end("a", "clear", T + 1000);
    desk.start("s-w1", "clear", 10, T + 1001);
    desk.lists(&all, T + 2000);
    desk.end("a", "clear", T + 3000);
    desk.start("mine", "clear", 10, T + 3001);
    desk.lists(&all, T + 4000);
    assert_eq!(desk.boss(), "a");
    // Nor once the coordinator is gone: neither began by a `/clear` in the
    // program Claude Code says it runs in.
    desk.lists(&all[1..], T + 60_000);
    assert_eq!(desk.boss(), "a");
    // The hooks alone, of a session nobody lists, give nothing.
    desk.cleared("a", "ghost", 10, T + 61_000);
    desk.lists(&all[1..], T + 62_000);
    assert_eq!(desk.boss(), "a");
    assert_eq!(desk.store.went_on().unwrap(), []);
}

#[test]
fn a_transcript_is_believed_only_as_far_as_the_hooks_agree() {
    let eyes = Fake::default().from("x", cleared("a"));
    // It runs in another program than the one that would have cleared it.
    let desk = Desk::new();
    desk.mission();
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("x", 30)], &eyes, T + 60_000);
    assert_eq!(desk.boss(), "a");
    assert!(memory.doubt("a").is_some());
    // That program is the one, and the coordinator said another end.
    let desk = Desk::new();
    desk.mission();
    desk.end("a", "other", T + 1000);
    desk.look(&mut Memory::default(), &[("x", 10)], &eyes, T + 60_000);
    assert_eq!(desk.boss(), "a");
}

/// Of a session volee keeps nothing for, a `/clear` leaves nothing.
#[test]
fn a_conversation_nobody_gave_a_role_leaves_no_trace() {
    let desk = Desk::new();
    desk.start("p", "startup", 10, T);
    desk.clear("p", "q", 10, T + 1000);
    assert_eq!(desk.store.went_on().unwrap(), []);
}

#[test]
fn the_two_halves_of_a_clear_may_come_in_any_order() {
    let desk = Desk::new();
    desk.mission();
    desk.start("b", "clear", 10, T + 1000);
    desk.lists(&[("b", 10)], T + 1001);
    assert_eq!(desk.boss(), "a");
    desk.end("a", "clear", T + 1002);
    desk.lists(&[("b", 10)], T + 1100);
    assert_eq!(desk.boss(), "b");
    desk.start("c", "clear", 10, T + 2000);
    desk.end("b", "clear", T + 2001);
    desk.lists(&[("c", 10)], T + 2100);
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
    let missed = after(|file, ids| drop(file.missed(ids, "no sign of it")));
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
    desk.lists(&[("a", 10)], T + 3200);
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
    desk.lists(&[("other", 10)], T + 1200);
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

/// The person opens the first conversation again to read it, then moves the one
/// that has the work to the background.
#[test]
fn an_earlier_conversation_does_not_take_what_goes_on_in_a_copy() {
    let there = |proven: bool, runs: bool| {
        let desk = Desk::new();
        desk.mission();
        desk.clear("a", "b", 10, T + 1000);
        desk.turn("b", T + 2000);
        desk.start("a", "resume", 40, T + 30_000);
        let eyes = Fake::default().runs(40, T + 29_000);
        let eyes = if runs { eyes.runs(10, T - 500) } else { eyes };
        let eyes = if proven {
            eyes.from("c", forked("b"))
        } else {
            eyes
        };
        let mut memory = Memory::default();
        let listed = [("a", 40), ("c", 11)];
        desk.looks(&mut memory, &listed, &eyes, T + 60_000);
        (desk, memory)
    };
    let (desk, _) = there(true, true);
    assert_eq!(desk.boss(), "c");
    let (desk, memory) = there(true, false);
    assert_eq!(desk.boss(), "b", "the copy may be it");
    assert!(memory.doubt("b").is_some());
    let (desk, memory) = there(false, true);
    assert_eq!(desk.boss(), "b", "its program runs: it goes on somewhere");
    assert!(memory.doubt("b").is_some());
    // Its terminal was closed since, without a word: the other one is left.
    desk.look(
        &mut Memory::default(),
        &[("a", 40)],
        &Fake::default().runs(40, T + 29_000),
        T + 90_000,
    );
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
    assert!(memory.doubt("a").is_some());
    // Its program ended: it is one that was stopped, as ever.
    let mut memory = Memory::default();
    desk.look(&mut memory, &[], &Fake::default(), T + 60_000);
    assert!(memory.doubt("a").is_none());
    // Its number is that of another program since.
    let eyes = Fake::default().runs(10, T + 30_000);
    desk.look(&mut Memory::default(), &[], &eyes, T + 60_000);
    assert!(memory.doubt("a").is_none());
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
    desk.looks(&mut Memory::default(), &[("b", 11)], &eyes, T + 20_000);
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
    desk.looks(&mut Memory::default(), &[(b, 11)], &eyes, T + 20_000);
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
    assert!(memory.doubt("a").is_none());
    // It was killed: nobody can tell, and only the person starts it again.
    let desk = Desk::new();
    desk.mission();
    let eyes = Fake::default().from("b", forked("a"));
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("b", 11)], &eyes, T + 20_000);
    assert_eq!(desk.boss(), "a");
    assert!(memory.doubt("a").is_some());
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

/// The new session is seen, and dressed as another agent, before anything says
/// whose work it goes on with.
#[test]
fn whatever_the_way_there_the_agent_keeps_its_own_colours() {
    let dressed = |desk: &Desk| {
        desk.mission();
        let row = volee_store::StoredPlumage {
            session_id: "b".to_owned(),
            mission: None,
            rank: "worker".to_owned(),
            body: "{}".to_owned(),
        };
        desk.store.put_plumage(&row, T).unwrap();
    };
    let own = |desk: &Desk| {
        assert_eq!(desk.boss(), "b");
        assert_eq!(desk.store.plumage_of("b").unwrap(), None);
    };
    let desk = Desk::new();
    dressed(&desk);
    desk.clear("a", "b", 10, T + 1000);
    own(&desk);
    // The left arrow.
    let desk = Desk::new();
    dressed(&desk);
    let eyes = Fake::default().from("b", forked("a")).runs(10, T - 500);
    desk.looks(&mut Memory::default(), &[("b", 11)], &eyes, T + 20_000);
    own(&desk);
    // A change of its settings.
    let desk = Desk::new();
    dressed(&desk);
    go_on(&desk.store, desk.path(), "a", "b", Via::Settings, T + 1000).unwrap();
    own(&desk);
}

/// The settings of one worker, changed several times: each change makes a copy.
#[test]
fn from_one_copy_to_the_next_everything_follows() {
    // Whether the caller names the copy before, or the first session.
    for named in ["b", "s-w1"] {
        let desk = Desk::new();
        desk.mission();
        let mine = volee_store::StoredPlumage {
            session_id: "s-w1".to_owned(),
            mission: Some("cart".to_owned()),
            rank: "worker".to_owned(),
            body: "mine".to_owned(),
        };
        desk.store.put_plumage(&mine, T).unwrap();
        let roles = desk.path().join(volee_proto::roles::FILE);
        let role = Role::Worker {
            mission: Some("cart".to_owned()),
            lead: Some("a".to_owned()),
        };
        roles::change(&roles, |file| {
            file.set(RoleRecord {
                session_id: "s-w1".to_owned(),
                name: None,
                role: role.clone(),
                source: RoleSource::Linked,
                at: T,
            });
            true
        })
        .unwrap();
        desk.report("s-w1");
        let waits = desk.letter("s-w1", None);
        let step = |from: &str, into: &str, at: i64| {
            go_on(&desk.store, desk.path(), from, into, Via::Settings, at).unwrap()
        };
        let all_in = |session: &str| {
            let launch = desk.launched("w1");
            assert_eq!(launch.session_id.as_deref(), Some(session), "{named}");
            assert_eq!(launch.mission.as_deref(), Some("cart"));
            assert_eq!(launch.parent.as_deref(), Some("a"));
            let file: RolesFile = roles::read(&roles);
            assert_eq!(file.roles.len(), 1);
            assert_eq!(file.roles[0].session_id, session);
            assert_eq!(file.roles[0].role, role);
            let coat = desk.store.plumage_of(session).unwrap().unwrap();
            assert_eq!(
                (coat.body.as_str(), coat.mission.as_deref()),
                ("mine", Some("cart"))
            );
            let letter = desk.store.letter(waits).unwrap().unwrap();
            assert_eq!(letter.session_id, session);
            assert_eq!(desk.reports().reports[0].parent, session);
        };
        assert!(step("s-w1", "b", T + 1000).is_some());
        all_in("b");
        assert!(step(named, "c", T + 2000).is_some());
        all_in("c");
        // Said again, whichever is named: it is there already.
        for from in ["s-w1", "b", "c"] {
            assert_eq!(step(from, "c", T + 3000), None);
        }
        all_in("c");
        // The change is undone in the first session itself.
        assert!(step("s-w1", "s-w1", T + 4000).is_some());
        all_in("s-w1");
        assert_eq!(step("s-w1", "s-w1", T + 5000), None);
    }
}

#[test]
fn a_copy_that_was_cleared_before_volee_said_whose_it_is_keeps_nothing_for_itself() {
    let desk = Desk::new();
    desk.mission();
    let step = |from: &str, into: &str| {
        go_on(
            &desk.store,
            desk.path(),
            from,
            into,
            Via::Settings,
            T + 2000,
        )
        .unwrap()
    };
    desk.start("b", "resume", 11, T + 1000);
    desk.clear("b", "c", 11, T + 1100);
    assert!(step("a", "b").is_some());
    desk.lists(&[("c", 11)], T + 2100);
    assert_eq!(desk.boss(), "c");
    assert_eq!(step("a", "b"), None);
    assert_eq!(desk.boss(), "c");
    // Any other way, a session whose work went on has nothing to give.
    let other = go_on(&desk.store, desk.path(), "a", "z", Via::Clear, T + 3000);
    assert_eq!(other.unwrap(), None);
    assert_eq!(desk.boss(), "c");
}

/// The summary of a session that ran before the update, whose first hooks were
/// erased since: it does not say when its program started.
fn kept_by_an_older_volee(desk: &Desk, session: &str) {
    let digest = desk.digests.of(&desk.store, session);
    let mut body = serde_json::to_value(&*digest).unwrap();
    body.as_object_mut().unwrap().remove("pane_at").unwrap();
    let kept = volee_store::StoredDigest {
        session_id: session.to_owned(),
        upto: digest.upto,
        body: body.to_string(),
    };
    let all: Vec<i64> = (1..=digest.upto).collect();
    desk.store.erase_hook_events(&all, &[kept]).unwrap();
    desk.digests.forget(session);
    assert_eq!(desk.digests.of(&desk.store, session).pane_at, None);
}

#[test]
fn one_that_ran_before_the_update_is_followed_and_held_as_any_other() {
    let eyes = || Fake::default().runs(10, T - 500);
    // Its terminal shows something else, and nothing says what yet.
    let desk = Desk::new();
    desk.mission();
    kept_by_an_older_volee(&desk, "a");
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("b", 11)], &eyes(), T + 60_000);
    assert!(memory.doubt("a").is_some(), "a report would start it again");
    // Then its transcript does.
    let eyes = eyes().from("b", forked("a"));
    desk.looks(&mut Memory::default(), &[("b", 11)], &eyes, T + 70_000);
    assert_eq!(desk.boss(), "b");
    // Another program with its number, since: its own is gone.
    let desk = Desk::new();
    desk.mission();
    kept_by_an_older_volee(&desk, "a");
    let eyes = Fake::default().runs(10, T + 30_000);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[], &eyes, T + 60_000);
    assert!(memory.doubt("a").is_none());
}

/// It remembers nothing: its role alone would leave its action to nobody.
#[test]
fn a_cleared_worker_is_told_what_it_was_doing() {
    use volee_proto::work::{Action, Asker, Step};
    let desk = Desk::new();
    desk.mission();
    desk.start("s-w1", "startup", 20, T);
    desk.turn("s-w1", T + 10);
    let action = |id: u32, state: Step, agent: &str, goal: &str| Action {
        id,
        state,
        goal: goal.to_owned(),
        by: Asker::person(),
        agent: Some(agent.to_owned()),
        started_at: Some(T + i64::from(id)),
        ..Action::default()
    };
    crate::launches::rewrite(&desk.store, "boss", |record| {
        record.actions = vec![
            action(1, Step::Done, "w1", "Draw the cart"),
            action(2, Step::Doing, "w1", "Count the tax"),
            action(3, Step::Doing, "another", "Send the mail"),
        ];
    })
    .unwrap();
    let told = |session: &str| {
        let file = desk.path().join(crate::notices::FILE);
        let taken = crate::notices::take(&file, session, "UserPromptSubmit", T + 9000);
        taken.unwrap().1.text
    };
    desk.clear("s-w1", "s-w2", 20, T + 1000);
    let text = told("s-w2");
    assert!(text.contains("the mission \"cart\""), "{text}");
    assert!(
        text.contains("action 2, asked by the person as \"Count the tax\""),
        "{text}"
    );
    assert!(
        text.contains("done \"<what came of it>\" --action cart/2"),
        "{text}"
    );
    assert!(!text.contains("Draw the cart") && !text.contains("Send the mail"));
    // Its coordinator does none itself.
    desk.clear("a", "b", 10, T + 2000);
    let text = told("b");
    assert!(!text.contains("--action"), "{text}");
}

fn coordinator(mission: &str) -> Role {
    Role::Coordinator {
        mission: mission.to_owned(),
        objective: None,
        lead: None,
    }
}

fn worker(mission: &str) -> Role {
    Role::Worker {
        mission: Some(mission.to_owned()),
        lead: None,
    }
}

/// What happened, what volee kept, what Claude Code lists, and what else is seen.
type Case = (&'static str, Desk, Vec<(&'static str, u32)>, Fake);

/// The three ways to be in doubt about `a`, with the session it may go on in.
fn doubts() -> Vec<Case> {
    let killed = Desk::new();
    killed.mission();
    // Its hooks say that it ended another way than its copy does.
    let against = Desk::new();
    against.mission();
    against.end("a", "other", T + 500);
    // The daemon heard the end by a `/clear`, and not the start that follows.
    let half = Desk::new();
    half.mission();
    half.end("a", "clear", T + 500);
    vec![
        (
            "a copy, and the first one was killed",
            killed,
            vec![("b", 11)],
            Fake::default().from("b", forked("a")),
        ),
        (
            "a transcript the hooks contradict",
            against,
            vec![("b", 10)],
            Fake::default().from("b", cleared("a")),
        ),
        (
            "half of a clear",
            half,
            vec![("b", 10)],
            Fake::default().runs(10, T - 500),
        ),
    ]
}

/// Two coordinators would run: the one the person linked, and the old one that
/// the next report starts again.
#[test]
fn linked_to_the_role_of_the_one_in_doubt_it_is_the_same_agent() {
    for (what, desk, listed, eyes) in doubts() {
        crate::launches::rewrite(&desk.store, "boss", |r| r.objective = Some("Pay".into()))
            .unwrap();
        desk.report("a");
        let mut memory = Memory::default();
        desk.look(&mut memory, &listed, &eyes, T + 60_000);
        let doubt = memory.doubt("a").unwrap();
        assert_eq!(doubt.session.as_deref(), Some("b"), "{what}");
        assert_eq!(desk.boss(), "a", "{what}");

        desk.link("b", coordinator("cart"), T + 61_000);
        desk.look(&mut memory, &listed, &eyes, T + 62_000);
        assert_eq!(desk.boss(), "b", "{what}");
        assert!(memory.doubt("a").is_none(), "{what}");
        assert_eq!(desk.launched("w1").parent.as_deref(), Some("b"), "{what}");
        assert_eq!(desk.reports().reports[0].parent, "b", "{what}");
        assert_eq!(Ways::read(&desk.store).end("a"), "b", "{what}");
        // The goal and the lead, that the person did not say again.
        let file = roles::read(&desk.path().join(volee_proto::roles::FILE));
        let whole = Role::Coordinator {
            mission: "cart".to_owned(),
            objective: Some("Pay".to_owned()),
            lead: Some("s-lead".to_owned()),
        };
        assert_eq!(file.roles.len(), 1, "{what}");
        assert_eq!(file.roles[0].role, whole, "{what}");
    }
}

#[test]
fn linked_to_anything_else_it_is_another_agent() {
    for role in [
        Role::Alone,
        Role::Lead,
        coordinator("other"),
        worker("cart"),
    ] {
        for (what, desk, listed, eyes) in doubts() {
            let mut memory = Memory::default();
            desk.look(&mut memory, &listed, &eyes, T + 60_000);
            assert!(memory.doubt("a").is_some(), "{what}");
            desk.link("b", role.clone(), T + 61_000);
            desk.look(&mut memory, &listed, &eyes, T + 62_000);
            assert_eq!(desk.boss(), "a", "{what}, {role:?}");
            assert!(memory.doubt("a").is_none(), "{what}, {role:?}");
            assert_eq!(desk.store.went_on().unwrap(), [], "{what}, {role:?}");
        }
    }
}

/// Nothing says where it went: a mission has one coordinator, and many workers.
#[test]
fn a_coordinator_nobody_can_find_is_the_one_the_person_names() {
    let desk = Desk::new();
    desk.mission();
    desk.start("s-w1", "startup", 20, T);
    desk.turn("s-w1", T + 10);
    let eyes = Fake::default().runs(10, T - 500).runs(20, T - 500);
    let listed = [("x", 30), ("y", 31)];
    let mut memory = Memory::default();
    desk.look(&mut memory, &listed, &eyes, T + 60_000);
    assert!(memory.doubt("a").is_some() && memory.doubt("s-w1").is_some());
    desk.link("x", worker("cart"), T + 61_000);
    desk.look(&mut memory, &listed, &eyes, T + 62_000);
    assert_eq!(desk.launched("w1").session_id.as_deref(), Some("s-w1"));
    assert!(memory.doubt("s-w1").is_some());
    desk.link("y", coordinator("cart"), T + 63_000);
    desk.look(&mut memory, &listed, &eyes, T + 64_000);
    assert_eq!(desk.boss(), "y");
}

/// It is not one that ended: another conversation of it runs.
#[test]
fn half_of_a_clear_is_a_doubt_once_the_other_half_is_late() {
    let desk = Desk::new();
    desk.mission();
    desk.end("a", "clear", T + 1000);
    let eyes = Fake::default().runs(10, T - 500);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[], &eyes, T + 3000);
    assert!(memory.doubt("a").is_none(), "the start may still come");
    desk.look(&mut memory, &[], &eyes, T + 20_000);
    let doubt = memory.doubt("a").unwrap();
    assert_eq!((doubt.session, doubt.pid), (None, Some(10)));
    // Its program ended: so did what ran there.
    let mut memory = Memory::default();
    desk.look(&mut memory, &[], &Fake::default(), T + 20_000);
    assert!(memory.doubt("a").is_none());
    // An agent volee launched has that program: it is not this one.
    desk.launch("other", Place::Mission, "o", None);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("o", 10)], &eyes, T + 21_000);
    assert!(memory.doubt("a").is_none());
}

/// Another worker made from the conversation of one that ended is another one.
#[test]
fn a_copy_of_an_ended_coordinator_is_it_once_the_person_says_so() {
    let desk = Desk::new();
    desk.mission();
    desk.start("s-w1", "startup", 20, T);
    desk.end("s-w1", "other", T + 500);
    desk.end("a", "other", T + 500);
    let eyes = Fake::default()
        .from("b", forked("a"))
        .from("w2", forked("s-w1"));
    let listed = [("b", 11), ("w2", 21)];
    desk.link("b", coordinator("cart"), T + 1000);
    desk.link("w2", worker("cart"), T + 1000);
    desk.look(&mut Memory::default(), &listed, &eyes, T + 60_000);
    assert_eq!(desk.boss(), "b");
    assert_eq!(desk.launched("w1").session_id.as_deref(), Some("s-w1"));
}

/// Cleared again while the daemon was down, before anybody spoke to it: it has the
/// work, and nothing proves where that went.
#[test]
fn one_cleared_that_nobody_spoke_to_is_in_doubt_as_any_other() {
    let desk = Desk::new();
    desk.mission();
    desk.clear("a", "b", 10, T + 1000);
    assert_eq!(desk.boss(), "b");
    let eyes = Fake::default().runs(10, T - 500);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[], &eyes, T + 60_000);
    assert_eq!(memory.doubt("b").and_then(|doubt| doubt.pid), Some(10));
    let store = &desk.store;
    let digest = Digests::default().of(store, "b");
    let ran = || Some(HashMap::from([(10, T - 500)]));
    assert_eq!(proof::may_be_moving(&digest, true, ran), Some(true));
    assert_eq!(proof::may_be_moving(&digest, false, ran), Some(false));
    assert_eq!(proof::may_be_moving(&digest, true, || None), None);
}

impl Desk {
    /// The left arrow, into a program that was ready before: `ago` seconds after
    /// the last answer.
    fn taken(&self, session: &str, pid: u32, ago: i64, at: i64) {
        let payload = json!({"source": "fork", "seconds_since_last_response": ago,
            "volee_pane": {"PPID": pid.to_string()}});
        self.hook(session, "SessionStart", &payload, at);
    }
}

fn spare(eyes: Fake, pid: u32) -> Fake {
    let line = "claude bg-spare --bg-spare /tmp/cc-daemon-501/d2139d0f/spare/668b242d.claim.sock";
    let mut eyes = eyes;
    eyes.commands.insert(pid, line.to_owned());
    eyes
}

/// Seen on 2.1.358: Claude Code gives the conversation to a program it had ready,
/// whose command names no session, and writes no transcript before the first word.
#[test]
fn an_agent_moved_to_a_program_that_was_ready_keeps_its_role() {
    let desk = Desk::new();
    desk.mission();
    desk.report("a");
    desk.taken("b", 50, 15, T + 15_100);
    let eyes = spare(Fake::default().runs(10, T - 500), 50);
    let mut memory = Memory::default();
    // Still listed: the person made a copy.
    desk.look(&mut memory, &[("a", 10), ("b", 50)], &eyes, T + 16_000);
    assert_eq!(desk.boss(), "a");
    // Another copy may be listed in a moment.
    desk.look(&mut memory, &[("b", 50)], &eyes, T + 18_000);
    assert_eq!(desk.boss(), "a");
    desk.look(&mut memory, &[("b", 50)], &eyes, T + 23_000);
    assert_eq!(desk.boss(), "b");
    let ways = desk.store.went_on().unwrap();
    assert_eq!(ways[0].via, "background");
    let reports = desk.reports();
    assert_eq!(reports.reports[0].parent, "b", "none is lost");
}

#[test]
fn a_program_that_was_ready_takes_no_role_without_a_proof() {
    // What is done to the desk, the program `b` is listed in, and whether the
    // first program still runs.
    type Case = (&'static str, fn(&Desk), u32, bool);
    let cases: [Case; 9] = [
        (
            "opened again, not copied",
            |desk| {
                let payload = json!({"source": "resume", "seconds_since_last_response": 15,
                "volee_pane": {"PPID": "50"}});
                desk.hook("b", "SessionStart", &payload, T + 15_100);
            },
            50,
            true,
        ),
        (
            "another answer",
            |desk| desk.taken("b", 50, 60, T + 15_100),
            50,
            true,
        ),
        (
            "it ended",
            |desk| {
                desk.taken("b", 50, 15, T + 15_100);
                desk.end("a", "prompt_input_exit", T + 15_200);
            },
            50,
            true,
        ),
        (
            "its program is gone",
            |desk| desk.taken("b", 50, 15, T + 15_100),
            50,
            false,
        ),
        (
            "another program",
            |desk| desk.taken("b", 51, 15, T + 15_100),
            50,
            true,
        ),
        (
            "its own program",
            |desk| desk.taken("b", 10, 15, T + 15_100),
            10,
            true,
        ),
        (
            "no copy",
            |desk| desk.start("b", "startup", 50, T + 15_100),
            50,
            true,
        ),
        (
            "nothing is said of the answer",
            |desk| desk.start("b", "fork", 50, T + 15_100),
            50,
            true,
        ),
        (
            "two of them",
            |desk| {
                desk.start("s-w1", "startup", 20, T);
                desk.turn("s-w1", T + 500);
                desk.taken("b", 50, 15, T + 15_100);
            },
            50,
            true,
        ),
    ];
    for (why, does, pid, runs) in cases {
        let desk = Desk::new();
        desk.mission();
        does(&desk);
        let eyes = if runs {
            Fake::default().runs(10, T - 500).runs(20, T - 500)
        } else {
            Fake::default()
        };
        let mut memory = Memory::default();
        desk.looks(&mut memory, &[("b", pid)], &spare(eyes, pid), T + 40_000);
        assert_eq!(desk.boss(), "a", "{why}");
        let worker = desk.launched("w1").session_id;
        assert_eq!(worker.as_deref(), Some("s-w1"), "{why}");
    }
}

#[test]
fn a_copy_that_says_no_whole_number_of_seconds_takes_no_role() {
    let whole = |ago: serde_json::Value| {
        let desk = Desk::new();
        desk.mission();
        let payload = json!({"source": "fork", "seconds_since_last_response": ago,
            "volee_pane": {"PPID": "50"}});
        desk.hook("b", "SessionStart", &payload, T + 15_100);
        let eyes = spare(Fake::default().runs(10, T - 500), 50);
        desk.looks(&mut Memory::default(), &[("b", 50)], &eyes, T + 40_000);
        desk.boss()
    };
    assert_eq!(whole(json!(15)), "b");
    for not in [
        json!(-15),
        json!("15"),
        json!(15.0),
        json!(null),
        json!([15]),
    ] {
        assert_eq!(whole(not.clone()), "a", "{not}");
    }
}

/// The turn the person cut has no end: the one before says nothing of it.
#[test]
fn a_turn_that_was_cut_proves_nothing_nor_does_another_folder() {
    let desk = Desk::new();
    desk.mission();
    let digest = || desk.digests.of(&desk.store, "a");
    let copy = |cwd: &str| Listed {
        session: "b".to_owned(),
        pid: 50,
        cwd: PathBuf::from(cwd),
    };
    assert!(proof::may_be_copied(&digest(), &copy("/repo"), T + 15_100));
    assert!(!proof::may_be_copied(
        &digest(),
        &copy("/other"),
        T + 15_100
    ));
    assert!(
        !proof::may_be_copied(&digest(), &copy("/repo"), T - 1),
        "it began before"
    );
    desk.hook(
        "a",
        "UserPromptSubmit",
        &json!({"prompt": "go on"}),
        T + 12_000,
    );
    desk.taken("b", 50, 15, T + 15_100);
    let eyes = spare(Fake::default().runs(10, T - 500), 50);
    desk.looks(&mut Memory::default(), &[("b", 50)], &eyes, T + 40_000);
    assert_eq!(desk.boss(), "a");
}

/// Nothing proves it: the person is told which session it may be, and says it.
#[test]
fn the_person_says_what_a_copy_that_proves_nothing_is() {
    let away = |desk: &Desk| {
        desk.mission();
        desk.start("b", "fork", 50, T + 15_100);
    };
    let eyes = || spare(Fake::default().runs(10, T - 500).runs(20, T - 500), 50);
    let cart = || Role::Coordinator {
        mission: "cart".to_owned(),
        objective: None,
        lead: Some("s-lead".to_owned()),
    };
    for (role, boss) in [(cart(), "b"), (Role::Alone, "a")] {
        let desk = Desk::new();
        away(&desk);
        let mut memory = Memory::default();
        desk.look(&mut memory, &[("b", 50)], &eyes(), T + 40_000);
        let doubt = memory.doubt("a").unwrap();
        assert_eq!(doubt.session.as_deref(), Some("b"));
        desk.link("b", role, T + 50_000);
        desk.look(&mut memory, &[("b", 50)], &eyes(), T + 60_000);
        assert_eq!(desk.boss(), boss);
        assert!(memory.doubt("a").is_none());
    }
    let desk = Desk::new();
    desk.launch("lead", Place::Lead, "a", None);
    desk.start("a", "startup", 10, T);
    desk.turn("a", T + 10);
    desk.start("b", "fork", 50, T + 15_100);
    desk.link("b", Role::Lead, T + 50_000);
    desk.look(&mut Memory::default(), &[("b", 50)], &eyes(), T + 60_000);
    assert_eq!(desk.launched("lead").session_id.as_deref(), Some("b"));
    // Said before it went away, that is of something else.
    let desk = Desk::new();
    away(&desk);
    desk.link("b", Role::Alone, T - 5000);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("b", 50)], &eyes(), T + 40_000);
    assert!(memory.doubt("a").is_some());
    // Of two copies, neither is named; and of two leads that went away, the word
    // of the person does not say which one it is.
    desk.start("c", "fork", 51, T + 15_200);
    desk.look(&mut memory, &[("b", 50), ("c", 51)], &eyes(), T + 41_000);
    assert!(memory.doubt("a").is_some());
    let desk = Desk::new();
    desk.launch("lead", Place::Lead, "a", None);
    desk.launch("lead2", Place::Lead, "a2", None);
    for (session, pid) in [("a", 10), ("a2", 20)] {
        desk.start(session, "startup", pid, T);
        desk.turn(session, T + 10);
    }
    desk.start("b", "fork", 50, T + 15_100);
    desk.link("b", Role::Lead, T + 50_000);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("b", 50)], &eyes(), T + 60_000);
    assert_eq!(desk.launched("lead").session_id.as_deref(), Some("a"));
    assert_eq!(desk.launched("lead2").session_id.as_deref(), Some("a2"));
    assert!(memory.doubt("a").is_some() && memory.doubt("a2").is_some());
}

/// `ps` may give nothing once: that is no answer to keep.
#[test]
fn a_command_that_was_not_read_is_read_again() {
    let desk = Desk::new();
    desk.mission();
    let (old, new) = (
        "3e3ac6d9-62c4-49c5-ae0c-9c9c2aab1e57",
        "0664e71a-6ca4-4de8-b56b-12e1f1998cc0",
    );
    crate::launches::rewrite(&desk.store, "boss", |r| r.session_id = Some(old.to_owned())).unwrap();
    desk.start(old, "startup", 10, T);
    desk.turn(old, T + 10);
    desk.start(new, "fork", 50, T + 15_000);
    let mut eyes = Fake::default().runs(10, T - 500);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[(new, 50)], &eyes, T + 16_000);
    assert_eq!(desk.boss(), old);
    let line = format!("claude --session-id {new} --fork-session --resume /p/{old}.jsonl");
    eyes.commands.insert(50, line);
    desk.look(&mut memory, &[(new, 50)], &eyes, T + 21_000);
    assert_eq!(desk.boss(), new);
}

fn cart() -> Role {
    Role::Coordinator {
        mission: "cart".to_owned(),
        objective: None,
        lead: Some("s-lead".to_owned()),
    }
}

/// The person made a copy by hand, and works in both.
#[test]
fn a_copy_that_lived_beside_an_agent_never_takes_its_role() {
    // Whether something was said in the copy: its transcript names the first one.
    for said in [true, false] {
        let desk = Desk::new();
        desk.mission();
        desk.taken("c", 40, 1, T + 1000);
        let eyes = || {
            let eyes = spare(spare(Fake::default().runs(10, T - 500), 40), 50);
            if said {
                eyes.from("c", forked("a"))
            } else {
                eyes
            }
        };
        let mut memory = Memory::default();
        for at in [2000, 8000, 14_000] {
            desk.look(&mut memory, &[("a", 10), ("c", 40)], &eyes(), T + at);
        }
        for at in [16_000, 22_000, 30_000] {
            desk.look(&mut memory, &[("c", 40)], &eyes(), T + at);
            assert_eq!(desk.boss(), "a", "{said} {at}");
        }
        desk.taken("b", 50, 15, T + 15_100);
        desk.look(&mut memory, &[("c", 40), ("b", 50)], &eyes(), T + 32_000);
        assert_eq!(desk.boss(), "b", "{said}");
    }
}

/// Of two copies, nobody knows in which one it went on, whoever is listed first.
#[test]
fn two_copies_of_an_agent_are_a_doubt_until_the_person_says_which_one() {
    for order in [[("b", 50), ("c", 40)], [("c", 40), ("b", 50)]] {
        for role in [cart(), Role::Alone] {
            let alone = role == Role::Alone;
            let desk = Desk::new();
            desk.mission();
            desk.taken("c", 40, 14, T + 14_100);
            desk.taken("b", 50, 15, T + 15_100);
            let eyes =
                spare(spare(Fake::default().runs(10, T - 500), 40), 50).from("c", forked("a"));
            let mut memory = Memory::default();
            desk.look(&mut memory, &[("a", 10), ("c", 40)], &eyes, T + 14_500);
            // The other one is not listed yet.
            desk.look(&mut memory, &[("c", 40)], &eyes, T + 16_000);
            assert_eq!(desk.boss(), "a");
            desk.look(&mut memory, &order, &eyes, T + 18_000);
            desk.look(&mut memory, &order, &eyes, T + 40_000);
            assert_eq!(desk.boss(), "a");
            assert!(memory.doubt("a").is_some());
            // It is that one, or it is the other one.
            desk.link("c", role, T + 50_000);
            desk.look(&mut memory, &order, &eyes, T + 60_000);
            assert_eq!(desk.boss(), if alone { "b" } else { "c" });
            assert!(memory.doubt("a").is_none());
        }
    }
}

#[test]
fn a_copy_made_before_the_last_words_is_not_where_the_agent_went() {
    let desk = Desk::new();
    desk.mission();
    desk.start("c", "fork", 40, T + 5000);
    desk.turn("a", T + 8000);
    let eyes = Fake::default().runs(10, T - 500).from("c", forked("a"));
    let mut memory = Memory::default();
    desk.looks(&mut memory, &[("c", 40)], &eyes, T + 40_000);
    assert_eq!(desk.boss(), "a");
}

/// A second lead is one more lead, not the first one.
#[test]
fn a_copy_that_was_made_a_lead_beside_the_first_one_takes_nothing_from_it() {
    let desk = Desk::new();
    desk.launch("lead", Place::Lead, "a", None);
    desk.start("a", "startup", 10, T);
    desk.turn("a", T + 10);
    desk.taken("c", 40, 1, T + 1000);
    desk.link("c", Role::Lead, T + 5000);
    let eyes = spare(spare(Fake::default().runs(10, T - 500), 40), 50).from("c", forked("a"));
    let lead = || desk.launched("lead").session_id.unwrap();
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("a", 10), ("c", 40)], &eyes, T + 14_000);
    desk.look(&mut memory, &[("c", 40)], &eyes, T + 16_000);
    desk.look(&mut memory, &[("c", 40)], &eyes, T + 40_000);
    assert_eq!(lead(), "a");
    desk.taken("b", 50, 15, T + 15_100);
    desk.look(&mut memory, &[("c", 40), ("b", 50)], &eyes, T + 42_000);
    assert_eq!(lead(), "b");
}

/// One that began while no daemon ran says nothing, and may be the one.
#[test]
fn a_copy_nobody_heard_of_leaves_the_others_without_a_proof() {
    let desk = Desk::new();
    desk.mission();
    desk.taken("b", 50, 15, T + 15_100);
    let eyes = spare(spare(Fake::default().runs(10, T - 500), 40), 50);
    let mut memory = Memory::default();
    let both = [("c", 40), ("b", 50)];
    desk.looks(&mut memory, &both, &eyes, T + 40_000);
    assert_eq!(desk.boss(), "a");
    assert!(memory.doubt("a").is_some());
    desk.link("c", Role::Alone, T + 50_000);
    desk.look(&mut memory, &both, &eyes, T + 60_000);
    assert_eq!(desk.boss(), "b");
}

/// The person closes its terminal before a word is said in the copy: started
/// again, it would run beside it.
#[test]
fn an_agent_that_may_go_on_in_a_copy_is_in_doubt_as_long_as_the_copy_is_there() {
    let desk = Desk::new();
    desk.mission();
    let prompt = json!({"prompt": "go on"});
    desk.hook("a", "UserPromptSubmit", &prompt, T + 12_000);
    desk.taken("b", 50, 15, T + 15_100);
    let mut memory = Memory::default();
    let here = spare(Fake::default().runs(10, T - 500), 50);
    desk.look(&mut memory, &[("b", 50)], &here, T + 40_000);
    let said = memory.doubt("a").unwrap();
    // Another memory: what was read of the programs is believed for a while.
    let mut memory = Memory::default();
    let closed = spare(Fake::default(), 50);
    desk.look(&mut memory, &[("b", 50)], &closed, T + 41_000);
    assert_eq!(memory.doubt("a").unwrap(), said);
    assert_eq!(said.session.as_deref(), Some("b"));
    // The copy ends, or says what it is.
    desk.look(&mut memory, &[], &closed, T + 42_000);
    assert!(memory.doubt("a").is_none());
    let mut memory = Memory::default();
    let known = closed.from("b", forked("another"));
    desk.look(&mut memory, &[("b", 50)], &known, T + 43_000);
    assert!(memory.doubt("a").is_none());
    assert_eq!(desk.boss(), "a");
}

/// Moved to the background, it is found in a moment: nothing rings meanwhile.
#[test]
fn an_agent_is_in_doubt_some_time_after_it_went_away_not_after_it_began() {
    let desk = Desk::new();
    desk.mission();
    let eyes = Fake::default().runs(10, T - 500);
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("a", 10)], &eyes, T + 100_000);
    for (at, doubt) in [(102_000, false), (116_000, false), (118_000, true)] {
        desk.look(&mut memory, &[], &eyes, T + at);
        assert_eq!(memory.doubt("a").is_some(), doubt, "{at}");
    }
}

/// Its last answer is not known, but it is not older than the last turn that ended.
#[test]
fn a_copy_of_an_older_answer_is_not_the_agent_that_was_cut() {
    for (ago, doubt) in [(15, false), (4, true)] {
        let desk = Desk::new();
        desk.mission();
        desk.turn("a", T + 10_000);
        let prompt = json!({"prompt": "go on"});
        desk.hook("a", "UserPromptSubmit", &prompt, T + 12_000);
        desk.taken("b", 50, ago, T + 15_100);
        let mut memory = Memory::default();
        let closed = spare(Fake::default(), 50);
        desk.look(&mut memory, &[("b", 50)], &closed, T + 40_000);
        assert_eq!(memory.doubt("a").is_some(), doubt, "{ago}");
    }
}

/// One the person opened while no daemon ran, and never spoke to.
#[test]
fn a_session_nobody_heard_of_does_not_hold_what_is_proven_without_it() {
    let eyes = || spare(spare(Fake::default().runs(10, T - 500), 40), 50);
    // It was there before the agent went away.
    let desk = Desk::new();
    desk.mission();
    let mut memory = Memory::default();
    let both = [("c", 40), ("b", 50)];
    desk.looks(&mut memory, &[("a", 10), ("c", 40)], &eyes(), T + 8000);
    desk.look(&mut memory, &[("a", 10), ("c", 40)], &eyes(), T + 14_000);
    desk.taken("b", 50, 15, T + 15_100);
    desk.looks(&mut memory, &both, &eyes(), T + 22_000);
    assert_eq!(desk.boss(), "b");
    // Nobody knows since when it is there, but the transcript of the other one
    // names the agent.
    let desk = Desk::new();
    desk.mission();
    desk.taken("b", 50, 15, T + 15_100);
    let said = eyes().from("b", forked("a"));
    desk.looks(&mut Memory::default(), &both, &said, T + 40_000);
    assert_eq!(desk.boss(), "b");
}

/// Seen on 2.1.358: closed after the left arrow, the first terminal says the end of
/// the session it left, which goes on elsewhere.
#[test]
fn the_end_said_by_the_terminal_an_agent_left_is_not_its_end() {
    let eyes = || spare(Fake::default(), 50);
    let ended = |reason: &str, closed: i64, first: Option<i64>| {
        let desk = Desk::new();
        desk.mission();
        let mut memory = Memory::default();
        desk.look(&mut memory, &[("a", 10)], &eyes(), T + 14_000);
        desk.taken("b", 50, 15, T + 15_100);
        if let Some(at) = first {
            // Claude Code may list it for a while.
            desk.look(&mut memory, &[("a", 10), ("b", 50)], &eyes(), T + at);
            desk.look(&mut memory, &[("b", 50)], &eyes(), T + at + 1000);
        }
        desk.end("a", reason, T + closed);
        desk.looks(&mut memory, &[("b", 50)], &eyes(), T + 30_000);
        (desk.boss(), memory.doubt("a").is_some())
    };
    let moved = |closed: i64, first: Option<i64>| ended("other", closed, first);
    // Before any listing, and once it was listed no more.
    assert_eq!(moved(15_500, None), ("b".to_owned(), false));
    assert_eq!(moved(18_000, Some(16_000)), ("b".to_owned(), false));
    // It said it while it was still listed: the person may have closed the terminal of
    // one of two, and only they know.
    assert_eq!(moved(16_500, Some(16_000)), ("a".to_owned(), true));
    let quit = ended("prompt_input_exit", 16_500, Some(16_000));
    assert_eq!(quit, ("a".to_owned(), false), "the person quit it");
    // The copy had been there for a while: it is another one.
    assert_eq!(moved(28_000, Some(27_500)), ("a".to_owned(), false));

    // Nothing proves where it went: the end takes no doubt away.
    let desk = Desk::new();
    desk.mission();
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("a", 10)], &eyes(), T + 11_000);
    let prompt = json!({"prompt": "go on"});
    desk.hook("a", "UserPromptSubmit", &prompt, T + 12_000);
    desk.taken("b", 50, 15, T + 15_100);
    desk.end("a", "other", T + 20_000);
    desk.look(&mut memory, &[("b", 50)], &eyes(), T + 21_000);
    let doubt = memory.doubt("a").unwrap();
    assert_eq!(doubt.session.as_deref(), Some("b"));
    assert_eq!(desk.boss(), "a");
    // It went to another conversation in its program: that one is no copy.
    let desk = Desk::new();
    desk.mission();
    let mut memory = Memory::default();
    desk.look(&mut memory, &[("a", 10)], &eyes(), T + 14_000);
    desk.taken("b", 50, 15, T + 15_100);
    desk.end("a", "resume", T + 15_500);
    desk.looks(&mut memory, &[("b", 50)], &eyes(), T + 30_000);
    assert_eq!(desk.boss(), "a");
}

/// The daemon restarts once the terminal it left is closed, and remembers nothing.
#[test]
fn a_doubt_outlives_the_daemon_once_the_first_terminal_is_closed() {
    let after = |reason: &str, fork: i64, prompt: i64| {
        let desk = Desk::new();
        desk.mission();
        let words = json!({"prompt": "go on"});
        desk.hook("a", "UserPromptSubmit", &words, T + prompt);
        desk.start("b", "fork", 50, T + fork);
        desk.end("a", reason, T + 40_000);
        let mut memory = Memory::default();
        let eyes = spare(Fake::default(), 50);
        desk.looks(&mut memory, &[("b", 50)], &eyes, T + 60_000);
        assert_eq!(desk.boss(), "a");
        let doubt = memory.doubt("a").is_some();
        // Once the copy ends, nothing holds it.
        desk.look(&mut memory, &[], &eyes, T + 70_000);
        assert!(memory.doubt("a").is_none());
        doubt
    };
    assert!(after("other", 15_100, 12_000));
    assert!(
        !after("prompt_input_exit", 15_100, 12_000),
        "the person quit it"
    );
    assert!(!after("other", 45_000, 12_000), "it had ended before");
    assert!(!after("other", 15_100, 20_000), "it was told more since");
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
