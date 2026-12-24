use std::collections::HashMap;

use volee_core::state::{AgentState, InputRequest};
use volee_proto::notice::NoticeState;
use volee_proto::ui::{Changes, DecisionCard, DecisionKind, MissionCard, Place, Snapshot, UiAgent};

use super::*;

const NOW: i64 = 10_000_000;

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

#[test]
fn a_worker_that_ended_its_turn_is_reported_once_to_its_coordinator() {
    let tree = mission_tree(rested("api", "coord", 10_000));
    let stops = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: Some("All tests pass and the branch is committed.".to_owned()),
            background_tasks: 0,
            turn: None,
        },
    )]);
    let found = events(&tree, &stops, "volee", NOW);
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
    assert_eq!(file.record(found.clone(), NOW).len(), 1);
    assert!(file.record(found, NOW + 5000).is_empty(), "said once");
}

#[test]
fn a_stop_that_may_be_followed_or_that_leaves_tasks_running_is_not_an_end() {
    let young = mission_tree(rested("api", "coord", SETTLE_MS - 1));
    assert_eq!(events(&young, &no_stops(), "volee", NOW), Vec::new());
    let tasks = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: None,
            background_tasks: 1,
            turn: None,
        },
    )]);
    let busy_behind = mission_tree(rested("api", "coord", 60_000));
    assert_eq!(events(&busy_behind, &tasks, "volee", NOW), Vec::new());
    let mut working = rested("api", "coord", 60_000);
    working.state = Some(AgentState::Working);
    assert_eq!(
        events(&mission_tree(working), &no_stops(), "volee", NOW),
        Vec::new()
    );
}

#[test]
fn a_worker_straight_under_a_lead_reports_to_the_lead() {
    let tree = snapshot(vec![
        agent("lead", Place::Lead, None, AgentState::Idle),
        rested("docs", "lead", 20_000),
    ]);
    let found = events(&tree, &no_stops(), "volee", NOW);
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
    });
    assert_eq!(events(&tree, &no_stops(), "volee", NOW), Vec::new());
    let own = snapshot(vec![
        agent("solo", Place::Own, None, AgentState::Idle),
        rested("api", "solo", 20_000),
    ]);
    assert_eq!(events(&own, &no_stops(), "volee", NOW), Vec::new());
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
    let found = events(&tree, &no_stops(), "/opt/volee", NOW);
    assert_eq!(found.len(), 1, "{found:?}");
    let text = &found[0].text;
    assert_eq!(found[0].what, What::Question);
    assert!(
        text.contains("\"Which port?\" (choices: 1. 8080, 2. 9090)"),
        "{text}"
    );
    assert!(text.contains("/opt/volee answer api"), "{text}");
    assert!(text.contains("For you"), "{text}");
    // Its hold runs out: the terminal asks the same question, said once.
    let mut file = File::default();
    file.record(found, NOW);
    tree.decisions.clear();
    let later = events(&tree, &no_stops(), "/opt/volee", NOW + 3_600_000);
    assert_eq!(later.len(), 1);
    assert!(later[0].key.starts_with("qt:"));
    assert_eq!(file.record(later, NOW + 3_600_000), Vec::new());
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
    let found = events(&mission_tree(asking), &no_stops(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].text.contains("in its own terminal"),
        "{}",
        found[0].text
    );
    let mut file = File::default();
    assert_eq!(file.record(found, NOW).len(), 1);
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
    let found = events(&tree, &no_stops(), "volee", NOW);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].what, What::Permission);
    let mut file = File::default();
    file.record(found, NOW);
    let parents = HashMap::from([("coord".to_owned(), Parent::Rests)]);
    assert_eq!(file.plan(&parents, true, "volee", NOW + 60_000), Vec::new());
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
            turn: None,
        },
    )]);
    let found = events(&mission_tree(failed), &stops, "volee", NOW);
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
        to_lead(events(&before, &no_stops(), "volee", NOW)),
        Vec::new()
    );
    // It rested after: the lead is told, with each worker's changes.
    let after = coordinator_tree(10_000, 30_000);
    let found = to_lead(events(&after, &no_stops(), "volee", NOW));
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
        to_lead(events(&busy, &no_stops(), "volee", NOW)),
        Vec::new()
    );
}

#[test]
fn a_turn_a_report_caused_makes_no_new_report() {
    // The coordinator was woken by the worker's report, worked and rests
    // again: its workers did nothing new, so the lead hears nothing new.
    let mut file = File::default();
    let first = coordinator_tree(10_000, 30_000);
    let said = file.record(events(&first, &no_stops(), "volee", NOW), NOW);
    assert_eq!(
        said.len(),
        2,
        "the worker to the coordinator, the coordinator to the lead"
    );
    let later = NOW + 50_000;
    let mut again = coordinator_tree(10_000, 30_000);
    again.agents[1].since = Some(later - SETTLE_MS - 1000);
    assert_eq!(
        file.record(events(&again, &no_stops(), "volee", later), later),
        Vec::new()
    );
}

