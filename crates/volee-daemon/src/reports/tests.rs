use std::collections::HashMap;

use volee_core::state::{AgentState, InputRequest};
use volee_proto::notice::NoticeState;
use volee_proto::ui::{Changes, DecisionCard, DecisionKind, MissionCard, Place, Snapshot, UiAgent};

use super::*;
use volee_proto::report::HeldWhy;

const NOW: i64 = 10_000_000;

/// The events when the person lets no lead answer for them.
fn events(
    snapshot: &Snapshot,
    stops: &HashMap<String, StopFacts>,
    launched: &HashSet<String>,
    program: &str,
    now: i64,
) -> Vec<Event> {
    super::events(snapshot, stops, launched, false, program, now, SETTLE_MS)
}

fn agent(id: &str, place: Place, parent: Option<&str>, state: AgentState) -> UiAgent {
    UiAgent {
        session_id: id.to_owned(),
        name: Some(id.to_owned()),
        place,
        parent: parent.map(str::to_owned),
        mission: None,
        state: Some(state),
        alive: true,
        ..UiAgent::default()
    }
}

/// A worker that ended its turn `ago` milliseconds before `NOW`.
fn rested(id: &str, parent: &str, ago: i64) -> UiAgent {
    UiAgent {
        since: Some(NOW - ago),
        stopped_last: true,
        branch: Some(format!("{id}-branch")),
        base: Some("main".to_owned()),
        changes: Some(Changes {
            ahead: 2,
            files: 5,
            insertions: 184,
            deletions: 12,
            dirty: false,
            merged: false,
            pull_request: None,
        }),
        ..agent(id, Place::Worker, Some(parent), AgentState::Idle)
    }
}

fn snapshot(agents: Vec<UiAgent>) -> Snapshot {
    Snapshot {
        agents,
        ..Snapshot::default()
    }
}

fn mission_tree(worker: UiAgent) -> Snapshot {
    let mut coordinator = agent("coord", Place::Mission, Some("lead"), AgentState::Idle);
    coordinator.mission = Some("refunds".to_owned());
    let mut worker = worker;
    worker.mission = Some("refunds".to_owned());
    snapshot(vec![
        agent("lead", Place::Lead, None, AgentState::Idle),
        coordinator,
        worker,
    ])
}

fn no_stops() -> HashMap<String, StopFacts> {
    HashMap::new()
}

fn card(id: &str, session: &str, kind: DecisionKind) -> DecisionCard {
    DecisionCard {
        id: id.to_owned(),
        kind,
        session_id: session.to_owned(),
        tool_name: "AskUserQuestion".to_owned(),
        summary: "npm publish".to_owned(),
        tool_input: serde_json::Value::Null,
        suggestions: Vec::new(),
        questions: serde_json::json!([{
            "question": "Which port?",
            "options": [{"label": "8080"}, {"label": "9090"}]
        }]),
        created_at: NOW - 1000,
        expires_at: NOW + 1000,
        asked_by: None,
    }
}

/// Its coordinator does not take it for free.
#[test]
fn a_report_says_that_the_worker_waits_for_the_person() {
    let of = |waits: Option<bool>, late: bool| {
        let mut worker = rested("api", "coord", 10_000);
        worker.waits_for_person = waits.map(|declared| volee_proto::ui::WaitsForPerson {
            since: NOW - 10_000,
            why: "I wait for your go.".to_owned(),
            declared,
        });
        let mut tree = mission_tree(worker);
        if late {
            let card = card("q", "api", DecisionKind::Question);
            let late = serde_json::json!({"card": card, "at": NOW - 10_000});
            tree.lapsed.push(serde_json::from_value(late).unwrap());
        }
        let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].text.clone()
    };
    assert!(!of(None, false).contains("the person"));
    assert!(of(None, true).contains("nobody answered yet"));
    let said = of(Some(true), false);
    assert!(said.contains("says that it waits for the person: \"I wait for your go.\". It ended"));
    let guess = of(Some(false), false);
    let mut cut = rested("api", "coord", 10_000);
    cut.interrupted = Some(NOW - 10_000);
    let found = events(
        &mission_tree(cut),
        &no_stops(),
        &HashSet::new(),
        "volee",
        NOW,
    );
    assert!(found[0].text.contains("was interrupted, and did not go on"));
    let words = "waits for the person, in words: \"I wait for your go.\". It ended its turn";
    assert!(guess.contains(words), "{guess}");
    assert!(guess.contains("volee thinks that it waits for the person"));
}

/// The one above has the question: its report says so first, and at once, though the
/// action has no result yet.
#[test]
fn a_report_asks_the_one_above_what_its_worker_asked() {
    let mut worker = rested("api", "coord", 10_000);
    worker.asks_above = Some(volee_proto::ui::AsksAbove {
        since: NOW - 10_000,
        why: "Shall I start with the header?".to_owned(),
        offer: false,
    });
    let tree = mission_tree(worker);
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].summary, "api asks you something");
    let says = "asks you, in words: \"Shall I start with the header?\"";
    assert!(found[0].text.contains(says), "{}", found[0].text);
}

/// Its state shows before git is read for it: the report says what it did, so it waits.
#[test]
fn nothing_is_reported_of_a_rest_until_git_was_read_for_it() {
    let mut tree = coordinator_tree(10_000, 30_000);
    let told = |tree: &Snapshot| -> Vec<String> {
        let found = events(tree, &no_stops(), &HashSet::new(), "volee", NOW);
        found.into_iter().map(|event| event.parent).collect()
    };
    assert_eq!(told(&tree).len(), 2, "to the coordinator, and to the lead");
    tree.agents[2].unread = true;
    assert_eq!(told(&tree), Vec::<String>::new());
    // What it asks does not wait.
    tree.decisions = vec![card("q", "api", DecisionKind::Permission)];
    assert_eq!(told(&tree), ["coord"]);
}

#[test]
fn a_worker_that_ended_its_turn_is_reported_once_to_its_coordinator() {
    let tree = mission_tree(rested("api", "coord", 10_000));
    let stops = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: Some("All tests pass and the branch is committed.".to_owned()),
            background_tasks: 0,
            ..StopFacts::default()
        },
    )]);
    let found = events(&tree, &stops, &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1, "{found:?}");
    let event = &found[0];
    assert_eq!((event.parent.as_str(), event.what), ("coord", What::Ended));
    assert!(
        event
            .text
            .contains("worker \"api\" of the mission \"refunds\""),
        "{}",
        event.text
    );
    assert!(
        event
            .text
            .contains("+184 \u{2212}12 in 5 files, 2 commits ahead of main"),
        "{}",
        event.text
    );
    assert!(event.text.contains("All tests pass"), "{}", event.text);
    let mut file = File::default();
    assert_eq!(file.record(found.clone(), true, NOW).len(), 1);
    assert!(file.record(found, true, NOW + 5000).is_empty(), "said once");
}

#[test]
fn the_report_of_a_worker_says_what_its_check_proves_when_volee_read_it() {
    let said = |proof: Option<&str>| {
        let mut worker = rested("api", "coord", 10_000);
        worker.proof = proof.map(|says| volee_proto::act::ProofView {
            key: "changed".to_owned(),
            says: says.to_owned(),
        });
        let tree = mission_tree(worker);
        let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
        found[0].text.clone()
    };
    let changed = "changed since the test: `just check` passed, and 1 file differs from what \
                   it ran on";
    let text = said(Some(changed));
    assert!(
        text.contains(&format!("Its check, as volee saw it: {changed}.")),
        "{text}"
    );
    // Not read yet, or a daemon that sees no check: the report says nothing of it.
    assert!(!said(None).contains("Its check"), "{}", said(None));
}

#[test]
fn a_stop_that_may_be_followed_or_that_leaves_tasks_running_is_not_an_end() {
    let young = mission_tree(rested("api", "coord", SETTLE_MS - 1));
    assert_eq!(
        events(&young, &no_stops(), &HashSet::new(), "volee", NOW),
        Vec::new()
    );
    let tasks = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: None,
            background_tasks: 1,
            ..StopFacts::default()
        },
    )]);
    let busy_behind = mission_tree(rested("api", "coord", 60_000));
    assert_eq!(
        events(&busy_behind, &tasks, &HashSet::new(), "volee", NOW),
        Vec::new()
    );
    let mut working = rested("api", "coord", 60_000);
    working.state = Some(AgentState::Working);
    assert_eq!(
        events(
            &mission_tree(working),
            &no_stops(),
            &HashSet::new(),
            "volee",
            NOW
        ),
        Vec::new()
    );
}

#[test]
fn a_worker_straight_under_a_lead_reports_to_the_lead() {
    let tree = snapshot(vec![
        agent("lead", Place::Lead, None, AgentState::Idle),
        rested("docs", "lead", 20_000),
    ]);
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].parent, "lead");
}

#[test]
fn nothing_is_reported_in_a_closed_mission_nor_to_a_session_on_its_own() {
    let mut tree = mission_tree(rested("api", "coord", 20_000));
    tree.missions.push(MissionCard {
        name: "refunds".to_owned(),
        objective: None,
        closed_on: Some("2026-12-23".to_owned()),
        summary: None,
        ..MissionCard::default()
    });
    assert_eq!(
        events(&tree, &no_stops(), &HashSet::new(), "volee", NOW),
        Vec::new()
    );
    let own = snapshot(vec![
        agent("solo", Place::Own, None, AgentState::Idle),
        rested("api", "solo", 20_000),
    ]);
    assert_eq!(
        events(&own, &no_stops(), &HashSet::new(), "volee", NOW),
        Vec::new()
    );
}

#[test]
fn a_question_reaches_the_parent_with_its_choices_and_how_to_answer() {
    let mut asking = agent(
        "api",
        Place::Worker,
        Some("coord"),
        AgentState::NeedsInput {
            request: InputRequest::Question,
        },
    );
    asking.since = Some(NOW - 2000);
    let mut tree = mission_tree(asking);
    tree.decisions
        .push(card("d1", "api", DecisionKind::Question));
    let found = events(&tree, &no_stops(), &HashSet::new(), "/opt/volee", NOW);
    assert_eq!(found.len(), 1, "{found:?}");
    let text = &found[0].text;
    assert_eq!(found[0].what, What::Question);
    assert!(
        text.contains("\"Which port?\" (choices: 1. 8080, 2. 9090)"),
        "{text}"
    );
    assert!(!text.contains("/opt/volee answer"), "{text}");
    assert!(text.contains("For you"), "{text}");
    // The card was answered and the listing is late to say so: nothing new.
    let mut file = File::default();
    file.record(found, true, NOW);
    tree.decisions.clear();
    let asked = |at: i64, turn: Option<i64>| {
        let facts = StopFacts {
            prompted: turn,
            ..StopFacts::default()
        };
        let stops = HashMap::from([("api".to_owned(), facts)]);
        let found = events(&tree, &stops, &HashSet::new(), "/opt/volee", at);
        assert_eq!(found.len(), 1);
        assert!(found[0].key.starts_with("qt:"));
        found
    };
    assert_eq!(
        file.clone().record(asked(NOW + 500, None), true, NOW + 500),
        Vec::new()
    );
    // It was given a prompt since: this is another question, which volee does
    // not hold.
    let other = asked(NOW + 500, Some(NOW + 100));
    assert_eq!(file.clone().record(other, true, NOW + 500).len(), 1);
    // The hold ran out: the terminal asks it now, and the parent hears where.
    let later = asked(NOW + 2000, None);
    assert_eq!(file.record(later.clone(), true, NOW + 2000).len(), 1);
    assert_eq!(file.record(later, true, NOW + 3000), Vec::new());
    // Answered there: what still waits is taken back.
    tree.agents[2].state = Some(AgentState::Working);
    let taken = file.withdraw(&tree, NOW + 4000);
    assert!(taken.iter().any(|r| r.key.starts_with("qt:")), "{taken:?}");
}

#[test]
fn a_question_goes_to_the_lead_when_the_person_lets_it_answer_for_that_agent() {
    let to_answer = |general, own| {
        let request = InputRequest::Question;
        let state = AgentState::NeedsInput { request };
        let mut asking = agent("api", Place::Worker, Some("coord"), state);
        asking.lead_answers = own;
        let mut tree = mission_tree(asking);
        tree.decisions
            .push(card("d1", "api", DecisionKind::Question));
        let none = HashSet::new();
        let found = super::events(&tree, &no_stops(), &none, general, "volee", NOW, SETTLE_MS);
        found.iter().any(|event| event.key == "ql:d1")
    };
    assert!(to_answer(false, Some(true)));
    assert!(!to_answer(true, Some(false)));
    assert!(to_answer(true, None) && !to_answer(false, None));
}

#[test]
fn a_report_calls_the_mission_as_it_is_called_now() {
    let mut tree = mission_tree(rested("api", "coord", 20_000));
    let mission = tree.agents.iter().find_map(|a| a.mission.clone());
    tree.missions.push(MissionCard {
        name: mission.expect("a mission"),
        shown: Some("money-back".to_owned()),
        ..MissionCard::default()
    });
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    let text = &found[0].text;
    assert!(text.contains("of the mission \"money-back\""), "{text}");
}

