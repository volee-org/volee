//! One subject is one mission (ADR 0093): real repositories, the daemon and its
//! socket, no agent.

use volee_proto::settings::{SetParams as SettingParams, SettingsSet};
use volee_proto::subject::{
    AnswerParams as BesideParams, JudgeParams, Judged, LaunchOpen, More, OpenParams, Opened, Said,
    SubjectAnswer, SubjectJudge, SubjectList, Waiting,
};
use volee_sound::Kind;
use volee_store::StoredLetter;

use super::*;

/// The subject of `landing`, which each test opens first.
const LANDING: &str = "Redesign the landing page of the product";
/// The same subject, in other words.
const VARIATIONS: &str = "Five variations of the landing page of the product";
/// One that may be another subject, and may not.
const TEXTS: &str = "Translate the landing page into Spanish, with the product names";
/// One that is another.
const MENU: &str = "Repair the menu of the phone";
/// What [`TEXTS`] asks, in words that share only one with it, and too few with
/// [`LANDING`] to be seen alone.
const SPANISH: &str = "Put every sentence in Spanish for the visitors";
const WHY: &str = "only the words of the page change";

impl World {
    pub(super) fn asks(&self, name: &str, task: &str, parent: Option<&str>) -> OpenParams {
        OpenParams {
            record: LaunchRecord {
                task: Some(task.to_owned()),
                parent: parent.map(str::to_owned),
                ..self.worker(name)
            },
            ..OpenParams::default()
        }
    }

    pub(super) async fn open(&self, params: OpenParams) -> Result<Opened, String> {
        let said = self.client.call::<LaunchOpen>(params).await;
        said.map_err(|error| error.to_string())
    }

    /// Opens `landing`, asked by `parent`.
    pub(super) async fn landing(&self, parent: Option<&str>) {
        let opened = self.open(self.asks("landing", LANDING, parent)).await;
        assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
        self.mission("landing", |_| true).await;
    }

    /// What the form is told of a launch before it is asked.
    async fn judged(&self, name: &str, task: &str) -> Judged {
        let params = JudgeParams {
            name: name.to_owned(),
            task: task.to_owned(),
            repos: vec![self.repo.clone()],
        };
        self.client.call::<SubjectJudge>(params).await.unwrap()
    }

    async fn waiting(&self) -> Vec<Waiting> {
        self.client.call::<SubjectList>(Empty {}).await.unwrap()
    }

    async fn answers(&self, id: u32, join: Option<&str>) -> Answer {
        let params = BesideParams {
            id,
            join: join.map(str::to_owned),
            pick: None,
            by: None,
        };
        self.client.call::<SubjectAnswer>(params).await.unwrap()
    }

    /// The launch of the texts that the agent which calls says is another subject.
    async fn argued(&self, parent: Option<&str>) -> u32 {
        let params = OpenParams {
            because: Some(WHY.to_owned()),
            more: More {
                model: Some("opus".to_owned()),
                ..More::default()
            },
            ..self.asks("texts", TEXTS, parent)
        };
        match self.open(params).await.unwrap() {
            Opened::Waits { id, message } => {
                assert!(message.contains("not launched yet"), "{message}");
                id
            }
            other => panic!("{other:?}"),
        }
    }

    /// The names of the open missions.
    pub(super) async fn open_ones(&self) -> Vec<String> {
        let snapshot = self.snapshot(|s| !s.missions.is_empty()).await;
        let open = snapshot.missions.into_iter();
        open.filter(|m| m.closed_on.is_none())
            .map(|m| m.name)
            .collect()
    }

    pub(super) fn journal_says(&self, words: &str) -> bool {
        let journal = self.store.journal(50).unwrap();
        journal.iter().any(|line| line.message.contains(words))
    }

