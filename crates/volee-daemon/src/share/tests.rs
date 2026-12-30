use volee_proto::ui::{Drone, UiAgent};
use volee_proto::work::Action;

use super::*;

const NOW: i64 = 1_000_000;
const MIN: i64 = 60_000;

fn agent(commands: &[&str]) -> UiAgent {
    UiAgent {
        alive: true,
        drones: commands
            .iter()
            .map(|command| Drone {
                source: DroneSource::Command,
                command: Some((*command).to_owned()),
                ..Drone::default()
            })
            .collect(),
        ..UiAgent::default()
    }
}

fn picture(agents: Vec<UiAgent>) -> Snapshot {
    Snapshot {
        updated_at: Some(NOW),
        agents,
        ..Snapshot::default()
    }
}

fn values(first: First) -> Values {
    Values {
        first,
        ..Values::default()
    }
}

/// A state where volee holds for the missions named, with `runs` seen.
fn state(runs: u32, chosen: &[&str]) -> State {
    let mut state = State {
        chosen: chosen.iter().map(|name| (*name).to_owned()).collect(),
        ..State::default()
    };
    state.look(Some(runs), NOW);
    state
}

fn missions(gone: &[(Held, Why)]) -> Vec<(&str, Why)> {
    let all = gone.iter();
    all.map(|(held, why)| (held.mission.as_str(), *why))
        .collect()
}

#[test]
fn whole_runs_are_counted_from_the_commands_agents_wait_for() {
    let whole = "cargo nextest run --workspace --all-features --locked";
    let snapshot = picture(vec![
        // A pipe hides the result, not the run.
        agent(&[&format!("{whole} 2>&1 | tail -5")]),
        agent(&[whole, "cargo build"]),
        agent(&["cd api && cargo test --workspace 2>/dev/null; echo $?"]),
        // A part of the tests is not a whole run.
        agent(&["cargo nextest run -p volee-core"]),
    ]);
    assert_eq!(runs(&snapshot), Some(3));
}

#[test]
fn what_ended_or_is_not_a_command_of_an_agent_is_not_counted() {
    let whole = "cargo test --workspace";
    let mut ended = agent(&[whole]);
    ended.drones[0].ended_at = Some(NOW);
    let mut program = agent(&[whole]);
    program.drones[0].source = DroneSource::Program;
    let mut gone = agent(&[whole]);
    gone.alive = false;
    assert_eq!(runs(&picture(vec![ended, program, gone])), Some(0));
}

#[test]
fn a_picture_in_doubt_counts_nothing() {
    let mut snapshot = picture(vec![agent(&["cargo test --workspace"])]);
    snapshot.error = Some("claude agents failed".to_owned());
    assert_eq!(runs(&snapshot), None);
    assert_eq!(runs(&Snapshot::default()), None);
}

#[test]
fn nothing_is_shown_under_two_runs() {
    assert_eq!(state(0, &[]).view(), None);
    assert_eq!(state(1, &["cart"]).view(), None);
    let two = state(2, &[]).view().unwrap();
    assert_eq!((two.runs, two.since, two.held.len()), (2, Some(NOW), 0));
}

#[test]
fn since_when_they_are_several_is_kept_until_they_are_not() {
    let mut state = state(2, &[]);
    state.look(Some(3), NOW + MIN);
    assert_eq!(state.view().unwrap().since, Some(NOW));
    state.look(Some(1), NOW + 2 * MIN);
    state.look(Some(2), NOW + 3 * MIN);
    assert_eq!(state.view().unwrap().since, Some(NOW + 3 * MIN));
}

#[test]
fn an_action_waits_only_where_the_person_chose_and_from_the_value() {
    let all = values(First::Nobody);
    let mut calm = state(1, &["cart"]);
    // Not chosen: it goes, and an advice may say it.
    let mut state = state(2, &["cart"]);
    assert_eq!(state.keep(&all, "blog", 1, NOW), Keep::Go);
    assert_eq!(state.passing.get("blog"), Some(&NOW));
    // Chosen, and as many runs as the value.
    assert_eq!(state.keep(&all, "cart", 3, NOW), Keep::New(2));
    assert_eq!(state.keep(&all, "cart", 3, NOW + 1), Keep::Held);
    let held = state.view().unwrap().held;
    assert_eq!(held.len(), 1);
    assert_eq!((held[0].since, held[0].until), (NOW, NOW + HOLD_MAX_MS));
    // Fewer runs than the value: nothing is held.
    assert_eq!(calm.keep(&all, "cart", 3, NOW), Keep::Go);
    assert!(calm.passing.is_empty());
}

