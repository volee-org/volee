//! An agent that names effort `max`, or the strongest model for work the table calls
//! ordinary or light, makes the person choose before anything starts (ADR 0094, point
//! 1): real repositories, the daemon and its socket, no agent.

use volee_proto::above::{Door, Pick, What};
use volee_proto::subject::{
    AnswerParams as Chosen, More, OpenParams, Opened, SubjectAnswer, SubjectList, Waiting,
};

use super::*;

const TOTAL: &str = "Fix the total of the cart";
const MENU: &str = "Repair the menu of the phone";

impl World {
    /// A launch that names `model` and `effort`, asked by `parent`.
    fn names(&self, name: &str, model: &str, effort: &str, parent: Option<&str>) -> OpenParams {
        let some = |word: &str| (!word.is_empty()).then(|| word.to_owned());
        let options = some(effort).map(|effort| vec!["--effort".to_owned(), effort]);
        let params = self.asks(name, TOTAL, parent);
        OpenParams {
            record: LaunchRecord {
                model: some(model),
                options: options.unwrap_or_default(),
                ..params.record
            },
            more: More {
                model: some(model),
                effort: some(effort),
                ..More::default()
            },
            ..OpenParams::default()
        }
    }

    /// The number it waits under, and what its agent is told.
    async fn waits(&self, params: OpenParams) -> (u32, String) {
        match self.open(params).await {
            Ok(Opened::Waits { id, message }) => (id, message),
            other => panic!("{other:?}"),
        }
    }

    fn lists_its_repository(&self) {
        let config = Paths::rooted(self.repo.with_file_name("volee")).config_file();
        let lua = format!(
            r#"return {{ repos = {{ shop = {{ path = "{}" }} }} }}"#,
            self.repo.display()
        );
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(config, lua).unwrap();
    }

    async fn all_waiting(&self) -> Vec<Waiting> {
        self.client.call::<SubjectList>(Empty {}).await.unwrap()
    }

    async fn picks(&self, id: u32, pick: Option<Pick>) -> Answer {
        let params = Chosen {
            id,
            pick,
            ..Chosen::default()
        };
        self.client.call::<SubjectAnswer>(params).await.unwrap()
    }

