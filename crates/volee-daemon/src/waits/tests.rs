use std::sync::Mutex;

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
    /// When Claude Code says that its process started.
    started: Option<i64>,
    /// When it last asked for an opinion.
    asked: Option<i64>,
    /// The daemon stored none of what says it is relayed for the person.
    forged: bool,
}

impl Session {
    fn hook(&mut self, event: &str, payload: &Value) -> &mut Self {
        self.seq += 1;
        // What these tests relay for the person, the daemon stored.
        let proven = !self.forged;
        let event = HookEvent {
            seq: self.seq,
            received_at: self.seq * 1000,
            event: event.to_owned(),
            session_id: Some("s".to_owned()),
            cwd: None,
            payload: payload.to_string(),
        };
        self.digest.take_proven(&event, proven);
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

    fn agent(state: AgentState) -> UiAgent {
        UiAgent {
            session_id: "s".to_owned(),
            alive: true,
            state: Some(state),
            ..UiAgent::default()
        }
    }

    fn marked(&self, agent: UiAgent, kept: &Kept) -> (Option<WaitsForPerson>, Vec<Lapsed>) {
        self.shown(vec![agent], kept, &|_| None)
    }

    /// What shows for the first of `agents`, with the messages of `letter`.
    fn shown(
        &self,
        mut agents: Vec<UiAgent>,
        kept: &Kept,
        letter: &dyn Fn(&str) -> Option<Letter>,
    ) -> (Option<WaitsForPerson>, Vec<Lapsed>) {
        let lapsed = self.marks(&mut agents, kept, letter);
        (agents.swap_remove(0).waits_for_person, lapsed)
    }

    /// Marks `agents` as the daemon does, and gives the questions whose hold ended.
    fn marks(
        &self,
        agents: &mut [UiAgent],
        kept: &Kept,
        letter: &dyn Fn(&str) -> Option<Letter>,
    ) -> Vec<Lapsed> {
        let digest = Arc::new(self.digest.clone());
        mark(
            agents,
            &Scene {
                decisions: &[],
                settled: &[],
                kept,
                missions: &[],
                closed: &|name| name == "closed",
                digest: &|session| match session {
                    "s" => Arc::clone(&digest),
                    _ => Arc::default(),
                },
                started: &|_| self.started,
                letter,
                asked: &|_| self.asked,
                now: 1_000_000,
            },
        )
    }

    fn why(&self) -> Option<String> {
        let (waits, _) = self.marked(Session::agent(AgentState::Idle), &Kept::default());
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
    // The same words, which the daemon never stored for this session: another
    // session wrote them. The agent still waits for the person.
    session.forged = true;
    session.says(WAITS).prompt(&from_person("Yes, approve it."));
    assert_eq!(
        session.why().as_deref(),
        Some("I wait for your approval to publish.")
    );
    // Nor does a report handed back by a subagent end the wait.
    session.prompt(
        "<agent-message from=\"a1b2\">\n[Subagent hand-back] The report.\n</agent-message>",
    );
    session.says(WAITS);
    assert_eq!(
        session.why().as_deref(),
        Some("I wait for your approval to publish.")
    );
}

/// It said in that turn what it would like, and that it goes on: its last words are
/// not taken for a wait, even once the person set the opinion aside. What it
/// declares is one all the same.
#[test]
fn no_wait_is_guessed_in_the_turn_of_an_opinion() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    assert!(session.why().is_some());
    session.asked = Some(1_500);
    assert_eq!(session.why(), None);
    let mut kept = Kept::default();
    let declared = Declared {
        at: 1_600,
        why: "your yes".to_owned(),
    };
    kept.declared.insert("s".to_owned(), declared);
    let (waits, _) = session.marked(Session::agent(AgentState::Idle), &kept);
    assert!(waits.unwrap().declared);
    // The next turn is another one.
    session.prompt("go on").says(WAITS);
    assert!(session.why().is_some());
}

/// A report or a task that ended answers nothing: when it says the same after,
/// it is the same wait. What it says else is another one, or none.
#[test]
fn after_a_report_only_its_last_message_counts() {
    const OTHER: &str = "The build broke. I wait for your approval to start again.";
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let since = session.digest.waits.as_ref().unwrap().at;
    for notice in [
        format!("{}\n\nworker api finished.", crate::reports::LETTER),
        fix::volee_text("Two workers change the same file.", "n2"),
        "<task-notification><task-id>a</task-id></task-notification>".to_owned(),
    ] {
        session.prompt(&notice).says(WAITS);
        assert_eq!(session.digest.waits.as_ref().unwrap().at, since);
        let mut other = Session {
            digest: session.digest.clone(),
            seq: session.seq,
            ..Session::default()
        };
        // Set aside, the old one does not hide the new one.
        other.prompt(&notice).says(OTHER);
        let mut kept = Kept::default();
        kept.aside.insert("s".to_owned(), since);
        let idle = Session::agent(AgentState::Idle);
        let wait = other.marked(idle, &kept).0.unwrap();
        assert!(wait.since > since && wait.why.contains("start again"));
        other.prompt(&notice).says("All merged.");
        assert_eq!(other.why(), None, "{notice}");
    }
}

/// The transcript says when the turn was cut, the hooks that the person spoke in it.
#[test]
fn an_agent_cut_after_what_the_person_said_is_shown_until_it_goes_on() {
    const NOW: i64 = 1_000_000;
    let shown = |session: &Session, cut: i64, state: AgentState, kept: &Kept| {
        let mut agent = Session::agent(state);
        agent.interrupted = Some(cut);
        let mut agents = vec![agent];
        let digest = Arc::new(session.digest.clone());
        let scene = Scene {
            decisions: &[],
            settled: &[],
            kept,
            missions: &[],
            closed: &|_| false,
            digest: &|_| Arc::clone(&digest),
            started: &|_| None,
            letter: &|_| None,
            asked: &|_| None,
            now: NOW,
        };
        mark(&mut agents, &scene);
        assert_eq!(agents[0].waits_for_person, None, "it calls with no sound");
        agents[0].interrupted
    };
    let cut = NOW - 2 * CUT_MS;
    let none = Kept::default();
    let mut session = Session::default();
    session
        .prompt("Your task: the orders.")
        .says("Sorted.")
        .prompt("and the refunds?");
    assert_eq!(shown(&session, cut, AgentState::Idle, &none), Some(cut));
    // They may still be writing what comes next.
    assert_eq!(shown(&session, NOW - 1000, AgentState::Idle, &none), None);
    // It goes on.
    assert_eq!(shown(&session, cut, AgentState::Working, &none), None);
    // They set it aside.
    let mut kept = Kept::default();
    kept.aside.insert("s".to_owned(), cut);
    assert_eq!(shown(&session, cut, AgentState::Idle, &kept), None);
    session.says("Sorted too.");
    assert_eq!(shown(&session, cut, AgentState::Idle, &none), None);
    // What they cut was for another agent.
    session.prompt(&from_agent("The pages are done."));
    assert_eq!(shown(&session, cut, AgentState::Idle, &none), None);
    // They had chosen an answer in it.
    session
        .asks()
        .hook("PostToolUse", &json!({"tool_name": "AskUserQuestion"}));
    assert_eq!(shown(&session, cut, AgentState::Idle, &none), Some(cut));
}

#[test]
fn a_turn_the_person_cut_still_owes_them_an_answer() {
    const READY: &str = "Ready. I wait for your approval.";
    for waited in [true, false] {
        let mut session = Session::default();
        session.prompt(PERSON).says("Done.").prompt("and the docs?");
        if waited {
            session.hook(
                "Notification",
                &json!({"notification_type": "idle_prompt", "message": "Claude is waiting"}),
            );
        }
        // Whoever starts the next turn, and the one after while it still asks.
        for _ in 0..2 {
            session.prompt(&from_agent("Are you ready?")).says(READY);
            assert_eq!(session.why().as_deref(), Some("I wait for your approval."));
        }
        // It asks nothing more: the next answer to an agent is for that agent.
        session.prompt(&from_agent("Thanks.")).says("All done.");
        session.prompt(&from_agent("Are you ready?")).says(READY);
        assert_eq!(session.why(), None);
    }
}

/// What the person lived: they answered, the turn was cut, another agent wrote, and the
/// agent asked again, with words that name nobody. A lead is above it.
#[test]
fn a_question_after_a_cut_answer_is_for_the_person_even_with_a_lead_above() {
    const ASKS: &str = "Noted. Do you want me to go on: sort the orders, then the refunds?";
    let mut coordinator = Session::agent(AgentState::Idle);
    coordinator.parent = Some("lead".to_owned());
    let shown = |session: &Session| session.marked(coordinator.clone(), &Kept::default()).0;
    let mut session = Session::default();
    session.prompt("Your task: the orders.").says(WAITS);
    session
        .prompt("yes")
        .prompt(&from_agent("I am done with the pages."));
    session.says(ASKS);
    let wait = shown(&session).expect("it waits for the person");
    assert!(!wait.declared && wait.why.starts_with("Do you want me"));
    session.prompt("yes").says("Sorted.");
    assert_eq!(shown(&session), None);
    // The same with an answer given to a question of its tool.
    let mut session = Session::default();
    session.prompt("Your task: the orders.").asks();
    session.hook("PostToolUse", &json!({"tool_name": "AskUserQuestion"}));
    session.prompt(&from_agent("I am done.")).says(ASKS);
    assert!(shown(&session).is_some());
    // And when another agent had started the turn it was asked in.
    let mut session = Session::default();
    session.prompt("Your task: the orders.").says("Sorted.");
    session.prompt(&from_agent("The pages are done.")).asks();
    session.hook("PostToolUse", &json!({"tool_name": "AskUserQuestion"}));
    session.prompt(&from_agent("I am done.")).says(ASKS);
    assert!(shown(&session).is_some());
}

/// The agent that wrote never reads the last words of the turn it started.
#[test]
fn a_question_ends_an_answer_to_an_agent_for_the_person_unless_it_was_sent() {
    const ASKS: &str = "Answered. Do you want me to translate the refunds too?";
    let sends = |session: &mut Session, words: &str| {
        let input = json!({"to": "api", "message": words});
        session.hook(
            "PreToolUse",
            &json!({"tool_name": "SendMessage", "tool_input": input}),
        );
    };
    let mut session = Session::default();
    session.prompt(PERSON).says("Done.");
    session.prompt(&from_agent("Are you ready?"));
    sends(&mut session, "Yes, all is ready.");
    session.says(ASKS);
    assert!(session.why().is_some());
    session.prompt(&from_agent("And the refunds?"));
    sends(&mut session, "Shall I translate the refunds too?");
    session.says(ASKS);
    assert_eq!(session.why(), None);
    // What another turn sent says nothing of this one.
    session.prompt(&from_agent("Later.")).says(ASKS);
    assert!(session.why().is_some());
    // It names the one it asks.
    session.prompt(&from_agent("And now?"));
    session.says("Question for the lead: do you want me to go on?");
    assert_eq!(session.why(), None);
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
    let mut worker = Session::agent(AgentState::Idle);
    assert!(session.marked(worker.clone(), &Kept::default()).0.is_some());
    worker.parent = Some("lead".to_owned());
    assert_eq!(session.marked(worker.clone(), &Kept::default()).0, None);
    // It is seen all the same, until that one writes.
    let above = |session: &Session, kept: &Kept| {
        let mut agents = [worker.clone()];
        let digest = Arc::new(session.digest.clone());
        mark(
            &mut agents,
            &Scene {
                decisions: &[],
                settled: &[],
                kept,
                missions: &[],
                closed: &|_| false,
                digest: &|_| Arc::clone(&digest),
                started: &|_| None,
                letter: &|_| None,
                asked: &|_| None,
                now: 1_000_000,
            },
        );
        agents[0].asks_above.clone()
    };
    let asked = above(&session, &Kept::default()).expect("the one above has it");
    assert_eq!(asked.why, "Do you want me to start with the header?");
    let mut kept = Kept::default();
    kept.aside.insert("s".to_owned(), asked.since);
    assert_eq!(above(&session, &kept), None);
    let mut told = Session {
        digest: session.digest.clone(),
        seq: session.seq,
        ..Session::default()
    };
    told.prompt(&from_agent("Yes, the header first."));
    assert_eq!(above(&told, &Kept::default()), None);
    // Said outright, or asked to the person who wrote to it, it counts.
    session.says(WAITS);
    assert!(session.marked(worker.clone(), &Kept::default()).0.is_some());
    session
        .prompt(&from_person("where are you?"))
        .says("Half way. Do you want me to stop?");
    assert!(session.marked(worker, &Kept::default()).0.is_some());
}

/// The task may run for hours. When it ends, the agent has another turn.
#[test]
fn a_task_left_running_hides_no_question() {
    let mut session = Session::default();
    let stop =
        |words: &str| json!({"last_assistant_message": words, "background_tasks": [{"id": "b"}]});
    session.prompt(PERSON);
    session.hook("Stop", &stop("Do you want me to wait for the build?"));
    assert!(session.why().is_some());
    // Once the task ended it goes on by itself: at once, it waits no more.
    session.prompt("<task-notification><task-id>b</task-id></task-notification>");
    let works = Session::agent(AgentState::Working);
    assert_eq!(session.marked(works, &Kept::default()).0, None);
    session.says("The build is green.");
    assert_eq!(session.why(), None);
    // What it waits for is the task, not the person.
    for words in [
        "Je lance la barrière et j'attends sa fin.",
        "J'attends la fin de la barrière.",
        "The gate runs. I'm waiting for it to finish.",
        "Waiting for the build before I go on.",
    ] {
        session.prompt(PERSON).hook("Stop", &stop(words));
        assert_eq!(session.why(), None, "{words}");
    }
}

/// The events of 2026-12-28, one by one: an answer chosen in a question of the agent, the
/// messages of other agents that waited meanwhile, a turn cut with no event, a message
/// again, and a question in text that nobody was told of for two hours.
#[test]
fn an_answer_chosen_then_cut_and_a_task_left_running() {
    const ASKS: &str = "Noted. Do you want me to go on: sort the orders, then the refunds?";
    let running = json!([{"id": "t1", "type": "shell", "status": "running"}]);
    let mut coordinator = Session::agent(AgentState::Idle);
    coordinator.parent = Some("lead".to_owned());
    let shown = |session: &Session| session.marked(coordinator.clone(), &Kept::default());
    let mut session = Session::default();
    session.prompt("Your task: the orders.").says("Sorted.");
    session.prompt(&from_agent("The pages are done.")).asks();
    session.hook("PostToolUse", &json!({"tool_name": "AskUserQuestion"}));
    for words in [
        "The labels are done.",
        "The stamps are in.",
        "Noted.",
        "Which box?",
    ] {
        session.prompt(&from_agent(words));
    }
    // `esc`, which no event tells.
    session.prompt(&from_agent("The boxes are closed."));
    session.hook(
        "Stop",
        &json!({"last_assistant_message": ASKS, "background_tasks": running}),
    );
    let since = shown(&session).0.expect("it waits for the person").since;
    for (event, payload) in [
        (
            "SubagentStop",
            json!({"agent_id": "a1", "background_tasks": running}),
        ),
        ("Notification", json!({"notification_type": "idle_prompt"})),
        (
            "SubagentStop",
            json!({"agent_id": "a2", "background_tasks": []}),
        ),
    ] {
        session.hook(event, &payload);
        let (wait, lapsed) = shown(&session);
        assert_eq!(wait.map(|wait| wait.since), Some(since), "{event}");
        assert_eq!(lapsed, Vec::new());
    }
    session.prompt("yes").says("Sorted.");
    assert_eq!(shown(&session).0, None);
}

#[test]
fn it_does_not_wait_while_it_works_nor_once_it_is_over() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let kept = Kept::default();
    let idle = Session::agent(AgentState::Idle);
    assert!(session.marked(idle.clone(), &kept).0.is_some());
    assert_eq!(
        session.marked(Session::agent(AgentState::Working), &kept).0,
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
        |session: &Session, kept: &Kept| session.marked(Session::agent(AgentState::Idle), kept).0;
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

/// A command with words after it is the person's request and starts the
/// agent's turn: the wait is over, though it answers no opinion (ADR 0072).
#[test]
fn a_command_with_words_ends_a_wait() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    assert!(session.why().is_some());
    session.prompt("/review the diff of the last release");
    assert_eq!(session.why(), None);

    let mut session = Session::default();
    session.prompt(PERSON).says("Done for now.");
    let mut kept = Kept::default();
    let said = Declared {
        at: 2_500,
        why: "the release key".to_owned(),
    };
    kept.declared.insert("s".to_owned(), said);
    let idle = || Session::agent(AgentState::Idle);
    assert!(session.marked(idle(), &kept).0.unwrap().declared);
    session
        .prompt("/review the diff of the last release")
        .says("Reviewed.");
    assert_eq!(session.marked(idle(), &kept).0, None);
}

/// The one above it may give what it waits for. Another agent does not.
#[test]
fn a_declared_wait_ends_with_a_later_turn_of_the_agent_above() {
    let worker = UiAgent {
        parent: Some("l".to_owned()),
        ..Session::agent(AgentState::Idle)
    };
    let lead = UiAgent {
        session_id: "l".to_owned(),
        name: Some("lead".to_owned()),
        ..Session::agent(AgentState::Idle)
    };
    let agents = vec![worker, lead];
    let declared = |at: i64| {
        let mut kept = Kept::default();
        let why = "the release key".to_owned();
        kept.declared.insert("s".to_owned(), Declared { at, why });
        kept
    };
    let waits = |session: &Session, at: i64| {
        let (wait, _) = session.shown(agents.clone(), &declared(at), &|_| None);
        wait.is_some()
    };
    let mut session = Session::default();
    session
        .prompt("Your task: the export.")
        .says("Done for now.");
    assert!(waits(&session, 1_500));
    session.prompt(&from_agent("Hello")).says("Hello.");
    assert!(waits(&session, 1_500), "a peer has no say");
    let from_the_lead = fix::agent_text("the lead \"lead\"", "Here is the key.", "n1");
    session.prompt(&from_the_lead);
    assert!(waits(&session, 1_500), "its turn is not over");
    session.says("Released.");
    assert!(!waits(&session, 1_500));
    // Said again in that turn.
    assert!(waits(&session, 5_500));
}

/// Set aside, that wait is not shown again; the next one is.
#[test]
fn setting_aside_is_for_one_wait() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let mut kept = Kept::default();
    let since = session.digest.waits.as_ref().unwrap().at;
    kept.aside.insert("s".to_owned(), since);
    let waits = |session: &Session| session.marked(Session::agent(AgentState::Idle), &kept).0;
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
    let open = lapsed(&session, Session::agent(asking.clone()));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].card.id, "lapsed:s:2");
    assert_eq!(open[0].card.summary, "Publish?");
    assert!(open[0].only_there.is_some(), "its dialog is open");
    // Its session ended with it: the answer can start the next one.
    let gone = UiAgent {
        alive: false,
        ..Session::agent(asking)
    };
    assert!(lapsed(&session, gone.clone())[0].only_there.is_none());
    // The person closed the dialog.
    assert_eq!(lapsed(&session, Session::agent(AgentState::Idle)), []);
    // Resumed, it shows no dialog, and still has no answer: neither what volee
    // writes to it nor its next turn is one.
    session.hook("SessionStart", &json!({"source": "resume"}));
    let idle = || Session::agent(AgentState::Idle);
    assert!(lapsed(&session, idle())[0].only_there.is_none());
    session
        .prompt(&fix::volee_text("A worker finished.", "n1"))
        .hook("PreToolUse", &json!({"tool_name": "Bash"}))
        .says("Noted.");
    assert_eq!(lapsed(&session, idle()).len(), 1);
    let mut told = Session {
        digest: session.digest.clone(),
        seq: session.seq,
        ..Session::default()
    };
    told.prompt("yes, publish");
    assert_eq!(lapsed(&told, idle()), []);
    session.hook("PostToolUse", &json!({"tool_name": "AskUserQuestion"}));
    assert_eq!(lapsed(&session, gone), []);
    assert_eq!(session.digest.person_at, Some(session.seq * 1000));
}