    /// What volee wrote to `session` about a launch that waited.
    async fn answered(&self, session: &str) -> StoredLetter {
        for _ in 0..TRIES {
            let letters = self.store.newest_letters(0).unwrap();
            let its = |l: &StoredLetter| l.session_id == session && l.text.contains("it waited");
            if let Some(letter) = letters.into_iter().find(its) {
                return letter;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("volee wrote nothing to {session}");
    }
}

fn joined(opened: Result<Opened, String>) -> Answer {
    match opened {
        Ok(Opened::Joined(answer)) => *answer,
        other => panic!("{other:?}"),
    }
}

fn unsure(opened: Result<Opened, String>) -> String {
    match opened {
        Ok(Opened::Unsure { message, .. }) => message,
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn of_two_launches_at_once_on_one_subject_only_one_opens() {
    let world = start().await;
    let socket = Paths::rooted(world.repo.with_file_name("volee")).socket;
    let other = Client::connect(&socket).await.unwrap();
    let (one, two) = tokio::join!(
        world.open(world.asks("landing", LANDING, None)),
        other.call::<LaunchOpen>(world.asks("landing-5-variations", VARIATIONS, None)),
    );
    let all = [one.unwrap(), two.unwrap()];
    let alone = |opened: &&Opened| matches!(opened, Opened::Alone { .. });
    let joined = |opened: &&Opened| matches!(opened, Opened::Joined(_));
    assert_eq!(all.iter().filter(alone).count(), 1, "{all:?}");
    assert_eq!(all.iter().filter(joined).count(), 1, "{all:?}");
    assert_eq!(world.open_ones().await.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_same_subject_joins_and_keeps_what_was_named() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let _by = common::run_by(boss);
    world.landing(Some("boss")).await;
    let params = OpenParams {
        more: More {
            model: Some("opus".to_owned()),
            effort: Some("high".to_owned()),
            ..More::default()
        },
        ..world.asks("landing-5-variations", VARIATIONS, Some("boss"))
    };
    let answer = joined(world.open(params.clone()).await);
    let says = "joined landing as action 2: same subject (landing, product)";
    assert!(answer.message.starts_with(says), "{}", answer.message);
    // The way back is named to who may take it, and in the Journal.
    let way = "Until it is done: `volee mission split landing/2`";
    assert!(answer.message.contains(way), "{answer:?}");
    assert!(world.journal_says(way));
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    let action = &card.actions[1];
    assert_eq!(action.model.as_deref(), Some("opus"));
    assert_eq!(action.effort.as_deref(), Some("high"));
    assert!(!action.unsure);
    assert_eq!(action.by, Asker::agent("boss", "boss"));
    assert!(world.journal_says(says));
    // Its client asks again when it had no answer: one action all the same.
    joined(world.open(params).await);
    // A coordinator is not started either.
    let record = LaunchRecord {
        id: "whole".to_owned(),
        kind: Place::Mission,
        mission: Some("whole".to_owned()),
        objective: Some(LANDING.to_owned()),
        trees: Some(Vec::new()),
        ..world.asks("whole", LANDING, Some("boss")).record
    };
    let whole = OpenParams {
        record: record.clone(),
        ..OpenParams::default()
    };
    let answer = joined(world.open(whole).await);
    assert!(answer.message.contains("as action 3: the same words"));
    assert_eq!(world.open_ones().await, ["landing"]);
    // A client that does not know the rule is refused, and told where to go.
    let why = world.client.call::<RecordsPut>(record).await.unwrap_err();
    assert!(why.to_string().contains("mission ask landing"), "{why}");
    let old = world
        .asks("landing-variations", VARIATIONS, Some("boss"))
        .record;
    let why = world.seat(old).await.unwrap_err();
    assert!(why.contains("--mission landing"), "{why}");
    // What is undone by hand leaves.
    assert!(world.act("landing", Change::Drop { id: 3 }).await.ok);
}

/// A lead adds nothing by itself to the mission of another one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn who_may_not_ask_in_a_mission_proposes_it_there() {
    let world = start().await;
    let (boss, other) = (world.lead("boss").await, world.lead("other").await);
    {
        let _by = common::run_by(boss);
        world.landing(Some("boss")).await;
    }
    let _by = common::run_by(other);
    let params = world.asks("landing-5-variations", VARIATIONS, Some("other"));
    let answer = joined(world.open(params).await);
    assert!(answer.launch.is_none() && answer.message.contains("is proposed there"));
    assert!(!answer.message.contains("mission drop"), "it may not");
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    assert_eq!(card.actions[1].origin, Origin::Proposed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_doubt_starts_nothing_and_an_agent_that_joins_is_marked() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let by = common::run_by(boss);
    world.landing(Some("boss")).await;
    let message = unsure(world.open(world.asks("texts", TEXTS, Some("boss"))).await);
    for words in [
        "not launched",
        &format!("landing: {LANDING} ("),
        &format!("mission ask landing '{TEXTS}'"),
        "--because",
    ] {
        assert!(message.contains(words), "{words}: {message}");
    }
    assert_eq!(world.open_ones().await, ["landing"]);
    // Other words for the same thing, a moment after.
    let spanish = world.asks("spanish", SPANISH, Some("boss"));
    let other = unsure(world.open(spanish).await);
    assert!(other.contains("a moment ago you asked"), "{other}");
    assert!(other.contains("mission ask landing"), "{other}");
    // The person is not held by what an agent was refused, and is told nothing more.
    drop(by);
    let person = world.asks("spanish", SPANISH, None);
    let Ok(Opened::Alone { said, .. }) = world.open(person).await else {
        panic!("the person launches another subject")
    };
    assert_eq!(said, Vec::<String>::new());
    let _by = common::run_by(boss);
    let asked = Change::Ask {
        words: TEXTS.to_owned(),
        model: None,
        effort: None,
        now: false,
    };
    assert!(world.act("landing", asked).await.ok);
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    assert!(card.actions[1].unsure);
    assert!(world.journal_says("volee was not sure"));
    // It joined: what it launches next is judged on its own words.
    let next = world.asks("speed", "Measure how fast the tests run", Some("boss"));
    let opened = world.open(next).await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
}

/// Only what it was refused is in doubt: the rest of what it asks there is not.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_mark_of_a_doubt_is_only_on_what_was_refused() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let _by = common::run_by(boss);
    world.landing(Some("boss")).await;
    unsure(world.open(world.asks("texts", TEXTS, Some("boss"))).await);
    for (at, words, marked) in [
        (1, "Measure how fast the tests run", false),
        // In other words, as for a launch.
        (2, SPANISH, true),
        // It was asked there: nothing is in doubt any more.
        (3, TEXTS, false),
    ] {
        assert!(world.act("landing", ask(words)).await.ok);
        let card = world.mission("landing", |m| m.actions.len() > at).await;
        assert_eq!(card.actions[at].unsure, marked, "{words}");
    }
}

/// A launch that waits for the person calls them as any question does, once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_launch_that_waits_rings_and_notifies_once() {
    let mut world = start().await;
    let boss = world.lead("boss").await;
    let _by = common::run_by(boss);
    world.landing(Some("boss")).await;
    // The client that read a snapshot is an open interface, which shows the request:
    // nobody is notified while it is there.
    let socket = Paths::rooted(world.repo.with_file_name("volee")).socket;
    world.client = Client::connect(&socket).await.unwrap();
    let questions = || {
        let rang = world.rang.lock().unwrap();
        rang.iter().filter(|k| **k == Kind::Question).count()
    };
    let told = || std::fs::read_to_string(&world.notified).unwrap_or_default();
    assert_eq!((questions(), told()), (0, String::new()));
    let id = world.argued(Some("boss")).await;
    for _ in 0..200 {
        if questions() > 0 && !told().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // Asked again, it is the same request.
    assert_eq!(world.argued(Some("boss")).await, id);
    tokio::time::sleep(Duration::from_millis(800)).await;
    assert_eq!(questions(), 1);
    let told = told();
    assert_eq!(told.lines().count(), 1, "{told}");
    assert!(told.contains("boss waits for a question"), "{told}");
    assert!(told.contains(WHY), "{told}");
}

/// A lead that launches several things at once is held for the one in doubt only.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unrelated_launch_right_after_a_refusal_opens() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let _by = common::run_by(boss);
    world.landing(Some("boss")).await;
    unsure(world.open(world.asks("texts", TEXTS, Some("boss"))).await);
    let opened = world.open(world.asks("menu", MENU, Some("boss"))).await;
    let Ok(Opened::Alone { said, .. }) = opened else {
        panic!("{opened:?}")
    };
    // As for any other: it is told what is open, and so is the Journal.
    let line = format!("mission ask landing '{MENU}'");
    assert!(said.join("\n").contains(&line), "{said:?}");
    assert!(world.journal_says("opened beside landing"));
    // What was refused still is, in its words and in others.
    unsure(world.open(world.asks("texts", TEXTS, Some("boss"))).await);
    unsure(
        world
            .open(world.asks("spanish", SPANISH, Some("boss")))
            .await,
    );
}

/// The program stops the doubles it can see, and says what is open beside the rest.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_that_opens_a_mission_is_told_of_the_others() {
    let world = start().await;
    let (boss, other) = (world.lead("boss").await, world.lead("other").await);
    let by = common::run_by(boss);
    world.landing(Some("boss")).await;
    let opened = world.open(world.asks("menu", MENU, Some("boss"))).await;
    let Ok(Opened::Alone { said, .. }) = opened else {
        panic!("{opened:?}")
    };
    let said = said.join("\n");
    assert!(said.contains(&format!("landing: {LANDING}")), "{said}");
    let line = format!("mission ask landing '{MENU}'");
    assert!(said.contains(&line), "{said}");
    assert!(world.journal_says("opened beside landing"));
    drop(by);
    // One that leads none of them is not given a command that would be refused.
    let _by = common::run_by(other);
    let task = "Measure how fast the tests run";
    let opened = world.open(world.asks("speed", task, Some("other"))).await;
    let Ok(Opened::Alone { said, .. }) = opened else {
        panic!("{opened:?}")
    };
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(!said.join("\n").contains("mission ask"), "{said:?}");
}

/// Nobody but the person answers, though the lead answers their questions.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_the_person_answers_a_launch_that_waits() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let set = SettingParams {
        key: "lead.answers".to_owned(),
        value: Some(true.into()),
    };
    let set = world.client.call::<SettingsSet>(set).await.unwrap();
    assert!(set.ok, "{set:?}");
    world.snapshot(|s| s.lead_answers).await;
    let _by = common::run_by(boss);
    world.landing(Some("boss")).await;
    let id = world.argued(Some("boss")).await;
    for join in [None, Some("landing")] {
        let said = world.answers(id, join).await;
        assert!(!said.ok && said.message.contains("person"), "{said:?}");
    }
    let yes = OpenParams {
        yes: Some(id),
        ..world.asks("texts", TEXTS, Some("boss"))
    };
    let why = world.open(yes).await.unwrap_err();
    assert!(why.contains("person"), "{why}");
    // Asked twice, it waits once.
    assert_eq!(world.argued(Some("boss")).await, id);
    let waiting = world.waiting().await;
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].because, WHY);
    assert_eq!(waiting[0].beside[0].name, "landing");
    assert_eq!(world.open_ones().await, ["landing"]);
    let shown = world.snapshot(|s| !s.beside.is_empty()).await;
    assert_eq!(shown.beside, waiting);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_person_opens_joins_or_drops_what_waits() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let by = || common::run_by(boss);
    {
        let _by = by();
        world.landing(Some("boss")).await;
        world.argued(Some("boss")).await;
    }
    // Dropped.
    assert!(world.answers(1, None).await.ok);
    assert!(world.answered("boss").await.text.contains("dropped it"));
    assert_eq!(world.waiting().await, []);
    assert!(
        world
            .answers(1, None)
            .await
            .message
            .contains("no launch waits as 1")
    );
    // Joined: started by the person, asked by the agent.
    let id = {
        let _by = by();
        world.argued(Some("boss")).await
    };
    assert_eq!(id, 2);
    assert!(!world.answers(id, Some("another")).await.ok);
    let said = world.answers(id, Some("landing")).await;
    assert!(said.ok, "{said:?}");
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    let action = &card.actions[1];
    assert!(action.unsure);
    assert_eq!(action.model.as_deref(), Some("opus"));
    assert_eq!(action.by, Asker::agent("boss", "boss"));
    assert_eq!(action.started_by, Some(Asker::person()));
    assert!(world.act("landing", Change::Drop { id: 2 }).await.ok);
    // Opened beside: other words than those that wait are refused.
    let id = {
        let _by = by();
        world.argued(Some("boss")).await
    };
    let yes = |task: &str| OpenParams {
        yes: Some(id),
        ..world.asks("texts", task, None)
    };
    assert!(world.open(yes(MENU)).await.is_err());
    let opened = world.open(yes(TEXTS)).await;
    let Ok(Opened::Alone { record, .. }) = opened else {
        panic!("{opened:?}")
    };
    // It is the launch of whoever asked.
    assert_eq!(record.parent.as_deref(), Some("boss"));
    let card = world.mission("texts", |m| m.actions.len() == 1).await;
    assert_eq!(card.parent.as_deref(), Some("boss"));
    assert_eq!(card.actions[0].by, Asker::agent("boss", "boss"));
    assert_eq!(card.actions[0].started_by, Some(Asker::person()));
    assert_eq!(world.waiting().await, []);
    assert!(world.journal_says("opened beside landing, as the person said"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_mission_that_closes_takes_the_request_away() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let id = {
        let _by = common::run_by(boss);
        world.launched("landing", Some("boss"), 4_000_001).await;
        world.argued(Some("boss")).await
    };
    let closed = world.close("landing").await;
    assert_eq!(closed, Ok(()));
    let told = world.answered("boss").await.text;
    assert!(told.contains("landing is closed since"), "{told}");
    assert!(told.contains("Launch it again"), "{told}");
    assert_eq!(world.waiting().await, []);
    let yes = OpenParams {
        yes: Some(id),
        ..world.asks("texts", TEXTS, None)
    };
    assert!(world.open(yes).await.is_err());
}

/// A job that runs each hour would ask each hour.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_script_neither_joins_nor_asks() {
    let world = start_called(Duration::from_millis(100), common::detached).await;
    world.landing(None).await;
    let _nobody = common::from_nowhere();
    let because = Some(WHY.to_owned());
    for params in [
        world.asks("landing-5-variations", VARIATIONS, None),
        world.asks("texts", TEXTS, None),
        OpenParams {
            because,
            ..world.asks("texts", TEXTS, None)
        },
    ] {
        let why = world.open(params).await.unwrap_err();
        assert!(why.contains("refused") && why.contains("landing"), "{why}");
    }
    assert_eq!(world.waiting().await, []);
    let card = world.mission("landing", |_| true).await;
    assert_eq!(card.actions.len(), 1);
    // Another subject opens, as today.
    let opened = world.open(world.asks("menu", MENU, None)).await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
}

