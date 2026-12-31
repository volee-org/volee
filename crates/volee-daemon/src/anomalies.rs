//! `anomalies.list`: what is wrong between the agents, from what volee
//! already knows (ADR 0045). It only looks: nothing is stored, sent or
//! repaired. [`find`] is pure.

use std::collections::HashMap;
use std::sync::Arc;

use volee_core::state::{AgentState, InputRequest};
use volee_proto::anomaly::{Anomaly, AnomalyKind, AnomalyList};
use volee_proto::between::{AgentMessage, BetweenParams, Delivery, MAX_LIMIT};
use volee_proto::mission::display_name;
use volee_proto::notice::NoticeState;
use volee_proto::ui::{DecisionKind, Place, Snapshot, UiAgent};

use crate::error::DaemonError;
use crate::reports::{File, Report};
use crate::server::Shared;
use crate::support::blocking;

const MINUTE: i64 = 60_000;
/// A child that ended is reported within seconds, a minute at most when its
/// turn was cut, and after ten minutes when it left a task running.
const NO_REPORT_MS: i64 = 15 * MINUTE;
/// How long a question may wait before it is worth a line.
const UNANSWERED_MS: i64 = 10 * MINUTE;
/// How long an agent may wait for the person with no question asked.
const NOT_ASKED_MS: i64 = 15 * MINUTE;
/// How long a report may wait for a turn of its parent.
const WAITS_MS: i64 = 60 * MINUTE;
/// How long a listing may lag behind the hooks.
const SETTLES_MS: i64 = 5 * MINUTE;
/// A message that did not arrive is old news after this long.
const RECENT_MS: i64 = 3 * 24 * 60 * MINUTE;

/// What the events say of a session.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    prompted_at: Option<i64>,
    last_at: Option<i64>,
}

/// Answers `anomalies.list`.
pub(crate) async fn list(shared: &Arc<Shared>) -> Result<AnomalyList, DaemonError> {
    let messages = crate::between::between(
        shared,
        BetweenParams {
            limit: Some(MAX_LIMIT),
            id: None,
        },
    )
    .await?
    .messages;
    let snapshot = shared
        .ui
        .get()
        .and_then(|ui| ui.with_roles())
        .unwrap_or_default();
    let services = shared.services.get();
    let told = shared.live.now().await?.reports().enabled;
    let reports = services
        .and_then(|services| services.reports_file.clone())
        .filter(|_| told);
    let database = services.and_then(|services| services.database.clone());
    let digests = shared
        .agents
        .as_ref()
        .map(|agents| Arc::clone(agents.digests()));
    let now = shared.now();
    let asked = Arc::clone(shared);
    let anomalies = blocking(move || {
        let mut seen = HashMap::new();
        let mut told = reports.map(|path| crate::reports::read(&path));
        if let (Some(digests), Some(path)) = (digests, database) {
            let store = volee_store::Store::open(&path)?;
            if let Some(file) = &mut told {
                let launches = crate::between::launches(&store.all_launches()?);
                let hidden = crate::between::hidden(&asked, &store, &launches);
                file.reports
                    .retain(|r| !hidden(&r.child) && !hidden(&r.parent));
            }
            for agent in &snapshot.agents {
                let digest = digests.of(&store, &agent.session_id);
                let said = Seen {
                    prompted_at: digest.prompted_at,
                    last_at: digest.last.as_ref().map(|last| last.at),
                };
                seen.insert(agent.session_id.clone(), said);
            }
        }
        Ok::<_, volee_store::StoreError>(find(&snapshot, told.as_ref(), &messages, &seen, now))
    })
    .await?
    .map_err(|error| DaemonError::Unavailable(format!("cannot look for anomalies: {error}")))?;
    Ok(AnomalyList { anomalies })
}