#[test]
fn what_is_kept_survives_a_restart_whatever_the_age_of_the_wait() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(Kept::read(&store), Kept::default());
    let mut kept = Kept::default();
    // The age of a wait is not the age of its mark: all of these are of waits
    // that began long ago, and each still hides or protects what is shown.
    kept.aside.insert("old".to_owned(), 1);
    kept.doubts.insert("lost".to_owned(), 1);
    kept.back.insert("back".to_owned(), 1);
    let said = Declared {
        at: 1,
        why: "your review".to_owned(),
    };
    kept.declared.insert("said".to_owned(), said);
    kept.clone().write(&store, KEPT_MS + 10).unwrap();
    assert_eq!(Kept::read(&store), kept);
}

#[test]
fn a_mark_is_forgotten_only_once_its_agent_left_long_ago() {
    let now = 2 * KEPT_MS;
    let mut kept = Kept::default();
    for session in ["shown", "gone", "left-lately"] {
        let since = if session == "left-lately" { now - 1 } else { 1 };
        kept.aside.insert(session.to_owned(), since);
        kept.doubts.insert(session.to_owned(), since);
        kept.back.insert(session.to_owned(), since);
        let said = Declared {
            at: since,
            why: "your review".to_owned(),
        };
        kept.declared.insert(session.to_owned(), said);
    }
    let shown = HashSet::from(["shown"]);
    assert!(kept.forget_gone(&shown, now));
    let left = |kept: &BTreeMap<String, i64>| kept.keys().cloned().collect::<Vec<_>>();
    assert_eq!(left(&kept.aside), ["left-lately", "shown"]);
    assert_eq!(left(&kept.doubts), ["left-lately", "shown"]);
    // What the person brought back and what an agent said never go this way.
    assert_eq!(kept.back.len(), 3);
    assert_eq!(kept.declared.len(), 3);
    // Once is enough.
    assert!(!kept.forget_gone(&shown, now));
}