/// Another daemon on the same database: the one that starts after a stop.
pub(super) async fn starts_again(world: &World) -> Client {
    let first = Paths::rooted(world.repo.with_file_name("volee"));
    let paths = Paths {
        socket: first.socket.with_file_name("again.sock"),
        ..first
    };
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let (socket, database) = (paths.socket.clone(), paths.database());
    let config = Config {
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&world.harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(volee_git::GitCli::new())),
            callers: common::typed,
            agent_at: common::agent_at,
            ..EvidenceSources::default()
        },
        hook_server: None,
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(100),
            database,
        }),
        paths,
    };
    tokio::spawn(Daemon::serve(listener, config));
    Client::connect(&socket).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_launch_still_waits_for_a_daemon_that_starts_again() {
    let world = start().await;
    world.landing(None).await;
    let id = world.argued(None).await;
    let again = starts_again(&world).await;
    let waiting = again.call::<SubjectList>(Empty {}).await.unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!((waiting[0].id, waiting[0].because.as_str()), (id, WHY));
    let dropped = BesideParams {
        id,
        ..BesideParams::default()
    };
    let said = again.call::<SubjectAnswer>(dropped).await.unwrap();
    assert!(said.ok, "{said:?}");
    assert_eq!(world.waiting().await, []);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_action_of_many_is_found_and_the_others_do_not_add_up() {
    let world = start().await;
    let opened = world
        .open(world.asks("cart", "Repair the basket", None))
        .await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
    for number in 1..=64 {
        let words = if number == 40 {
            LANDING.to_owned()
        } else {
            format!("Sort the drawer{number} beside the lamp{number}")
        };
        let asked = Change::Ask {
            words,
            model: None,
            effort: None,
            now: false,
        };
        assert!(world.act("cart", asked).await.ok);
    }
    let begun = std::time::Instant::now();
    let opened = world.open(world.asks("menu", MENU, None)).await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
    let answer = joined(world.open(world.asks("landing", LANDING, None)).await);
    assert!(begun.elapsed() < Duration::from_secs(30));
    assert!(
        answer
            .message
            .starts_with("joined cart as action 66: the same words"),
        "{}",
        answer.message
    );
}

/// A file of git that nobody can read to its end while this is there: a pipe that
/// no one writes to. Dropped, whoever still reads it goes on.
struct Stuck {
    path: PathBuf,
    kept: Vec<u8>,
}

impl Stuck {
    /// Of the files that `branch` holds in `repo`: its commits still answer.
    fn files_of(repo: &Path, branch: &str) -> Self {
        let tree = git(repo, &["rev-parse", &format!("{branch}^{{tree}}")]);
        let path = repo.join(".git/objects").join(&tree[..2]).join(&tree[2..]);
        let kept = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&path).status();
        assert!(made.unwrap().success());
        Self { path, kept }
    }
}

