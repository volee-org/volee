use serde_json::json;
use volee_store::HookEvent;

use super::*;
use crate::actions::fix;

const PERSON: &str = "Do the export, then publish.";

/// Feeds the hooks of a session, one a second.
#[derive(Default)]
struct Session {
    digest: Digest,
    seq: i64,
}

impl Session {
    fn hook(&mut self, event: &str, payload: &Value) -> &mut Self {
        self.seq += 1;
        self.digest.take(&HookEvent {
            seq: self.seq,
            received_at: self.seq * 1000,
            event: event.to_owned(),
            session_id: Some("s".to_owned()),
            cwd: None,
            payload: payload.to_string(),
        });
        self
    }

    fn prompt(&mut self, text: &str) -> &mut Self {
        self.hook("UserPromptSubmit", &json!({ "prompt": text }))
    }

    fn says(&mut self, text: &str) -> &mut Self {
        self.hook("Stop", &json!({ "last_assistant_message": text }))
    }

    fn asks(&mut self) -> &mut Self {
        let input = json!({"questions": [{"question": "Publish?", "options": [{"label": "Yes"}]}]});
        self.hook(
            "PermissionRequest",
            &json!({"tool_name": "AskUserQuestion", "tool_input": input}),
        )
    }

    fn agent(&self, state: AgentState) -> UiAgent {
        UiAgent {
            session_id: "s".to_owned(),
            alive: true,
            state: Some(state),
            ..UiAgent::default()
        }
    }

    fn marked(&self, mut agent: UiAgent, kept: &Kept) -> (Option<WaitsForPerson>, Vec<Lapsed>) {
        let digest = Arc::new(self.digest.clone());
        let lapsed = mark(
            std::slice::from_mut(&mut agent),
            &Scene {
                decisions: &[],
                settled: &[],
                kept,
                closed: &|name| name == "closed",
                digest: &|_| Arc::clone(&digest),
                now: 1_000_000,
            },
        );
        (agent.waits_for_person, lapsed)
    }

    fn why(&self) -> Option<String> {
        let (waits, _) = self.marked(self.agent(AgentState::Idle), &Kept::default());
        waits.map(|waits| waits.why)
    }
}

fn from_agent(words: &str) -> String {
    fix::agent_text("the worker \"api\"", words, "n1")
}

fn from_person(words: &str) -> String {
    fix::message_text(words, "n1")
}

const WAITS: &str = "All green. I wait for your approval to publish.";

#[test]
fn its_last_words_make_it_wait_until_the_person_speaks() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    assert_eq!(
        session.why().as_deref(),
        Some("I wait for your approval to publish.")
    );
    session.prompt("go");
    assert_eq!(session.why(), None);
    session.says("Published.");
    assert_eq!(session.why(), None);
    // From volee, the person speaks too.
    session.says(WAITS).prompt(&from_person("go"));
    assert_eq!(session.why(), None);
}

/// A report or a task that ended answers nothing: it still waits, since then.
#[test]
fn what_volee_and_claude_code_say_answers_nothing() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let since = session.digest.waits.as_ref().unwrap().at;
    for notice in [
        format!("{}\n\nworker api finished.", crate::reports::LETTER),
        fix::volee_text("Two workers change the same file.", "n2"),
        "<task-notification><task-id>a</task-id></task-notification>".to_owned(),
    ] {
        session.prompt(&notice).says("Noted.");
        assert!(session.why().is_some(), "{notice}");
        session.prompt(&notice).says(WAITS);
        assert_eq!(session.digest.waits.as_ref().unwrap().at, since);
    }
}