#[test]
fn a_value_of_zero_and_runs_nobody_can_count_hold_nothing() {
    let never = Values {
        at_once: 0,
        ..Values::default()
    };
    assert_eq!(state(5, &["cart"]).keep(&never, "cart", 1, NOW), Keep::Go);
    let mut unknown = state(5, &["cart"]);
    unknown.look(None, NOW);
    let all = Values::default();
    assert_eq!(unknown.keep(&all, "cart", 1, NOW), Keep::Go);
}

#[test]
fn with_no_order_every_held_action_goes_on_when_a_run_ends() {
    let all = values(First::Nobody);
    let mut state = state(2, &["cart", "blog"]);
    state.keep(&all, "cart", 1, NOW);
    state.keep(&all, "blog", 4, NOW + 1);
    assert_eq!(state.release(&all, NOW + MIN), []);
    state.look(Some(1), NOW + 2 * MIN);
    let gone = state.release(&all, NOW + 2 * MIN);
    assert_eq!(
        missions(&gone),
        [("cart", Why::Ended), ("blog", Why::Ended)]
    );
    assert_eq!(state.view(), None);
    // The keeper gives it now, and it is not held again.
    assert_eq!(state.keep(&all, "cart", 1, NOW + 2 * MIN), Keep::Go);
}

#[test]
fn nearest_to_the_end_goes_first_then_one_more_a_minute() {
    let all = values(First::Nearest);
    let mut state = state(2, &["long", "short", "mid"]);
    state.left = [("long", 5), ("short", 1), ("mid", 3)]
        .into_iter()
        .map(|(name, left)| (name.to_owned(), left))
        .collect();
    for (id, name) in ["long", "short", "mid"].into_iter().enumerate() {
        let id = u32::try_from(id).unwrap();
        assert_eq!(state.keep(&all, name, id, NOW), Keep::New(2));
    }
    state.look(Some(1), NOW + MIN);
    let first = state.release(&all, NOW + MIN);
    assert_eq!(missions(&first), [("short", Why::Turn)]);
    // Not two in the same minute.
    assert_eq!(state.release(&all, NOW + MIN + 1_000), []);
    let second = state.release(&all, NOW + 2 * MIN);
    assert_eq!(missions(&second), [("mid", Why::Turn)]);
    let third = state.release(&all, NOW + 3 * MIN);
    assert_eq!(missions(&third), [("long", Why::Turn)]);
}

#[test]
fn by_hand_nothing_goes_on_by_itself_before_the_longest_hold() {
    let all = values(First::ByHand);
    let mut state = state(2, &["cart", "blog"]);
    state.keep(&all, "cart", 1, NOW);
    state.keep(&all, "blog", 2, NOW);
    state.look(Some(0), NOW + MIN);
    assert_eq!(state.release(&all, NOW + MIN), []);
    // The key of the person.
    let gone = state.let_go(Some("blog"));
    assert_eq!(gone.len(), 1);
    assert_eq!(gone[0].mission, "blog");
    // And the bound for the other, whatever runs.
    let late = NOW + HOLD_MAX_MS;
    assert_eq!(state.release(&all, late - 1), []);
    assert_eq!(missions(&state.release(&all, late)), [("cart", Why::Bound)]);
}

#[test]
fn no_hold_outlives_its_bound_while_the_runs_stay() {
    let all = values(First::Nobody);
    let mut state = state(3, &["cart"]);
    state.keep(&all, "cart", 1, NOW);
    let late = NOW + HOLD_MAX_MS;
    let gone = state.release(&all, late);
    assert_eq!(missions(&gone), [("cart", Why::Bound)]);
    // Still three runs: the same action is not held a second time.
    assert_eq!(state.keep(&all, "cart", 1, late + 1), Keep::Go);
    // Nor another one of that mission, among the same runs.
    assert_eq!(state.keep(&all, "cart", 2, late + 1), Keep::Go);
}

#[test]
fn what_the_person_lets_go_is_not_held_again() {
    let all = values(First::Nobody);
    let mut state = state(2, &["cart"]);
    state.keep(&all, "cart", 1, NOW);
    assert_eq!(state.let_go(None).len(), 1);
    assert_eq!(state.let_go(Some("cart")), []);
    assert_eq!(state.keep(&all, "cart", 1, NOW + 1), Keep::Go);
}