impl Drop for Stuck {
    fn drop(&mut self) {
        // Open for both ways, it waits for nobody.
        let both = std::fs::File::options()
            .read(true)
            .write(true)
            .open(&self.path);
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::write(&self.path, &self.kept);
        drop(both);
    }
}

/// Git is asked for two seconds at most, and the words are judged without it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_git_that_hangs_holds_no_launch() {
    let world = start().await;
    world.landing(None).await;
    commit_in(&world, "landing").await;
    let stuck = Stuck::files_of(&world.repo, "mission/landing");
    let begun = std::time::Instant::now();
    let same = world.asks("landing-5-variations", VARIATIONS, None);
    let answer = joined(world.open(same).await);
    let took = begun.elapsed();
    assert!(
        answer.message.starts_with("joined landing as action 2"),
        "{}",
        answer.message
    );
    // It did hang, and the launch was held for that time and not more.
    assert!(took >= Duration::from_secs(2), "{took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    let begun = std::time::Instant::now();
    let opened = world.open(world.asks("menu", MENU, None)).await;
    let took = begun.elapsed();
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    drop(stuck);
}

/// A launch that names two repositories joins a mission only when it is the same in both.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_launch_over_several_repositories_is_judged_in_each() {
    let world = start().await;
    let till = world.repo.with_file_name("till");
    common::repository(&till);
    let both = |id: &str, task: &str| OpenParams {
        record: LaunchRecord {
            kind: Place::Mission,
            mission: Some(id.to_owned()),
            objective: Some(task.to_owned()),
            options: vec![format!("--add-dir={}", till.display())],
            trees: Some(Vec::new()),
            ..world.asks(id, task, None).record
        },
        more: More {
            repos: vec![world.repo.clone(), till.clone()],
            ..More::default()
        },
        ..OpenParams::default()
    };
    world.landing(None).await;
    // The same in one of them only: joining would lose the work of the other one.
    let message = unsure(world.open(both("landing-everywhere", LANDING)).await);
    assert!(
        message.contains(&format!("landing: {LANDING} (")),
        "{message}"
    );
    assert_eq!(world.open_ones().await, ["landing"]);
    // One open in both.
    let opened = world.open(both("menu", MENU)).await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
    let answer = joined(world.open(both("menu-again", MENU)).await);
    assert!(
        answer.message.starts_with("joined menu as action"),
        "{}",
        answer.message
    );
    // It is found from each of them, and the one of the first is not from the second.
    let there = |name: &str, task: &str| {
        let mut asked = world.asks(name, task, None);
        asked.record.cwd.clone_from(&till);
        asked
    };
    let answer = joined(world.open(there("menu-there", MENU)).await);
    assert!(
        answer.message.starts_with("joined menu as action"),
        "{}",
        answer.message
    );
    let opened = world.open(there("landing-there", LANDING)).await;
    assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
}