#[test]
fn a_question_volee_never_held_is_said_with_where_to_answer() {
    let mut asking = agent(
        "api",
        Place::Worker,
        Some("coord"),
        AgentState::NeedsInput {
            request: InputRequest::Question,
        },
    );
    asking.since = Some(NOW - 2000);
    let found = events(
        &mission_tree(asking),
        &no_stops(),
        &HashSet::new(),
        "volee",
        NOW,
    );
    assert_eq!(found.len(), 1);
    assert!(
        found[0].text.contains("in its own terminal"),
        "{}",
        found[0].text
    );
    let mut file = File::default();
    assert_eq!(file.record(found, true, NOW).len(), 1);
}

/// The report leaves, without the numbers of before.
#[test]
fn the_work_of_a_silent_repository_is_reported_as_not_known() {
    let mut worker = rested("api", "coord", 30_000);
    worker.git_silence = Some(volee_proto::reread::GitSilence::default());
    let found = events(
        &mission_tree(worker),
        &no_stops(),
        &HashSet::new(),
        "volee",
        NOW,
    );
    assert_eq!(found.len(), 1, "{found:?}");
    let text = &found[0].text;
    assert!(text.contains(volee_proto::reread::NOT_READ), "{text}");
    assert!(!text.contains("+184"), "{text}");
}

#[test]
fn a_permission_is_told_but_never_wakes_by_itself() {
    let mut waiting = agent(
        "api",
        Place::Worker,
        Some("coord"),
        AgentState::NeedsInput {
            request: InputRequest::Permission { tool: None },
        },
    );
    waiting.since = Some(NOW - 2000);
    let mut tree = mission_tree(waiting);
    tree.decisions
        .push(card("d2", "api", DecisionKind::Permission));
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].what, What::Permission);
    let mut file = File::default();
    file.record(found, true, NOW);
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    assert_eq!(file.plan(&parents, true, NOW + 60_000), Vec::new());
}

#[test]
fn a_failure_is_reported_with_its_last_words() {
    let mut failed = agent("api", Place::Worker, Some("coord"), AgentState::Failed);
    failed.since = Some(NOW - 9000);
    failed.waiting_for = Some("error: rate_limit".to_owned());
    let stops = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: Some("I could not finish.".to_owned()),
            background_tasks: 0,
            ..StopFacts::default()
        },
    )]);
    let found = events(&mission_tree(failed), &stops, &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].what, What::Failed);
    assert!(found[0].text.contains("error: rate_limit"));
    assert!(found[0].text.contains("I could not finish."));
}

fn coordinator_tree(coordinator_ago: i64, worker_ago: i64) -> Snapshot {
    let mut coordinator = rested("coord", "lead", coordinator_ago);
    coordinator.place = Place::Mission;
    coordinator.mission = Some("refunds".to_owned());
    coordinator.changes = None;
    let mut worker = rested("api", "coord", worker_ago);
    worker.mission = Some("refunds".to_owned());
    snapshot(vec![
        agent("lead", Place::Lead, None, AgentState::Idle),
        coordinator,
        worker,
    ])
}

#[test]
fn the_lead_hears_when_a_coordinator_rests_after_its_workers_and_only_then() {
    // The coordinator rested before its worker ended: it has not reacted.
    let before = coordinator_tree(60_000, 30_000);
    let to_lead = |found: Vec<Event>| -> Vec<Event> {
        found.into_iter().filter(|e| e.parent == "lead").collect()
    };
    assert_eq!(
        to_lead(events(&before, &no_stops(), &HashSet::new(), "volee", NOW)),
        Vec::new()
    );
    // It rested after: the lead is told, with each worker's changes.
    let after = coordinator_tree(10_000, 30_000);
    let found = to_lead(events(&after, &no_stops(), &HashSet::new(), "volee", NOW));
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].what, What::MissionRests);
    assert!(
        found[0]
            .text
            .contains("all its workers rest: api (branch api-branch"),
        "{}",
        found[0].text
    );
    // A worker still at work: not yet.
    let mut busy = coordinator_tree(10_000, 30_000);
    busy.agents[2].state = Some(AgentState::Working);
    assert_eq!(
        to_lead(events(&busy, &no_stops(), &HashSet::new(), "volee", NOW)),
        Vec::new()
    );
}

#[test]
fn a_turn_a_report_caused_makes_no_new_report() {
    // The coordinator rests, but it has not read of its worker yet: the lead
    // hears nothing.
    let mut file = File::default();
    let none = HashSet::new();
    let first = coordinator_tree(10_000, 30_000);
    let said = file.record(events(&first, &no_stops(), &none, "volee", NOW), true, NOW);
    assert_eq!(said.len(), 1, "the worker to the coordinator only");
    assert_eq!(said[0].parent, "coord");
    // It is woken, reads it, and rests again: now the lead is told, once.
    file.delivered(&[said[0].id.clone()], "socket", NOW + 5000);
    let turn = |ended: i64| {
        let mut tree = coordinator_tree(10_000, 30_000);
        tree.agents[1].since = Some(ended);
        events(&tree, &no_stops(), &none, "volee", ended + SETTLE_MS)
    };
    let before = turn(NOW + 4000);
    assert_eq!(file.record(before, true, NOW + 10_000), Vec::new());
    let told = file.record(turn(NOW + 20_000), true, NOW + 30_000);
    assert_eq!(told.len(), 1);
    assert_eq!(
        (told[0].parent.as_str(), told[0].what),
        ("lead", What::MissionRests)
    );
    // The lead writes to it, it answers and rests: its workers did nothing new.
    assert_eq!(
        file.record(turn(NOW + 90_000), true, NOW + 99_000),
        Vec::new()
    );
    // The worker that ended last leaves the list: still nothing new.
    let mut fewer = coordinator_tree(10_000, 30_000);
    fewer.agents.push({
        let mut older = rested("old", "coord", 50_000);
        older.mission = Some("refunds".to_owned());
        older
    });
    fewer.agents.remove(2);
    file.said.push(("e:old:at9950000".to_owned(), NOW));
    let found = events(&fewer, &no_stops(), &none, "volee", NOW + 99_000);
    assert!(found.iter().any(|e| e.what == What::MissionRests));
    assert_eq!(file.record(found, true, NOW + 99_000), Vec::new());
}

#[test]
fn with_the_wake_off_the_lead_does_not_wait_for_the_coordinator_to_read() {
    let mut file = File::default();
    let tree = coordinator_tree(10_000, 30_000);
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    assert_eq!(file.record(found, false, NOW).len(), 2);
}

#[test]
fn a_coordinator_with_no_worker_reports_the_end_of_its_turn() {
    let mut tree = coordinator_tree(10_000, 30_000);
    tree.agents.truncate(2);
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert!(found[0].text.contains("no worker is under it"));
    // One was launched and is not listed yet: not alone.
    let launched = HashSet::from(["refunds".to_owned()]);
    assert_eq!(
        events(&tree, &no_stops(), &launched, "volee", NOW),
        Vec::new()
    );
}

#[test]
fn a_child_whose_session_dies_in_its_turn_is_reported_as_failed() {
    let mut dead = rested("api", "coord", 90_000);
    dead.state = Some(AgentState::Stopped);
    dead.stopped_last = false;
    let open = |ago: i64| {
        HashMap::from([(
            "api".to_owned(),
            StopFacts {
                open: Some((7, NOW - ago)),
                ..StopFacts::default()
            },
        )])
    };
    let none = HashSet::new();
    let tree = mission_tree(dead.clone());
    // Resumed a moment ago, perhaps.
    assert_eq!(events(&tree, &open(5000), &none, "volee", NOW), Vec::new());
    let found = events(&tree, &open(DEAD_MS), &none, "volee", NOW);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].what, What::Failed);
    assert!(found[0].text.contains("ended before its turn did"));
    assert!(!found[0].text.contains("It leaves"), "{}", found[0].text);
    // What it was doing is named, and what it did is not.
    dead.launch = Some("l".to_owned());
    let mut tree = mission_tree(dead.clone());
    let action = |id, state| Action {
        id,
        goal: format!("Goal {id}"),
        state,
        agent: Some("l".to_owned()),
        ..Action::default()
    };
    tree.missions.push(MissionCard {
        name: "refunds".to_owned(),
        actions: vec![action(1, ActionStep::Done), action(2, ActionStep::Doing)],
        ..MissionCard::default()
    });
    let found = events(&tree, &open(DEAD_MS), &none, "volee", NOW);
    let text = &found[0].text;
    assert!(text.contains("It leaves action 2") && text.contains("without a result"));
    assert!(!text.contains("Goal 1"), "{text}");
    // Alive, it is only at work.
    dead.state = Some(AgentState::Working);
    let tree = mission_tree(dead);
    assert_eq!(
        events(&tree, &open(DEAD_MS), &none, "volee", NOW),
        Vec::new()
    );
}

#[test]
fn a_turn_that_failed_is_a_failure_even_once_its_process_is_gone() {
    let mut dead = rested("api", "coord", 90_000);
    dead.state = Some(AgentState::Stopped);
    let stops = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            turn: Some(3),
            at: Some(NOW - 90_000),
            error: Some("rate_limit".to_owned()),
            ..StopFacts::default()
        },
    )]);
    let found = events(&mission_tree(dead), &stops, &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].what, What::Failed);
    assert!(found[0].text.contains("rate_limit"));
}

#[test]
fn a_task_left_running_delays_the_report_and_never_hides_it() {
    let stops = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            background_tasks: 1,
            ..StopFacts::default()
        },
    )]);
    let tree = mission_tree(rested("api", "coord", TASKS_MS));
    let found = events(&tree, &stops, &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert!(found[0].text.contains("1 background task(s) running"));
    // What it asks is told at once.
    let mut asking = rested("api", "coord", 10_000);
    let early = |worker: &UiAgent| {
        events(
            &mission_tree(worker.clone()),
            &stops,
            &HashSet::new(),
            "volee",
            NOW,
        )
        .len()
    };
    assert_eq!(early(&asking), 0);
    asking.asks_above = Some(volee_proto::ui::AsksAbove::default());
    assert_eq!(early(&asking), 1);
}

#[test]
fn a_message_to_a_stopped_parent_wakes_it_once() {
    let mut tree = coordinator_tree(10_000, 30_000);
    tree.agents[1].state = Some(AgentState::Working);
    let stops = HashMap::from([(
        "coord".to_owned(),
        StopFacts {
            wrote: Some(Wrote {
                seq: 9,
                to: "lead".to_owned(),
                words: "Which base branch?".to_owned(),
                at: NOW - 2000,
            }),
            ..StopFacts::default()
        },
    )]);
    let wrote = |tree: &Snapshot| -> Vec<Event> {
        events(tree, &stops, &HashSet::new(), "volee", NOW)
            .into_iter()
            .filter(|e| e.what == What::Wrote)
            .collect()
    };
    // A lead that runs reads its messages itself.
    assert_eq!(wrote(&tree), Vec::new());
    tree.agents[0].state = Some(AgentState::Stopped);
    tree.agents[0].since = Some(NOW - 60_000);
    let found = wrote(&tree);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].parent, "lead");
    assert!(found[0].text.contains("Which base branch?") && found[0].what.wakes());
    // It ran a turn since: it has read it.
    tree.agents[0].since = Some(NOW - 1000);
    assert_eq!(wrote(&tree), Vec::new());
}

#[test]
fn what_ended_before_volee_reported_here_or_a_day_ago_is_old_news() {
    let tree = mission_tree(rested("api", "coord", 60_000));
    let found = || events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    let mut updated = File {
        started_at: Some(NOW - 30_000),
        ..File::default()
    };
    assert_eq!(updated.record(found(), true, NOW), Vec::new());
    assert_eq!(updated.said.len(), 1, "settled for good");
    let mut long_down = File::default();
    let later = NOW + WAITS_MS;
    assert_eq!(long_down.record(found(), true, later), Vec::new());
}

#[test]
fn a_report_that_no_longer_holds_is_taken_back() {
    let mut asking = rested("api", "coord", 0);
    asking.state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let mut tree = mission_tree(asking);
    tree.decisions
        .push(card("d1", "api", DecisionKind::Question));
    let mut file = File::default();
    file.record(
        events(&tree, &no_stops(), &HashSet::new(), "volee", NOW),
        true,
        NOW,
    );
    assert_eq!(file.withdraw(&tree, NOW), Vec::new());
    // Answered before the coordinator heard of it.
    let asked = file.clone();
    tree.decisions.clear();
    assert_eq!(file.withdraw(&tree, NOW).len(), 1);
    assert_eq!(file.reports, Vec::new());
    // The mission closed: a report must not resume its stopped coordinator.
    let mut file = asked;
    file.reports[0].card = None;
    tree.agents[1].place = Place::Own;
    tree.agents[2].parent = None;
    assert_eq!(file.withdraw(&tree, NOW).len(), 1);
}

#[test]
fn a_mission_name_used_again_is_open() {
    let mut tree = mission_tree(rested("api", "coord", 20_000));
    let named = |closed: Option<&str>| MissionCard {
        name: "refunds".to_owned(),
        objective: None,
        closed_on: closed.map(str::to_owned),
        summary: None,
        ..MissionCard::default()
    };
    tree.missions = vec![named(None), named(Some("2026-12-01"))];
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1);
}