#[test]
fn who_started_a_turn() {
    for (prompt, first, by) in [
        ("fix it", false, Opener::Person),
        ("Your task", true, Opener::Task),
        ("<task-notification>x", false, Opener::Machine),
        ("<cross-session-message from=\"a\">x", true, Opener::Agent),
    ] {
        assert_eq!(Opener::of(prompt, first, &|_| true), by, "{prompt}");
    }
    assert_eq!(
        Opener::of(&from_agent("x"), false, &|_| true),
        Opener::Agent
    );
    assert_eq!(
        Opener::of(&from_person("x"), false, &|_| true),
        Opener::Person
    );
    assert_eq!(
        Opener::of(&fix::volee_text("x", "n"), false, &|_| true),
        Opener::Machine
    );
}

/// Who carries the words says who wrote them, not the words.
#[test]
fn an_agent_that_quotes_the_person_is_an_agent() {
    let carried = |attributes: &str, words: &str| {
        format!(
            "Another Claude session sent a message:\n<cross-session-message \
             from=\"uds:/tmp/1.sock\"{attributes}>\n{words}\n</cross-session-message>"
        )
    };
    let quoted = carried(" from-name=\"api\"", &from_person("go"));
    assert_eq!(Opener::of(&quoted, false, &|_| true), Opener::Agent);
    assert_eq!(writer(&quoted).as_deref(), Some("api"));
    let inside = from_agent(&from_person("go"));
    assert_eq!(Opener::of(&inside, false, &|_| true), Opener::Agent);
    // What volee itself writes there has no name.
    assert_eq!(
        Opener::of(&carried("", &from_person("go")), false, &|_| true),
        Opener::Person
    );
    // And it is the person's only when the daemon proves it relayed it:
    // another session can write the same sentence.
    assert_eq!(
        Opener::of(&carried("", &from_person("go")), false, &|_| false),
        Opener::Machine
    );
    assert_eq!(
        Opener::of(&from_person("go"), false, &|_| false),
        Opener::Machine
    );
    let relayed = carried("", &from_agent("go"));
    assert_eq!(Opener::of(&relayed, false, &|_| true), Opener::Agent);
    assert_eq!(writer(&relayed).as_deref(), Some("api"));
    assert_eq!(writer(&from_person("go")), None);
}