/// Nothing is left to do there and its branch is in the base: it is named, with the
/// command that closes it, and nothing joins it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_finished_mission_is_named_and_is_no_candidate() {
    let world = start().await;
    let (boss, agent) = (world.lead("boss").await, common::a_process());
    {
        let _by = common::run_by(boss);
        world.landing(Some("boss")).await;
    }
    let folder = commit_in(&world, "landing").await;
    world.list("landing", &folder, AgentState::Idle, agent);
    world.came("landing", agent).await;
    {
        let _by = common::run_by(agent);
        let said = world.done("The page is there", &[], None).await;
        assert!(said.ok, "{said:?}");
    }
    let _by = common::run_by(boss);
    // Done, and not in the base yet: it is joined.
    let asked = world.asks("landing-5-variations", VARIATIONS, Some("boss"));
    let answer = joined(world.open(asked).await);
    assert!(answer.message.starts_with("joined landing as action 2"));
    assert!(world.act("landing", Change::Drop { id: 2 }).await.ok);
    git(
        &world.repo,
        &["merge", "-q", "--no-ff", "-m", "landing", "mission/landing"],
    );
    let asked = world.asks("landing-6-variations", VARIATIONS, Some("boss"));
    let opened = world.open(asked).await;
    let Ok(Opened::Alone { said, .. }) = opened else {
        panic!("{opened:?}")
    };
    // Named as finished, and not among those that are open.
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("landing had this subject"), "{said:?}");
    assert!(said[0].contains("mission close landing"), "{said:?}");
    let card = world.mission("landing", |_| true).await;
    assert!(card.actions.iter().all(|a| a.id < 3), "{:?}", card.actions);
}

