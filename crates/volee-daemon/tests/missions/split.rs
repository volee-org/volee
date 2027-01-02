//! An action leaves its mission, for one of its own or for another that is open (ADR
//! 0093, section 6): real repositories, the daemon and its socket, no agent. Whatever
//! is asked, no branch moves and no commit is lost.

use volee_proto::split::{MissionSplit, SplitParams};
use volee_proto::subject::Opened;

use super::hand_over::{cart_and_web, commit, deliver, hears, mission_of, refs, says_done};
use super::*;

fn splits(mission: &str, id: u32, into: Option<&str>) -> SplitParams {
    SplitParams {
        mission: mission.to_owned(),
        id,
        into: into.map(str::to_owned),
        by: None,
    }
}

impl World {
    async fn split(&self, mission: &str, id: u32, into: Option<&str>) -> Answer {
        let params = splits(mission, id, into);
        self.client.call::<MissionSplit>(params).await.unwrap()
    }

    /// Asks `words` in `mission`, which its agent gets later.
    async fn asked(&self, mission: &str, words: &str) -> u32 {
        let answer = self.act(mission, ask(words)).await;
        assert!(answer.ok && answer.launch.is_none(), "{answer:?}");
        answer.action.unwrap().id
    }

    /// Lists `id` at work in `folder`, or at rest.
    async fn works(&self, id: &str, folder: &Path, pid: u32, state: AgentState) {
        self.list(id, folder, state.clone(), pid);
        let is = |a: &UiAgent| a.session_id == id && a.state.as_ref() == Some(&state);
        self.snapshot(|s| s.agents.iter().any(is)).await;
    }

    /// The process of the agent `id`.
    fn launch_pid(&self, id: &str) -> u32 {
        let sessions = self.sessions.lock().unwrap();
        sessions.iter().find(|s| s.id == id).unwrap().pid
    }

    /// An idea in `mission`, which waits for somebody to choose it.
    async fn proposes(&self, mission: &str, goal: &str) -> u32 {
        let before = self.mission(mission, |_| true).await.actions.len();
        self.rewrite(|record| {
            if record.mission.as_deref() == Some(mission) && record.kind == Place::Mission {
                let id = record.actions.iter().map(|a| a.id).max().unwrap_or(0) + 1;
                record.actions.push(Action {
                    id,
                    goal: goal.to_owned(),
                    origin: Origin::Proposed,
                    at: now().as_millis(),
                    ..Action::default()
                });
            }
        })
        .await;
        let card = self.mission(mission, |m| m.actions.len() > before).await;
        card.actions.last().unwrap().id
    }

    fn launch(&self, id: &str) -> LaunchRecord {
        let bodies = self.store.open_launches().unwrap().into_iter();
        let mut all = bodies.map(|body| serde_json::from_str::<LaunchRecord>(&body).unwrap());
        all.find(|l| l.id == id).unwrap()
    }
}

fn refused(answer: &Answer, why: &str) {
    assert!(!answer.ok && answer.message.contains(why), "{answer:?}");
}

/// Whether `branch` has the commit `id`.
fn has(world: &World, branch: &str, id: &str) -> bool {
    git(&world.repo, &["rev-list", branch])
        .lines()
        .any(|line| line == id)
}