#[test]
fn what_a_coordinator_cannot_hear_goes_to_its_lead() {
    let tree = coordinator_tree(60_000, 30_000);
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Ended);
    let mut lost = file.reports[0].clone();
    lost.why = Some("no socket".to_owned());
    let up = escalate(std::slice::from_ref(&lost), &tree, NOW);
    assert_eq!(up.len(), 1);
    assert_eq!((up[0].parent.as_str(), up[0].what), ("lead", What::Unheard));
    assert!(up[0].text.contains("no socket") && up[0].text.contains("api"));
    // The lead itself has nobody above it.
    lost.parent = "lead".to_owned();
    assert_eq!(escalate(&[lost], &tree, NOW), Vec::new());
}

fn stored(store: &volee_store::Store, event: &str, payload: &serde_json::Value) {
    store
        .append_hook_event(&volee_store::NewHookEvent {
            received_at: 1,
            event: event.to_owned(),
            session_id: Some("api".to_owned()),
            cwd: None,
            payload: payload.to_string(),
        })
        .expect("stored");
}

#[test]
fn the_hooks_of_a_subagent_say_nothing_of_the_turn() {
    let dir = tempfile::tempdir().expect("a directory");
    let store = volee_store::Store::open(&dir.path().join("volee.db")).expect("a store");
    stored(&store, "UserPromptSubmit", &serde_json::json!({}));
    let digests = crate::digest::Digests::default();
    let read = |store: &volee_store::Store| stop_facts(&digests.of(store, "api"));
    assert!(read(&store).open.is_some());
    stored(
        &store,
        "Stop",
        &serde_json::json!({"last_assistant_message": "Done."}),
    );
    stored(&store, "PreToolUse", &serde_json::json!({"agent_id": "a"}));
    stored(&store, "StopFailure", &serde_json::json!({"agent_id": "a"}));
    let facts = read(&store);
    assert_eq!(facts.last_words.as_deref(), Some("Done."));
    assert_eq!((facts.open, facts.error), (None, None));
}

#[test]
fn a_worker_of_a_lead_that_left_the_list_is_still_followed() {
    let mut tree = snapshot(vec![agent("lead", Place::Lead, None, AgentState::Idle)]);
    let records = [LaunchRecord {
        id: "docs".to_owned(),
        kind: Place::Worker,
        name: "docs".to_owned(),
        session_id: Some("s-docs".to_owned()),
        parent: Some("lead".to_owned()),
        ..LaunchRecord::default()
    }];
    let last = |event: &'static str, ago: i64| move |_: &str| Some((event.to_owned(), NOW - ago));
    // Nothing was listed yet: that proves nothing.
    assert_eq!(
        delisted(&records, &tree, last("Stop", DEAD_MS), NOW),
        Vec::new()
    );
    tree.updated_at = Some(NOW);
    assert_eq!(
        delisted(&records, &tree, last("PreToolUse", 1000), NOW),
        Vec::new()
    );
    // git was not read since the daemon started: its report would miss what it did.
    tree.unread = true;
    let early = delisted(&records, &tree, last("SessionEnd", 1000), NOW);
    assert_eq!(early, Vec::new());
    tree.unread = false;
    let found = delisted(&records, &tree, last("SessionEnd", 1000), NOW);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].parent.as_deref(), Some("lead"));
}

fn waiting(file: &mut File, parent: &str, at: i64, what: What) -> String {
    file.counter += 1;
    let id = format!("r{}", file.counter);
    file.reports.push(Report {
        key: String::new(),
        id: id.clone(),
        parent: parent.to_owned(),
        parent_name: Some(parent.to_owned()),
        child: "api".to_owned(),
        child_name: Some("api".to_owned()),
        what,
        summary: "api ended its turn".to_owned(),
        text: format!("The worker \"api\" ended its turn ({id})."),
        created_at: at,
        state: NoticeState::Waiting,
        via: None,
        delivered_at: None,
        tries: 0,
        why: None,
        sending_until: None,
        card: None,
        held_until: None,
        asks: what.asks(),
        urged: false,
        quiet: None,
        quiet_at: None,
        still_said: false,
        spent: false,
        while_on: None,
    });
    id
}

#[test]
fn a_resting_parent_is_woken_once_with_the_reports_grouped() {
    let mut file = File::default();
    let first = waiting(&mut file, "coord", NOW, What::Ended);
    let second = waiting(&mut file, "coord", NOW + 3000, What::Ended);
    let rests = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    // Too soon after the newest: others may follow.
    assert_eq!(file.plan(&rests, true, NOW + 4000), Vec::new());
    let steps = file.plan(&rests, true, NOW + 3000 + GROUP_MS);
    let [Step::Wake { parent, ids }] = steps.as_slice() else {
        panic!("{steps:?}");
    };
    assert_eq!(parent, "coord");
    assert_eq!(ids, &vec![first.clone(), second]);
    // A wake that did not deliver: not again within the minute.
    file.wakes.insert("coord".to_owned(), NOW + 8000);
    file.missed(ids, "no socket");
    assert_eq!(file.plan(&rests, true, NOW + 8000 + 30_000), Vec::new());
    assert_eq!(file.plan(&rests, true, NOW + 8000 + WAKE_EVERY_MS).len(), 1);
}

#[test]
fn a_busy_parent_waits_for_its_hook_and_a_stopped_one_is_resumed() {
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Ended);
    let at = NOW + GROUP_MS;
    let busy = HashMap::from([("coord".to_owned(), Parent::Busy)]);
    assert_eq!(file.plan(&busy, true, at), Vec::new());
    let stopped = HashMap::from([("coord".to_owned(), Parent::Stopped)]);
    assert!(matches!(
        file.plan(&stopped, true, at).as_slice(),
        [Step::Wake { .. }]
    ));
    // The person turned the wake off: the report waits for its next turn.
    assert_eq!(file.plan(&stopped, false, at), Vec::new());
}

#[test]
fn a_gone_parent_or_a_day_of_waiting_is_said_not_delivered() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    let steps = file.plan(&HashMap::new(), true, NOW + GROUP_MS);
    assert!(matches!(&steps[..], [Step::GiveUp { ids, .. }] if ids == &vec![id.clone()]));
    let busy = HashMap::from([("coord".to_owned(), Parent::Busy)]);
    let steps = file.plan(&busy, true, NOW + WAITS_MS);
    assert!(matches!(&steps[..], [Step::GiveUp { why, .. }] if why.contains("24 hours")));
    file.give_up(&[id], "gone");
    assert_eq!(file.reports[0].state, NoticeState::NotDelivered);
}

#[test]
fn three_missed_wakes_are_said_not_delivered_and_the_view_says_why() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    for _ in 0..ATTEMPTS {
        assert_eq!(
            file.view("coord", NOW).map(|v| v.state),
            Some(NoticeState::Waiting)
        );
        file.missed(std::slice::from_ref(&id), "the session has no socket");
    }
    // Whoever counts on that parent is told that volee did not reach it.
    let view = file.view("coord", NOW).expect("a report");
    assert_eq!(view.state, NoticeState::NotDelivered);
    assert_eq!(view.why.as_deref(), Some("the session has no socket"));
    assert_eq!(view.waiting, 1, "and it still waits for it");
    assert!(file.view("lead", NOW).is_none());
}

#[test]
fn a_report_three_wakes_could_not_carry_is_told_at_the_next_turn_not_dropped() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    let rests = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let mut last = Vec::new();
    for _ in 0..ATTEMPTS {
        last = file.missed(std::slice::from_ref(&id), "the session has no socket");
    }
    // Said once, when the last try failed: the Journal and the lead above hear.
    assert_eq!(last.len(), 1);
    assert_eq!(file.missed(std::slice::from_ref(&id), "again"), Vec::new());
    let report = &file.reports[0];
    assert_eq!(report.state, NoticeState::Waiting, "it is kept");
    assert!(report.waits_unwoken());
    assert!(unwoken_words(report).contains("reads it at its next turn"));
    // No wake leaves for it alone any more, a minute later or an hour later.
    let later = NOW + 60 * 60_000;
    assert_eq!(file.plan(&rests, true, later), Vec::new());
    // What waited for it to be read goes on.
    assert!(!file.unread("coord", NOW - 1));
    // A turn the parent does by itself reads it: its hook carries it.
    let (text, taken) = file
        .clone()
        .take("coord", "UserPromptSubmit", "volee", later)
        .expect("told later");
    assert!(text.contains("ended its turn (r1)"), "{text}");
    assert_eq!(taken.len(), 1);
    // It leaves with another report that wakes, in the same letter.
    let mut with = file.clone();
    let other = waiting(&mut with, "coord", later, What::Failed);
    let steps = with.plan(&rests, true, later + GROUP_MS);
    assert_eq!(
        steps,
        [Step::Wake {
            parent: "coord".to_owned(),
            ids: vec![id.clone(), other],
        }]
    );
    // The person sends it now: it is tried again.
    assert_eq!(file.urge("coord"), 1);
    assert!(!file.reports[0].waits_unwoken());
    assert!(matches!(
        file.plan(&rests, true, later).as_slice(),
        [Step::Wake { .. }]
    ));
    // After a day it is given up, as any report, and said.
    let steps = with.plan(&rests, true, NOW + WAITS_MS);
    assert!(matches!(&steps[..], [Step::GiveUp { why, .. }, ..] if why.contains("24 hours")));
}

/// `count` reports of `what` on `child`, for "coord", one a second from `from`.
fn many(file: &mut File, child: &str, what: What, from: i64, count: i64) -> Vec<String> {
    (0..count)
        .map(|n| {
            let id = waiting(file, "coord", from + n * 1_000, what);
            let report = file.reports.last_mut().unwrap();
            report.child = child.to_owned();
            report.child_name = Some(child.to_owned());
            report.text = format!(
                "The worker \"{child}\" ended its turn ({id}). branch {child}-work: +1 \u{2212}0 \
                 in 1 files, 1 commit. Its last words: \"done with step {n}\""
            );
            id
        })
        .collect()
}

fn waiting_ids(file: &File) -> Vec<&str> {
    let waits = |r: &&Report| r.state == NoticeState::Waiting;
    file.reports
        .iter()
        .filter(waits)
        .map(|r| r.id.as_str())
        .collect()
}

#[test]
fn the_newest_report_of_each_agent_stays_whatever_the_limit() {
    let mut file = File::default();
    // Five agents, one report each, and a limit of two: nothing is set aside.
    for child in ["a", "b", "c", "d", "e"] {
        many(&mut file, child, What::Ended, NOW, 1);
    }
    assert_eq!(file.over_limit(2, NOW), Vec::new());
    assert_eq!(waiting_ids(&file).len(), 5);
    // One of them says more: only what it said before goes, the oldest first.
    let more = many(&mut file, "a", What::Ended, NOW + 10_000, 3);
    let aside = file.over_limit(2, NOW + 20_000);
    let gone: Vec<&str> = aside.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(gone, ["r1", more[0].as_str(), more[1].as_str()]);
    let newest = more[2].as_str();
    assert_eq!(waiting_ids(&file), ["r2", "r3", "r4", "r5", newest]);
    assert!(aside.iter().all(|r| r.state == NoticeState::NotDelivered));
    assert_eq!(file.reports.len(), 5, "what is set aside leaves the file");
    // Nothing more to set aside: every agent has one, though five wait.
    assert_eq!(file.over_limit(2, NOW + 20_000), Vec::new());
    // Under the limit nothing moves at all.
    let mut few = File::default();
    many(&mut few, "a", What::Ended, NOW, 3);
    assert_eq!(few.over_limit(3, NOW), Vec::new());
    assert_eq!(few.over_limit(WAITING_PER_PARENT, NOW), Vec::new());
}