    /// What volee wrote to `session` of what the person chose.
    async fn told_of(&self, session: &str, words: &str) -> bool {
        for _ in 0..TRIES {
            let letters = self.store.newest_letters(0).unwrap();
            if letters
                .iter()
                .any(|l| l.session_id == session && l.text.contains(words))
            {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        false
    }
}

fn named(words: &str, model: Option<&str>, effort: Option<&str>) -> Change {
    Change::Ask {
        words: words.to_owned(),
        model: model.map(str::to_owned),
        effort: effort.map(str::to_owned),
        now: false,
    }
}

fn alone(opened: Result<Opened, String>) -> (LaunchRecord, Vec<String>) {
    match opened {
        Ok(Opened::Alone { record, said }) => (*record, said),
        other => panic!("{other:?}"),
    }
}

/// In every position: the one of the practice says nothing of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn max_named_by_an_agent_is_asked_in_every_position() {
    let world = start().await;
    let boss = world.lead("boss").await;
    for position in Position::ALL {
        world.practice(None, position).await;
        let by = common::run_by(boss);
        let (id, said) = world
            .waits(world.names("total", "", "max", Some("boss")))
            .await;
        for words in ["max", "2 January 2027", "$20", "do not wait"] {
            assert!(said.contains(words), "{words}: {said}");
        }
        // Asked twice, it waits once.
        let again = world.names("total", "", "max", Some("boss"));
        assert_eq!(world.waits(again).await.0, id);
        let all = world.all_waiting().await;
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].above.as_ref().unwrap().what, What::Effort);
        // Nobody but the person answers, whatever they let a lead answer.
        let no = world.picks(id, Some(Pick::Named)).await;
        assert!(!no.ok && no.message.contains("only the person"), "{no:?}");
        let yes = OpenParams {
            yes: Some(id),
            pick: Some(Pick::Named),
            ..world.names("total", "", "max", Some("boss"))
        };
        assert!(
            world
                .open(yes)
                .await
                .unwrap_err()
                .contains("only the person")
        );
        drop(by);
        assert!(world.picks(id, None).await.ok, "dropped");
        assert_eq!(world.all_waiting().await, []);
    }
    // Asked again within the table, it starts at once and the question goes.
    let _by = common::run_by(boss);
    let asked = |effort| world.names("total", "", effort, Some("boss"));
    world.waits(asked("max")).await;
    alone(world.open(asked("high")).await);
    assert_eq!(world.all_waiting().await, []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_person_picks_for_a_launch_and_its_agent_is_told() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let id = {
        let _by = common::run_by(boss);
        let asked = world.names("total", "fable", "max", Some("boss"));
        world.waits(asked).await.0
    };
    let yes = |model: &str, effort: &str, pick| OpenParams {
        yes: Some(id),
        pick,
        ..world.names("total", model, effort, None)
    };
    // One question at a time: the effort, then the model.
    let none = world.open(yes("fable", "max", None)).await.unwrap_err();
    assert!(none.contains("another answer"), "{none}");
    let high = yes("fable", "high", Some(Pick::Table));
    let (same, said) = world.waits(high).await;
    assert_eq!(same, id);
    assert!(said.contains("one more thing"), "{said}");
    let now = world.all_waiting().await;
    assert_eq!(now[0].above.as_ref().unwrap().what, What::Model);
    assert_eq!(now[0].more.effort.as_deref(), Some("high"));
    let shown = world.snapshot(|s| !s.above.is_empty()).await;
    assert!(shown.beside.is_empty(), "that is another question");
    // It is the launch of whoever asked, and the model is no question there any more.
    let always = yes("fable", "high", Some(Pick::Always));
    let (given, _) = alone(world.open(always).await);
    assert_eq!(given.parent.as_deref(), Some("boss"));
    assert_eq!(given.model.as_deref(), Some("fable"));
    assert_eq!(world.all_waiting().await, []);
    assert!(world.told_of("boss", "They chose fable, high effort").await);
    let _by = common::run_by(boss);
    let more = world.act("total", named(MENU, Some("fable"), None)).await;
    assert!(more.ok && more.action.is_some(), "{more:?}");
    // Max is asked each time.
    let most = world.act("total", named("Fix the tax", None, Some("max")));
    assert!(most.await.message.contains("the person is asked"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_strongest_model_follows_the_position_and_hard_work_is_free() {
    let world = start().await;
    let boss = world.lead("boss").await;
    // Nobody chose: it is a question.
    let by = common::run_by(boss);
    let asked = world.names("total", "fable", "", Some("boss"));
    let (id, said) = world.waits(asked.clone()).await;
    assert!(said.contains("fable for this, and not opus?"), "{said}");
    drop(by);
    assert!(world.picks(id, None).await.ok);
    world.practice(None, Position::Never).await;
    let by = common::run_by(boss);
    let (given, _) = alone(world.open(asked.clone()).await);
    assert_eq!(given.model.as_deref(), Some("fable"));
    let said = world.act("total", named(MENU, Some("fable"), None)).await;
    assert!(
        said.message.contains("The model is fable, as named"),
        "{said:?}"
    );
    drop(by);
    world.practice(None, Position::LookAfter).await;
    let by = common::run_by(boss);
    // In a repository volee does not know, it looks after nothing by itself.
    let tax = || named("Fix the tax", Some("fable"), None);
    let said = world.act("total", tax()).await;
    assert!(said.message.contains("the person is asked"), "{said:?}");
    world.lists_its_repository();
    let said = world.act("total", tax()).await;
    assert_eq!(world.all_waiting().await, [], "its question goes");
    assert!(
        said.message.contains("opus, and not fable as named"),
        "{said:?}"
    );
    let card = world.mission("total", |m| m.actions.len() == 3).await;
    assert_eq!(card.actions[1].model.as_deref(), Some("fable"));
    assert_eq!(card.actions[2].model, None);
    // Hard work is what it is for.
    let hard = named("Fix the risky race of the cart", Some("fable"), None);
    let said = world.act("total", hard).await;
    assert!(
        said.ok && !said.message.contains("The model is"),
        "{said:?}"
    );
    // And a launch says it, on the model of the table.
    let other = OpenParams {
        record: LaunchRecord {
            task: Some("Write the texts of the shop".to_owned()),
            ..world.names("menu", "fable", "", Some("boss")).record
        },
        ..OpenParams::default()
    };
    let (given, said) = alone(world.open(other).await);
    assert_eq!(given.model.as_deref(), Some("opus"));
    assert!(
        said[0].starts_with("model      opus, and not fable"),
        "{said:?}"
    );
    drop(by);
}

/// Who names them is the person: nothing is asked.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_person_is_not_asked_and_a_script_is_refused() {
    let world = start_called(Duration::from_millis(100), common::detached).await;
    alone(world.open(world.names("total", "fable", "max", None)).await);
    let most = named(MENU, Some("fable"), Some("max"));
    let said = world.act("total", most).await;
    assert!(said.ok && said.action.is_some(), "{said:?}");
    let _nobody = common::from_nowhere();
    let other = OpenParams {
        record: LaunchRecord {
            task: Some("Write the texts of the shop".to_owned()),
            ..world.names("menu", "", "max", None).record
        },
        ..OpenParams::default()
    };
    let why = world.open(other).await.unwrap_err();
    assert!(why.contains("Only the person chooses"), "{why}");
    assert_eq!(world.all_waiting().await, []);
}

/// What an agent asks of an open mission waits too, each door.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_action_a_worker_and_a_coordinator_wait_and_go_on_as_they_were_asked() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let by = common::run_by(boss);
    alone(world.open(world.names("total", "", "", Some("boss"))).await);
    let said = world
        .act("total", named(MENU, Some("fable"), Some("max")))
        .await;
    assert!(said.ok && said.action.is_none() && said.launch.is_none());
    let said = world.act("total", ask("Fix the tax")).await;
    let id = said.action.unwrap().id;
    let start = Change::Start {
        id,
        model: None,
        effort: Some("max".to_owned()),
        now: false,
        untested: false,
    };
    let said = world.act("total", start).await;
    assert!(said.message.contains("the person is asked"), "{said:?}");
    // One more worker there, by the call that says why and by the one that does not.
    let more = |task: &str| OpenParams {
        record: LaunchRecord {
            mission: Some("total".to_owned()),
            task: Some(task.to_owned()),
            ..world.names("more", "fable", "", Some("boss")).record
        },
        ..OpenParams::default()
    };
    let (worker, _) = world.waits(more("Write the texts")).await;
    let why = world
        .seat(more("Write the tests").record)
        .await
        .unwrap_err();
    assert!(why.contains("the person is asked"), "{why}");
    // A coordinator and a lead hand out work: that is ordinary.
    for (kind, name) in [(Place::Mission, "whole"), (Place::Lead, "chief")] {
        let mut asked = world.names(name, "fable", "", Some("boss"));
        asked.record.kind = kind;
        asked.record.task = Some(MENU.to_owned());
        asked.record.mission = (kind == Place::Mission).then(|| name.to_owned());
        asked.record.trees = (kind == Place::Mission).then(Vec::new);
        world.waits(asked).await;
    }
    drop(by);
    let all = world.all_waiting().await;
    let doors: Vec<bool> = all.iter().map(|one| one.door == Door::Launch).collect();
    assert_eq!(doors, [false, false, true, true, true, true]);
    let card = world.mission("total", |m| m.actions.len() == 2).await;
    assert!(card.actions.iter().all(|a| a.effort.is_none()), "{card:?}");
    // The effort, then the model, and it is the action of whoever asked.
    let first = world.picks(all[0].id, Some(Pick::Table)).await;
    assert!(first.ok && first.action.is_none(), "{first:?}");
    let then = world.picks(all[0].id, Some(Pick::Named)).await;
    assert!(then.ok && then.action.is_some(), "{then:?}");
    let card = world.mission("total", |m| m.actions.len() == 3).await;
    let action = &card.actions[2];
    assert_eq!(action.by, Asker::agent("boss", "boss"));
    assert_eq!(action.model.as_deref(), Some("fable"));
    assert_eq!(action.effort.as_deref(), Some("high"));
    let begun = world.picks(all[1].id, Some(Pick::Named)).await;
    assert!(begun.ok, "{begun:?}");
    let card = world
        .mission("total", |m| {
            m.actions.iter().any(|a| a.effort.as_deref() == Some("max"))
        })
        .await;
    let action = card.actions.iter().find(|a| a.id == id).unwrap();
    assert_eq!(action.effort.as_deref(), Some("max"));
    // The worker takes its place on the person's answer.
    let yes = OpenParams {
        yes: Some(worker),
        pick: Some(Pick::Named),
        ..more("Write the texts")
    };
    let (given, _) = alone(world.open(yes).await);
    assert!(given.seat.is_some() && given.action.is_some());
    assert_eq!(given.parent.as_deref(), Some("boss"));
    // What waits for a mission that is closed waits no more.
    assert!(world.told_of("boss", "They chose").await);
}

/// Its subject first, then what it names: one question at a time, one request.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_launch_that_waits_for_both_is_asked_its_subject_first() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let asked = |name: &str, parent| OpenParams {
        because: Some("only the words change".to_owned()),
        record: LaunchRecord {
            task: Some(
                "Translate the landing page into Spanish, with the product names".to_owned(),
            ),
            ..world.names(name, "", "max", parent).record
        },
        more: More {
            effort: Some("max".to_owned()),
            ..More::default()
        },
        ..OpenParams::default()
    };
    let (one, other) = {
        let _by = common::run_by(boss);
        world.landing(Some("boss")).await;
        let one = world.waits(asked("texts", Some("boss"))).await.0;
        let other = world.waits(asked("words", Some("boss"))).await.0;
        (one, other)
    };
    let all = world.all_waiting().await;
    assert!(
        all.iter()
            .all(|w| w.above.is_none() && !w.beside.is_empty())
    );
    let early = world.picks(one, Some(Pick::Table)).await;
    assert!(!early.ok && early.message.contains("another subject"));
    // Joined: an action there, which waits for its effort.
    let join = Chosen {
        id: one,
        join: Some("landing".to_owned()),
        ..Chosen::default()
    };
    let said = world.client.call::<SubjectAnswer>(join).await.unwrap();
    assert!(said.ok && said.action.is_none(), "{said:?}");
    assert!(
        said.message.contains("One more thing to choose"),
        "{said:?}"
    );
    let all = world.all_waiting().await;
    assert_eq!(all[0].door, Door::Join("landing".to_owned()));
    let done = world.picks(one, Some(Pick::Table)).await;
    assert!(done.ok && done.action.is_some(), "{done:?}");
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    assert_eq!(card.actions[1].effort.as_deref(), Some("high"));
    // Opened beside: the same, and its agent starts once both are settled.
    let yes = OpenParams {
        yes: Some(other),
        because: None,
        ..asked("words", None)
    };
    assert_eq!(world.waits(yes.clone()).await.0, other);
    assert_eq!(world.open_ones().await, ["landing"]);
    let picked = OpenParams {
        pick: Some(Pick::Named),
        ..yes
    };
    alone(world.open(picked).await);
    assert_eq!(world.all_waiting().await, []);
}

/// What is wrong in a repository, and the settings of an agent that runs.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fix_waits_and_goes_on_for_its_agent() {
    let world = start().await;
    let boss = world.lead("boss").await;
    world.tag("v1.2.0");
    {
        let _by = common::run_by(boss);
        let params = FixParams {
            repo: world.repo.clone(),
            words: TOTAL.to_owned(),
            effort: Some("max".to_owned()),
            ..FixParams::default()
        };
        let said = world.client.call::<MissionFix>(params).await.unwrap();
        assert!(said.ok && said.launch.is_none() && !said.opened, "{said:?}");
    }
    let id = world.all_waiting().await[0].id;
    let said = world.picks(id, Some(Pick::Named)).await;
    assert!(said.opened && said.launch.is_some(), "{said:?}");
    let card = world.mission("shop-1.2.1", |m| m.actions.len() == 2).await;
    assert_eq!(card.actions[0].effort.as_deref(), Some("max"));
    assert_eq!(card.actions[0].by.name.as_deref(), Some("boss"));
}