const TEXTS: &str = "Translate the landing page\nand keep the product names";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_action_nobody_started_opens_its_own_mission() {
    let world = start().await;
    world.launched("landing", None, common::a_process()).await;
    let asked = Change::Ask {
        words: TEXTS.to_owned(),
        model: Some("opus".to_owned()),
        effort: Some("high".to_owned()),
        now: false,
    };
    // Its agent works: nobody is launched for it now.
    let folder = world.launch("landing").seat.unwrap().folder;
    let pid = world.launch_pid("landing");
    world
        .works("landing", &folder, pid, AgentState::Working)
        .await;
    world.asked("landing", "Sort the drawers").await;
    let answer = world.act("landing", asked).await;
    assert!(answer.ok, "{answer:?}");
    let before = refs(&world);
    world.started_before(3 * 60_000).await;
    let answer = world.split("landing", 3, None).await;
    assert!(answer.ok && answer.opened, "{answer:?}");
    let name = answer.action.clone().unwrap().mission;
    assert!(
        answer
            .message
            .contains(&format!("is the mission {name} now"))
    );
    // Its client starts an agent there, with what was named.
    let agent = answer.launch.unwrap();
    assert_eq!(agent.record.mission.as_deref(), Some(name.as_str()));
    assert_eq!(agent.model.as_deref(), Some("opus"));
    assert_eq!(agent.effort.as_deref(), Some("high"));
    let card = world.mission(&name, |m| m.actions.len() == 1).await;
    let action = &card.actions[0];
    assert_eq!(action.words.as_deref(), Some(TEXTS));
    assert_eq!(action.model.as_deref(), Some("opus"));
    assert_eq!(action.effort.as_deref(), Some("high"));
    assert!(action.by.is_person());
    let left = world.mission("landing", |m| m.actions.len() == 2).await;
    assert!(left.actions.iter().all(|a| a.id != 3));
    assert_eq!(refs(&world), before);
    assert!(world.journal_says("split off from landing/3"));
    assert!(world.journal_says(&format!("opened as {name}")));
    assert!(world.journal_says(&format!("landing: action 3 went to {name}/1")));
    // While that agent is on its way, it is nobody's to move.
    let again = world.split(&name, 1, Some("landing")).await;
    refused(&again, "is being launched");
    // It comes, in the worktree of its mission, as any other.
    let id = "texts-agent";
    let given = world.follow(*agent, id, common::a_process()).await.unwrap();
    assert!(!given.seat.unwrap().own);
    world
        .mission(&name, |m| step(m, 1) == Some(Step::Doing))
        .await;
}