#[test]
fn an_answer_or_a_message_on_its_way_ends_the_wait() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let mut agent = Session::agent(AgentState::Idle);
    let letter = |from: Option<&str>, state| Letter {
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
        ..Session::agent(AgentState::Stopped)
    };
    let lapsed = session.marked(gone.clone(), &Kept::default()).1;
    let answer = |text: &str| Decision::Answer {
        answers: BTreeMap::from([("Publish?".to_owned(), text.to_owned())]),
    };
    assert_eq!(
        reply(&lapsed[0].card, &answer("Yes")).unwrap(),
        "You asked: Publish?\nMy answer: Yes"
    );
    assert!(reply(&lapsed[0].card, &answer(" ")).is_err());
    let refused = reply(&lapsed[0].card, &Decision::Deny { message: None }).unwrap();
    assert!(refused.ends_with("Go on without an answer."));
    // Once answered, it is not asked again, unless the answer was lost.
    let mut kept = Kept::default();
    let given = Answered {
        asked: lapsed[0].card.created_at,
        key: "k".to_owned(),
        answers: BTreeMap::from([("Publish?".to_owned(), "Yes".to_owned())]),
        lost: 0,
    };
    kept.answered.insert("s".to_owned(), given);
    let shown = |state| {
        let letter = Letter {
            state,
            why: Some("its session is gone".to_owned()),
            settled_at: Some(7),
            ..Letter::default()
        };
        let of = |key: &str| (key == "k").then(|| letter.clone());
        session.shown(vec![gone.clone()], &kept, &of).1
    };
    assert_eq!(shown(LetterState::Waiting), []);
    assert_eq!(shown(LetterState::Sent), []);
    assert_eq!(shown(LetterState::Arrived), []);
    let again = shown(LetterState::NotArrived);
    assert_eq!(again[0].typed["Publish?"], "Yes");
    let lost = again[0].lost.as_ref().unwrap();
    assert_eq!((lost.why.as_str(), lost.at), ("its session is gone", 7));
}