/// "You" is the agent that wrote.
#[test]
fn an_answer_to_another_agent_is_not_for_the_person() {
    let mut session = Session::default();
    session.prompt(PERSON).says("Done.");
    session
        .prompt(&from_agent("Are you ready?"))
        .says("Ready. I wait for your approval.");
    assert_eq!(session.why(), None);
    session
        .prompt(&from_agent("Are you ready?"))
        .says("Ready. It waits for the person's approval.");
    assert!(session.why().is_some());
    // The person wrote during that turn: it speaks to them.
    session
        .prompt(&from_agent("And now?"))
        .prompt("and me?")
        .says(WAITS);
    assert!(session.why().is_some());
}

#[test]
fn a_question_at_the_end_is_for_who_is_above() {
    let mut session = Session::default();
    session
        .prompt("Your task: the export.")
        .says("Do you want me to start with the header?");
    let mut worker = session.agent(AgentState::Idle);
    assert!(session.marked(worker.clone(), &Kept::default()).0.is_some());
    worker.parent = Some("lead".to_owned());
    assert_eq!(session.marked(worker.clone(), &Kept::default()).0, None);
    // Said outright, or asked to the person who wrote to it, it counts.
    session.says(WAITS);
    assert!(session.marked(worker.clone(), &Kept::default()).0.is_some());
    session
        .prompt(&from_person("where are you?"))
        .says("Half way. Do you want me to stop?");
    assert!(session.marked(worker, &Kept::default()).0.is_some());
}

#[test]
fn with_a_task_of_its_own_running_a_last_question_says_nothing() {
    let mut session = Session::default();
    let stop =
        |words: &str| json!({"last_assistant_message": words, "background_tasks": [{"id": "b"}]});
    session
        .prompt(PERSON)
        .hook("Stop", &stop("Do you want me to wait for the build?"));
    assert_eq!(session.why(), None);
    session.hook("Stop", &stop(WAITS));
    assert!(session.why().is_some());
}

#[test]
fn it_does_not_wait_while_it_works_nor_once_it_is_over() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let kept = Kept::default();
    let idle = session.agent(AgentState::Idle);
    assert!(session.marked(idle.clone(), &kept).0.is_some());
    assert_eq!(
        session.marked(session.agent(AgentState::Working), &kept).0,
        None
    );
    let gone = UiAgent {
        alive: false,
        ..idle.clone()
    };
    assert!(session.marked(gone, &kept).0.is_some());
    let closed = UiAgent {
        mission: Some("closed".to_owned()),
        ..idle
    };
    assert_eq!(session.marked(closed, &kept).0, None);
}

#[test]
fn a_declared_wait_goes_before_words_and_ends_with_the_persons() {
    let mut session = Session::default();
    session.prompt(PERSON).says("Done for now.");
    let mut kept = Kept::default();
    let said = Declared {
        at: 3_500,
        why: "the release key".to_owned(),
    };
    kept.declared.insert("s".to_owned(), said);
    let waits =
        |session: &Session, kept: &Kept| session.marked(session.agent(AgentState::Idle), kept).0;
    let wait = waits(&session, &kept).unwrap();
    assert!(wait.declared && wait.why == "the release key" && wait.since == 3_500);
    // Its turn goes on, then volee speaks: it still waits.
    session
        .prompt(&fix::volee_text("A worker finished.", "n1"))
        .says(WAITS);
    assert!(waits(&session, &kept).unwrap().declared);
    session.prompt("here it is").says("Thanks.");
    assert_eq!(waits(&session, &kept), None);
}

/// Set aside, that wait is not shown again; the next one is.
#[test]
fn setting_aside_is_for_one_wait() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let mut kept = Kept::default();
    let since = session.digest.waits.as_ref().unwrap().at;
    kept.aside.insert("s".to_owned(), since);
    let waits = |session: &Session| session.marked(session.agent(AgentState::Idle), &kept).0;
    assert_eq!(waits(&session), None);
    session.prompt("and the docs?").says(WAITS);
    assert!(waits(&session).is_some());
}