/// The single action of a mission that was opened beside another joins it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_action_nobody_started_joins_and_an_empty_mission_is_closed() {
    let world = start().await;
    world.launched("landing", None, common::a_process()).await;
    let idea = world
        .proposes("landing", "Translate the landing page")
        .await;
    let answer = world.split("landing", idea, None).await;
    assert!(answer.ok && answer.launch.is_none(), "{answer:?}");
    assert!(answer.message.contains("is proposed there"), "{answer:?}");
    let name = answer.action.unwrap().mission;
    let before = refs(&world);
    let back = world.split(&name, 1, Some("landing")).await;
    assert!(back.ok, "{back:?}");
    let closed = format!("{name} had nothing else, and is closed");
    assert!(back.message.contains(&closed), "{back:?}");
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    assert_eq!(card.actions[1].origin, Origin::Proposed);
    world
        .snapshot(|s| {
            s.missions
                .iter()
                .all(|m| m.name != name || m.closed_on.is_some())
        })
        .await;
    assert_eq!(refs(&world), before);

    // One whose branch has something stays, whatever is left in its list.
    world.launched("menu", None, common::a_process()).await;
    let kept = commit_in(&world, "menu").await;
    let idea = world.proposes("menu", "Colour the menu").await;
    let moved = world.split("menu", idea, Some("landing")).await;
    assert!(
        moved.ok && moved.message.contains("--into menu"),
        "{moved:?}"
    );
    assert!(kept.join("total.rs").is_file());
    assert!(world.open_ones().await.contains(&"menu".to_owned()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_in_its_own_folder_goes_along_and_comes_back() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    let was = world.launch("web");
    let tip = commit(&folder, "web.rs", "1\n");
    std::fs::write(folder.join("draft.rs"), "2\n").unwrap();
    // It is never changed under an agent that works.
    world.works("web", &folder, pid, AgentState::Working).await;
    refused(&world.split("cart", 2, None).await, "only at rest");
    assert_eq!(world.open_ones().await, ["cart"]);
    world.works("web", &folder, pid, AgentState::Idle).await;

    let before = refs(&world);
    let answer = world.split("cart", 2, None).await;
    assert!(answer.ok && answer.launch.is_none(), "{answer:?}");
    assert!(answer.message.contains("web goes along with 1 commit"));
    let name = answer.action.unwrap().mission;
    let now = world
        .snapshot(|s| mission_of(s, "web").as_deref() == Some(name.as_str()))
        .await;
    assert!(
        now.agents
            .iter()
            .any(|a| a.session_id == "web" && a.action == Some(1))
    );
    // One branch more, at the base, and not one that moved.
    let after = refs(&world);
    let new: Vec<&str> = after.lines().filter(|l| !before.contains(l)).collect();
    assert_eq!(new.len(), 1, "{new:?}");
    assert!(new[0].starts_with(&format!("refs/heads/mission/{name} ")));
    assert!(before.lines().all(|line| after.contains(line)));
    assert!(folder.join("draft.rs").is_file());
    // It is told once, at its next step.
    let heard = hears(&world, "web").await;
    for words in [
        "was split off from the mission",
        &format!("git merge mission/{name}"),
        &format!("--action {name}/1"),
    ] {
        assert!(heard.contains(words), "{words}: {heard}");
    }
    assert!(!hears(&world, "web").await.contains("split off"));
    // The way back is not the one of a hand over, which would lose the action.
    let params = volee_proto::hand::HandOverParams {
        agent: "web".to_owned(),
        back: true,
        ..volee_proto::hand::HandOverParams::default()
    };
    let back = world
        .client
        .call::<volee_proto::hand::MissionHandOver>(params);
    let back = back.await.unwrap();
    let way = format!("mission split {name}/1 --into cart");
    assert!(!back.ok && back.message.contains(&way), "{back:?}");

    world.works("web", &folder, pid, AgentState::Idle).await;
    let back = world.split(&name, 1, Some("cart")).await;
    assert!(back.ok, "{back:?}");
    assert!(
        back.message.contains(&format!("{name} had nothing else")),
        "{back:?}"
    );
    // Its branch was made for it and had nothing: every ref is as it was.
    assert_eq!(refs(&world), before);
    let now = world.launch("web");
    assert_eq!(now.mission.as_deref(), Some("cart"));
    let place = |l: &LaunchRecord| {
        let seat = l.seat.clone().unwrap();
        (seat.branch, seat.mission_folder, seat.folder, seat.own)
    };
    assert_eq!(place(&now), place(&was));
    // And it delivers there.
    std::fs::remove_file(folder.join("draft.rs")).unwrap();
    let delivered = deliver(&world, pid).await;
    assert!(delivered.ok, "{delivered:?}");
    assert!(has(&world, "mission/cart", &tip));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_that_left_delivers_in_its_new_mission() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    let tip = commit(&folder, "web.rs", "1\n");
    let name = {
        let answer = world.split("cart", 2, None).await;
        assert!(answer.ok, "{answer:?}");
        answer.action.unwrap().mission
    };
    world
        .snapshot(|s| mission_of(s, "web").as_deref() == Some(name.as_str()))
        .await;
    let delivered = deliver(&world, pid).await;
    assert!(delivered.ok, "{delivered:?}");
    assert!(has(&world, &format!("mission/{name}"), &tip));
    assert!(!has(&world, "mission/cart", &tip));
    says_done(&world, pid, (&name, 1)).await;
    world
        .mission(&name, |m| step(m, 1) == Some(Step::Done))
        .await;
    refused(&world.split(&name, 1, Some("cart")).await, "is done");
}

/// What was done in the worktree of the mission is mixed: it is listed, and stays.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn work_in_the_worktree_of_the_mission_is_listed_and_stays() {
    let world = start().await;
    world.launched("cart", None, common::a_process()).await;
    world
        .mission("cart", |m| step(m, 1) == Some(Step::Doing))
        .await;
    let folder = world.launch("cart").seat.unwrap().folder;
    let first = commit(&folder, "one.rs", "1\n");
    let second = commit(&folder, "two.rs", "1\n");
    world.proposes("cart", "Something else").await;
    let before = refs(&world);
    let answer = world.split("cart", 1, None).await;
    assert!(answer.ok && answer.launch.is_none(), "{answer:?}");
    for words in [&first[..10], &second[..10], "one.rs", "two.rs", "2 commits"] {
        assert!(answer.message.contains(words), "{words}: {answer:?}");
    }
    assert_eq!(refs(&world), before);
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), second);
    let name = answer.action.unwrap().mission;
    let card = world.mission(&name, |m| m.actions.len() == 1).await;
    let action = &card.actions[0];
    // Nothing starts by itself: the work would be done twice.
    assert_eq!(
        (action.origin, action.state),
        (Origin::Proposed, Step::Next)
    );
    assert!(action.words.as_ref().unwrap().contains(&first[..10]));
    let card = world
        .mission("cart", |m| m.actions[0].split.is_some())
        .await;
    assert_eq!(step(&card, 1), Some(Step::Doing));
    let twice = world.split("cart", 1, None).await;
    refused(&twice, &format!("split off into {name} already"));
}