/// `reports` is `None` when the person turned them off.
fn find(
    snapshot: &Snapshot,
    reports: Option<&File>,
    messages: &[AgentMessage],
    seen: &HashMap<String, Seen>,
    now: i64,
) -> Vec<Anomaly> {
    let mut found = Vec::new();
    for agent in &snapshot.agents {
        let facts = seen.get(&agent.session_id).copied().unwrap_or_default();
        if let Some(file) = reports {
            found.extend(unreported(snapshot, agent, file, facts, now));
        }
        found.extend(contradicted(agent, facts, now));
        found.extend(asks_in_terminal(snapshot, agent, now));
        found.extend(not_asked(agent, now));
        if let Some(notice) = &agent.role_notice
            && notice.state == NoticeState::NotDelivered
        {
            found.push(about(
                agent,
                AnomalyKind::NotDelivered,
                &format!("role:{}", notice.created_at),
                Some(notice.created_at),
                "it was never told its role".to_owned(),
            ));
        }
    }
    found.extend(unanswered(snapshot, now));
    for report in reports.into_iter().flat_map(|file| &file.reports) {
        found.extend(stuck(snapshot, report, now));
    }
    for message in messages {
        // The reports are read from their file, just above.
        if message.state == Delivery::Failed && !message.by_volee && now - message.at < RECENT_MS {
            found.push(Anomaly {
                id: format!("not-delivered:{}", message.id),
                kind: AnomalyKind::NotDelivered,
                agent: message.from.name.clone(),
                session_id: message.from.session_id.clone(),
                mission: message.mission.clone(),
                since: Some(message.at),
                what: format!("its message to {} was not sent", message.to.name),
            });
        }
    }
    found.sort_by(|a, b| {
        let at = |x: &Anomaly| x.since.unwrap_or(i64::MAX);
        (at(a), &a.id).cmp(&(at(b), &b.id))
    });
    found
}

fn about(
    agent: &UiAgent,
    kind: AnomalyKind,
    subject: &str,
    since: Option<i64>,
    what: String,
) -> Anomaly {
    Anomaly {
        id: format!("{subject}:{}", agent.session_id),
        kind,
        agent: display_name(agent),
        session_id: Some(agent.session_id.clone()),
        mission: agent.mission.clone(),
        since,
        what,
    }
}

/// An agent under another that ended its last turn, or whose session is gone,
/// and about which no report was made since it was last given something to do.
fn unreported(
    snapshot: &Snapshot,
    agent: &UiAgent,
    file: &File,
    seen: Seen,
    now: i64,
) -> Option<Anomaly> {
    let parent = agent.parent.as_ref()?;
    let parent = snapshot.agents.iter().find(|a| a.session_id == *parent)?;
    let stopped = match agent.state.as_ref() {
        Some(AgentState::Stopped | AgentState::Lost | AgentState::Failed) => true,
        Some(AgentState::Idle | AgentState::Done) => false,
        _ => return None,
    };
    let last = seen.last_at?;
    // Its workers at work or at rest say why a coordinator is quiet.
    let below = |a: &UiAgent| a.parent.as_ref() == Some(&agent.session_id) && a.alive;
    let quiet = agent.place == Place::Mission && (!stopped || snapshot.agents.iter().any(below));
    // Nothing was ever asked of it, what ended before reports were made, or
    // what the person ended themselves.
    let asked = seen.prompted_at?;
    if quiet
        || !matches!(agent.place, Place::Worker | Place::Mission)
        || agent.runs_a_subagent()
        || now - last < NO_REPORT_MS
        || file.started_at.is_none_or(|start| last < start)
        || file.ended.contains_key(&agent.session_id)
        || file.may_have_told(&agent.session_id, asked)
    {
        return None;
    }
    let what = if stopped {
        "it stopped"
    } else {
        "it ended its turn"
    };
    Some(about(
        agent,
        AnomalyKind::NoReport,
        "no-report",
        Some(last),
        format!("{what}, and {} was told nothing", display_name(parent)),
    ))
}