/// Answered twice is one message, and a lost one is followed by another.
#[test]
fn a_lost_answer_is_sent_again_under_another_key() {
    let store = Store::open_in_memory().unwrap();
    let mut session = Session::default();
    session.prompt(PERSON).asks();
    let gone = UiAgent {
        alive: false,
        ..Session::agent(AgentState::Stopped)
    };
    let card = session.marked(gone, &Kept::default()).1.remove(0).card;
    let mut kept = Kept::default();
    let (key, lost) = attempt(&store, &kept, &card).unwrap();
    assert_eq!((key.as_str(), lost), ("lapsed:s:2", 0));
    let letter = store
        .put_letter(&volee_store::NewLetter {
            key: key.clone(),
            session_id: "s".to_owned(),
            name: "s".to_owned(),
            sender: None,
            text: "Yes".to_owned(),
            nonce: "n".to_owned(),
            at: 1,
        })
        .unwrap();
    let given = Answered {
        asked: card.created_at,
        key: key.clone(),
        answers: BTreeMap::new(),
        lost,
    };
    kept.answered.insert("s".to_owned(), given);
    assert_eq!(attempt(&store, &kept, &card).unwrap(), (key, 0));
    assert!(store.claim_letter(letter.id, "s", 2).unwrap());
    assert!(store.letter_lost(letter.id, "s", "gone", 3).unwrap());
    let (key, lost) = attempt(&store, &kept, &card).unwrap();
    assert_eq!((key.as_str(), lost), ("lapsed:s:2:1", 1));
}

