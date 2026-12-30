//! The work an agent still holds goes to another mission, with the agent
//! (ADR 0085): real repositories, the daemon and its socket, no agent.

use volee_proto::hand::{HandOverParams, MissionHandOver};

use super::*;

/// What the hook of `id` is answered, as Claude Code reads it.
async fn hears(world: &World, id: &str) -> String {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let message = hook_of(world.addr, id, &world.repo, "UserPromptSubmit", "go");
    let mut stream = TcpStream::connect(world.addr).await.unwrap();
    stream.write_all(message.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

async fn hand(world: &World, agent: &str, to: Option<&str>, back: bool) -> Acted {
    let params = HandOverParams {
        agent: agent.to_owned(),
        to: to.map(str::to_owned),
        back,
        ..HandOverParams::default()
    };
    world.client.call::<MissionHandOver>(params).await.unwrap()
}

fn commit(folder: &Path, file: &str, text: &str) -> String {
    std::fs::write(folder.join(file), text).unwrap();
    git(folder, &["add", "."]);
    git(folder, &["commit", "-qm", file]);
    git(folder, &["rev-parse", "HEAD"]).trim().to_owned()
}

fn refs(world: &World) -> String {
    git(
        &world.repo,
        &["for-each-ref", "--format=%(refname) %(objectname)"],
    )
}

/// The mission `cart` with its first agent, and `web`, a second worker in a
/// worktree of its own, at rest with its action done. The process of `web`
/// and its folder.
async fn cart_and_web(world: &World) -> (u32, PathBuf) {
    let first = common::a_process();
    world.launched("cart", None, first).await;
    let pid = common::a_process();
    let web = LaunchRecord {
        mission: Some("cart".to_owned()),
        ..world.worker("web")
    };
    let seat = world.seat(web).await.unwrap().seat.unwrap();
    assert!(seat.own);
    let path = seat.folder.to_str().unwrap();
    git(
        &world.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "worktree-web",
            path,
            &seat.branch,
        ],
    );
    world.list("web", &seat.folder, AgentState::Idle, pid);
    world.came("web", pid).await;
    let doing = |m: &MissionCard| step(m, 2) == Some(Step::Doing);
    world.mission("cart", doing).await;
    (pid, seat.folder)
}

async fn says_done(world: &World, pid: u32, action: (&str, u32)) {
    let _by = common::run_by(pid);
    let said = world.done("Right", &[], Some(action)).await;
    assert!(said.ok, "{said:?}");
}

async fn deliver(world: &World, pid: u32) -> volee_proto::trees::Delivered {
    let _by = common::run_by(pid);
    let said = world
        .client
        .call::<MissionDeliver>(DeliverParams::default());
    said.await.unwrap()
}

fn mission_of(snapshot: &Snapshot, id: &str) -> Option<String> {
    let mut agents = snapshot.agents.iter();
    agents.find(|a| a.session_id == id)?.mission.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[allow(clippy::too_many_lines)] // one story, from the hand over to the delivery
async fn an_agent_and_its_commits_go_to_another_mission_and_no_commit_moves() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    let tip = commit(&folder, "web.rs", "1\n");
    // It still does its action: it is not handed over.
    world.launched("pay", None, common::a_process()).await;
    let said = hand(&world, "web", Some("pay"), false).await;
    assert!(
        !said.ok && said.message.contains("still does action 2"),
        "{said:?}"
    );
    says_done(&world, pid, ("cart", 2)).await;
    // The mission it would go to moved on meanwhile.
    let pay = commit_in(&world, "pay").await;
    let before = refs(&world);
    // Said first, and nothing changes.
    let params = HandOverParams {
        agent: "web".to_owned(),
        dry_run: true,
        ..HandOverParams::default()
    };
    let dry = world.client.call::<MissionHandOver>(params).await.unwrap();
    assert!(
        dry.ok && dry.message.starts_with("Would hand web over to pay"),
        "{dry:?}"
    );
    assert!(
        dry.message.contains("the only other open mission"),
        "{dry:?}"
    );
    assert!(dry.message.contains("only on this machine"), "{dry:?}");
    let now = world.snapshot(|_| true).await;
    assert_eq!(mission_of(&now, "web").as_deref(), Some("cart"));

    let said = hand(&world, "web", None, false).await;
    assert!(said.ok, "{said:?}");
    for words in [
        "Handed web over to pay",
        "web holds 1 commit that cart did not get",
        "No commit moved",
        "mission handover web --back",
    ] {
        assert!(said.message.contains(words), "{words}: {said:?}");
    }
    // Not one ref moved, and its folder is as it was.
    assert_eq!(refs(&world), before);
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), tip);
    let now = world
        .snapshot(|s| mission_of(s, "web").as_deref() == Some("pay"))
        .await;
    let web = now.agents.iter().find(|a| a.session_id == "web").unwrap();
    assert_eq!(web.place, Place::Worker);
    // Its action there is in its hands already: no letter takes it there.
    let card = world.mission("pay", |m| m.actions.len() == 2).await;
    let given = of(&card, 2);
    assert_eq!(given.state, Step::Doing);
    assert_eq!(given.agent.as_deref(), Some("web"));
    assert!(
        given
            .goal
            .starts_with("Deliver what web left of cart: 1 commit"),
        "{given:?}"
    );
    assert_eq!(web.action, Some(2));
    tokio::time::sleep(Duration::from_millis(600)).await;
    let read = world.said.lock().unwrap().clone();
    assert!(
        !read.iter().any(|line| line.contains("Deliver what web")),
        "{read:#?}"
    );
    // Twice is refused, and says where it went.
    let again = hand(&world, "web", Some("pay"), false).await;
    assert!(
        !again.ok && again.message.contains("handed over to pay already"),
        "{again:?}"
    );

    // It reads it once, at its next step.
    let heard = hears(&world, "web").await;
    for words in [
        "worker of the mission",
        "git merge mission/pay",
        "--action pay/2",
    ] {
        assert!(heard.contains(words), "{words}: {heard}");
    }
    assert!(!hears(&world, "web").await.contains("git merge mission/pay"));

    // It delivers by its ordinary way, and is told to merge, never to rebase.
    let refused = deliver(&world, pid).await;
    assert!(
        !refused.ok && refused.message.contains("git merge mission/pay"),
        "{refused:?}"
    );
    assert!(refused.message.contains("never a rebase"), "{refused:?}");
    git(&folder, &["merge", "-q", "--no-edit", "mission/pay"]);
    let delivered = deliver(&world, pid).await;
    assert!(
        delivered.ok && delivered.message.contains("Delivered into mission/pay"),
        "{delivered:?}"
    );
    let tip_now = git(&folder, &["rev-parse", "HEAD"]);
    assert_eq!(git(&pay, &["rev-parse", "HEAD"]), tip_now);
    // The commit it held is the same one, in the branch of the other mission.
    git(
        &world.repo,
        &["merge-base", "--is-ancestor", &tip, "mission/pay"],
    );
    says_done(&world, pid, ("pay", 2)).await;
    world
        .mission("pay", |m| step(m, 2) == Some(Step::Done))
        .await;

    // Closing the mission it left leaves it where it is now.
    world.close("cart").await.unwrap();
    let now = world
        .snapshot(|s| {
            s.missions
                .iter()
                .all(|m| m.name != "cart" || m.closed_on.is_some())
        })
        .await;
    assert_eq!(mission_of(&now, "web").as_deref(), Some("pay"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_hand_over_is_taken_back_and_the_launch_is_as_it_was() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    commit(&folder, "web.rs", "1\n");
    says_done(&world, pid, ("cart", 2)).await;
    world.launched("pay", None, common::a_process()).await;
    let seat_of = |world: &World| {
        let bodies = world.store.open_launches().unwrap().into_iter();
        let mut all = bodies.map(|body| serde_json::from_str::<LaunchRecord>(&body).unwrap());
        all.find(|l| l.id == "web").unwrap()
    };
    let was = seat_of(&world);
    // Nothing to go back to yet.
    let said = hand(&world, "web", None, true).await;
    assert!(
        !said.ok && said.message.contains("was not handed over"),
        "{said:?}"
    );
    assert!(hand(&world, "web", Some("pay"), false).await.ok);
    world.mission("pay", |m| m.actions.len() == 2).await;
    let before = refs(&world);
    let said = hand(&world, "web", None, true).await;
    assert!(
        said.ok && said.message.contains("web is a worker of cart again"),
        "{said:?}"
    );
    world
        .snapshot(|s| mission_of(s, "web").as_deref() == Some("cart"))
        .await;
    let now = seat_of(&world);
    assert_eq!(
        (&now.mission, &now.seat, &now.parent, &now.handed),
        (&was.mission, &was.seat, &was.parent, &None)
    );
    assert!(
        now.taken_back.is_some(),
        "volee would hand it over again by itself"
    );
    // Its action there is gone, and no ref moved.
    world.mission("pay", |m| m.actions.len() == 1).await;
    assert_eq!(refs(&world), before);
    // The last word only: it is not told that it was handed over.
    let heard = hears(&world, "web").await;
    assert!(heard.contains("took your hand over back"), "{heard}");
    assert!(!heard.contains("git merge mission/pay"), "{heard}");
    // And it delivers into its own mission again.
    let delivered = deliver(&world, pid).await;
    assert!(
        delivered.ok && delivered.message.contains("mission/cart"),
        "{delivered:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_refusal_says_why_and_changes_nothing() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    says_done(&world, pid, ("cart", 2)).await;
    // Nothing is left.
    let said = hand(&world, "web", None, false).await;
    assert!(
        !said.ok && said.message.contains("holds nothing"),
        "{said:?}"
    );
    commit(&folder, "web.rs", "1\n");
    // Nowhere to go.
    let said = hand(&world, "web", None, false).await;
    assert!(
        !said.ok && said.message.contains("no other open mission"),
        "{said:?}"
    );
    for (name, why) in [
        ("cart", "of the mission cart already"),
        ("nowhere", "no open mission is called nowhere"),
    ] {
        let said = hand(&world, "web", Some(name), false).await;
        assert!(!said.ok && said.message.contains(why), "{said:?}");
    }
    // A mission whose branch has all of it already is nowhere to hand it over to.
    world.launched("old", None, common::a_process()).await;
    let old = world.mission("old", |m| !m.trees.is_empty()).await;
    git(
        &old.trees[0].folder,
        &["merge", "-q", "--no-edit", "worktree-web"],
    );
    let said = hand(&world, "web", None, false).await;
    assert!(
        !said.ok && said.message.contains("no other open mission"),
        "{said:?}"
    );
    world.launched("pay", None, common::a_process()).await;
    world.launched("ship", None, common::a_process()).await;
    // Two can take it, and nothing says which.
    let said = hand(&world, "web", None, false).await;
    assert!(
        !said.ok && said.message.contains("pay, ship could each take it"),
        "{said:?}"
    );
    // At work, it is not handed over.
    world.list("web", &folder, AgentState::Working, pid);
    world
        .snapshot(|s| {
            s.agents
                .iter()
                .any(|a| a.session_id == "web" && a.state == Some(AgentState::Working))
        })
        .await;
    let said = hand(&world, "web", Some("pay"), false).await;
    assert!(
        !said.ok
            && said
                .message
                .contains("web works: an agent is handed over only at rest"),
        "{said:?}"
    );
    // Nobody but the person, or a lead above both, hands over.
    world.list("web", &folder, AgentState::Idle, pid);
    world
        .snapshot(|s| {
            s.agents
                .iter()
                .any(|a| a.session_id == "web" && a.state == Some(AgentState::Idle))
        })
        .await;
    {
        let _by = common::run_by(pid);
        let said = hand(&world, "web", Some("pay"), false).await;
        assert!(
            !said.ok && said.message.contains("refused: only"),
            "{said:?}"
        );
    }
    let now = world.snapshot(|_| true).await;
    assert_eq!(mission_of(&now, "web").as_deref(), Some("cart"));
    // A word of the person in an action there proves nothing: it is said, quoted.
    let asked = world.act("ship", ask("Take over what cart left")).await;
    assert!(asked.ok, "{asked:?}");
    let params = HandOverParams {
        agent: "web".to_owned(),
        dry_run: true,
        ..HandOverParams::default()
    };
    let dry = world.client.call::<MissionHandOver>(params).await.unwrap();
    assert!(
        dry.ok
            && dry
                .message
                .contains("has the word cart: a word proves nothing"),
        "{dry:?}"
    );
    // An open action of the person that names an action of the mission makes it sure.
    let asked = world.act("pay", ask("Take over cart/2")).await;
    assert!(asked.ok, "{asked:?}");
    let said = hand(&world, "web", None, false).await;
    assert!(
        said.ok && said.message.contains("Handed web over to pay"),
        "{said:?}"
    );
    assert!(
        said.message
            .contains("which you asked and is still open, names an action of cart"),
        "{said:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_agent_in_the_folder_of_its_mission_goes_with_the_whole_branch() {
    let world = start().await;
    let pid = common::a_process();
    let given = world.launched("cart", None, pid).await;
    let folder = given.seat.unwrap().folder;
    let tip = commit(&folder, "total.rs", "1\n");
    says_done(&world, pid, ("cart", 1)).await;
    world.launched("pay", None, common::a_process()).await;
    let before = refs(&world);
    let said = hand(&world, "cart", Some("pay"), false).await;
    assert!(said.ok, "{said:?}");
    assert!(
        said.message
            .contains("the branch of cart has 1 commit its base lacks"),
        "{said:?}"
    );
    assert!(said.message.contains("cart stays open"), "{said:?}");
    assert_eq!(refs(&world), before);
    world
        .snapshot(|s| mission_of(s, "cart").as_deref() == Some("pay"))
        .await;
    // The close of the mission it left has nobody of it to stop, and the one it
    // joined is not finished while its action there is not done.
    let now = world.snapshot(|_| true).await;
    assert_eq!(volee_proto::mission::parts(&now, "cart").len(), 0);
    let pay = world.mission("pay", |m| m.actions.len() == 2).await;
    assert_ne!(volee_proto::work::undone(&pay.actions, true).len(), 0);
    // Nobody else is given the folder it works in.
    let next = LaunchRecord {
        mission: Some("cart".to_owned()),
        ..world.worker("more")
    };
    let seat = world.seat(next).await.unwrap().seat.unwrap();
    assert!(seat.own, "{seat:?}");
    // It delivers the branch into the other mission, by a fast-forward.
    let delivered = deliver(&world, pid).await;
    assert!(
        delivered.ok && delivered.message.contains("Delivered into mission/pay"),
        "{delivered:?}"
    );
    git(
        &world.repo,
        &["merge-base", "--is-ancestor", &tip, "mission/pay"],
    );
    assert_eq!(git(&world.repo, &["rev-parse", "mission/cart"]).trim(), tip);
}

/// The advice and its yes, and what volee does alone. Run with the delay of a
/// finished mission lowered by the environment of the daemon, as the journey
/// does: `VOLEE_CLOSE_AFTER_SECS=1 cargo test ... -- --ignored the_advice`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs VOLEE_CLOSE_AFTER_SECS=1 in the environment of the test"]
async fn the_advice_names_the_work_and_its_yes_hands_over() {
    let world = start().await;
    world.practice(None, Position::Never).await;
    let first = common::a_process();
    world.launched("cart", None, first).await;
    let folder = commit_in(&world, "cart").await;
    says_done(&world, first, ("cart", 1)).await;
    let other = common::a_process();
    world.launched("pay", None, other).await;
    says_done(&world, other, ("pay", 1)).await;
    assert_eq!(world.advice(false).await, None);
    world.practice(Some("hand_over"), Position::Propose).await;
    let advice = world.advice(true).await.unwrap();
    assert_eq!(advice.practice, "hand_over");
    assert!(
        advice
            .seen
            .contains("cart ends: the branch of cart has 1 commit"),
        "{advice:?}"
    );
    assert!(
        advice.why.contains("pay can take it") && advice.why.contains("stays open"),
        "{advice:?}"
    );
    // It is still said a few looks later, and the yes is taken.
    tokio::time::sleep(Duration::from_secs(8)).await;
    let again = world.advice(true).await.unwrap();
    assert_eq!(again.id, advice.id);
    let answer = practice::AnswerParams {
        id: advice.id,
        answer: practice::Answer::Yes,
    };
    let did = world.client.call::<PracticeAnswer>(answer).await.unwrap();
    assert!(
        did.ok && did.message.contains("Handed cart over to pay"),
        "{did:?}"
    );
    world.mission("pay", |m| m.actions.len() == 2).await;
    assert_eq!(
        git(&folder, &["rev-parse", "HEAD"]),
        git(&world.repo, &["rev-parse", "mission/cart"])
    );
    assert_eq!(world.advice(false).await, None);
}

/// A mission that merged what the first one delivered holds none of the work
/// that is left: it is not sure by git, and is only one candidate among others.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_mission_that_only_has_what_was_delivered_is_not_sure_by_git() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    // What the mission delivered already, which another mission then merged.
    commit_in(&world, "cart").await;
    world.launched("pay", None, common::a_process()).await;
    let pay = world.mission("pay", |m| !m.trees.is_empty()).await;
    git(
        &pay.trees[0].folder,
        &["merge", "-q", "--no-edit", "mission/cart"],
    );
    world.launched("ship", None, common::a_process()).await;
    // The worker has what its mission delivered, and what it still holds is in neither.
    git(&folder, &["merge", "-q", "--no-edit", "mission/cart"]);
    commit(&folder, "web.rs", "1\n");
    says_done(&world, pid, ("cart", 2)).await;
    let said = hand(&world, "web", None, false).await;
    assert!(
        !said.ok && said.message.contains("pay, ship could each take it"),
        "{said:?}"
    );
}

/// The sequence a real run met: an agent is handed over to a mission and
/// delivers there. The branch of that mission then has a commit its base
/// lacks, and its own agent sits in its folder: that is no work left, and no
/// advice proposes to hand it over to a third mission. The third one, which
/// holds work of its own, is still advised. Run as the advice test above.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs VOLEE_CLOSE_AFTER_SECS=1 in the environment of the test"]
async fn work_handed_over_to_a_mission_is_not_proposed_on_to_a_third_one() {
    let world = start().await;
    world.practice(None, Position::Never).await;
    let first = common::a_process();
    world.launched("cart", None, first).await;
    commit_in(&world, "cart").await;
    says_done(&world, first, ("cart", 1)).await;
    let other = common::a_process();
    world.launched("pay", None, other).await;
    says_done(&world, other, ("pay", 1)).await;
    let said = hand(&world, "cart", Some("pay"), false).await;
    assert!(said.ok, "{said:?}");
    // It delivers there, and says so.
    let pay = world.mission("pay", |m| m.actions.len() == 2).await;
    git(
        &pay.trees[0].folder,
        &["merge", "-q", "--no-edit", "mission/cart"],
    );
    says_done(&world, first, ("pay", 2)).await;
    // A third mission holds work of its own.
    let third = common::a_process();
    world.launched("ship", None, third).await;
    let ship = world.mission("ship", |m| !m.trees.is_empty()).await;
    commit(&ship.trees[0].folder, "ship.rs", "1\n");
    says_done(&world, third, ("ship", 1)).await;
    world.practice(Some("hand_over"), Position::Propose).await;
    // Every advice said in the next looks, the person answering "not now" to each.
    // With no change of the screen, the next look comes within a minute.
    let mut seen: Vec<String> = Vec::new();
    let mut after = 0;
    for _ in 0..150 {
        if seen.iter().any(|seen| seen.contains("ship ends")) {
            after += 1;
        }
        if after > 12 {
            break;
        }
        if let Some(advice) = world.advice(false).await {
            if !seen.contains(&advice.seen) {
                seen.push(advice.seen.clone());
            }
            let answer = practice::AnswerParams {
                id: advice.id,
                answer: practice::Answer::NotNow,
            };
            let _ = world.client.call::<PracticeAnswer>(answer).await.unwrap();
        }
    }
    assert!(
        seen.iter().any(|seen| seen.contains("ship ends")),
        "{seen:?}"
    );
    assert!(
        !seen.iter().any(|seen| seen.contains("pay ends")),
        "{seen:?}"
    );
}
