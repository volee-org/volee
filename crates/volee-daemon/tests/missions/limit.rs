//! The limit of the subscription (ADR 0094, point 6): what is next waits while it is near,
//! and nobody at work is stopped.

use volee_core::practice::QUOTA_STOP;
use volee_proto::limit::{LimitLetGo, LimitSeen, Seen, Window};
use volee_proto::share::LetGo;

use super::*;

/// An agent of this account said that `used` % of the five hours is used.
async fn seen(world: &World, used: u8, mark: u64) {
    let account = volee_harness::status_line::account(|name| std::env::var_os(name)).unwrap();
    let resets_at = now().plus_millis(3_600_000).as_millis();
    let seen = Seen {
        account,
        mark: Some(mark),
        five_hour: Some(Window { used, resets_at }),
        seven_day: None,
    };
    world.client.call::<LimitSeen>(seen).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_next_action_waits_while_the_limit_is_near_until_the_person_lets_it_go() {
    let world = start().await;
    world.practice(Some(QUOTA_STOP), Position::LookAfter).await;
    let boss = world.lead("boss").await;
    let agent = world.process.id();
    let folder = {
        let _by = common::run_by(boss);
        let given = world.launched("cart", Some("boss"), agent).await;
        let asked = world.act("cart", ask("Two")).await;
        assert!(asked.ok && asked.launch.is_none(), "{asked:?}");
        given.seat.unwrap().folder
    };
    world.hook("cart", "UserPromptSubmit").await;
    world.list("cart", &folder, AgentState::Working, agent);
    seen(&world, 82, 1).await;
    let near = |s: &Snapshot| s.limit.as_ref().is_some_and(|l| l.near.is_some());
    world.snapshot(near).await;
    // The agent at work goes on to its end: only what comes next waits.
    {
        let _by = common::run_by(agent);
        let done = world.done("Result 1", &[], Some(("cart", 1))).await;
        assert!(done.ok, "{done:?}");
    }
    world.hook_with("cart", "Stop", "Result 1").await;
    world.list("cart", &folder, AgentState::Idle, agent);
    let held = |s: &Snapshot| s.limit.as_ref().is_some_and(|l| !l.held.is_empty());
    let said = world.snapshot(held).await.limit.unwrap();
    assert_eq!(said.held[0].mission.as_deref(), Some("cart"));
    assert_eq!(said.held[0].action, Some(2));
    assert!(said.held[0].until > now().as_millis());
    // An agent cannot let it go; the person can, and it is given then.
    let all = || LetGo { mission: None };
    {
        let _by = common::run_by(boss);
        let refused = world.client.call::<LimitLetGo>(all()).await;
        assert!(!refused.is_ok_and(|done| done.ok), "an agent let it go");
    }
    let done = world.client.call::<LimitLetGo>(all()).await.unwrap();
    assert!(done.ok, "{done:?}");
    world.heard("action 2 of your mission").await;
    let empty = |s: &Snapshot| s.limit.as_ref().is_some_and(|l| l.held.is_empty());
    world.snapshot(empty).await;
}