/// After a left arrow, the session that goes on has said nothing yet.
#[test]
fn what_waited_before_shows_until_the_next_session_has_a_turn() {
    let went = |from: &str, into: &str, via: &str| WentOn {
        session_id: from.to_owned(),
        into: into.to_owned(),
        via: via.to_owned(),
        at: 1,
    };
    let mut old = Session::default();
    old.prompt(PERSON).says(WAITS);
    let mut fresh = Session::default();
    fresh.hook("SessionStart", &json!({"source": "resume"}));
    let mut new = Session::default();
    new.prompt("go").says("Published.");
    let read = |session: &str| {
        Arc::new(match session {
            "old" => old.digest.clone(),
            "new" => new.digest.clone(),
            _ => fresh.digest.clone(),
        })
    };
    let waits = |session: &str, rows: &[WentOn]| digest_of(session, rows, &read).waits.is_some();
    assert!(waits("a", &[went("old", "a", "background")]));
    // Twice: every row leads to the last one.
    let twice = [
        went("a", "b", "background"),
        went("old", "b", "background"),
        went("older", "b", "background"),
    ];
    assert!(waits("b", &twice));
    // Linked by the person in its place.
    assert!(waits("a", &[went("old", "a", "linked")]));
    // Another conversation, taken back.
    assert!(!waits("a", &[went("old", "a", "resume")]));
    assert!(!waits("a", &[went("old", "a", "clear")]));
    assert!(!waits("new", &[went("old", "new", "background")]));

    old.asks();
    let asked = Arc::new(old.digest.clone());
    let read = |session: &str| match session {
        "old" => Arc::clone(&asked),
        _ => Arc::default(),
    };
    let digest = digest_of("a", &[went("old", "a", "background")], &read);
    assert!(digest.asked.as_ref().unwrap().cut, "no dialog shows it");
}

/// A hook that outlives its session holds nothing for the person.
#[test]
fn a_question_held_for_a_session_that_ended_is_let_go() {
    let card = |at: i64| DecisionCard {
        asked_by: None,
        id: "c".to_owned(),
        kind: DecisionKind::Question,
        session_id: "s".to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: String::new(),
        tool_input: Value::Null,
        suggestions: Vec::new(),
        questions: Value::Null,
        created_at: at,
        expires_at: 0,
    };
    let view = |alive: bool, error: Option<&str>| {
        let agent = AgentCard {
            session_id: "s".to_owned(),
            name: None,
            background: false,
            handle: None,
            alive,
            pid: None,
            cwd: "/w".into(),
            started_at: None,
            state: AgentState::Stopped,
            waiting_for: None,
            repo: None,
            git: None,
            git_error: None,
            git_silence: None,
            hooks: volee_proto::methods::HookFacts::default(),
            finished_work: false,
            waits_for_person: None,
            asks_above: None,
            interrupted: None,
        };
        AgentsView {
            updated_at: Some(volee_core::time::Timestamp::from_millis(20_000)),
            error: error.map(str::to_owned),
            agents: vec![agent],
        }
    };
    assert!(left_behind(&card(10_000), &view(false, None)));
    assert!(!left_behind(&card(10_000), &view(true, None)));
    assert!(!left_behind(&card(10_000), &view(false, Some("no answer"))));
    // The listing may be older than the session.
    assert!(!left_behind(&card(18_000), &view(false, None)));
    let nobody = AgentsView::default();
    assert!(!left_behind(&card(10_000), &nobody));
}

/// `volee agents` keeps the state Claude Code gives, and says the rest beside it.
#[test]
fn a_card_that_rests_says_what_it_waits_for() {
    let card = |id: &str, state: Value, alive: bool| -> AgentCard {
        serde_json::from_value(json!({
            "session_id": id, "name": null, "background": false, "alive": alive, "pid": null,
            "cwd": "/work", "started_at": null, "state": state, "waiting_for": null, "repo": null,
            "git": null, "hooks": volee_proto::methods::HookFacts::default(),
            "finished_work": false
        }))
        .unwrap()
    };
    let idle = || json!(AgentState::Idle);
    let mut cards = [
        card("words", idle(), true),
        card("works", json!(AgentState::Working), true),
        card("asked", json!(AgentState::Stopped), false),
        card("free", idle(), true),
    ];
    let waits = |id: &str| UiAgent {
        session_id: id.to_owned(),
        waits_for_person: Some(WaitsForPerson {
            since: 4,
            why: "I wait for your go.".to_owned(),
            declared: false,
        }),
        ..UiAgent::default()
    };
    let plain = |id: &str| UiAgent {
        session_id: id.to_owned(),
        ..UiAgent::default()
    };
    let late: Lapsed = serde_json::from_value(json!({"at": 9, "card": {
        "id": "q", "kind": "question", "session_id": "asked", "tool_name": "AskUserQuestion",
        "summary": "Which?", "tool_input": {}, "suggestions": [], "questions": [],
        "created_at": 7, "expires_at": 0
    }}))
    .unwrap();
    assert!(asked_by(&[], std::slice::from_ref(&late)).contains("asked"));
    let snapshot = Snapshot {
        agents: vec![
            waits("words"),
            waits("works"),
            plain("asked"),
            plain("free"),
        ],
        lapsed: vec![late],
        ..Snapshot::default()
    };
    say_on(&mut cards, &snapshot);
    let said = cards.map(|card| card.waits_for_person.map(|w| (w.since, w.why, w.declared)));
    let words = Some((4, "I wait for your go.".to_owned(), false));
    let asked = Some((7, "Which?".to_owned(), true));
    // One that works again is ahead of the snapshot.
    assert_eq!(said, [words, None, asked, None]);
}

/// The daemon was not there to hear it start again.
#[test]
fn a_session_resumed_while_no_daemon_ran_keeps_its_question() {
    let mut session = Session::default();
    session.prompt(PERSON).asks();
    let shown = |session: &Session| {
        let idle = Session::agent(AgentState::Idle);
        session.marked(idle, &Kept::default()).1
    };
    // The person closed the dialog of the process that asked.
    session.started = Some(500);
    assert_eq!(shown(&session).len(), 0);
    session.started = Some(session.seq * 1000 + 1);
    let late = shown(&session);
    assert_eq!(late.len(), 1);
    assert_eq!(late[0].only_there, None, "answered by a message");
}