fn waiting(file: &mut File, parent: &str, at: i64, what: What) -> String {
    file.counter += 1;
    let id = format!("r{}", file.counter);
    file.reports.push(Report {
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
    assert_eq!(file.plan(&rests, true, "volee", NOW + 4000), Vec::new());
    let steps = file.plan(&rests, true, "volee", NOW + 3000 + GROUP_MS);
    let [Step::Wake { parent, ids, text }] = steps.as_slice() else {
        panic!("{steps:?}");
    };
    assert_eq!(parent, "coord");
    assert_eq!(ids, &vec![first.clone(), second]);
    assert!(text.contains(&format!("({first})")) && text.starts_with("From volee"));
    // A wake that did not deliver: not again within the minute.
    file.wakes.insert("coord".to_owned(), NOW + 8000);
    file.missed(ids, "no socket");
    assert_eq!(
        file.plan(&rests, true, "volee", NOW + 8000 + 30_000),
        Vec::new()
    );
    assert_eq!(
        file.plan(&rests, true, "volee", NOW + 8000 + WAKE_EVERY_MS)
            .len(),
        1
    );
}

#[test]
fn a_busy_parent_waits_for_its_hook_and_a_stopped_one_is_resumed() {
    let mut file = File::default();
    waiting(&mut file, "coord", NOW, What::Ended);
    let at = NOW + GROUP_MS;
    let busy = HashMap::from([("coord".to_owned(), Parent::Busy)]);
    assert_eq!(file.plan(&busy, true, "volee", at), Vec::new());
    let stopped = HashMap::from([("coord".to_owned(), Parent::Stopped)]);
    assert!(matches!(
        file.plan(&stopped, true, "volee", at).as_slice(),
        [Step::Wake { .. }]
    ));
    // The person turned the wake off: the report waits for its next turn.
    assert_eq!(file.plan(&stopped, false, "volee", at), Vec::new());
}

#[test]
fn a_gone_parent_or_a_day_of_waiting_is_said_not_delivered() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    let steps = file.plan(&HashMap::new(), true, "volee", NOW + GROUP_MS);
    assert!(matches!(&steps[..], [Step::GiveUp { ids, .. }] if ids == &vec![id.clone()]));
    let busy = HashMap::from([("coord".to_owned(), Parent::Busy)]);
    let steps = file.plan(&busy, true, "volee", NOW + WAITS_MS);
    assert!(matches!(&steps[..], [Step::GiveUp { why, .. }] if why.contains("24 hours")));
    file.give_up(&[id], "gone");
    assert_eq!(file.reports[0].state, NoticeState::NotDelivered);
}

#[test]
fn three_missed_wakes_make_it_not_delivered_and_the_view_says_why() {
    let mut file = File::default();
    let id = waiting(&mut file, "coord", NOW, What::Ended);
    for _ in 0..ATTEMPTS {
        assert_eq!(
            file.view("coord", NOW).map(|v| v.state),
            Some(NoticeState::Waiting)
        );
        file.missed(std::slice::from_ref(&id), "the session has no socket");
    }
    let view = file.view("coord", NOW).expect("a report");
    assert_eq!(view.state, NoticeState::NotDelivered);
    assert_eq!(view.why.as_deref(), Some("the session has no socket"));
    assert!(file.view("lead", NOW).is_none());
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
        file.record(Vec::new(), 2);
        ((), true)
    });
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
    assert_eq!(file.plan(&parents, true, "volee", NOW + 80_000), Vec::new());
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
        },
    )]);
    let mut file = File::default();
    let first = events(
        &mission_tree(rested("api", "coord", 10_000)),
        &stops,
        "volee",
        NOW,
    );
    assert_eq!(file.record(first, NOW).len(), 1);
    // Claude Code reads it again, or its process stops: `since` moves, the
    // turn does not.
    let later = NOW + 600_000;
    let moved = events(
        &mission_tree(rested("api", "coord", 20_000)),
        &stops,
        "volee",
        later,
    );
    assert_eq!(file.record(moved, later), Vec::new());
    // A new turn is a new report.
    let next = HashMap::from([(
        "api".to_owned(),
        StopFacts {
            last_words: None,
            background_tasks: 0,
            turn: Some(57),
        },
    )]);
    let again = events(
        &mission_tree(rested("api", "coord", 20_000)),
        &next,
        "volee",
        later,
    );
    assert_eq!(file.record(again, later).len(), 1);
}