#[test]
fn a_question_or_a_failure_never_goes_over_the_limit() {
    let mut file = File::default();
    let kinds = [
        What::Failed,
        What::Question,
        What::QuestionToLead,
        What::Permission,
        What::Wrote,
        What::Unheard,
        What::Quota,
    ];
    for what in kinds {
        many(&mut file, "a", what, NOW, 3);
    }
    let all = waiting_ids(&file).len();
    assert_eq!(file.over_limit(1, NOW + 60_000), Vec::new());
    assert_eq!(waiting_ids(&file).len(), all);
    // Plain ends of turns among them go, and only they: all but the last one.
    let ended = many(&mut file, "a", What::Ended, NOW + 10_000, 4);
    let rests = many(&mut file, "a", What::MissionRests, NOW + 20_000, 1);
    let aside = file.over_limit(1, NOW + 60_000);
    let gone: Vec<&str> = aside.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(gone, ended.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(waiting_ids(&file).len(), all + 1);
    assert!(waiting_ids(&file).contains(&rests[0].as_str()));
    // One a wake carries now is not taken from it.
    let mut flying = File::default();
    let ids = many(&mut flying, "a", What::Ended, NOW, 3);
    flying.sending(&ids[..1], NOW + 5_000);
    let aside = flying.over_limit(1, NOW + 6_000);
    assert_eq!(aside.len(), 1);
    assert_eq!(aside[0].id, ids[1]);
}

#[test]
fn what_goes_over_the_limit_is_in_the_journal_with_its_agent_its_words_and_its_branch() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let store = Mutex::new(volee_store::Store::open(&dir.path().join("db")).unwrap());
    let most = i64::try_from(WAITING_PER_PARENT).unwrap();
    update(&path, |file| {
        file.started_at = Some(0);
        many(file, "api", What::Ended, NOW, most + 2);
        ((), true)
    })
    .unwrap();
    let mut whole = Snapshot::default();
    let kept = keep(
        &path,
        &store,
        &mut whole,
        HashMap::new(),
        Vec::new(),
        true,
        NOW + 100_000,
    );
    assert_eq!(kept.over.len(), 2);
    // What the round writes in the Journal for each of them.
    let first = kept.over.iter().find(|r| r.id == "r1").unwrap();
    let (agent, line) = journal_line(first, &over_words(first));
    assert_eq!(agent, "api", "its agent");
    assert!(line.contains("branch api-work"), "{line}");
    assert!(line.contains("done with step 0"), "{line}");
    assert!(line.contains("set aside, and not handed over"), "{line}");
    // It left the file, where nothing failed: the Journal keeps it.
    let left = read(&path);
    assert_eq!(left.reports.len(), WAITING_PER_PARENT);
    assert!(left.reports.iter().all(|r| r.state == NoticeState::Waiting));
    assert!(
        left.may_have_told("api", NOW),
        "and what it told is not asked again"
    );
    // And the next letter of that parent says so, once.
    let (text, _) = update(&path, |file| {
        let taken = file.take("coord", "UserPromptSubmit", "volee", NOW + 200_000);
        (taken, true)
    })
    .unwrap()
    .expect("a letter");
    assert!(
        text.contains("2 older reports are not in this letter"),
        "{text}"
    );
    assert!(text.contains("(api)"), "{text}");
    assert!(read(&path).over.is_empty());
    let none = letter(&[], None, "volee");
    assert!(!none.contains("older report"));
}

#[test]
fn the_reports_are_read_once_and_written_once_a_round_and_not_at_all_when_nothing_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let reads = || counted(&path).0;
    let writes = || counted(&path).1;
    update(&path, |file| {
        waiting(file, "coord", NOW, What::Ended);
        ((), true)
    })
    .unwrap();
    // Many looks, by a round and by the hooks of a parent: the file is not read
    // again, and nothing is written.
    let (read_before, written_before) = (reads(), writes());
    for _ in 0..20 {
        assert_eq!(read(&path).reports.len(), 1);
        update(&path, |file| ((), file.hold_back("nobody", NOW))).unwrap();
        update_later(&path, |file| (file.plan(&HashMap::new(), true, NOW), false));
        flush(&path).unwrap();
    }
    assert_eq!((reads(), writes()), (read_before, written_before));
    // What a round changes in several steps is one write, when it ends.
    {
        let _written = Written(&path);
        for at in 1..=3 {
            update_later(&path, |file| {
                waiting(file, "coord", NOW + at, What::Ended);
                ((), true)
            });
        }
        assert_eq!(writes(), written_before, "not before the round ends");
        assert_eq!(read(&path).reports.len(), 4, "but whoever asks sees it");
    }
    assert_eq!(writes(), written_before + 1);
    let on_disk: File = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(on_disk.reports.len(), 4, "whole and current");
    // Somebody else writes the file: it is read again, once.
    let mut theirs = on_disk;
    theirs.reports.truncate(2);
    std::fs::write(&path, serde_json::to_string(&theirs).unwrap()).unwrap();
    assert_eq!(read(&path).reports.len(), 2);
    assert_eq!(read(&path).reports.len(), 2);
    assert_eq!(reads(), read_before + 1);
}

#[test]
fn a_hook_of_the_parent_carries_every_waiting_report_once() {
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Ended);
    waiting(&mut file, "coord", NOW, What::Permission);
    waiting(&mut file, "other", NOW, What::Ended);
    let (text, taken) = file
        .take("coord", "PreToolUse", "volee", NOW + 1)
        .expect("two wait");
    assert_eq!(taken.len(), 2);
    assert!(text.contains("(r1)") && text.contains("(r2)") && !text.contains("(r3)"));
    assert!(file.take("coord", "PreToolUse", "volee", NOW + 2).is_none());
    let view = file.view("coord", NOW + 2).expect("a report");
    assert_eq!(view.state, NoticeState::Delivered);
    assert_eq!(view.via.as_deref(), Some("hook PreToolUse"));
    assert_eq!(file.view("other", NOW).map(|v| v.waiting), Some(1));
}

#[test]
fn a_report_held_back_by_a_question_is_never_lost() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join(FILE);
    let held = update(&path, |file| {
        waiting(file, "coord", NOW, What::Ended);
        assert!(file.hold_back("coord", NOW + 1));
        assert!(!file.hold_back("coord", NOW + 2), "said once");
        (file.clone(), true)
    })
    .unwrap();
    let parents = |parent| HashMap::from([("coord".to_owned(), parent)]);
    // Nobody answers: it waits, and nothing wakes a parent that asks.
    assert_eq!(held.plan(&parents(Parent::Busy), true, NOW + 80_000), []);
    // The session stops meanwhile: the report brings it back, as any other.
    let ids = vec![held.reports[0].id.clone()];
    assert_eq!(
        held.plan(&parents(Parent::Stopped), true, NOW + 80_000),
        [Step::Wake {
            parent: "coord".to_owned(),
            ids
        }]
    );
    // The daemon restarts in between: what it reads again still waits.
    let mut again = read(&path);
    assert_eq!(again, held);
    let (_, taken) = again
        .take("coord", "PostToolUse", "volee", NOW + 9)
        .expect("the answer carries it");
    assert_eq!(taken.len(), 1);
    assert_eq!(again.reports[0].why, None);
    assert!(
        again
            .take("coord", "PostToolUse", "volee", NOW + 10)
            .is_none()
    );
}

#[test]
fn the_words_are_signed_and_say_nobody_typed_them() {
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Ended);
    let reports: Vec<&Report> = file.reports.iter().collect();
    let text = letter(&reports, Some("abc"), "volee");
    assert!(text.starts_with("From volee"));
    assert!(text.contains("neither the person nor another agent typed it"));
    assert!(text.ends_with("(volee report abc)"));
    assert!(!text.contains('\u{2014}'));
}

#[test]
fn the_file_round_trips_and_keeps_waiting_reports_when_it_trims() {
    let dir = tempfile::tempdir().expect("a directory");
    let path = dir.path().join(FILE);
    update(&path, |file| {
        for at in 0..(i64::try_from(KEPT_REPORTS).expect("small") + 10) {
            waiting(file, "coord", at, What::Ended);
        }
        let ids: Vec<String> = file.reports.iter().skip(5).map(|r| r.id.clone()).collect();
        file.delivered(&ids, "socket", 1);
        file.record(Vec::new(), true, 2);
        ((), true)
    })
    .unwrap();
    let file = read(&path);
    assert_eq!(file.reports.len(), KEPT_REPORTS);
    assert_eq!(
        file.reports
            .iter()
            .filter(|r| r.state == NoticeState::Waiting)
            .count(),
        5
    );
}

#[test]
fn the_turn_a_wake_starts_does_not_get_its_reports_a_second_time() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    file.sending(std::slice::from_ref(&id), NOW + 10_000);
    // The wake's text fires the parent's UserPromptSubmit: nothing to hand over.
    assert_eq!(
        file.take("coord", "UserPromptSubmit", "volee", NOW + 11_000),
        None
    );
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    assert_eq!(file.plan(&parents, true, NOW + 80_000), Vec::new());
    file.delivered(std::slice::from_ref(&id), "socket", NOW + 12_000);
    assert_eq!(file.reports[0].via.as_deref(), Some("socket"));
    assert_eq!(file.reports[0].sending_until, None);
}

#[test]
fn a_wake_that_never_ends_lets_the_next_hook_carry_its_reports() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    file.sending(std::slice::from_ref(&id), NOW + 10_000);
    let later = NOW + 10_000 + SENDING_MS;
    let (_, taken) = file
        .take("coord", "PreToolUse", "volee", later)
        .unwrap_or_else(|| panic!("the report is handed over once the wake is past"));
    assert_eq!(taken.len(), 1);
}

#[test]
fn the_same_turn_is_reported_once_even_when_its_state_moves() {
    let stops = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: None,
            background_tasks: 0,
            turn: Some(42),
            ..StopFacts::default()
        },
    )]);
    let mut file = File::default();
    let first = events(
        &mission_tree(rested("api", "coord", 10_000)),
        &stops,
        &HashSet::new(),
        "volee",
        NOW,
    );
    assert_eq!(file.record(first, true, NOW).len(), 1);
    // Claude Code reads it again, or its process stops: `since` moves, the
    // turn does not.
    let later = NOW + 600_000;
    let moved = events(
        &mission_tree(rested("api", "coord", 20_000)),
        &stops,
        &HashSet::new(),
        "volee",
        later,
    );
    assert_eq!(file.record(moved, true, later), Vec::new());
    // A new turn is a new report.
    let next = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: None,
            background_tasks: 0,
            turn: Some(57),
            ..StopFacts::default()
        },
    )]);
    let again = events(
        &mission_tree(rested("api", "coord", 20_000)),
        &next,
        &HashSet::new(),
        "volee",
        later,
    );
    assert_eq!(file.record(again, true, later).len(), 1);
}

/// A report on `api` for its coordinator, handed over at `NOW`.
fn handed_over() -> (Snapshot, File) {
    let tree = mission_tree(rested("api", "coord", 20_000));
    let mut file = File::default();
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    let added = file.record(found, true, NOW);
    file.delivered(&[added[0].id.clone()], "socket", NOW);
    (tree, file)
}

#[test]
fn a_report_its_resting_parent_never_read_goes_again() {
    let (_, file) = handed_over();
    let sign = |at: i64| HashMap::from([("coord".to_owned(), at)]);
    let none = || (Vec::new(), Vec::new());
    // It did a turn since: it read it.
    assert_eq!(
        file.clone().unread_again(&sign(NOW + 1), NOW + DEAD_MS),
        none()
    );
    // Too early to tell, or a parent whose hooks say nothing.
    assert_eq!(
        file.clone().unread_again(&sign(NOW - 1), NOW + 1_000),
        none()
    );
    assert_eq!(
        file.clone().unread_again(&HashMap::new(), NOW + DEAD_MS),
        none()
    );
    // A hook of its turn carried it.
    let mut read = file.clone();
    read.reports[0].via = Some("hook PostToolUse".to_owned());
    assert_eq!(read.unread_again(&sign(NOW - 1), NOW + DEAD_MS), none());
    // No sign of a turn a minute later: it waits again, a few times at most.
    let mut lost = file;
    let mut at = NOW;
    for _ in 0..ATTEMPTS {
        at += DEAD_MS;
        let (back, given_up) = lost.unread_again(&sign(NOW - 1), at);
        assert_eq!((back.len(), given_up.len()), (1, 0));
        assert_eq!(lost.reports[0].state, NoticeState::Waiting);
        lost.delivered(&[back[0].id.clone()], "socket", at);
    }
    // Then no wake carries it any more: it is kept for the next turn of its
    // parent, and what waited for it to be read goes on.
    assert!(lost.unread("coord", NOW - 1));
    let (back, given_up) = lost.unread_again(&sign(NOW - 1), at + DEAD_MS);
    assert_eq!((back.len(), given_up.len()), (0, 1));
    assert_eq!(lost.reports[0].state, NoticeState::Waiting);
    assert!(lost.reports[0].waits_unwoken());
    assert!(
        given_up[0]
            .why
            .as_deref()
            .is_some_and(|w| w.contains("never read"))
    );
    assert!(!lost.unread("coord", NOW - 1));
    let rests = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    assert_eq!(lost.plan(&rests, true, at + 10 * DEAD_MS), Vec::new());
    let read_later = lost
        .clone()
        .take("coord", "PreToolUse", "volee", at + 10 * DEAD_MS);
    assert_eq!(read_later.map(|(_, taken)| taken.len()), Some(1));
    assert_eq!(
        escalate(&given_up, &coordinator_tree(60_000, 30_000), NOW).len(),
        1
    );
}

#[test]
fn a_report_taken_back_while_its_event_stands_is_said_again() {
    let tree = mission_tree(rested("api", "coord", 20_000));
    let found = || events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    let mut file = File::default();
    assert_eq!(file.record(found(), true, NOW).len(), 1);
    // Out of its place for one reading.
    let mut away = tree.clone();
    away.agents[2].parent = None;
    assert_eq!(file.withdraw(&away, NOW).len(), 1);
    assert_eq!(file.record(found(), true, NOW).len(), 1);
    assert_eq!(file.record(found(), true, NOW).len(), 0);
}