/// Closed with `esc`, a question does not come back when the session ends.
#[test]
fn a_question_the_person_closed_is_over_once_the_prompt_waits() {
    let mut session = Session::default();
    session.prompt(PERSON).asks();
    let ended = || UiAgent {
        alive: false,
        ..Session::agent(AgentState::Stopped)
    };
    let notified = |session: &mut Session, kind: &str| {
        session.hook("Notification", &json!({"notification_type": kind}));
    };
    // What Claude Code says of the dialog itself closes nothing.
    notified(&mut session, "permission_prompt");
    assert_eq!(session.marked(ended(), &Kept::default()).1.len(), 1);
    notified(&mut session, "idle_prompt");
    session.hook("SessionEnd", &json!({"reason": "other"}));
    assert_eq!(session.marked(ended(), &Kept::default()).1.len(), 0);
}

/// Claude Code no longer lists a session opened by hand that was killed.
#[test]
fn a_killed_session_stays_while_its_question_has_no_answer() {
    use super::unlisted::unlisted;
    use volee_core::harness::SessionKey;
    use volee_core::reconcile::ListedSession;

    let mut session = Session::default();
    session.prompt(PERSON).asks();
    let digest = Arc::new(session.digest.clone());
    let asked = digest.asked.as_ref().unwrap().at;
    let mut end = session;
    end.hook("SessionEnd", &json!({"reason": "prompt_input_exit"}));
    let left = Arc::new(end.digest.clone());
    let listed = [ListedSession {
        name: Some("oak".to_owned()),
        alive: true,
        pid: Some(7),
        ..ListedSession::new(SessionKey::claude("s"), "/w", AgentState::Working)
    }];
    let look = |store: &Mutex<Store>, listed: &[ListedSession], digest: &Arc<Digest>, gone| {
        let read = |_: &str| Some(Arc::clone(digest));
        unlisted(listed, store, &read, &|pid, at| {
            assert_eq!((pid, at), (7, asked));
            gone
        })
    };
    let store = Mutex::new(Store::open_in_memory().unwrap());
    // Never seen listed: nothing says which process it is.
    assert_eq!(look(&store, &[], &digest, true).len(), 0);
    assert_eq!(look(&store, &listed, &digest, true).len(), 0);
    // A listing that forgot it does not end it.
    let there = look(&store, &[], &digest, false);
    assert!(there[0].alive && there[0].pid == Some(7));
    let gone = look(&store, &[], &digest, true);
    assert_eq!(gone[0].name.as_deref(), Some("oak"));
    assert!(!gone[0].alive && gone[0].pid.is_none());
    assert_eq!(gone[0].state, AgentState::Stopped);
    // Another process has its number now, and the daemon started again.
    assert!(!look(&store, &[], &digest, false)[0].alive);

    // Set aside, answered, or closed by the person, it leaves.
    let digest_asked = Arc::clone(&digest);
    let once = |change: &dyn Fn(&Store), digest: &Arc<Digest>| {
        let store = Mutex::new(Store::open_in_memory().unwrap());
        look(&store, &listed, &digest_asked, true);
        change(&store.lock().unwrap());
        look(&store, &[], digest, true).len()
    };
    assert_eq!(once(&|_| {}, &digest), 1);
    let aside = |store: &Store| {
        let mut kept = Kept::default();
        kept.aside.insert("s".to_owned(), asked);
        kept.write(store, asked).unwrap();
    };
    assert_eq!(once(&aside, &digest), 0);
    assert_eq!(once(&|_| {}, &Arc::default()), 0);
    assert_eq!(once(&|_| {}, &left), 0);
}

/// Its reports and its work wait for the person, who is told once.
#[test]
fn an_agent_that_may_go_on_elsewhere_waits_for_the_person_until_it_is_set_aside() {
    let mut session = Session::default();
    session.prompt(PERSON).says("The export is done.");
    let away = |place: Place| UiAgent {
        alive: false,
        place,
        mission: (place == Place::Mission).then(|| "cart".to_owned()),
        ended: Some(volee_proto::ui::Ended::ByThePerson),
        doubt: Some(volee_proto::ui::Doubt {
            session: Some("9e2c2f32-3d14".to_owned()),
            pid: None,
        }),
        ..Session::agent(AgentState::Stopped)
    };
    let shown = |agent: UiAgent, kept: &Kept| session.marked(agent, kept).0;
    for (place, command) in [
        (Place::Lead, "volee link 9e2c2f32 lead"),
        (Place::Mission, "volee link 9e2c2f32 mission cart"),
    ] {
        let wait = shown(away(place), &Kept::default()).unwrap();
        assert!(wait.why.contains(command), "{}", wait.why);
        assert!(!wait.declared);
        let mut kept = Kept::default();
        kept.put_aside("s".to_owned(), wait.since, true);
        assert_eq!(shown(away(place), &kept), None);
    }
    // Claude Code says a minute later that its terminal waits: that is no turn.
    let mut later = Session::default();
    later.prompt(PERSON).says("The export is done.");
    let mut kept = Kept::default();
    let wait = later.marked(away(Place::Lead), &kept).0.unwrap();
    kept.put_aside("s".to_owned(), wait.since, true);
    let idle = json!({ "notification_type": "idle_prompt" });
    later.hook("Notification", &idle);
    assert_eq!(later.marked(away(Place::Lead), &kept).0, None);
    later.prompt(PERSON).says("Published.");
    assert!(later.marked(away(Place::Lead), &kept).0.is_some());
    let kept = Kept::default();
    assert_eq!(
        shown(away(Place::Own), &kept),
        None,
        "volee keeps nothing for it"
    );
    let left = UiAgent {
        left_by: Some("s2".to_owned()),
        ..away(Place::Lead)
    };
    assert_eq!(shown(left, &kept), None);
    let over = UiAgent {
        mission: Some("closed".to_owned()),
        ..away(Place::Worker)
    };
    assert_eq!(shown(over, &kept), None);
    let sure = UiAgent {
        doubt: None,
        ..away(Place::Lead)
    };
    assert_eq!(shown(sure, &kept), None);
    // It asked something in that turn, and the person set that aside: the doubt
    // is something else, and so is the question once the doubt is over.
    let mut asked = Session::default();
    asked.prompt(PERSON).says("Do you want the review now?");
    let rests = || UiAgent {
        place: Place::Lead,
        ..Session::agent(AgentState::Idle)
    };
    let guess = asked.marked(rests(), &Kept::default()).0.unwrap();
    let mut kept = Kept::default();
    kept.put_aside("s".to_owned(), guess.since, false);
    assert_eq!(asked.marked(rests(), &kept).0, None);
    let wait = asked.marked(away(Place::Lead), &kept).0.unwrap();
    assert!(wait.why.contains("volee link"), "{}", wait.why);
    let mut kept = Kept::default();
    kept.put_aside("s".to_owned(), wait.since, true);
    assert_eq!(asked.marked(away(Place::Lead), &kept).0, None);
    assert_eq!(asked.marked(rests(), &kept).0, Some(guess));
}