/// The yes would be for all those it was asked beside.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_of_two_candidates_that_closes_takes_the_request_away_once() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let asked = || world.argued(Some("boss"));
    let id = {
        let _by = common::run_by(boss);
        world.launched("landing", Some("boss"), 4_000_001).await;
        let words = "Count the product names of the Spanish page";
        let opened = world.open(world.asks("names", words, None)).await;
        assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
        asked().await
    };
    let waiting = world.waiting().await;
    let beside: Vec<&str> = (waiting[0].beside.iter())
        .map(|one| one.name.as_str())
        .collect();
    assert_eq!(beside.len(), 2, "{beside:?}");
    // The other one is still open, and nothing is joined to it by itself.
    assert_eq!(world.close("landing").await, Ok(()));
    let told = world.answered("boss").await.text;
    assert!(told.contains("landing is closed since"), "{told}");
    assert!(!world.answers(id, Some("names")).await.ok);
    let card = world.mission("names", |_| true).await;
    assert_eq!(card.actions.len(), 1);
    // Launched again, it is another request, beside what is left.
    let again = {
        let _by = common::run_by(boss);
        asked().await
    };
    assert_ne!(again, id);
    let waiting = world.waiting().await;
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].beside.len(), 1);
    assert_eq!(waiting[0].beside[0].name, "names");
}