#[test]
fn runs_that_cannot_be_counted_and_a_setting_taken_back_end_a_hold() {
    let all = values(First::ByHand);
    let mut state = state(2, &["cart", "blog"]);
    state.keep(&all, "cart", 1, NOW);
    state.keep(&all, "blog", 2, NOW);
    state.chosen.remove("blog");
    assert_eq!(
        missions(&state.release(&all, NOW + 1)),
        [("blog", Why::Setting)]
    );
    state.look(None, NOW + 2);
    assert_eq!(
        missions(&state.release(&all, NOW + 2)),
        [("cart", Why::Unknown)]
    );
    assert_eq!(state.view(), None);
}

#[test]
fn a_yes_holds_the_mission_while_the_runs_are_that_many() {
    let share = Share::new(values(First::Nobody));
    assert!(share.say_yes("cart").is_err(), "nothing runs");
    share.state().look(Some(2), NOW);
    share.state().keep(&share.values(), "cart", 1, NOW);
    assert_eq!(share.passing(), [("cart".to_owned(), 2, NOW)]);
    assert!(share.say_yes("cart").unwrap().contains("15 min at most"));
    assert_eq!(share.passing(), []);
    assert_eq!(
        share.state().keep(&share.values(), "cart", 2, NOW),
        Keep::New(2)
    );
    // The runs end: the action goes on, and the yes is over.
    share.state().look(Some(0), NOW + MIN);
    assert_eq!(share.release(NOW + MIN).len(), 1);
    share.state().look(Some(2), NOW + 2 * MIN);
    assert_eq!(
        share
            .state()
            .keep(&share.values(), "cart", 3, NOW + 2 * MIN),
        Keep::Go
    );
}

#[test]
fn what_the_person_started_themselves_is_never_held() {
    let share = Share::new(Values::default());
    share.choose(["cart".to_owned()].into(), HashMap::new());
    share.state().look(Some(2), NOW);
    let action = |id: u32, by: Option<Asker>| Action {
        id,
        goal: "ship the cart".to_owned(),
        started_by: by,
        ..Action::default()
    };
    let mission = LaunchRecord {
        mission: Some("cart".to_owned()),
        actions: vec![action(1, Some(Asker::default())), action(2, None)],
        ..LaunchRecord::default()
    };
    assert!(Asker::default().is_person());
    assert_eq!(share.holds(&mission, 1, NOW), (false, None));
    let (held, said) = share.holds(&mission, 2, NOW);
    let said = said.unwrap();
    assert!(held);
    assert!(said.contains("#2, ship the cart"), "{said}");
    assert!(
        said.contains("at least 2 whole test runs at once"),
        "{said}"
    );
    assert!(said.contains("15 min at most"), "{said}");
    assert!(said.contains("No command is delayed or stopped"), "{said}");
    // Said once.
    assert_eq!(share.holds(&mission, 2, NOW + 1), (true, None));
    // An action nobody knows, and a launch that is no mission, hold nothing.
    assert_eq!(share.holds(&mission, 9, NOW), (false, None));
    assert_eq!(share.holds(&LaunchRecord::default(), 2, NOW), (false, None));
}

#[test]
fn a_trial_lowers_the_longest_hold_and_never_raises_it() {
    let config = volee_config::Share::default();
    let read = |said: &'static str| Values::read(config, move |_| Some(said.to_owned()));
    assert_eq!(Values::read(config, |_| None), Values::default());
    assert_eq!(read("20").hold_max_ms, 20_000);
    assert_eq!(read("7200").hold_max_ms, HOLD_MAX_MS);
    assert_eq!(read("soon").hold_max_ms, HOLD_MAX_MS);
    let theirs = volee_config::Share {
        at_once: 3,
        first: volee_config::First::Nearest,
    };
    let values = Values::read(theirs, |_| None);
    assert_eq!((values.at_once, values.first), (3, First::Nearest));
}

#[test]
fn a_duration_is_said_in_minutes_or_seconds() {
    assert_eq!(lasted(HOLD_MAX_MS), "15 min");
    assert_eq!(lasted(40_000), "40 s");
}

const WHOLE: &str = "cargo test --workspace";