#[test]
fn a_question_nothing_holds_is_kept_while_nobody_answered() {
    let request = InputRequest::Question;
    let asking = AgentState::NeedsInput { request };
    let lapsed = |session: &Session, agent: UiAgent| session.marked(agent, &Kept::default()).1;
    let mut session = Session::default();
    session.prompt(PERSON).asks();
    let open = lapsed(&session, session.agent(asking.clone()));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].card.id, "lapsed:s:2");
    assert_eq!(open[0].card.summary, "Publish?");
    assert!(open[0].only_there.is_some(), "its dialog is open");
    // Its session ended with it: the answer can start the next one.
    let gone = UiAgent {
        alive: false,
        ..session.agent(asking)
    };
    assert!(lapsed(&session, gone.clone())[0].only_there.is_none());
    // The person closed the dialog.
    assert!(lapsed(&session, session.agent(AgentState::Idle)).is_empty());
    session.hook("PostToolUse", &json!({"tool_name": "AskUserQuestion"}));
    assert!(lapsed(&session, gone).is_empty());
    assert_eq!(session.digest.person_at, Some(3000));
}

#[test]
fn what_is_kept_survives_a_restart_and_is_forgotten_in_the_end() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(Kept::read(&store), Kept::default());
    let mut kept = Kept::default();
    kept.aside.insert("old".to_owned(), 1);
    kept.aside.insert("s".to_owned(), KEPT_MS);
    kept.write(&store, KEPT_MS + 10).unwrap();
    let read = Kept::read(&store);
    assert_eq!(read.aside.keys().collect::<Vec<_>>(), ["s"]);
}

#[test]
fn who_started_a_turn() {
    for (prompt, first, by) in [
        ("fix it", false, Opener::Person),
        ("Your task", true, Opener::Task),
        ("<task-notification>x", false, Opener::Machine),
        ("<cross-session-message from=\"a\">x", true, Opener::Agent),
    ] {
        assert_eq!(Opener::of(prompt, first), by, "{prompt}");
    }
    assert_eq!(Opener::of(&from_agent("x"), false), Opener::Agent);
    assert_eq!(Opener::of(&from_person("x"), false), Opener::Person);
    assert_eq!(
        Opener::of(&fix::volee_text("x", "n"), false),
        Opener::Machine
    );
}

#[test]
fn an_answer_or_a_message_on_its_way_ends_the_wait() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let mut agent = session.agent(AgentState::Idle);
    let letter = |from: Option<&str>, state| volee_proto::letters::Letter {
        from: from.map(str::to_owned),
        state,
        ..Default::default()
    };
    let waits = |agent: &UiAgent| session.marked(agent.clone(), &Kept::default()).0.is_some();
    for (from, state, still) in [
        (None, LetterState::Waiting, false),
        (None, LetterState::Sent, false),
        (None, LetterState::NotArrived, true),
        (Some("api"), LetterState::Waiting, true),
    ] {
        agent.letter = Some(letter(from, state));
        assert_eq!(waits(&agent), still);
    }
}

#[test]
fn a_lapsed_question_is_answered_in_words_that_say_what_was_asked() {
    let mut session = Session::default();
    session.prompt(PERSON).asks();
    let gone = UiAgent {
        alive: false,
        ..session.agent(AgentState::Stopped)
    };
    let lapsed = session.marked(gone.clone(), &Kept::default()).1;
    let answer = |text: &str| Decision::Answer {
        answers: BTreeMap::from([("Publish?".to_owned(), text.to_owned())]),
    };
    assert_eq!(
        reply(&lapsed[0].card, answer("Yes")).unwrap(),
        "You asked: Publish?\nMy answer: Yes"
    );
    assert!(reply(&lapsed[0].card, answer(" ")).is_err());
    let refused = reply(&lapsed[0].card, Decision::Deny { message: None }).unwrap();
    assert!(refused.ends_with("Go on without an answer."));
    // Once answered, it is not asked again.
    let mut kept = Kept::default();
    kept.aside.insert("s".to_owned(), lapsed[0].card.created_at);
    assert!(session.marked(gone, &kept).1.is_empty());
}