/// What was delivered is in the branch of the mission, though its agent has its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn delivered_work_is_listed_and_stays() {
    let world = start().await;
    let (pid, folder) = cart_and_web(&world).await;
    world.launched("pay", None, common::a_process()).await;
    let first = commit(&folder, "web.rs", "1\n");
    assert!(deliver(&world, pid).await.ok);
    let later = commit(&folder, "later.rs", "1\n");
    let before = refs(&world);
    let answer = world.split("cart", 2, Some("pay")).await;
    assert!(answer.ok && !answer.opened, "{answer:?}");
    for id in [&first, &later] {
        assert!(answer.message.contains(&id[..10]), "{answer:?}");
    }
    assert_eq!(refs(&world), before);
    let card = world.mission("pay", |m| m.actions.len() == 2).await;
    assert_eq!(card.actions[1].origin, Origin::Proposed);
    let now = world.snapshot(|_| true).await;
    assert_eq!(mission_of(&now, "web").as_deref(), Some("cart"));
}

/// Its branch holds what it did for something else: taking it along would mix both.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_that_holds_older_work_does_not_leave() {
    let world = start().await;
    let (_, folder) = cart_and_web(&world).await;
    std::fs::write(folder.join("old.rs"), "1\n").unwrap();
    git(&folder, &["add", "."]);
    let date = "--date=2020-01-01T00:00:00Z";
    git(&folder, &["commit", "-qm", "old work", date]);
    let before = refs(&world);
    let answer = world.split("cart", 2, None).await;
    assert!(
        answer.ok && answer.message.contains("is mixed"),
        "{answer:?}"
    );
    assert!(!answer.message.contains("old work"), "{answer:?}");
    assert_eq!(refs(&world), before);
    let now = world.snapshot(|_| true).await;
    assert_eq!(mission_of(&now, "web").as_deref(), Some("cart"));
}

