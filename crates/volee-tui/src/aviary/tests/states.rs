//! The state of a bird is what the list says of its agent.

use volee_proto::ui::AsksAbove;

use super::*;

fn bird(app: &App, id: &str) -> State {
    app.bird_state(app.agent(id).expect("listed"))
}

/// What an agent wrote without a commit is to read in the Tree, and its bird has the egg.
#[test]
fn a_result_without_a_commit_is_to_read_on_its_bird_too() {
    for alive in [true, false] {
        let mut facts = missions();
        agent(&mut facts, "login-times").alive = alive;
        let mut app = app(facts);
        let status = |app: &App| app.own_status(app.agent("login-times").expect("listed"));
        assert_eq!(status(&app), Status::Result, "{alive}");
        assert_eq!(bird(&app, "login-times"), State::Finished, "{alive}");
        // Once read, it rests.
        app.result_is_read("login-times", 1);
        assert!(!status(&app).is_to_read(), "{alive}");
        if app.perches(app.agent("login-times").expect("listed")) {
            assert_eq!(bird(&app, "login-times"), State::Resting, "{alive}");
        }
    }
}

/// It waits for the agent above it, not for the person: it neither sleeps nor calls.
#[test]
fn one_that_asked_the_agent_above_it_does_not_sleep() {
    for alive in [true, false] {
        let mut facts = snapshot();
        facts.decisions.clear();
        let (id, chief) = worker(&facts);
        let one = agent(&mut facts, &id);
        one.alive = alive;
        one.state = Some(AgentState::Idle);
        one.asks_above = Some(AsksAbove {
            since: NOW,
            why: "Which status for a partial refund?".to_owned(),
            offer: false,
        });
        let app = app(facts);
        let of = |id: &str| app.agent(id).expect("listed");
        assert_eq!(app.own_status(of(&id)), Status::AsksAbove, "{alive}");
        assert_eq!(bird(&app, &id), State::Awake, "{alive}");
        assert!(!bird(&app, &id).needs_you(), "{alive}");
        // The bottom line has the words of the list.
        let said = app.words(of(&id), Status::AsksAbove);
        assert_eq!(member_of(&app, &id).words, Some(said), "{alive}");
        assert_ne!(chief, id);
    }
}

/// Nothing to do itself while one under it waits: the one that waits calls, not its coordinator.
#[test]
fn a_coordinator_whose_worker_waits_rests_and_the_worker_calls() {
    let mut facts = snapshot();
    facts.decisions.clear();
    let (id, chief) = worker(&facts);
    let above = agent(&mut facts, &chief);
    (above.state, above.finished) = (Some(AgentState::Idle), false);
    (above.merged_commit, above.changes) = (None, None);
    let request = InputRequest::Question;
    agent(&mut facts, &id).state = Some(AgentState::NeedsInput { request });
    let app = app(facts);
    let status = app.status(app.agent(&chief).expect("listed"));
    assert!(matches!(status, Status::Waits(_)), "{status:?}");
    assert_eq!(bird(&app, &chief), State::Resting);
    assert_eq!(bird(&app, &id), State::Waiting);
}