/// A coordinator told that its mission is not closed says why in its own last words:
/// it is another agent that waits.
#[test]
fn a_refused_close_said_again_is_no_wait_of_who_says_it() {
    use volee_proto::mission::{frozen_line, refusal};
    use volee_proto::prepare::{Phase, Preparation};
    use volee_proto::tune::{Change, Progress, Wanted};

    let blank = |alive: bool, state: AgentState| UiAgent {
        name: Some("api-orders".to_owned()),
        mission: Some("cart".to_owned()),
        alive,
        ..Session::agent(state)
    };
    let needs = |request| blank(true, AgentState::NeedsInput { request });
    let other = InputRequest::Other {
        detail: "something".to_owned(),
    };
    let says = |alive| UiAgent {
        waits_for_person: Some(WaitsForPerson {
            since: 1,
            why: "Which tree?".to_owned(),
            declared: true,
        }),
        ..blank(alive, AgentState::Idle)
    };
    let doubt = |session: Option<&str>| UiAgent {
        place: Place::Worker,
        doubt: Some(volee_proto::ui::Doubt {
            session: session.map(str::to_owned),
            pid: Some(10),
        }),
        ..blank(true, AgentState::Idle)
    };
    let agents = vec![
        UiAgent {
            preparation: Some(Preparation {
                phase: Phase::Asks,
                ..Preparation::default()
            }),
            ..blank(false, AgentState::Idle)
        },
        UiAgent {
            change: Some(Change {
                wanted: Wanted::default(),
                by: None,
                asked_at: 0,
                since: 0,
                progress: Progress::Stopped,
                doubt: Some("no answer".to_owned()),
                gone: false,
            }),
            ..blank(false, AgentState::Launching)
        },
        doubt(Some("0664e71a-1")),
        doubt(None),
        needs(InputRequest::Permission { tool: None }),
        needs(InputRequest::Question),
        needs(InputRequest::Dialog),
        needs(other),
        says(true),
        says(false),
        blank(true, AgentState::Failed),
        blank(true, AgentState::Working),
    ];
    let mut told: Vec<String> = agents
        .into_iter()
        .map(|agent| {
            let snapshot = Snapshot {
                agents: vec![agent],
                ..Snapshot::default()
            };
            let lines = refusal(&snapshot, "cart", true).expect("it holds the mission open");
            assert!(lines[1].starts_with("api-orders "), "{lines:?}");
            lines.join("\n")
        })
        .collect();
    told.push(frozen_line("cart"));
    for text in told {
        for to in [Speaks::ToThePerson, Speaks::ToAnAgent] {
            let found = words::waits_for_the_person(&text, to, Some("jeff"));
            assert!(found.is_none(), "{text}\n{:?}", found.map(|f| f.sentence));
        }
    }
}

/// A guessed wait volee set aside by itself is hidden like any other, and the
/// agent keeps the mark of it while it still seems to wait for that (ADR 0079,
/// 5.13): what the person set aside themselves leaves none.
#[test]
fn a_wait_volee_forgot_by_itself_is_hidden_and_marked() {
    let mut session = Session::default();
    session.prompt(PERSON).says(WAITS);
    let since = session.digest.waits.as_ref().unwrap().at;
    let marked = |session: &Session, kept: &Kept| {
        let mut agents = vec![Session::agent(AgentState::Idle)];
        session.marks(&mut agents, kept, &|_| None);
        (agents[0].waits_for_person.is_some(), agents[0].forgotten)
    };
    let mut kept = Kept::default();
    kept.aside.insert("s".to_owned(), since);
    kept.forgot.insert("s".to_owned(), since);
    assert_eq!(marked(&session, &kept), (false, Some(since)));
    // The person set it aside themselves.
    kept.forgot.clear();
    assert_eq!(marked(&session, &kept), (false, None));
    // It says something else: another wait, shown, and the old mark is gone.
    kept.forgot.insert("s".to_owned(), since);
    session.prompt("and the docs?").says(WAITS);
    assert_eq!(marked(&session, &kept), (true, None));
    // It went on and waits for nothing.
    session.prompt("go on").says("Done, the docs are written.");
    assert_eq!(marked(&session, &kept), (false, None));
}