/// What the listing says of an agent, against its process and its hooks.
fn contradicted(agent: &UiAgent, seen: Seen, now: i64) -> Option<Anomaly> {
    let works = matches!(
        agent.state,
        Some(AgentState::Working | AgentState::Launching)
    );
    let waits = matches!(agent.state, Some(AgentState::NeedsInput { .. }));
    let settled = |at: Option<i64>| at.is_none_or(|at| now - at >= SETTLES_MS);
    let (what, since) = if !agent.alive && (works || waits) && settled(agent.since) {
        let state = if works { "working" } else { "waiting" };
        (
            format!("it is listed as {state}, but its process is gone"),
            agent.since,
        )
    } else if agent.alive
        && works
        && agent.stopped_last
        && agent.drones.iter().all(|d| d.ended_at.is_some())
        && settled(seen.last_at)
    {
        (
            "it is listed as working, but it ended its turn and runs nothing".to_owned(),
            seen.last_at,
        )
    } else {
        let why = agent.hooks_lead.as_ref()?;
        (
            format!("it waits, but volee received no hook from it: {why}"),
            agent.since,
        )
    };
    Some(about(
        agent,
        AnomalyKind::Contradiction,
        "contradiction",
        since,
        what,
    ))
}

/// An agent that waits for the person in its words: they may not know it
/// (ADR 0065). One that ended waits as well.
fn not_asked(agent: &UiAgent, now: i64) -> Option<Anomaly> {
    let wait = agent.waits_for_person.as_ref()?;
    if now - wait.since < NOT_ASKED_MS {
        return None;
    }
    let says = if wait.declared {
        "it says that it waits for the person"
    } else {
        "it seems to wait for the person"
    };
    Some(about(
        agent,
        AnomalyKind::NotAsked,
        "not-asked",
        Some(wait.since),
        format!("{says}, and asked no question: {}", wait.why),
    ))
}

/// The questions and permissions volee holds, and the questions whose hold ended
/// that it can still answer.
fn unanswered(snapshot: &Snapshot, now: i64) -> Vec<Anomaly> {
    let late = snapshot.lapsed.iter().filter(|l| l.only_there.is_none());
    snapshot
        .decisions
        .iter()
        .chain(late.map(|late| &late.card))
        .filter(|card| now - card.created_at >= UNANSWERED_MS)
        .map(|card| {
            let agent = snapshot
                .agents
                .iter()
                .find(|a| a.session_id == card.session_id);
            let what = match card.kind {
                DecisionKind::Question => "question",
                DecisionKind::Permission => "request for a permission",
            };
            Anomaly {
                id: format!("unanswered:{}", card.id),
                kind: AnomalyKind::Unanswered,
                agent: agent
                    .map(display_name)
                    .or_else(|| card.asked_by.clone())
                    .unwrap_or_else(|| card.session_id.chars().take(8).collect()),
                session_id: agent.map(|a| a.session_id.clone()),
                mission: agent.and_then(|a| a.mission.clone()),
                since: Some(card.created_at),
                what: format!("its {what} has no answer: {}", card.summary),
            }
        })
        .collect()
}

/// A question only the agent's own terminal still asks.
fn asks_in_terminal(snapshot: &Snapshot, agent: &UiAgent, now: i64) -> Option<Anomaly> {
    let asks = matches!(
        agent.state,
        Some(AgentState::NeedsInput {
            request: InputRequest::Question | InputRequest::Permission { .. }
        })
    );
    let held = |card: &volee_proto::ui::DecisionCard| {
        card.session_id == agent.session_id && !card.is_about_settings()
    };
    let since = agent.since?;
    if !asks || !agent.alive || now - since < UNANSWERED_MS || snapshot.decisions.iter().any(held) {
        return None;
    }
    Some(about(
        agent,
        AnomalyKind::Unanswered,
        "terminal",
        Some(since),
        "it waits for an answer in its own terminal; volee does not hold the question".to_owned(),
    ))
}