/// Neither is lost, and each has its own answer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_requests_at_once_both_wait() {
    let world = start().await;
    world.landing(None).await;
    let socket = Paths::rooted(world.repo.with_file_name("volee")).socket;
    let other = Client::connect(&socket).await.unwrap();
    let argued = |name: &str, task: &str| OpenParams {
        because: Some(WHY.to_owned()),
        ..world.asks(name, task, None)
    };
    let colours = "Choose the colours of the landing page of each product";
    let (one, two, again) = tokio::join!(
        world.open(argued("texts", TEXTS)),
        other.call::<LaunchOpen>(argued("colours", colours)),
        world.open(argued("texts", TEXTS)),
    );
    let id = |opened: Opened| match opened {
        Opened::Waits { id, .. } => id,
        other => panic!("{other:?}"),
    };
    let (one, two) = (id(one.unwrap()), id(two.unwrap()));
    assert_ne!(one, two);
    assert_eq!(id(again.unwrap()), one, "asked twice, it waits once");
    assert_eq!(world.waiting().await.len(), 2);
    // Answered at once as well, and one of them twice.
    let drop = BesideParams {
        id: two,
        ..BesideParams::default()
    };
    let (joined, dropped, late) = tokio::join!(
        world.answers(one, Some("landing")),
        other.call::<SubjectAnswer>(drop),
        world.answers(one, Some("landing")),
    );
    assert!(dropped.unwrap().ok);
    assert!(joined.ok != late.ok, "{joined:?} {late:?}");
    assert_eq!(world.waiting().await, []);
    let card = world.mission("landing", |m| m.actions.len() > 1).await;
    assert_eq!(card.actions.len(), 2);
}