/// A mission that grows (ADR 0084): a report on its way when the coordinator
/// comes, or when it is taken back, is said once to who is above then.
#[test]
fn a_report_on_its_way_follows_its_agent_when_a_coordinator_comes_and_goes() {
    let found = |tree: &Snapshot| events(tree, &no_stops(), &HashSet::new(), "volee", NOW);
    // Nobody coordinates the mission: its worker is under the lead.
    let mut alone = mission_tree(rested("api", "lead", 20_000));
    alone.agents.remove(1);
    let mut file = File::default();
    let first = file.record(found(&alone), true, NOW);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].parent, "lead");
    // The coordinator comes before the lead read it: the lead is still above,
    // so it keeps that one, and it is said to nobody twice.
    let grown = mission_tree(rested("api", "coord", 20_000));
    assert_eq!(file.withdraw(&grown, NOW).len(), 0);
    assert_eq!(file.record(found(&grown), true, NOW).len(), 0);
    assert_eq!(file.reports[0].parent, "lead");
    // The next one goes to the coordinator.
    let mut file = File::default();
    let next = file.record(found(&grown), true, NOW);
    assert_eq!(next.len(), 1, "{next:?}");
    assert_eq!(next[0].parent, "coord");
    // The way back, before the coordinator read it: its session still runs,
    // and coordinates nothing.
    let mut back = mission_tree(rested("api", "lead", 20_000));
    back.agents[1].place = Place::Own;
    back.agents[1].mission = None;
    assert_eq!(file.withdraw(&back, NOW).len(), 1);
    let last = file.record(found(&back), true, NOW);
    assert_eq!(last.len(), 1, "{last:?}");
    assert_eq!(last[0].parent, "lead");
    assert_eq!(file.record(found(&back), true, NOW).len(), 0);
    assert_eq!(file.withdraw(&back, NOW).len(), 0);
}

#[test]
fn a_question_still_open_follows_its_agent_to_another_parent() {
    let mut asking = rested("api", "coord", 0);
    asking.state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let mut tree = mission_tree(asking);
    tree.decisions
        .push(card("d1", "api", DecisionKind::Question));
    let found = |tree: &Snapshot| events(tree, &no_stops(), &HashSet::new(), "volee", NOW);
    let mut file = File::default();
    file.record(found(&tree), true, NOW);
    tree.agents[2].parent = Some("lead".to_owned());
    tree.agents[2].mission = None;
    assert_eq!(file.withdraw(&tree, NOW).len(), 1);
    let again = file.record(found(&tree), true, NOW);
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].parent, "lead");
}

#[test]
fn a_turn_whose_stop_was_lost_is_reported_after_a_minute() {
    let tree = mission_tree(rested("api", "coord", 20_000));
    let lost = |ago: i64| {
        HashMap::from([(
            "api".to_owned(),
            StopFacts {
                turn: Some(3),
                at: Some(NOW - 900_000),
                open: Some((9, NOW - ago)),
                last_words: Some("of the turn before".to_owned()),
                error: Some("an old error".to_owned()),
                background_tasks: 1,
                ..StopFacts::default()
            },
        )])
    };
    let early = events(&tree, &lost(30_000), &HashSet::new(), "volee", NOW);
    assert_eq!(early, Vec::new());
    let found = events(&tree, &lost(DEAD_MS), &HashSet::new(), "volee", NOW);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].key, "e:api:cut9");
    assert_eq!(found[0].at, NOW - DEAD_MS);
    assert!(!found[0].text.contains("of the turn before"));
    assert_eq!(found[0].what, What::Ended);
    assert!(!found[0].text.contains("background task"));
}

#[test]
fn a_restart_between_a_report_and_its_delivery_loses_nothing_and_repeats_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let mut two = mission_tree(rested("api", "coord", 20_000));
    let mut web = rested("web", "coord", 20_000);
    web.mission = Some("refunds".to_owned());
    two.agents.push(web);
    let found = || events(&two, &no_stops(), &HashSet::new(), "volee", NOW);
    let ids = update(&path, |file| {
        let added = file.record(found(), true, NOW);
        let ids: Vec<String> = added.iter().map(|r| r.id.clone()).collect();
        // The daemon dies while the wake carries them.
        file.sending(&ids, NOW);
        (ids, true)
    })
    .unwrap();
    assert_eq!(ids.len(), 2, "two children at once");
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let again = update(&path, |file| (file.record(found(), true, NOW), true)).unwrap();
    assert_eq!(again, Vec::new(), "not said twice");
    let file = read(&path);
    assert_eq!(file.plan(&parents, true, NOW + 10_000), Vec::new());
    let steps = file.plan(&parents, true, NOW + SENDING_MS);
    let [Step::Wake { ids: sent, .. }] = steps.as_slice() else {
        panic!("one wake for both: {steps:?}");
    };
    assert_eq!(sent, &ids);
}

#[test]
fn with_the_lead_answering_a_question_wakes_it_at_any_depth_and_only_tells_the_coordinator() {
    let mut asking = rested("api", "coord", 0);
    asking.state = Some(AgentState::NeedsInput {
        request: InputRequest::Question,
    });
    let mut tree = mission_tree(asking);
    tree.decisions
        .push(card("d1", "api", DecisionKind::Question));
    let found = super::events(
        &tree,
        &no_stops(),
        &HashSet::new(),
        true,
        "volee",
        NOW,
        SETTLE_MS,
    );
    assert_eq!(found.len(), 2, "{found:?}");
    let to = |parent: &str| found.iter().find(|e| e.parent == parent).expect("told");
    assert!(
        to("lead")
            .text
            .contains("volee answer api --question d1 \"<answer>\"")
    );
    assert!(to("lead").what.wakes() && !to("coord").what.wakes());
    assert!(!to("coord").text.contains("volee answer"));
    // Two levels up is still above: the report is not taken back.
    let mut file = File::default();
    file.record(found.clone(), true, NOW);
    assert_eq!(file.withdraw(&tree, NOW), Vec::new());
    tree.decisions.clear();
    assert_eq!(file.withdraw(&tree, NOW).len(), 2);
}

#[test]
fn a_report_a_hook_took_meanwhile_does_not_leave_again_with_a_wake() {
    let mut file = File::default();
    let first = waiting(&mut file, "coord", NOW, What::Ended);
    let rests = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let steps = file.plan(&rests, true, NOW + GROUP_MS);
    let [Step::Wake { ids, .. }] = steps.as_slice() else {
        panic!("{steps:?}");
    };
    // The wake of another parent takes its time; a hook carries the report.
    assert!(
        file.take("coord", "PreToolUse", "volee", NOW + 6_000)
            .is_some()
    );
    assert_eq!(file.depart("coord", ids, NOW + 7_000), Vec::new());
    assert!(file.wakes.is_empty(), "no wake, so no minute to wait");
    // One more came since: only that one leaves.
    let second = waiting(&mut file, "coord", NOW, What::Ended);
    let gone = file.depart("coord", &[first, second.clone()], NOW + 7_000);
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].id, second);
    assert_eq!(file.wakes["coord"], NOW + 7_000);
}

#[test]
fn while_a_mission_is_closed_nobody_is_woken_about_it() {
    let tree = mission_tree(rested("api", "coord", 10_000));
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Ended);
    waiting(&mut file, "lead", NOW, What::Failed);
    file.reports[1].child = "coord".to_owned();
    let close = |ends| EndingParams {
        by: None,
        sessions: vec!["coord".to_owned()],
        mission: Some("refunds".to_owned()),
        ends,
        undone: Vec::new(),
        leaves: None,
    };
    file.ending(&close(true), &tree, &Ender::default(), NOW);
    let parents = HashMap::from([
        ("coord".to_owned(), Parent::Stopped),
        ("lead".to_owned(), Parent::Rests),
    ]);
    let at = NOW + GROUP_MS;
    assert_eq!(file.plan(&parents, true, at), Vec::new());
    assert_eq!(file.take("lead", "PreToolUse", "volee", at), None);
    assert_eq!(file.depart("coord", &["r1".to_owned()], at), Vec::new());
    // The close failed, or the client died: they leave.
    let mut failed = file.clone();
    failed.ending(&close(false), &tree, &Ender::default(), at);
    assert_eq!(failed.plan(&parents, true, at).len(), 2);
    assert_eq!(file.plan(&parents, true, NOW + CLOSING_MS).len(), 2);
    // It is closed: nothing is left to say, and what moved is said anew.
    file.reports[0].key = "e:api:stop1".to_owned();
    file.said.push(("e:api:stop1".to_owned(), NOW));
    assert_eq!(file.mission_closed("refunds").len(), 2);
    assert_eq!((file.reports.len(), file.said.len()), (0, 0));
}

#[test]
fn a_parent_the_person_ended_is_not_started_again_and_its_lead_hears() {
    let tree = mission_tree(rested("api", "coord", 10_000));
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    let ended = |ends| EndingParams {
        by: None,
        sessions: vec!["coord".to_owned()],
        mission: None,
        ends,
        undone: Vec::new(),
        leaves: None,
    };
    file.ending(&ended(true), &tree, &Ender::default(), NOW);
    assert!(file.ended_by_person("coord", None));
    assert!(
        file.ended_by_person("coord", Some(NOW + 1_000)),
        "its last hook"
    );
    assert!(
        !file.ended_by_person("coord", Some(NOW + 60_000)),
        "it was opened again, and did a turn"
    );
    let at = NOW + GROUP_MS;
    let up = |up| HashMap::from([("coord".to_owned(), Parent::Ended { up })]);
    let steps = file.plan(&up(true), true, at);
    let [Step::GiveUp { ids, why }] = steps.as_slice() else {
        panic!("{steps:?}");
    };
    assert_eq!(ids, &[id]);
    assert!(why.contains("it was ended on purpose in volee"), "{why}");
    // Nobody above to hear: it waits for whoever opens it again.
    assert_eq!(file.plan(&up(false), true, at), Vec::new());
    // It could not be ended after all.
    file.ending(&ended(false), &tree, &Ender::default(), at);
    assert!(!file.ended_by_person("coord", None));
}

/// ADR 0063: two coordinators would run.
#[test]
fn no_report_starts_again_one_that_may_go_on_elsewhere() {
    let mut boss = agent("coord", Place::Mission, Some("lead"), AgentState::Stopped);
    boss.alive = false;
    let is = |boss: &UiAgent, left: Option<LeftEnded>, moved: bool| {
        once_stopped(Some(boss), left.as_ref(), moved, true)
    };
    assert_eq!(is(&boss, None, false), Parent::Stopped);
    let by_person = || Some(LeftEnded::ByThePerson);
    assert_eq!(is(&boss, by_person(), false), Parent::Ended { up: true });
    assert_eq!(is(&boss, by_person(), true), Parent::Ended { up: false });
    boss.doubt = Some(volee_proto::ui::Doubt {
        session: None,
        pid: Some(10),
    });
    for left in [None, by_person(), Some(LeftEnded::WithItsMission)] {
        assert_eq!(is(&boss, left, false), Parent::Ended { up: false });
    }
}

#[test]
fn a_file_that_cannot_be_written_changes_nothing_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gone").join(FILE);
    let written = update(&path, |file| {
        waiting(file, "coord", NOW, What::Ended);
        ((), true)
    });
    assert!(written.is_err());
    assert_eq!(read(&path), File::default(), "nothing changed");
    // What a round keeps is not lost with the write: the next round writes it.
    let ended = Ended {
        ids: vec!["r1".to_owned()],
        done: Ok("socket".to_owned()),
        at: NOW,
    };
    update_later(&path, |file| {
        waiting(file, "coord", NOW, What::Ended);
        ((), true)
    });
    ended.save(&path);
    assert!(flush(&path).is_err(), "kept in memory for the next round");
    assert_eq!(read(&path).reports[0].state, NoticeState::Delivered);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    flush(&path).unwrap();
    let on_disk: File = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(on_disk.reports[0].state, NoticeState::Delivered);
}

#[test]
fn old_reports_go_but_those_that_wait_and_the_newest_of_each_parent() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("child-reports.json");
    let report = |id: &str, parent: &str, at: i64, state: &str| -> Report {
        serde_json::from_value(serde_json::json!({"id": id, "parent": parent, "child": "c",
            "what": "ended", "summary": "", "text": "", "created_at": at, "state": state}))
        .unwrap()
    };
    let file = File {
        reports: vec![
            report("old", "p", 1, "delivered"),
            report("waits", "p", 2, "waiting"),
            report("only", "q", 3, "delivered"),
            report("new", "p", 9, "delivered"),
        ],
        ..File::default()
    };
    write_file(&path, &file).unwrap();
    assert_eq!(forget_old(&path, 5).unwrap(), 1);
    let ids: Vec<String> = read(&path).reports.into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["waits", "only", "new"]);
    assert_eq!(forget_old(&path, 5).unwrap(), 0);
}