/// A report that did not reach its parent, or that waits for too long.
fn stuck(snapshot: &Snapshot, report: &Report, now: i64) -> Option<Anomaly> {
    let age = now - report.created_at;
    let what = match report.state {
        NoticeState::NotDelivered if age < RECENT_MS => "was not delivered",
        NoticeState::Waiting if age >= WAITS_MS => "still waits",
        // Kept for the next turn of its parent, which no wake starts any more.
        NoticeState::Waiting if report.waits_unwoken() && age < RECENT_MS => {
            "could not be handed over, and waits for its next turn"
        }
        _ => return None,
    };
    let parent = snapshot
        .agents
        .iter()
        .find(|a| a.session_id == report.parent);
    let why = report.why.as_ref();
    let why = why.map_or_else(String::new, |why| format!(" ({why})"));
    Some(Anomaly {
        id: format!("report:{}", report.id),
        kind: AnomalyKind::NotDelivered,
        agent: parent
            .map(display_name)
            .or_else(|| report.parent_name.clone())
            .unwrap_or_else(|| report.parent.chars().take(8).collect()),
        session_id: Some(report.parent.clone()),
        mission: parent.and_then(|a| a.mission.clone()),
        since: Some(report.created_at),
        what: format!("a report to it {what}: {}{why}", report.summary),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use volee_proto::between::Party;
    use volee_proto::ui::DecisionCard;

    use super::*;

    const NOW: i64 = 100 * 60 * MINUTE;

    fn agent(id: &str, place: Place, parent: Option<&str>, state: AgentState) -> UiAgent {
        UiAgent {
            session_id: id.to_owned(),
            name: Some(format!("the-{id}")),
            place,
            parent: parent.map(str::to_owned),
            mission: Some("refunds".to_owned()),
            alive: !matches!(state, AgentState::Stopped | AgentState::Lost),
            state: Some(state),
            since: Some(NOW - 30 * MINUTE),
            ..UiAgent::default()
        }
    }

    fn report(child: &str, state: &str, at: i64) -> Report {
        serde_json::from_value(json!({"id": format!("{child}{at}"), "parent": "coord",
            "child": child, "what": "ended", "summary": "it ended its turn", "text": "t",
            "created_at": at, "state": state, "why": "the socket is gone"}))
        .unwrap()
    }

    fn file(reports: Vec<Report>) -> File {
        File {
            reports,
            started_at: Some(1),
            ..File::default()
        }
    }

    /// Everybody was asked something 40 minutes ago, and was last heard 30
    /// minutes ago.
    fn look(agents: Vec<UiAgent>, file: Option<&File>) -> Vec<(AnomalyKind, String, String)> {
        let seen = agents
            .iter()
            .map(|a| {
                let seen = Seen {
                    prompted_at: Some(NOW - 40 * MINUTE),
                    last_at: Some(NOW - 30 * MINUTE),
                };
                (a.session_id.clone(), seen)
            })
            .collect();
        let snapshot = Snapshot {
            agents,
            ..Snapshot::default()
        };
        find(&snapshot, file, &[], &seen, NOW)
            .into_iter()
            .map(|a| (a.kind, a.agent, a.what))
            .collect()
    }

    fn team(worker: AgentState) -> Vec<UiAgent> {
        vec![
            agent("coord", Place::Mission, Some("lead"), AgentState::Idle),
            agent("api", Place::Worker, Some("coord"), worker),
        ]
    }

    #[test]
    fn an_agent_that_stopped_with_no_report_is_found_and_one_reported_is_not() {
        let none = file(vec![]);
        for (state, said) in [
            (
                AgentState::Stopped,
                "it stopped, and the-coord was told nothing",
            ),
            (
                AgentState::Idle,
                "it ended its turn, and the-coord was told nothing",
            ),
        ] {
            assert_eq!(
                look(team(state), Some(&none)),
                [(AnomalyKind::NoReport, "the-api".to_owned(), said.to_owned())]
            );
        }
        assert_eq!(look(team(AgentState::Working), Some(&none)), []);
        let told = file(vec![report("api", "delivered", NOW - 30 * MINUTE)]);
        assert_eq!(look(team(AgentState::Stopped), Some(&told)), []);
        // A report of an earlier turn says nothing of this one.
        let earlier = file(vec![report("api", "delivered", NOW - 50 * MINUTE)]);
        assert_eq!(look(team(AgentState::Stopped), Some(&earlier)).len(), 1);
        // It was told, and that report is let go since: nobody can say.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(crate::reports::FILE);
        crate::reports::update(&path, |kept| {
            *kept = file(vec![
                report("api", "delivered", NOW - 30 * MINUTE),
                report("coord", "delivered", NOW - 20 * MINUTE),
            ]);
            ((), true)
        })
        .unwrap();
        crate::reports::forget_old(&path, NOW).unwrap();
        let left = crate::reports::read(&path);
        assert_eq!(left.reports.len(), 1);
        assert_eq!(look(team(AgentState::Stopped), Some(&left)), []);
        // The same when the file is full, one that volee 0.22 cut included.
        let many = (0..400).map(|i| report("x", "delivered", NOW - 35 * MINUTE + i));
        let full = file(many.collect());
        assert_eq!(look(team(AgentState::Stopped), Some(&full)), []);
        // Ended by the person, older than the reports, or reports turned off.
        let mut ended = none.clone();
        ended.ended.insert("api".to_owned(), 1);
        assert_eq!(look(team(AgentState::Stopped), Some(&ended)), []);
        let mut newer = none.clone();
        newer.started_at = Some(NOW - 5 * MINUTE);
        assert_eq!(look(team(AgentState::Stopped), Some(&newer)), []);
        assert_eq!(look(team(AgentState::Stopped), None), []);
    }

    #[test]
    fn a_report_that_failed_or_waits_for_an_hour_is_found() {
        let reports = file(vec![
            report("a", "not-delivered", NOW - 2 * RECENT_MS),
            report("b", "not-delivered", NOW - 30 * 60 * MINUTE),
            report("c", "waiting", NOW - 90 * MINUTE),
            report("d", "waiting", NOW - 10 * MINUTE),
            report("api", "delivered", NOW - 20 * MINUTE),
        ]);
        let said: Vec<_> = look(team(AgentState::Idle), Some(&reports))
            .into_iter()
            .map(|(kind, agent, what)| {
                assert_eq!(kind, AnomalyKind::NotDelivered);
                assert_eq!(agent, "the-coord");
                what
            })
            .collect();
        assert_eq!(
            said,
            [
                "a report to it was not delivered: it ended its turn (the socket is gone)",
                "a report to it still waits: it ended its turn (the socket is gone)"
            ]
        );
    }

    #[test]
    fn a_message_that_was_not_sent_is_found_and_one_not_proved_read_is_not() {
        let message = |state, by_volee, at| AgentMessage {
            id: format!("event-{at}"),
            at,
            from: Party {
                name: "api".to_owned(),
                session_id: None,
            },
            to: Party {
                name: "coord".to_owned(),
                session_id: None,
            },
            state,
            by_volee,
            ..AgentMessage::default()
        };
        let messages = [
            message(Delivery::Sent, false, NOW - 9),
            message(Delivery::Failed, false, NOW - 8),
            message(Delivery::Failed, true, NOW - 7),
            message(Delivery::Failed, false, NOW - RECENT_MS),
        ];
        let found = find(&Snapshot::default(), None, &messages, &HashMap::new(), NOW);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, format!("not-delivered:event-{}", NOW - 8));
        assert_eq!(found[0].what, "its message to coord was not sent");
    }

    #[test]
    fn a_question_that_waits_is_found_where_it_waits() {
        let card = |id: &str, session: &str, age: i64| DecisionCard {
            id: id.to_owned(),
            kind: DecisionKind::Question,
            session_id: session.to_owned(),
            tool_name: "AskUserQuestion".to_owned(),
            summary: "Which color?".to_owned(),
            tool_input: json!({}),
            suggestions: vec![],
            questions: json!([]),
            created_at: NOW - age,
            expires_at: 0,
            asked_by: (session.is_empty()).then(|| "codex".to_owned()),
        };
        let asks = AgentState::NeedsInput {
            request: InputRequest::Question,
        };
        let snapshot = Snapshot {
            agents: vec![
                agent("api", Place::Own, None, asks.clone()),
                agent("web", Place::Own, None, asks),
            ],
            decisions: vec![
                card("1", "api", 11 * MINUTE),
                card("2", "", 20 * MINUTE),
                card("3", "api", 9 * MINUTE),
            ],
            ..Snapshot::default()
        };
        let found = find(&snapshot, None, &[], &HashMap::new(), NOW);
        let said: Vec<_> = found
            .iter()
            .map(|a| (a.kind, a.id.as_str(), a.agent.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (AnomalyKind::Unanswered, "terminal:web", "the-web"),
                (AnomalyKind::Unanswered, "unanswered:2", "codex"),
                (AnomalyKind::Unanswered, "unanswered:1", "the-api"),
            ]
        );
    }

    #[test]
    fn an_agent_that_waits_in_its_words_is_found_after_a_quarter_of_an_hour() {
        let waits = |id: &str, age: i64, declared| UiAgent {
            waits_for_person: Some(volee_proto::ui::WaitsForPerson {
                since: NOW - age,
                why: "I wait for your go.".to_owned(),
                declared,
            }),
            ..agent(id, Place::Own, None, AgentState::Idle)
        };
        let mut ended = waits("ended", 16 * MINUTE, true);
        ended.alive = false;
        let agents = vec![
            waits("api", 15 * MINUTE, false),
            waits("web", 14 * MINUTE, false),
            ended,
        ];
        let found = look(agents, None);
        let said: Vec<_> = found
            .iter()
            .map(|(kind, agent, what)| {
                assert_eq!(*kind, AnomalyKind::NotAsked);
                (agent.as_str(), what.as_str())
            })
            .collect();
        assert_eq!(
            said,
            [
                (
                    "the-ended",
                    "it says that it waits for the person, and asked no question: I wait for \
                     your go."
                ),
                (
                    "the-api",
                    "it seems to wait for the person, and asked no question: I wait for your go."
                ),
            ]
        );
    }

    #[test]
    fn a_question_whose_hold_ended_is_found_once_wherever_it_can_be_answered() {
        let lapsed = |only_there: Option<&str>| {
            let card = serde_json::from_value(json!({"id": "lapsed:api:7", "kind": "question",
                "session_id": "api", "tool_name": "AskUserQuestion", "summary": "Which color?",
                "tool_input": {}, "suggestions": [], "questions": [], "created_at": NOW - 20 * MINUTE, "expires_at": 0}))
            .unwrap();
            volee_proto::waits::Lapsed {
                card,
                at: NOW - 5 * MINUTE,
                only_there: only_there.map(str::to_owned),
                typed: std::collections::BTreeMap::new(),
                lost: None,
            }
        };
        let asks = AgentState::NeedsInput {
            request: InputRequest::Question,
        };
        for (lapsed, state, id) in [
            (lapsed(None), AgentState::Idle, "unanswered:lapsed:api:7"),
            (lapsed(Some("its dialog is open")), asks, "terminal:api"),
        ] {
            let snapshot = Snapshot {
                agents: vec![agent("api", Place::Own, None, state)],
                lapsed: vec![lapsed],
                ..Snapshot::default()
            };
            let found = find(&snapshot, None, &[], &HashMap::new(), NOW);
            let ids: Vec<_> = found.iter().map(|a| a.id.as_str()).collect();
            assert_eq!(ids, [id]);
        }
    }

    #[test]
    fn a_state_the_process_or_the_hooks_deny_is_found() {
        let working = || agent("api", Place::Own, None, AgentState::Working);
        assert_eq!(look(vec![working()], None), []);
        let mut gone = working();
        gone.alive = false;
        let mut frozen = working();
        frozen.stopped_last = true;
        let mut mute = agent("api", Place::Own, None, AgentState::Idle);
        mute.hooks_lead = Some("no hook is set".to_owned());
        for (agent, word) in [
            (gone, "process is gone"),
            (frozen, "runs nothing"),
            (mute, "no hook"),
        ] {
            let found = look(vec![agent], None);
            assert_eq!(found.len(), 1, "{word}");
            assert_eq!(found[0].0, AnomalyKind::Contradiction);
            assert!(found[0].2.contains(word), "{}", found[0].2);
        }
    }
}