/// A mission opened beside another, whose only agent works: all of it joins the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_whole_mission_joins_another_with_its_agent() {
    let world = start().await;
    world.launched("landing", None, common::a_process()).await;
    let pid = common::a_process();
    world.launched("menu", None, pid).await;
    let doing = |m: &MissionCard| step(m, 1) == Some(Step::Doing);
    world.mission("menu", doing).await;
    let folder = world.launch("menu").seat.unwrap().folder;
    let tip = commit(&folder, "menu.rs", "1\n");
    commit_in(&world, "landing").await;
    let before = refs(&world);
    let answer = world.split("menu", 1, Some("landing")).await;
    assert!(answer.ok && answer.launch.is_none(), "{answer:?}");
    for words in ["menu goes along with 1 commit", "menu stays open"] {
        assert!(answer.message.contains(words), "{words}: {answer:?}");
    }
    assert_eq!(refs(&world), before);
    let now = world
        .snapshot(|s| mission_of(s, "menu").as_deref() == Some("landing"))
        .await;
    let open = |name: &str| (now.missions.iter()).any(|m| m.name == name && m.closed_on.is_none());
    assert!(open("menu") && open("landing"));
    git(&folder, &["merge", "-q", "--no-edit", "mission/landing"]);
    let delivered = deliver(&world, pid).await;
    assert!(delivered.ok, "{delivered:?}");
    assert!(has(&world, "mission/landing", &tip));
    says_done(&world, pid, ("landing", 2)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_does_not_leave_says_why() {
    let world = start().await;
    world.launched("cart", None, common::a_process()).await;
    world.launched("pay", None, common::a_process()).await;
    world
        .mission("cart", |m| step(m, 1) == Some(Step::Doing))
        .await;
    refused(
        &world.split("cart", 1, None).await,
        "a mission of its own already",
    );
    refused(
        &world.split("cart", 1, Some("cart")).await,
        "is in cart already",
    );
    refused(
        &world.split("cart", 1, Some("gone")).await,
        "no open mission is called gone",
    );
    refused(
        &world.split("gone", 1, None).await,
        "no open mission is called gone",
    );
    let idea = world.proposes("cart", "Something else").await;
    assert!(world.act("cart", Change::Drop { id: idea }).await.ok);
    refused(
        &world.split("cart", idea, None).await,
        "it was dropped, or left",
    );
    world.mission("cart", |m| m.actions.len() == 1).await;
    world.proposes("cart", "Another thing").await;
    assert!(world.done("Right", &[], Some(("cart", 1))).await.ok);
    refused(
        &world.split("cart", 1, None).await,
        "what was done stays in cart",
    );
    // Nothing goes from one project to another.
    let till = world.repo.with_file_name("till");
    common::repository(&till);
    let mut there = world.asks("till", "Count the coins", None);
    there.record.cwd = till;
    let opened = world.open(there).await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
    refused(
        &world.split("pay", 1, Some("till")).await,
        "another repository",
    );
    // The release of a version is of that version.
    world.tag("v0.25.0");
    let fixed = world.fix("The total is wrong").await;
    assert!(fixed.ok, "{fixed:?}");
    let version = fixed.action.unwrap().mission;
    let card = world.mission(&version, |m| m.actions.len() == 2).await;
    let release = card.actions.iter().find(|a| a.release).unwrap().id;
    refused(
        &world.split(&version, release, None).await,
        "is the release",
    );
}

/// Never an agent for itself, nor a coordinator, nor a lead of one of the two only.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_the_person_or_a_lead_above_both_splits() {
    let world = start_called(Duration::from_millis(100), common::detached).await;
    let (boss, other) = (world.lead("boss").await, world.lead("other").await);
    let (cart, pay) = (common::a_process(), common::a_process());
    {
        let _by = common::run_by(boss);
        world.launched("cart", Some("boss"), cart).await;
        world.proposes("cart", "Something else").await;
    }
    {
        let _by = common::run_by(other);
        world.launched("pay", Some("other"), pay).await;
    }
    for (who, into) in [
        (cart, None),
        (other, None),
        (boss, Some("pay")),
        (other, Some("pay")),
    ] {
        let _by = common::run_by(who);
        refused(
            &world.split("cart", 2, into).await,
            "refused: only the person or the lead above",
        );
    }
    {
        let _nobody = common::from_nowhere();
        refused(&world.split("cart", 2, None).await, "cannot tell who asks");
    }
    assert_eq!(world.mission("cart", |_| true).await.actions.len(), 2);
    let _by = common::run_by(boss);
    let answer = world.split("cart", 2, None).await;
    assert!(answer.ok, "{answer:?}");
    // It goes under the same lead, and the Journal says who did it.
    let name = answer.action.unwrap().mission;
    let under = world.mission(&name, |_| true).await;
    assert_eq!(under.parent.as_deref(), Some("boss"));
    assert!(world.journal_says("(by boss)"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn of_two_splits_at_once_one_moves_it() {
    let world = start().await;
    let (_, folder) = cart_and_web(&world).await;
    world.launched("pay", None, common::a_process()).await;
    let tip = commit(&folder, "web.rs", "1\n");
    let socket = Paths::rooted(world.repo.with_file_name("volee")).socket;
    let other = Client::connect(&socket).await.unwrap();
    let (one, two) = tokio::join!(
        world.split("cart", 2, None),
        other.call::<MissionSplit>(splits("cart", 2, Some("pay"))),
    );
    let all = [one, two.unwrap()];
    assert_eq!(all.iter().filter(|a| a.ok).count(), 1, "{all:?}");
    let no = all.iter().find(|a| !a.ok).unwrap();
    assert!(no.message.contains("has no action 2"), "{no:?}");
    let to = all
        .iter()
        .find_map(|a| a.action.clone().filter(|_| a.ok))
        .unwrap();
    let web = world.launch("web");
    assert_eq!(web.mission, Some(to.mission));
    assert_eq!(web.action, Some(to.id));
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), tip);
}

/// A daemon that stopped in the middle: what moved is whole, and the next one says the rest.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_daemon_that_starts_again_goes_on_with_a_split() {
    let world = start().await;
    let (_, folder) = cart_and_web(&world).await;
    let tip = commit(&folder, "web.rs", "1\n");
    let answer = world.split("cart", 2, None).await;
    let name = answer.action.unwrap().mission;
    // As if it had stopped right after that, before its agent was told.
    let asides = world.repo.with_file_name("volee").join("state/asides.json");
    let _ = std::fs::remove_file(&asides);
    world
        .rewrite(|record| {
            if let Some(handed) = &mut record.handed {
                handed.told = false;
            }
        })
        .await;
    let again = subjects::starts_again(&world).await;
    world
        .snapshot(|s| mission_of(s, "web").as_deref() == Some(name.as_str()))
        .await;
    for _ in 0..200 {
        if world.launch("web").handed.is_some_and(|handed| handed.told) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(world.launch("web").handed.unwrap().told);
    let back = again.call::<MissionSplit>(splits(&name, 1, Some("cart")));
    let back = back.await.unwrap();
    assert!(back.ok, "{back:?}");
    assert_eq!(world.launch("web").mission.as_deref(), Some("cart"));
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), tip);
}

/// A daemon that died once the branch was made, and before the action moved: the action
/// is where it was, and asked again it goes, beside what was left.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_a_dead_daemon_left_does_not_stop_the_next_split() {
    let world = start().await;
    let (_, folder) = cart_and_web(&world).await;
    let tip = commit(&folder, "web.rs", "1\n");
    let card = world.mission("cart", |m| m.actions.len() == 2).await;
    let name = volee_proto::work::name_from(&card.actions[1].goal);
    let branch = format!("mission/{name}");
    let left = world.repo.with_file_name("left");
    let left = left.to_str().unwrap();
    git(
        &world.repo,
        &["worktree", "add", "-q", "-b", &branch, left, "main"],
    );
    let before = refs(&world);
    let answer = world.split("cart", 2, None).await;
    assert!(answer.ok, "{answer:?}");
    let to = answer.action.unwrap().mission;
    assert_ne!(to, name);
    assert_eq!(world.launch("web").mission, Some(to));
    let after = refs(&world);
    assert!(before.lines().all(|line| after.contains(line)));
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]).trim(), tip);
}