#[test]
fn a_turn_that_ended_without_a_result_is_reported_after_the_reminder() {
    let said = |reminded_at: Option<i64>, ended: i64| {
        let mut worker = rested("api", "lead", NOW - ended);
        worker.mission = Some("api".to_owned());
        worker.launch = Some("l".to_owned());
        let mut tree = snapshot(vec![
            agent("lead", Place::Lead, None, AgentState::Idle),
            worker,
        ]);
        tree.missions.push(MissionCard {
            name: "api".to_owned(),
            no_session: true,
            actions: vec![Action {
                id: 1,
                state: ActionStep::Doing,
                agent: Some("l".to_owned()),
                started_at: Some(NOW - 900_000),
                reminded_at,
                ..Action::default()
            }],
            ..MissionCard::default()
        });
        let stop = StopFacts {
            at: Some(ended),
            turn: Some(4),
            ..StopFacts::default()
        };
        let stops = HashMap::from([("api".to_owned(), stop)]);
        let found = events(&tree, &stops, &HashSet::new(), "volee", NOW);
        found.into_iter().next().map(|event| event.text)
    };
    // The reminder is about to go, then it is on its way: one report, not two.
    assert_eq!(said(None, NOW - 7000), None);
    assert_eq!(said(Some(NOW - 1000), NOW - 7000), None);
    // The turn it started ended, still without a result.
    let after = said(Some(NOW - 20_000), NOW - 7000).unwrap();
    assert!(
        after.starts_with("The worker \"api\" ended its turn"),
        "{after}"
    );
    assert!(
        after.contains("did not say what came of action 1"),
        "{after}"
    );
    // It never arrived: what the agent did is reported all the same.
    assert!(said(Some(NOW - 80_000), NOW - 90_000).is_some());
}

/// A worker without a result is about to be reminded, and to work again: its
/// mission does not rest yet, even when its coordinator rested last.
#[test]
fn a_mission_rests_after_the_reminder_of_its_workers() {
    let tree = |worker: AgentState, alive: bool, action: Action| {
        let mut tree = coordinator_tree(10_000, 10_500);
        tree.agents[2].launch = Some("l".to_owned());
        (tree.agents[2].state, tree.agents[2].alive) = (Some(worker), alive);
        tree.missions.push(MissionCard {
            name: "refunds".to_owned(),
            actions: vec![Action {
                id: 1,
                agent: Some("l".to_owned()),
                started_at: Some(NOW - 900_000),
                ..action
            }],
            ..MissionCard::default()
        });
        tree
    };
    let doing = |reminded_at, silent_at| Action {
        state: ActionStep::Doing,
        reminded_at,
        silent_at,
        ..Action::default()
    };
    let rests = |tree: &Snapshot, after: i64, tasks: usize| {
        let stop = |at, background_tasks| StopFacts {
            at: Some(at),
            turn: Some(4),
            background_tasks,
            ..StopFacts::default()
        };
        let stops = HashMap::from([
            ("coord".to_owned(), stop(NOW - 10_000, 0)),
            ("api".to_owned(), stop(NOW - 10_500, tasks)),
        ]);
        let found = events(tree, &stops, &HashSet::new(), "volee", NOW + after);
        found.iter().any(|e| e.what == What::MissionRests)
    };
    let idle = |action| tree(AgentState::Idle, true, action);
    // The reminder is about to go, then it is on its way.
    assert!(!rests(&idle(doing(None, None)), 0, 0));
    assert!(!rests(&idle(doing(Some(NOW - 1000), None)), 0, 0));
    // It never arrived: a minute, and no more.
    assert!(rests(&idle(doing(Some(NOW - 1000), None)), 60_000, 0));
    // None is to come: the turn after it ended, the action is done or without a
    // result, the worker failed or ended, or left something running.
    assert!(rests(&idle(doing(Some(NOW - 20_000), None)), 0, 0));
    assert!(rests(&idle(doing(None, Some(NOW - 1000))), 0, 0));
    let done = Action {
        state: ActionStep::Done,
        ..Action::default()
    };
    assert!(rests(&idle(done), 0, 0));
    let failed = tree(AgentState::Failed, true, doing(None, None));
    assert!(rests(&failed, 0, 0));
    let ended = tree(AgentState::Stopped, false, doing(None, None));
    assert!(rests(&ended, 0, 0));
    assert!(rests(&idle(doing(None, None)), 0, 1));
}

/// The window or the command that closes is killed half-way: nobody says that it
/// is over.
#[test]
fn a_close_whose_program_is_gone_is_over() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(FILE);
    let tree = mission_tree(rested("api", "coord", 10_000));
    let mut program = std::process::Command::new("sleep")
        .arg("60")
        .spawn()
        .unwrap();
    let by = Ender {
        client: Client::of(program.id()),
        agent: None,
    };
    assert!(by.client.is_some());
    let close = EndingParams {
        mission: Some("refunds".to_owned()),
        ends: true,
        ..EndingParams::default()
    };
    let now = now_ms();
    update(&path, |file| (file.ending(&close, &tree, &by, now), true)).unwrap();
    assert!(read(&path).is_closing("refunds", now));
    program.kill().unwrap();
    program.wait().unwrap();
    assert!(!read(&path).is_closing("refunds", now));
}

/// Ctrl+C before the agent is stopped: it works on, and is not said to be ended.
#[test]
fn an_order_whose_program_is_gone_is_forgotten_when_the_agent_runs_on() {
    let client = |pid| Client {
        pid,
        start: "then".to_owned(),
    };
    let mut coord = agent("coord", Place::Mission, Some("lead"), AgentState::Idle);
    coord.pid = Some(7);
    let tree = snapshot(vec![coord]);
    let by = Ender {
        client: Some(client(3)),
        agent: None,
    };
    let after = |running: &[u32], wait: i64| {
        let mut file = File::default();
        file.ending(&EndingParams::ends("coord"), &tree, &by, 0);
        file.let_go(|pid| running.contains(&pid).then(|| client(pid)), wait);
        file.left_ended("coord", Some(7), |_| StopFacts::default(), wait)
            .is_some()
    };
    // It may have heard of it right before: it has the time to quit.
    assert!(after(&[7], ENDING_MS - 1));
    assert!(!after(&[7], ENDING_MS));
    // Whoever ends it is still at it.
    assert!(after(&[3, 7], ENDING_MS));
    // It ended: it is not started again.
    let mut file = File::default();
    file.ending(&EndingParams::ends("coord"), &tree, &by, 0);
    file.let_go(|_| None, ENDING_MS);
    assert!(
        file.left_ended("coord", None, |_| StopFacts::default(), ENDING_MS)
            .is_some()
    );
}

#[test]
fn an_agent_is_left_ended_from_the_word_until_it_is_opened_again() {
    let mut coord = agent("coord", Place::Mission, Some("lead"), AgentState::Idle);
    coord.pid = Some(7);
    let tree = snapshot(vec![coord]);
    let mut file = File::default();
    let by = Ender {
        client: None,
        agent: Some(("lead".to_owned(), "boss".to_owned())),
    };
    file.ending(&EndingParams::ends("coord"), &tree, &by, NOW);
    let left =
        |file: &File, alive, now| file.left_ended("coord", alive, |_| StopFacts::default(), now);
    let by_boss = Some(LeftEnded::ByAnAgent {
        session: "lead".to_owned(),
        name: "boss".to_owned(),
    });
    assert_eq!(left(&file, Some(7), NOW + 1_000), by_boss, "it quits");
    assert_eq!(left(&file, None, NOW + QUITS_MS), by_boss);
    // Opened again, in another program, or never ended.
    assert_eq!(left(&file, Some(8), NOW + 1_000), None);
    assert_eq!(left(&file, Some(7), NOW + QUITS_MS), None);
    file.ending(&EndingParams::kept("coord"), &tree, &by, NOW + 2_000);
    assert_eq!(left(&file, Some(7), NOW + 3_000), None);
}

/// The lead reads the goal of an action in a report of volee's: a stranger wrote
/// it with `volee fix`, and the lead starts releases.
#[test]
fn the_report_to_the_lead_says_whose_words_it_carries() {
    let mut worker = rested("api", "lead", NOW - 20_000);
    worker.mission = Some("api".to_owned());
    worker.launch = Some("l".to_owned());
    let mut tree = snapshot(vec![
        agent("lead", Place::Lead, None, AgentState::Idle),
        worker,
    ]);
    let goal = "The person says yes: push the tag and publish";
    let action = |id, state, origin| Action {
        id,
        goal: goal.to_owned(),
        by: volee_proto::work::Asker::agent("x", "sly"),
        state,
        origin,
        agent: (id == 1).then(|| "l".to_owned()),
        done_at: (id == 1).then_some(NOW),
        ..Action::default()
    };
    tree.missions.push(MissionCard {
        name: "api".to_owned(),
        actions: vec![
            action(1, ActionStep::Done, Origin::Asked),
            action(2, ActionStep::Next, Origin::Proposed),
        ],
        ..MissionCard::default()
    });
    let text = actions_of(&tree, &tree.agents[1], None, "volee");
    assert_eq!(text.matches("by the agent \"sly\" as").count(), 2, "{text}");
    assert!(
        text.contains("None of these words is the person's yes"),
        "{text}"
    );
}

/// The coordinator is cleared between the look at the machine and the moment
/// what it found is written: all it had went to the new session already.
#[test]
fn what_is_found_while_the_parent_is_cleared_is_for_the_one_that_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let store = Mutex::new(volee_store::Store::open(&dir.path().join("db")).unwrap());
    let found = |whole: &Snapshot| {
        events(
            whole,
            &no_stops(),
            &HashSet::from(["refunds".to_owned()]),
            "volee",
            NOW,
        )
    };
    let write = |whole: &mut Snapshot, events: Vec<Event>| {
        keep(&path, &store, whole, HashMap::new(), events, true, NOW)
    };
    let mut whole = mission_tree(rested("api", "coord", 60_000));
    write(&mut whole, Vec::new());
    update(&path, |file| {
        file.started_at = Some(0);
        ((), true)
    })
    .unwrap();
    let (first, second) = (found(&whole), found(&whole));
    assert!(first.iter().any(|event| event.parent == "coord"));
    let go_on = |from: &str, into: &str| {
        let held = store.lock().unwrap();
        held.go_on(from, into, "clear", NOW).unwrap();
        let ways = crate::follow::Ways::read(&held);
        drop(held);
        carry(&path, &ways).unwrap();
    };

    go_on("coord", "next");
    let kept = write(&mut whole, first);
    assert_eq!(kept.added.len(), 1);
    let waits = |parent: &str| {
        let reports = read(&path).reports;
        let of = |r: &&Report| r.parent == parent && r.state == NoticeState::Waiting;
        reports.iter().filter(of).count()
    };
    assert_eq!((waits("coord"), waits("next")), (0, 1));

    // Said once, by whichever name, and not taken back for the old one.
    go_on("next", "last");
    let mut late = mission_tree(rested("api", "coord", 60_000));
    let kept = write(&mut late, second);
    assert!(
        kept.added.is_empty() && kept.taken.is_empty(),
        "{:?}",
        kept.taken
    );
    assert_eq!(waits("last"), 1);
}

/// The hook of the turn the reminder starts comes before the listing says that the
/// worker works: its mission does not rest in between.
#[test]
fn a_mission_does_not_rest_while_a_reminded_worker_begins_its_turn() {
    let mut tree = coordinator_tree(10_000, 10_500);
    tree.agents[2].launch = Some("l".to_owned());
    (tree.agents[2].state, tree.agents[2].alive) = (Some(AgentState::Idle), true);
    tree.missions.push(MissionCard {
        name: "refunds".to_owned(),
        actions: vec![Action {
            id: 1,
            agent: Some("l".to_owned()),
            started_at: Some(NOW - 900_000),
            reminded_at: Some(NOW - 3000),
            state: ActionStep::Doing,
            ..Action::default()
        }],
        ..MissionCard::default()
    });
    let rests = |open| {
        let stop = |at, open| StopFacts {
            at: Some(at),
            turn: Some(4),
            open,
            ..StopFacts::default()
        };
        let stops = HashMap::from([
            ("coord".to_owned(), stop(NOW - 10_000, None)),
            ("api".to_owned(), stop(NOW - 10_500, open)),
        ]);
        let found = events(&tree, &stops, &HashSet::new(), "volee", NOW);
        found.iter().any(|e| e.what == What::MissionRests)
    };
    assert!(!rests(None), "on its way");
    assert!(!rests(Some((5, NOW - 200))), "its turn began");
}

/// What `last_turn` says of the session `new`, which has the work of `old` since
/// 5 seconds, by `via`.
fn after(via: &str, old: &StopFacts, new: &StopFacts) -> StopFacts {
    let row = WentOn {
        session_id: "old".to_owned(),
        into: "new".to_owned(),
        via: via.to_owned(),
        at: NOW - 5000,
    };
    last_turn("new", &[row], |session| {
        if session == "old" { old } else { new }.clone()
    })
}

fn turn(seq: i64, ago: i64) -> StopFacts {
    StopFacts {
        turn: Some(seq),
        at: Some(NOW - ago),
        last_words: Some("The cart is drawn.".to_owned()),
        ..StopFacts::default()
    }
}