/// A daemon that holds for `cart`, with the runs of `commands` in its picture.
fn holding(commands: &[&str]) -> (Share, LaunchRecord) {
    let share = Share::new(Values::default());
    share.choose(["cart".to_owned()].into(), HashMap::new());
    let runners = commands.iter().map(|command| agent(&[command])).collect();
    share.look(&picture(runners), NOW);
    let action = |id: u32| Action {
        id,
        goal: "ship the cart".to_owned(),
        ..Action::default()
    };
    let mission = LaunchRecord {
        mission: Some("cart".to_owned()),
        actions: vec![action(1), action(2), action(3)],
        ..LaunchRecord::default()
    };
    (share, mission)
}

/// The round that writes the Journal may come minutes late: the keeper and
/// the picture read the bound themselves.
#[test]
fn the_keeper_and_the_picture_judge_the_bound_with_no_other_round() {
    let (share, mission) = holding(&[WHOLE, WHOLE]);
    assert!(share.holds(&mission, 1, NOW).0);
    assert!(share.holds(&mission, 1, NOW + HOLD_MAX_MS - 1).0);
    assert_eq!(share.holds(&mission, 1, NOW + HOLD_MAX_MS), (false, None));
    // The Journal still gets its line, once.
    let said = share.release(NOW + HOLD_MAX_MS + MIN);
    assert_eq!(said.len(), 1);
    assert!(said[0].1.contains("15 min"), "{}", said[0].1);
    assert_eq!(share.release(NOW + HOLD_MAX_MS + MIN), []);

    let (share, mission) = holding(&[WHOLE, WHOLE]);
    assert!(share.holds(&mission, 1, NOW).0);
    let runners = vec![agent(&[WHOLE]), agent(&[WHOLE])];
    let shown = share.look(&picture(runners), NOW + HOLD_MAX_MS).unwrap();
    assert_eq!(shown.held, [], "no hold is shown past its bound");
}

#[test]
fn the_keeper_lets_it_go_as_soon_as_a_picture_counts_fewer_runs() {
    let (share, mission) = holding(&[WHOLE, WHOLE]);
    assert!(share.holds(&mission, 1, NOW).0);
    assert_eq!(share.look(&picture(vec![agent(&[WHOLE])]), NOW + MIN), None);
    assert_eq!(share.holds(&mission, 1, NOW + MIN), (false, None));
    assert_eq!(share.release(NOW + 5 * MIN).len(), 1);
}

/// A run whose end volee never saw is counted for ever: it costs a mission
/// one hold, not one for each of its actions.
#[test]
fn a_mission_held_to_the_bound_is_not_held_again_by_the_same_runs() {
    let all = values(First::Nobody);
    let mut state = state(3, &["cart", "blog"]);
    state.keep(&all, "cart", 1, NOW);
    let late = NOW + HOLD_MAX_MS;
    assert_eq!(missions(&state.release(&all, late)), [("cart", Why::Bound)]);
    assert_eq!(state.keep(&all, "cart", 2, late + 1), Keep::Go);
    // Another mission has its own wait.
    assert_eq!(state.keep(&all, "blog", 1, late + 1), Keep::New(3));
    // Fewer runs, then as many again: other runs, another wait.
    state.look(Some(0), late + MIN);
    state.release(&all, late + MIN);
    state.look(Some(3), late + 2 * MIN);
    assert_eq!(state.keep(&all, "cart", 3, late + 2 * MIN), Keep::New(3));
}

#[test]
fn a_yes_is_over_when_the_runs_cannot_be_counted() {
    let all = values(First::Nobody);
    let share = Share::new(all);
    share.state().look(Some(2), NOW);
    share.state().keep(&all, "cart", 1, NOW);
    share.say_yes("cart").unwrap();
    assert_eq!(share.state().keep(&all, "cart", 2, NOW), Keep::New(2));
    share.state().look(None, NOW + MIN);
    assert_eq!(share.release(NOW + MIN).len(), 1);
    share.state().look(Some(2), NOW + 2 * MIN);
    assert_eq!(
        share.state().keep(&all, "cart", 3, NOW + 2 * MIN),
        Keep::Go,
        "the yes was for the runs of then"
    );
}

#[test]
fn the_values_follow_the_setting_with_no_restart() {
    let (share, mission) = holding(&[WHOLE, WHOLE]);
    share.set(volee_config::Share {
        at_once: 3,
        first: volee_config::First::ByHand,
    });
    assert_eq!(share.holds(&mission, 1, NOW), (false, None));
    share.set(volee_config::Share::default());
    assert!(share.holds(&mission, 2, NOW).0);
}