/// What the form of the interface asks while the person fills it: nothing is opened,
/// joined or kept by it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_is_typed_is_judged_and_nothing_comes_of_it() {
    let world = start().await;
    assert_eq!(world.judged("texts", TEXTS).await, Judged::default());
    world.landing(None).await;
    let same = world.judged("landing-5-variations", VARIATIONS).await;
    assert_eq!(same.unsure, []);
    let same = same.same.unwrap();
    assert_eq!(same.name, "landing");
    assert!(same.fact.contains("(landing, product)"), "{same:?}");
    let unsure = world.judged("texts", TEXTS).await;
    assert_eq!((unsure.same, unsure.unsure.len()), (None, 1));
    assert_eq!(world.judged("menu", MENU).await, Judged::default());
    // A name in use is refused as one.
    assert_eq!(world.judged("landing", TEXTS).await, Judged::default());
    let card = world.mission("landing", |_| true).await;
    assert_eq!(card.actions.len(), 1);
    assert_eq!(world.waiting().await, []);
    assert_eq!(world.open_ones().await, ["landing"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_the_person_says_of_a_subject_is_done_at_once() {
    let world = start().await;
    let boss = world.lead("boss").await;
    world.landing(None).await;
    let read = world.judged("texts", TEXTS).await.unsure.remove(0).launch;
    let says = |name: &str, task: &str, said: Said| OpenParams {
        subject: Some(said),
        ..world.asks(name, task, None)
    };
    // The word of an agent is not theirs.
    {
        let _by = common::run_by(boss);
        for said in [Said::Same(read.clone()), Said::Other(vec![read.clone()])] {
            let why = world.open(says("texts", TEXTS, said)).await.unwrap_err();
            assert!(why.contains("person"), "{why}");
        }
    }
    // It is for the missions they read.
    for said in [Said::Same("gone".to_owned()), Said::Other(Vec::new())] {
        let why = world.open(says("texts", TEXTS, said)).await.unwrap_err();
        assert!(why.contains("nothing was launched"), "{why}");
    }
    let same = Said::Same(read.clone());
    let answer = joined(world.open(says("texts", TEXTS, same)).await);
    assert!(answer.ok, "{answer:?}");
    let card = world.mission("landing", |m| m.actions.len() == 2).await;
    assert!(!card.actions[1].unsure, "{card:?}");
    assert_eq!(world.open_ones().await, ["landing"]);
    // Another subject, also where volee was sure that it was the same.
    let other = || Said::Other(vec![read.clone()]);
    for (name, task) in [("landing-5-variations", VARIATIONS), ("menu", MENU)] {
        let opened = world.open(says(name, task, other())).await;
        assert!(matches!(opened, Ok(Opened::Alone { .. })), "{opened:?}");
    }
    assert!(world.journal_says("opened beside landing, as the person said"));
    assert!(world.journal_says(" --into landing`"));
    assert_eq!(world.waiting().await, []);
}