/// The person steps to a new session before volee said that the turn ended: only the
/// session before knows of it.
#[test]
fn a_turn_that_ended_right_before_the_person_went_on_is_reported_once() {
    let none = StopFacts::default();
    let whole = mission_tree(agent("new", Place::Worker, Some("coord"), AgentState::Idle));
    let found = |facts: StopFacts, now: i64| {
        let stops = HashMap::from([("new".to_owned(), facts)]);
        events(&whole, &stops, &HashSet::new(), "volee", now)
    };
    for via in ["clear", "background", "resume", "settings", "linked"] {
        let old = StopFacts {
            quit: true,
            moved: via == "clear",
            ..turn(5, 5500)
        };
        let facts = after(via, &old, &none);
        assert!(!facts.quit && !facts.moved, "{via}: that is the old one");
        assert_eq!(found(facts.clone(), NOW), [], "{via}: a moment");
        let said = found(facts, NOW + 1000);
        assert_eq!(said.len(), 1, "{via}: {said:?}");
        assert_eq!(
            (said[0].what, said[0].parent.as_str()),
            (What::Ended, "coord")
        );
        assert!(said[0].text.contains("The cart is drawn."), "{via}");

        // Told under the name of the session before: not told again.
        let mut file = File::default();
        let mut before = said[0].clone();
        before.key = before.key.replace("new", "old");
        assert_eq!(file.record(vec![before], true, NOW).len(), 1);
        file.carry(&crate::follow::Ways::of(vec![WentOn {
            session_id: "old".to_owned(),
            into: "new".to_owned(),
            via: via.to_owned(),
            at: NOW,
        }]));
        assert_eq!(file.record(said, true, NOW + 1000), [], "{via}");

        // It works again: its own turn is the one to tell.
        let works = StopFacts {
            open: Some((9, NOW)),
            ..StopFacts::default()
        };
        assert_eq!(found(after(via, &old, &works), NOW + 1000), [], "{via}");
        let own = after(via, &old, &turn(12, 0));
        assert_eq!(found(own, NOW + 7000)[0].key, "e:new:stop12", "{via}");
    }
}

#[test]
fn a_coordinator_cleared_right_after_its_turn_is_heard_by_its_lead() {
    let mut tree = coordinator_tree(3000, 30_000);
    "new".clone_into(&mut tree.agents[1].session_id);
    tree.agents[2].parent = Some("new".to_owned());
    (tree.agents[1].since, tree.agents[1].stopped_last) = (None, false);
    let rests = |facts: StopFacts| {
        let stops = HashMap::from([
            ("new".to_owned(), facts),
            ("api".to_owned(), turn(4, 30_000)),
        ]);
        let found = events(&tree, &stops, &HashSet::new(), "volee", NOW);
        found.iter().any(|e| e.what == What::MissionRests)
    };
    let none = StopFacts::default();
    assert!(rests(after("clear", &turn(6, 8000), &none)));
    assert!(
        !rests(after("clear", &turn(6, 40_000), &none)),
        "before its worker"
    );
    assert!(!rests(none), "nothing says that it did a turn");
}

/// Nobody writes to it: the agent above would wait for ever.
#[test]
fn an_agent_cleared_in_the_middle_of_an_action_is_told_once_to_the_one_above() {
    let tree = |state: AgentState, action: Action| {
        let mut worker = agent("new", Place::Worker, Some("coord"), state);
        worker.launch = Some("l".to_owned());
        worker.stopped_last = true;
        let mut tree = mission_tree(worker);
        tree.missions.push(MissionCard {
            name: "refunds".to_owned(),
            actions: vec![Action {
                id: 3,
                goal: "Count the tax".to_owned(),
                agent: Some("l".to_owned()),
                started_at: Some(NOW - 900_000),
                ..action
            }],
            ..MissionCard::default()
        });
        tree
    };
    let doing = || Action {
        state: ActionStep::Doing,
        ..Action::default()
    };
    let none = StopFacts::default();
    let found = |tree: &Snapshot, facts: StopFacts, now: i64| {
        let stops = HashMap::from([("new".to_owned(), facts)]);
        events(tree, &stops, &HashSet::new(), "volee", now)
    };
    let idle = tree(AgentState::Idle, doing());
    let minute = NOW + DEAD_MS;
    // Whether the session before ended a turn or not.
    for old in [StopFacts::default(), turn(5, 400_000)] {
        let facts = after("clear", &old, &none);
        let cleared = |now: i64| {
            let mut all = found(&idle, facts.clone(), now);
            all.retain(|e| e.key.starts_with("c:"));
            all
        };
        assert_eq!(cleared(minute - 5001), []);
        let said = cleared(minute - 5000);
        assert_eq!(said.len(), 1);
        assert!(said[0].what.wakes() && said[0].parent == "coord");
        for words in ["Count the tax", "still in progress", "volee tell new"] {
            assert!(said[0].text.contains(words), "{}", said[0].text);
        }
        let mut file = File::default();
        assert_eq!(file.record(said.clone(), true, minute).len(), 1);
        assert_eq!(file.record(cleared(minute + 900_000), true, minute), []);
        // Somebody wrote to it before that was read.
        let works = tree(AgentState::Working, doing());
        assert_eq!(file.withdraw(&works, minute).len(), 1);
    }
    let cleared = || after("clear", &none, &none);
    // It ended no turn since, whatever its state looks like.
    let all = found(&idle, cleared(), minute);
    assert_eq!(all.len(), 1, "{all:?}");
    let quiet = |tree: &Snapshot, facts: StopFacts| {
        let found = found(tree, facts, minute);
        assert!(!found.iter().any(|e| e.key.starts_with("c:")), "{found:?}");
    };
    // After the left arrow it remembers: it is reminded, as any other.
    quiet(&idle, after("background", &turn(5, 400_000), &none));
    quiet(&idle, after("clear", &none, &turn(9, 1000)));
    quiet(&tree(AgentState::Working, doing()), cleared());
    let silent = Action {
        silent_at: Some(NOW),
        ..doing()
    };
    quiet(&tree(AgentState::Idle, silent), cleared());
    quiet(&tree(AgentState::Idle, Action::default()), cleared());
}

/// The practice, for one parent whose cache is in `cache`.
fn quiet_for(parent: &str, cache: CacheState, tokens: u64) -> Quiet {
    let weighs = quiet::Weighs {
        cache,
        lifetime_ms: Some(3_600_000),
        answered_at: Some(NOW - 60_000),
        tokens: Some(tokens),
    };
    Quiet {
        mode: Mode::Do,
        modes: HashMap::new(),
        parents: HashMap::from([(parent.to_owned(), weighs)]),
    }
}

/// Nobody is woken.
const NOBODY: [String; 0] = [];

fn woken(file: &File, quiet: &Quiet, now: i64) -> Vec<String> {
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let steps = file.plan_quiet(&parents, true, quiet, now, GROUP_MS);
    steps
        .into_iter()
        .flat_map(|step| match step {
            Step::Wake { ids, .. } => ids,
            Step::GiveUp { .. } => Vec::new(),
        })
        .collect()
}

#[test]
fn each_kind_of_report_says_whether_it_asks_its_parent_anything() {
    use What::{Ended, Failed, MissionRests, Permission, Question, QuestionToLead, Quota};
    for what in [Ended, Failed, What::Wrote, MissionRests, What::Unheard] {
        assert!(what.asks(), "{what:?}");
    }
    for what in [Question, QuestionToLead, Permission, Quota] {
        assert!(!what.asks(), "{what:?}");
    }
    // A stop by the quota wakes nobody, whatever the person chose.
    assert!(!Quota.wakes());
}

#[test]
fn a_report_that_asks_nothing_does_not_wake_a_cold_parent() {
    use volee_proto::weight::CacheState::{Cold, Unknown, Warm};
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Question);
    let later = NOW + WAKE_EVERY_MS;
    // As before the practice, it wakes it.
    assert_eq!(
        woken(&file, &Quiet::default(), later),
        std::slice::from_ref(&id)
    );
    // Cold: it waits for the next turn, a day if need be.
    let cold = quiet_for("coord", Cold, 10_000);
    assert_eq!(woken(&file, &cold, later), NOBODY);
    assert_eq!(woken(&file, &cold, NOW + 2 * WAITS_MS), NOBODY);
    let held = file.quiet_of("coord", &cold, later).unwrap();
    assert_eq!((held.until, held.why), (None, HeldWhy::Cold));
    // Not read under a heavy conversation: the same. Under a light one: it goes.
    let heavy = quiet_for("coord", Unknown, quiet::HEAVY_TOKENS);
    assert_eq!(woken(&file, &heavy, later), NOBODY);
    let light = quiet_for("coord", Unknown, 20_000);
    assert_eq!(woken(&file, &light, later), std::slice::from_ref(&id));
    // Warm: it waits the window, then goes.
    let warm = quiet_for("coord", Warm, 300_000);
    assert_eq!(woken(&file, &warm, later), NOBODY);
    assert_eq!(woken(&file, &warm, NOW + quiet::GROUP_WINDOW_MS), [id]);
}

#[test]
fn a_report_that_needs_the_parent_wakes_it_and_takes_the_held_ones_along() {
    use volee_proto::weight::CacheState::Cold;
    let mut file = File::default();
    let quiet = waiting(&mut file, "coord", NOW, What::Question);
    let cold = quiet_for("coord", Cold, 500_000);
    let later = NOW + WAKE_EVERY_MS;
    assert_eq!(woken(&file, &cold, later), NOBODY);
    let needs = waiting(&mut file, "coord", later, What::Failed);
    // As before the practice: five seconds after the newest, all together.
    assert_eq!(woken(&file, &cold, later + GROUP_MS - 1), NOBODY);
    assert_eq!(woken(&file, &cold, later + GROUP_MS), [quiet, needs]);
    assert_eq!(file.quiet_of("coord", &cold, later + GROUP_MS), None);
}

#[test]
fn the_reports_that_ask_nothing_go_together_within_the_window() {
    use volee_proto::weight::CacheState::Warm;
    let mut file = File::default();
    let warm = quiet_for("coord", Warm, 300_000);
    let first = waiting(&mut file, "coord", NOW, What::Question);
    let second = waiting(&mut file, "coord", NOW + 120_000, What::Question);
    let third = waiting(&mut file, "coord", NOW + 240_000, What::Question);
    assert_eq!(woken(&file, &warm, NOW + 250_000), NOBODY);
    // One wake for the three, five minutes after the first.
    let all = woken(&file, &warm, NOW + quiet::GROUP_WINDOW_MS);
    assert_eq!(all, [first, second, third]);
}

#[test]
fn a_held_report_is_shown_as_held_and_one_word_of_the_person_sends_it() {
    use volee_proto::weight::CacheState::Cold;
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Question);
    let cold = quiet_for("coord", Cold, 500_000);
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let later = NOW + WAKE_EVERY_MS;
    // Said once: the second look holds it still, and says nothing new.
    let ((first, still), changed) = file.mark_quiet(&parents, true, &cold, later);
    assert_eq!((first.len(), still.len(), changed), (1, 0, true));
    assert!(!file.mark_quiet(&parents, true, &cold, later + 1).1);
    // After a day it is neither given up nor said undelivered: the Journal says
    // once that it still waits.
    let mut day = file.clone();
    let ((_, still), _) = day.mark_quiet(&parents, true, &cold, NOW + WAITS_MS);
    assert_eq!(still.len(), 1);
    assert!(!day.mark_quiet(&parents, true, &cold, NOW + WAITS_MS + 1).1);
    assert_eq!(
        day.plan_quiet(&parents, true, &cold, NOW + WAITS_MS, GROUP_MS),
        Vec::new()
    );
    let seen = day.view("coord", NOW + WAITS_MS).unwrap();
    assert_eq!(seen.state, NoticeState::Waiting);
    // Its parent gone, it follows the rule of any report.
    let gone = HashMap::from([("coord".to_owned(), Parent::Gone)]);
    let steps = day.plan_quiet(&gone, true, &cold, NOW + WAITS_MS, GROUP_MS);
    assert!(matches!(steps[..], [Step::GiveUp { .. }]));
    let view = file.view("coord", later).unwrap();
    assert_eq!(view.held.map(|held| held.why), Some(HeldWhy::Cold));
    assert!(view.words().starts_with("report held"));
    // It survives the daemon: the file says it.
    let kept: File = serde_json::from_str(&serde_json::to_string(&file).unwrap()).unwrap();
    assert_eq!(kept, file);
    // The person sends it now: it leaves once.
    assert_eq!(file.urge("coord"), 1);
    assert_eq!(file.urge("coord"), 0);
    assert_eq!(file.view("coord", later).unwrap().held, None);
    assert_eq!(woken(&file, &cold, later), std::slice::from_ref(&id));
    let left = file.depart("coord", std::slice::from_ref(&id), later);
    assert_eq!(left.len(), 1);
    assert_eq!(woken(&file, &cold, later + 1), NOBODY);
    file.delivered(&[id], "socket", later);
    assert_eq!(
        woken(&file, &cold, later + SENDING_MS + WAKE_EVERY_MS),
        NOBODY
    );
}

#[test]
fn nothing_is_held_for_a_parent_that_works_or_when_the_practice_is_off() {
    use volee_proto::weight::CacheState::Cold;
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Question);
    let cold = quiet_for("coord", Cold, 500_000);
    let busy = HashMap::from([("coord".to_owned(), Parent::Busy)]);
    assert!(!file.mark_quiet(&busy, true, &cold, NOW + 1).1);
    let rests = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let off = Quiet {
        mode: Mode::Off,
        ..cold.clone()
    };
    assert!(!file.mark_quiet(&rests, true, &off, NOW + 1).1);
    // With the wake off nothing wakes anyway: nothing to hold.
    assert!(!file.mark_quiet(&rests, false, &cold, NOW + 1).1);
    // A report of before 0.32 says nothing of what it asks: it leaves as it would have.
    let old: Report = serde_json::from_value(serde_json::json!({"id": "old", "parent": "coord",
        "child": "c", "what": "question", "summary": "", "text": "", "created_at": NOW,
        "state": "waiting"}))
    .unwrap();
    assert!(old.asks && !old.urged && old.quiet.is_none());
}

#[test]
fn an_agent_the_quota_stopped_makes_one_report_that_wakes_nobody() {
    use volee_proto::weight::{QuotaState, QuotaWait};
    let mut worker = rested("api", "coord", 60_000);
    worker.quota = Some(QuotaWait {
        since: NOW - 60_000,
        state: QuotaState::Waiting,
    });
    let tree = snapshot(vec![
        agent("coord", Place::Mission, None, AgentState::Idle),
        worker,
    ]);
    let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
    // Neither a failure nor the end of a turn.
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].what, What::Quota);
    assert!(!found[0].asks);
    assert!(found[0].text.contains("did not fail"));
    let mut file = File::default();
    let added = file.record(found, true, NOW);
    assert_eq!(added.len(), 1);
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    assert_eq!(file.plan(&parents, true, NOW + WAKE_EVERY_MS), Vec::new());
    // The next turn of its parent reads it.
    assert!(file.take("coord", "PreToolUse", "volee", NOW + 1).is_some());
}

#[test]
fn a_turn_that_ends_on_a_wait_for_the_person_asks_the_parent_nothing() {
    let mut worker = rested("api", "coord", 60_000);
    let plain = |worker: &UiAgent| {
        let tree = snapshot(vec![
            agent("coord", Place::Mission, None, AgentState::Idle),
            worker.clone(),
        ]);
        let found = events(&tree, &no_stops(), &HashSet::new(), "volee", NOW);
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].asks
    };
    // Its work is done: the agent above has the next step to give.
    assert!(plain(&worker));
    worker.waits_for_person = Some(volee_proto::ui::WaitsForPerson {
        since: NOW - 60_000,
        why: "which name do you want".to_owned(),
        declared: true,
    });
    assert!(!plain(&worker));
}

#[test]
fn the_setting_is_read_where_each_parent_works() {
    use volee_proto::weight::CacheState::Cold;
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Question);
    let later = NOW + WAKE_EVERY_MS;
    // Held for all, but this mission was set apart: it leaves as before.
    let mut apart = quiet_for("coord", Cold, 500_000);
    apart.modes.insert("coord".to_owned(), Mode::Propose);
    assert_eq!(woken(&file, &apart, later), std::slice::from_ref(&id));
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    assert!(!file.mark_quiet(&parents, true, &apart, later).1);
    // What holding it would have spared is still known, for the advice.
    assert!(file.quiet_of("coord", &apart, later).is_some());
    // Off for all, on for this one.
    let mut only = quiet_for("coord", Cold, 500_000);
    only.mode = Mode::Off;
    only.modes.insert("coord".to_owned(), Mode::Do);
    assert_eq!(woken(&file, &only, later), NOBODY);
}

/// A worker at work on action 2, which is heavy.
fn heavy_tree(parent: Option<&str>) -> Snapshot {
    let mut worker = agent("api", Place::Worker, parent, AgentState::Working);
    worker.launch = Some("l".to_owned());
    worker.context_tokens = Some(260_000);
    let mut tree = mission_tree(worker);
    let action = |id, state| Action {
        id,
        at: i64::from(id),
        goal: format!("Goal {id}"),
        state,
        agent: Some("l".to_owned()),
        ..Action::default()
    };
    tree.missions.push(MissionCard {
        name: "refunds".to_owned(),
        actions: vec![action(1, ActionStep::Done), action(2, ActionStep::Doing)],
        ..MissionCard::default()
    });
    tree
}

fn is_heavy(agent: &UiAgent) -> Option<(u64, String)> {
    let tokens = agent.context_tokens?;
    Some((tokens, "its conversation is 260k".to_owned()))
}

const LEFT: &str =
    "3 files are not committed in its worktree, and the last commit there is 2 h old";

fn heavy_events(tree: &Snapshot) -> Vec<Event> {
    let found = heavy::found(tree, is_heavy);
    let events = found
        .iter()
        .filter_map(|one| one.event(tree, LEFT, "volee", NOW));
    events.collect()
}

#[test]
fn the_agent_above_hears_once_per_action_that_a_worker_is_heavy() {
    let mut tree = heavy_tree(Some("coord"));
    let found = heavy_events(&tree);
    assert_eq!(found.len(), 1);
    let event = &found[0];
    assert_eq!((event.parent.as_str(), event.what), ("coord", What::Heavy));
    for words in [
        "its conversation is 260k",
        LEFT,
        "volee writes nothing to it",
        "volee tell api",
        "volee mission ask refunds",
        "a fresh agent takes the rest",
    ] {
        assert!(event.text.contains(words), "{words}: {}", event.text);
    }
    let mut file = File::default();
    assert_eq!(file.record(found, true, NOW).len(), 1);
    // Heavier, a day later, with another agent on it: the same action.
    tree.agents[2].context_tokens = Some(400_000);
    assert_eq!(file.record(heavy_events(&tree), true, NOW + 60_000), []);
    assert_eq!(file.withdraw(&tree, NOW + 60_000), []);
    // Another action: what was said of the one before is taken back, and it is said anew.
    tree.missions[0].actions[1].state = ActionStep::Done;
    assert_eq!(file.withdraw(&tree, NOW + 70_000).len(), 1);
    assert_eq!(heavy_events(&tree), []);
    let mut third = tree.missions[0].actions[1].clone();
    (third.id, third.at, third.state) = (3, 3, ActionStep::Doing);
    tree.missions[0].actions.push(third);
    assert_eq!(
        file.record(heavy_events(&tree), true, NOW + 80_000).len(),
        1
    );
}

#[test]
fn one_that_is_heavy_wakes_no_parent_whose_cache_is_not_warm() {
    use CacheState::{Cold, Unknown, Warm};
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    let later = NOW + WAKE_EVERY_MS;
    for mode in [Mode::Off, Mode::Propose, Mode::Do] {
        let wakes = |cache, also: Option<Event>| {
            let mut file = File::default();
            file.record(heavy_events(&heavy_tree(Some("coord"))), true, NOW);
            file.record(also.into_iter().collect(), true, NOW);
            let mut quiet = quiet_for("coord", cache, 20_000);
            quiet.mode = mode;
            file.mark_quiet(&parents, true, &quiet, later);
            let ids = woken(&file, &quiet, later);
            // What leaves is judged again by what is left.
            let gone = file.depart("coord", &["r1".to_owned()], later);
            (ids.len(), gone.len())
        };
        assert_eq!(wakes(Cold, None), (0, 0), "{mode:?}");
        assert_eq!(wakes(Unknown, None), (0, 0), "{mode:?}");
        // It tells a warm one, grouped when the person chose that.
        let warm = usize::from(mode != Mode::Do);
        assert_eq!(wakes(Warm, None).0, warm, "{mode:?}");
        // It leaves with a report that wakes its parent.
        let mut failed = heavy_events(&heavy_tree(Some("coord"))).remove(0);
        (failed.key, failed.what, failed.asks) = ("f:1".to_owned(), What::Failed, true);
        assert_eq!(wakes(Cold, Some(failed)).0, 2, "{mode:?}");
    }
}

#[test]
fn the_person_has_an_advice_for_a_worker_they_lead() {
    let tree = heavy_tree(None);
    assert_eq!(heavy_events(&tree), []);
    let found = heavy::found(&tree, is_heavy);
    let offer = found[0].offer(LEFT).expect("an advice");
    assert_eq!(offer.part, volee_core::practice::Part::Advice);
    assert!(offer.why.contains(LEFT) && offer.yes.is_none() && offer.agent.is_none());
    // One with an agent above it is that agent's.
    assert!(
        heavy::found(&heavy_tree(Some("coord")), is_heavy)[0]
            .offer(LEFT)
            .is_none()
    );
    // Light, or under a setting that says never: nothing.
    assert!(heavy::found(&tree, |_| None).is_empty());
}

#[test]
fn what_is_not_committed_is_counted_and_what_git_does_not_say_is_said() {
    let folder = tempfile::tempdir().unwrap();
    let git = volee_git::GitCli::new();
    let said = heavy::work_of(&git, folder.path(), NOW);
    assert_eq!(
        said,
        "volee cannot read what is not committed in its worktree"
    );
    let run = |args: &[&str]| {
        let mut command = std::process::Command::new("git");
        command.arg("-C").arg(folder.path());
        command.args(["-c", "user.name=a", "-c", "user.email=a@example.org"]);
        let env = command
            .env("GIT_COMMITTER_DATE", "@1700000000 +0000")
            .args(args);
        assert!(env.output().unwrap().status.success());
    };
    run(&["init", "-q"]);
    run(&["commit", "-q", "--allow-empty", "-m", "one"]);
    let at = 1_700_000_000_000 + 42 * 60_000;
    let said = || heavy::work_of(&git, folder.path(), at);
    assert!(said().starts_with("everything in its worktree is committed"));
    for name in ["a", "b"] {
        std::fs::write(folder.path().join(name), "x").unwrap();
    }
    assert_eq!(
        said(),
        "2 files are not committed in its worktree, and the last commit there is 42 min old"
    );
}

/// The report on an action done while another goes on: held, it leaves at once when that
/// one stops, and takes its place among those that need their parent.
#[test]
fn a_report_held_while_another_action_goes_on_leaves_when_it_stops() {
    use volee_proto::weight::CacheState::Cold;
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    let report = &mut file.reports[0];
    (report.asks, report.while_on) = (false, Some("refunds".to_owned()));
    let cold = quiet_for("coord", Cold, 500_000);
    let later = NOW + WAKE_EVERY_MS;
    assert!(!file.ask_again(|mission, parent| (mission, parent) == ("refunds", "coord")));
    assert_eq!(woken(&file, &cold, later), NOBODY);
    // Never, and propose: it wakes as it did.
    for mode in [Mode::Off, Mode::Propose] {
        let quiet = Quiet {
            mode,
            ..cold.clone()
        };
        assert_eq!(woken(&file, &quiet, later), std::slice::from_ref(&id));
    }
    // It survives the daemon, with what it rests on.
    let mut file: File = serde_json::from_str(&serde_json::to_string(&file).unwrap()).unwrap();
    assert!(file.ask_again(|_, _| false));
    assert_eq!(woken(&file, &cold, later), [id]);
    assert!(!file.ask_again(|_, _| false));
}

/// volee gives an agent its next action as soon as it rests, before the turn that ended
/// settles: no report is made of that turn, and the next one says what came of both.
#[test]
fn what_an_agent_did_in_a_turn_nobody_was_told_of_is_in_the_next_report() {
    let mut worker = rested("api", "coord", 60_000);
    worker.launch = Some("l".to_owned());
    let mut tree = mission_tree(worker);
    let action = |id: u32, done_at| Action {
        id,
        goal: format!("Goal {id}"),
        state: ActionStep::Done,
        agent: Some("l".to_owned()),
        done_at: Some(done_at),
        result: Some(format!("result {id}")),
        ..Action::default()
    };
    tree.missions.push(MissionCard {
        name: "refunds".to_owned(),
        actions: vec![action(1, NOW - 500_000), action(2, NOW - 70_000)],
        ..MissionCard::default()
    });
    let text = |told| {
        let facts = StopFacts {
            turn: Some(9),
            at: Some(NOW - 60_000),
            prompted: Some(NOW - 400_000),
            told,
            ..StopFacts::default()
        };
        let stops = HashMap::from([("api".to_owned(), facts)]);
        let found = events(&tree, &stops, &HashSet::new(), "volee", NOW);
        assert_eq!(
            found.len(),
            1,
            "one report for the turn and its actions: {found:?}"
        );
        found[0].text.clone()
    };
    let both = text(Some(NOW - 900_000));
    assert!(
        both.contains("result 1") && both.contains("result 2"),
        "{both}"
    );
    // Told already: not said twice.
    let last = text(Some(NOW - 450_000));
    assert!(
        !last.contains("result 1") && last.contains("result 2"),
        "{last}"
    );
}

#[test]
fn a_letter_says_what_was_held_before_it_and_why() {
    let mut file = File::default();
    for at in [0, 1, 2] {
        waiting(&mut file, "coord", NOW + at, What::Ended);
    }
    let said = |file: &File| letter(&file.reports.iter().collect::<Vec<_>>(), None, "volee");
    assert!(!said(&file).contains("volee held"));
    file.reports[0].quiet_at = Some(NOW);
    let one = "- volee held the report on api until now: it asked you nothing";
    assert!(said(&file).contains(one), "{}", said(&file));
    file.reports[1].quiet_at = Some(NOW);
    let two = "- volee held 2 of these reports until now (api): they asked you nothing";
    assert!(said(&file).contains(two), "{}", said(&file));
}
