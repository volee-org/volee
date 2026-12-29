//! The state of an agent never waits for git: a real daemon, a listing the test
//! sets, real repositories, and a git the test holds for as long as it wants.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{FakeHarness, TRIES, git, repository};
use tokio::net::UnixListener;
use tokio::sync::mpsc::UnboundedReceiver;
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::{AgentState, InputRequest};
use volee_daemon::{
    AgentsViewConfig, Chime, Config, Daemon, EvidenceSources, HoldSettings, HookServerConfig,
    ManualClock,
};
use volee_harness::Harness;
use volee_proto::act::{
    AgentRef, Fix, FixParams, JournalLine, JournalList, JournalParams, ListWorktrees, Merge,
    MergeParams, SetAside, TidyWorktree, WorkGet, WorktreesList, WorktreesSetAside, WorktreesTidy,
};
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::paths::Paths;
use volee_proto::records::{EndingParams, LaunchRecord, RecordsEnding};
use volee_proto::rpc::Notification;
use volee_proto::trees::{MissionRelease, ReleaseParams};
use volee_proto::ui::{Place, Snapshot, UiAgent, UiSubscribe};
use volee_sound::Kind;
use volee_store::{NewHookEvent, Store};

const ID: &str = "11111111-2222-4333-8444-555555555555";
/// The daemon of these tests started at 10 seconds.
const AFTER: i64 = 20_000;
/// No test waits so long.
const LONG: Duration = Duration::from_secs(60);

struct World {
    socket: PathBuf,
    harness: Arc<FakeHarness>,
    store: Store,
    repo: PathBuf,
    worktree: PathBuf,
    /// While this file is there, git does not answer.
    hold: PathBuf,
    rung: Arc<Mutex<Vec<Kind>>>,
    _dir: tempfile::TempDir,
}

/// Acts wait for git as long as it takes.
fn start() -> World {
    start_with(LONG, LONG, false)
}

/// One agent at work in a worktree with a commit to read, seen by the daemon, which
/// waits for git for `patience` before it refuses an act, and stops a git command after
/// `stopped`. In a folder with a file `<folder>.hold` beside it, git hangs, and with
/// `<folder>.broken` it fails to say what is not committed. git does not answer from the
/// start when it is `held`. With `<folder>.slow`, git takes that many seconds to say what
/// changed there, and always says it.
fn start_with(patience: Duration, stopped: Duration, held: bool) -> World {
    start_ruled(patience, stopped, held, None)
}

/// The same, under these rules of the person, `{REPO}` being the repository.
fn start_ruled(patience: Duration, stopped: Duration, mute: bool, rules: Option<&str>) -> World {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("alpha");
    repository(&repo);
    let worktree = root.join("alpha-feat");
    let path = worktree.to_str().unwrap();
    let add = ["worktree", "add", "--quiet", "-b", "feat/invoices", path];
    git(&repo, &add);
    std::fs::write(worktree.join("invoices.rs"), "pub fn total() {}\n").unwrap();
    git(&worktree, &["add", "invoices.rs"]);
    git(&worktree, &["commit", "--quiet", "-m", "Add invoices"]);

    let hold = root.join("hold");
    let program = root.join("held-git");
    let script = format!(
        "#!/bin/sh\nwhile [ -e '{}' ] || [ -e \"$2.hold\" ]; do sleep 0.02; done\n\
         case \" $* \" in *' status '*) [ -e \"$2.slow\" ] && \
         echo >> \"$2.asked\" && sleep \"$(cat \"$2.slow\")\";; esac\n\
         case \" $* \" in *' ls-files --others '*) \
         [ -e \"$2.broken\" ] && echo 'fatal: it broke' >&2 && exit 128;; esac\n\
         exec git \"$@\"\n",
        hold.display()
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();

    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    if let Some(rules) = rules {
        std::fs::create_dir_all(&paths.config_dir).unwrap();
        let rules = rules.replace("{REPO}", &repo.to_string_lossy());
        std::fs::write(paths.config_dir.join("rules.lua"), rules).unwrap();
    }
    let database = paths.database();
    let socket = paths.socket.clone();
    let listener = UnixListener::bind(&socket).unwrap();
    let rung = Arc::new(Mutex::new(Vec::new()));
    let rings = Arc::clone(&rung);
    let chime = Chime::new(
        || {
            let mut sound = volee_config::Sound::default();
            sound.finished.enabled = Some(true);
            sound.question.enabled = Some(true);
            volee_sound::Settings::merge(&sound, &sound)
        },
        move |kind, _| rings.lock().unwrap().push(kind),
    );
    let world = World {
        socket,
        harness: Arc::new(FakeHarness::default()),
        store: Store::open(&database).unwrap(),
        repo,
        worktree,
        hold,
        rung,
        _dir: dir,
    };
    world.says("UserPromptSubmit", AFTER, "");
    world.is(AgentState::Working);
    if mute {
        world.hold_git();
    }
    let git = volee_git::GitCli::with_program(&program)
        .timeout(stopped)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "test@example.com")
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "test@example.com");
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&world.harness) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(git)),
            git_patience: patience,
            chime: Some(chime),
            callers: common::typed,
            ..EvidenceSources::default()
        },
        // The acts are there only with it.
        hook_server: Some(HookServerConfig {
            addr: "127.0.0.1:0".parse().unwrap(),
            token: "test".into(),
            database: database.clone(),
            hold: HoldSettings {
                permission_timeout: Duration::from_secs(600),
                question_timeout: Duration::from_secs(600),
            },
        }),
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(50),
            database,
        }),
    };
    tokio::spawn(Daemon::serve(listener, config));
    world
}

impl World {
    /// What the next listings say of the agent.
    fn is(&self, state: AgentState) {
        self.harness.set(vec![self.session(ID, state)]);
    }

    fn session(&self, id: &str, state: AgentState) -> ListedSession {
        ListedSession {
            alive: true,
            name: Some("billing".into()),
            ..ListedSession::new(SessionKey::claude(id), &self.worktree, state)
        }
    }

    fn says(&self, event: &str, at: i64, words: &str) {
        let payload = serde_json::json!({
            "hook_event_name": event, "session_id": ID, "last_assistant_message": words,
        });
        self.store
            .append_hook_event(&NewHookEvent {
                received_at: at,
                event: event.to_owned(),
                session_id: Some(ID.to_owned()),
                cwd: Some(self.worktree.to_string_lossy().into_owned()),
                payload: payload.to_string(),
            })
            .unwrap();
    }

    /// Its turn ends at `at`.
    fn stops(&self, at: i64, words: &str) {
        self.says("Stop", at, words);
        self.is(AgentState::Idle);
    }

    fn starts_again(&self, at: i64) {
        self.says("UserPromptSubmit", at, "");
        self.is(AgentState::Working);
    }

    fn hold_git(&self) {
        std::fs::write(&self.hold, "").unwrap();
    }

    fn let_git_go(&self) {
        std::fs::remove_file(&self.hold).unwrap();
    }

    /// An open interface, once it shows what git says.
    async fn interface(&self) -> (Client, UnboundedReceiver<Notification>) {
        let mut client = common::client(&self.socket).await;
        let mut updates = client.take_notifications().unwrap();
        let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
        if first.agents.is_empty() || one(&first).branch.is_none() {
            until(&mut updates, |agent| agent.branch.is_some()).await;
        }
        (client, updates)
    }

    async fn rings(&self, wanted: &[Kind]) {
        for _ in 0..TRIES {
            if *self.rung.lock().unwrap() == wanted {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?} rang, not {wanted:?}", self.rung.lock().unwrap());
    }

    async fn merge(&self) -> volee_proto::act::Acted {
        let client = common::client(&self.socket).await;
        client.call::<Merge>(self.merging()).await.unwrap()
    }

    fn merging(&self) -> MergeParams {
        MergeParams {
            session_id: ID.to_owned(),
            tip: git(&self.worktree, &["rev-parse", "HEAD"]),
            base: None,
            by: None,
            dry_run: false,
        }
    }

    fn has_landed(&self) -> bool {
        Path::new(&self.repo).join("invoices.rs").exists()
    }
}

fn one(snapshot: &Snapshot) -> &UiAgent {
    let mut agents = snapshot.agents.iter();
    agents.find(|agent| agent.session_id == ID).unwrap()
}

fn read(notification: Notification) -> Snapshot {
    serde_json::from_value(notification.params).unwrap()
}

/// The next time the interface shows what `wanted` says of the agent.
async fn until(
    updates: &mut UnboundedReceiver<Notification>,
    wanted: impl Fn(&UiAgent) -> bool,
) -> Snapshot {
    let found = async {
        loop {
            let snapshot = read(updates.recv().await.unwrap());
            if snapshot.agents.iter().any(|a| a.session_id == ID) && wanted(one(&snapshot)) {
                return snapshot;
            }
        }
    };
    let found = tokio::time::timeout(Duration::from_secs(60), found).await;
    found.expect("the interface never showed it")
}

fn rests(agent: &UiAgent) -> bool {
    agent.state == Some(AgentState::Idle)
}

fn works(agent: &UiAgent) -> bool {
    agent.state == Some(AgentState::Working)
}

#[tokio::test]
async fn a_state_shows_while_git_is_read_and_finished_work_waits_for_git() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.hold_git();
    world.stops(AFTER + 100, "Done: the invoices are there.");

    let shown = until(&mut updates, rests).await;
    let agent = one(&shown);
    assert_eq!(agent.branch.as_deref(), Some("feat/invoices"));
    assert_eq!(agent.changes.map(|c| c.ahead), Some(1), "the last number");
    assert!(!agent.finished, "git has not said so");
    assert!(world.rung.lock().unwrap().is_empty());

    world.let_git_go();
    let shown = until(&mut updates, |agent| agent.finished).await;
    assert!(rests(one(&shown)));
    world.rings(&[Kind::Finished]).await;
}

#[tokio::test]
async fn one_that_waits_in_its_words_calls_the_person_while_git_is_read() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.hold_git();
    let words = "All green. I wait for your approval to publish.";
    world.stops(AFTER + 100, words);
    let shown = until(&mut updates, |agent| agent.waits_for_person.is_some()).await;
    assert!(rests(one(&shown)));
    world.rings(&[Kind::Question]).await;
    world.let_git_go();
    until(&mut updates, |agent| agent.finished).await;
    // The same wait, read again with git, calls nobody twice.
    let rung = world.rung.lock().unwrap().clone();
    let asked = rung.iter().filter(|kind| **kind == Kind::Question);
    assert_eq!(asked.count(), 1, "{rung:?}");
}

/// git answers for a listing that is over: the agent stopped, and works again.
#[tokio::test]
async fn an_answer_of_git_that_comes_late_takes_no_state_back() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.hold_git();
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, rests).await;
    world.starts_again(AFTER + 200);
    until(&mut updates, works).await;
    world.let_git_go();

    tokio::time::sleep(Duration::from_millis(500)).await;
    while let Ok(later) = updates.try_recv() {
        let later = read(later);
        assert!(works(one(&later)), "{:?}", one(&later));
        assert!(!one(&later).finished);
    }
}

/// The screen says that it rests, and the last reading of git that it works.
#[tokio::test]
async fn an_act_on_an_agent_that_rests_waits_for_git_instead_of_being_refused() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.hold_git();
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, rests).await;

    let mut merging = Box::pin(world.merge());
    let soon = tokio::time::timeout(Duration::from_millis(400), &mut merging).await;
    assert!(soon.is_err(), "judged before git was read: {soon:?}");
    world.let_git_go();
    let done = merging.await;
    assert!(done.ok, "{done:?}");
    assert!(world.has_landed());
}

/// The last reading of git says that its work is finished, and the newest listing
/// that it works again.
#[tokio::test]
async fn nothing_is_merged_of_an_agent_that_went_back_to_work() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    world.starts_again(AFTER + 200);
    let shown = until(&mut updates, works).await;
    assert!(!one(&shown).finished);

    let mut merging = Box::pin(world.merge());
    let soon = tokio::time::timeout(Duration::from_millis(400), &mut merging).await;
    assert!(soon.is_err(), "judged before git was read: {soon:?}");
    world.let_git_go();
    let done = merging.await;
    assert!(!done.ok, "{done:?}");
    assert!(!world.has_landed());
}

/// git hangs, and what it said before is that the work is finished.
async fn silent() -> (World, Client, UnboundedReceiver<Notification>) {
    // Enough for git on a loaded machine, once it answers again.
    let world = start_with(Duration::from_secs(3), LONG, false);
    let (client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    world.starts_again(AFTER + 200);
    until(&mut updates, works).await;
    world.stops(AFTER + 300, "Done.");
    until(&mut updates, rests).await;
    (world, client, updates)
}

impl World {
    /// The refusal says which repository is silent.
    fn refused_for_git(&self, said: &str) {
        assert!(said.contains("does not answer (git or GitHub)"), "{said}");
        assert!(said.contains(&*self.repo.to_string_lossy()), "{said}");
        assert!(said.contains("try again"), "{said}");
        assert!(!self.has_landed() && self.worktree.is_dir());
        let branch = git(&self.repo, &["branch", "--list", "feat/invoices"]);
        assert_ne!(branch, "");
    }

    fn tidying(&self) -> TidyWorktree {
        TidyWorktree {
            repo: self.repo.clone(),
            path: self.worktree.clone(),
            ..TidyWorktree::default()
        }
    }
}

#[tokio::test]
async fn nothing_is_merged_while_git_does_not_answer_and_all_is_once_it_does() {
    let (world, client, mut updates) = silent().await;
    let merged = world.merge().await;
    assert!(!merged.ok);
    world.refused_for_git(&merged.message);

    // Words of the person merge and remove nothing: git is not waited for.
    let fix = client.call::<Fix>(FixParams {
        session_id: ID.to_owned(),
        text: "Add a test.".to_owned(),
    });
    let fix = tokio::time::timeout(Duration::from_secs(30), fix).await;
    let fix = fix.expect("the fix request waited for git").unwrap();
    assert!(!fix.message.contains("git"), "{}", fix.message);

    world.let_git_go();
    until(&mut updates, |agent| agent.finished).await;
    let merged = world.merge().await;
    assert!(merged.ok, "{merged:?}");
    assert!(world.has_landed());
}

#[tokio::test]
async fn no_worktree_is_tidied_while_git_does_not_answer() {
    let (world, client, _updates) = silent().await;
    let tidied = client.call::<WorktreesTidy>(world.tidying()).await;
    world.refused_for_git(&tidied.unwrap_err().to_string());
}

/// What a close removes once its agents are stopped.
#[tokio::test]
async fn no_worktree_nor_branch_goes_with_a_close_while_git_does_not_answer() {
    let (world, client, _updates) = silent().await;
    let closing = client.call::<WorktreesTidy>(TidyWorktree {
        delete_branches: true,
        closing: Some("invoices".to_owned()),
        ..world.tidying()
    });
    world.refused_for_git(&closing.await.unwrap_err().to_string());
}

#[tokio::test]
async fn no_work_is_set_aside_while_git_does_not_answer() {
    let (world, client, _updates) = silent().await;
    let aside = client.call::<WorktreesSetAside>(SetAside {
        path: world.worktree.clone(),
        ..SetAside::default()
    });
    world.refused_for_git(&aside.await.unwrap().message);
}

#[tokio::test]
async fn no_worker_is_released_while_git_does_not_answer() {
    let (world, client, _updates) = silent().await;
    let released = client.call::<MissionRelease>(ReleaseParams {
        session_id: ID.to_owned(),
        ..ReleaseParams::default()
    });
    let released = released.await.unwrap();
    assert!(!released.ok);
    world.refused_for_git(&released.message);
}

/// git was stopped for taking too long, so the reading ended: without its numbers,
/// and that is no permission either.
#[tokio::test]
async fn nothing_is_merged_once_git_was_stopped_for_being_silent() {
    let world = start_with(LONG, Duration::from_secs(2), false);
    let (_client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    world.starts_again(AFTER + 200);
    until(&mut updates, works).await;
    let merged = world.merge().await;
    assert!(!merged.ok);
    let said = merged.message;
    assert!(said.contains("git could not read"), "{said}");
    assert!(said.contains("Try again"), "{said}");
    assert!(!world.has_landed());
    world.let_git_go();
}

/// How long git is given in the tests where it is given up on.
const SHORT: Duration = Duration::from_secs(2);

fn silent_since(agent: &UiAgent) -> bool {
    agent.git_silence.is_some()
}

#[tokio::test]
async fn finished_work_stays_to_read_while_git_is_silent_and_nothing_merges_it() {
    let world = start_with(LONG, SHORT, false);
    let (_client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    let shown = until(&mut updates, silent_since).await;
    let agent = one(&shown);
    let silence = agent.git_silence.clone().unwrap();
    assert_eq!(silence.repo, "alpha");
    assert!(silence.known && !silence.fails, "{silence:?}");
    assert!(agent.finished, "it is still there to be read");
    assert_eq!(agent.changes.map(|c| c.ahead), Some(1));

    let merged = world.merge().await;
    assert!(!merged.ok);
    assert!(merged.message.contains("git could not read"), "{merged:?}");
    assert!(!world.has_landed());

    // It does more, which nobody can read.
    world.starts_again(AFTER + 200);
    until(&mut updates, works).await;
    world.stops(AFTER + 300, "Done.");
    let shown = until(&mut updates, |agent| rests(agent) && silent_since(agent)).await;
    assert!(!one(&shown).finished, "that work was not read");

    world.let_git_go();
    until(&mut updates, |a| !silent_since(a) && a.finished).await;
    assert!(world.merge().await.ok);
}

/// How long volee waits for git before it refuses an act, out of the tests.
const PATIENCE: Duration = Duration::from_secs(30);

/// The work is finished, and from now on git takes `seconds` for each answer.
async fn slow(seconds: &str) -> (World, Client) {
    let world = start_with(PATIENCE, LONG, false);
    let (client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    std::fs::write(world.worktree.with_extension("slow"), seconds).unwrap();
    for _ in 0..TRIES {
        if world.asked() > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(world.asked() > 0);
    (world, client)
}

impl World {
    /// How often git was slow.
    fn asked(&self) -> usize {
        let asked = std::fs::read_to_string(self.worktree.with_extension("asked"));
        asked.map_or(0, |asked| asked.lines().count())
    }
}

/// Slow is not silent: git answers each time, later than a reading waits for it.
#[tokio::test]
async fn acts_go_where_git_is_slow_and_answers() {
    let (world, client) = slow("2.5").await;
    let dry = MergeParams {
        dry_run: true,
        ..world.merging()
    };
    let checked = client.call::<Merge>(dry).await.unwrap();
    assert!(checked.ok, "{checked:?}");

    let released = client.call::<MissionRelease>(ReleaseParams {
        session_id: ID.to_owned(),
        ..ReleaseParams::default()
    });
    let aside = client.call::<WorktreesSetAside>(SetAside {
        path: world.worktree.clone(),
        ..SetAside::default()
    });
    let tidied = client.call::<WorktreesTidy>(TidyWorktree {
        dry_run: true,
        ..world.tidying()
    });
    let (released, aside, tidied) = tokio::join!(released, aside, tidied);
    // Each is judged: this one is of no mission, and its work is not merged.
    let said = [
        released.unwrap().message,
        aside.unwrap().message,
        tidied.unwrap().message,
    ];
    for said in said {
        assert!(!said.contains("answer"), "{said}");
    }

    let merged = world.merge().await;
    assert!(merged.ok, "{merged:?}");
    assert!(world.has_landed());
}

#[tokio::test]
async fn a_merge_goes_where_git_takes_eight_seconds() {
    let (world, _client) = slow("8").await;
    let merged = world.merge().await;
    assert!(merged.ok, "{merged:?}");
    assert!(world.has_landed());
}

/// With nobody who asks for anything.
#[tokio::test]
async fn git_does_not_run_all_the_time_where_it_is_slow() {
    let (world, _client) = slow("2.5").await;
    let before = world.asked();
    tokio::time::sleep(Duration::from_secs(20)).await;
    let asked = world.asked() - before;
    // Without a rest, seven or eight.
    assert!((1..=4).contains(&asked), "{asked} times in 20 seconds");
}

#[tokio::test]
async fn a_repository_git_never_read_says_so() {
    let world = start_with(LONG, SHORT, true);
    let mut client = common::client(&world.socket).await;
    let mut updates = client.take_notifications().unwrap();
    client.call::<UiSubscribe>(Empty {}).await.unwrap();
    let shown = until(&mut updates, silent_since).await;
    let agent = one(&shown);
    assert!(!agent.git_silence.as_ref().unwrap().known);
    assert!(agent.changes.is_none() && !agent.finished);
    world.let_git_go();
    until(&mut updates, |a| !silent_since(a) && a.branch.is_some()).await;
}

/// The agent a closed mission left in the worktree, whose session ended long ago.
const LEFT: &str = "55555555-2222-4333-8444-555555555555";

impl World {
    fn left_by_a_closed_mission(&self) {
        let record = LaunchRecord {
            id: "left".to_owned(),
            kind: Place::Worker,
            name: "left".to_owned(),
            session_id: Some(LEFT.to_owned()),
            left_by: Some("refunds".to_owned()),
            cwd: self.worktree.clone(),
            ..LaunchRecord::default()
        };
        let body = serde_json::to_string(&record).unwrap();
        self.store.put_launch("left", &body, 1).unwrap();
        let at = self.worktree.to_str().unwrap();
        let ended = NewHookEvent {
            received_at: 2,
            event: "SessionEnd".to_owned(),
            session_id: Some(LEFT.to_owned()),
            cwd: Some(at.to_owned()),
            payload: format!(
                r#"{{"hook_event_name":"SessionEnd","session_id":"{LEFT}","cwd":"{at}","reason":"other"}}"#
            ),
        };
        self.store.append_hook_event(&ended).unwrap();
    }
}

/// Whether its work landed is not known while git says nothing: what a closed mission
/// left comes back to the list for work that is not merged, never for a silence.
#[tokio::test]
async fn what_a_closed_mission_left_does_not_come_back_while_git_is_silent() {
    let world = start_with(LONG, SHORT, true);
    world.left_by_a_closed_mission();

    let mut client = common::client(&world.socket).await;
    let mut updates = client.take_notifications().unwrap();
    client.call::<UiSubscribe>(Empty {}).await.unwrap();
    // Until `is`, and whether it was in the list at any time before.
    let mut watch = async |what: &str, is: fn(&UiAgent) -> bool| {
        let mut listed = false;
        let seen = async {
            loop {
                let shown = read(updates.recv().await.unwrap());
                let Some(left) = shown.agents.iter().find(|a| a.session_id == LEFT) else {
                    continue;
                };
                if is(left) {
                    return left.kept;
                }
                listed |= left.kept;
            }
        };
        let last = tokio::time::timeout(LONG, seen).await;
        (listed, last.unwrap_or_else(|_| panic!("never: {what}")))
    };
    let silent = watch("git is silent from the start", silent_since).await;
    assert_eq!(silent, (false, false), "it came back before git was read");
    world.let_git_go();
    let (_, there) = watch("its work is read", |a| a.changes.is_some()).await;
    assert!(there, "it has work that is not merged");

    let merge = ["merge", "--quiet", "--no-ff", "--no-edit", "feat/invoices"];
    git(&world.repo, &merge);
    watch("its work landed", |a| !a.kept).await;
    world.hold_git();
    let silent = watch("git is silent again", silent_since).await;
    assert_eq!(silent, (false, false), "it came back for a silence");
    world.let_git_go();
}

/// An error is an answer: it may last, and work nobody could read is not hidden.
#[tokio::test]
async fn what_a_closed_mission_left_is_shown_when_the_sessions_cannot_be_listed() {
    let world = start_with(LONG, SHORT, false);
    world.harness.fail(true);
    world.left_by_a_closed_mission();
    let mut client = common::client(&world.socket).await;
    let mut updates = client.take_notifications().unwrap();
    // What the interface is told first may say it already.
    let mut shown = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    let kept = |shown: &Snapshot| {
        let mut agents = shown.agents.iter();
        agents.any(|agent| agent.session_id == LEFT && agent.kept)
    };
    let listed = async {
        while !kept(&shown) {
            shown = read(updates.recv().await.unwrap());
        }
    };
    let listed = tokio::time::timeout(LONG, listed).await;
    listed.expect("it is never shown");
    assert!(shown.error.is_some(), "{shown:?}");
}

/// git is only given up on after half a minute: nobody waits that long to be told.
#[tokio::test]
async fn a_question_git_leaves_open_is_said_before_it_is_given_up_on() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    let shown = until(&mut updates, silent_since).await;
    assert!(one(&shown).finished && one(&shown).git_silence.as_ref().unwrap().known);
    world.let_git_go();
    until(&mut updates, |agent| !silent_since(agent)).await;
}

/// One repository hangs, and the agents of the others are read and merged as ever.
#[tokio::test]
async fn a_repository_that_hangs_holds_back_no_act_in_another_one() {
    const SILENT: &str = "44444444-2222-4333-8444-555555555555";
    let world = start_with(Duration::from_secs(10), LONG, false);
    let (client, mut updates) = world.interface().await;
    let beta = world.repo.with_file_name("beta");
    repository(&beta);
    std::fs::write(beta.with_extension("hold"), "").unwrap();
    let silent = ListedSession {
        alive: true,
        ..ListedSession::new(SessionKey::claude(SILENT), &beta, AgentState::Idle)
    };
    let both = |state| {
        world
            .harness
            .set(vec![world.session(ID, state), silent.clone()]);
    };
    both(AgentState::Working);
    let marked = async {
        loop {
            let shown = read(updates.recv().await.unwrap());
            let its = shown.agents.iter().find(|a| a.session_id == SILENT);
            if let Some(silence) = its.and_then(|agent| agent.git_silence.clone()) {
                assert!(!silent_since(one(&shown)), "the other one answers");
                return silence;
            }
        }
    };
    let silence = tokio::time::timeout(Duration::from_secs(60), marked).await;
    let silence = silence.expect("the silent one is never marked");
    assert_eq!((silence.repo.as_str(), silence.known), ("beta", false));

    world.says("Stop", AFTER + 100, "Done.");
    both(AgentState::Idle);
    until(&mut updates, |agent| agent.finished).await;
    let merging = MergeParams {
        session_id: SILENT.to_owned(),
        tip: "0".repeat(40),
        ..world.merging()
    };
    let asked = std::time::Instant::now();
    let refused = client.call::<Merge>(merging);
    let (refused, merged) = tokio::join!(refused, async { (world.merge().await, asked.elapsed()) });
    let (merged, took) = merged;
    assert!(merged.ok, "{merged:?}");
    assert!(
        took < Duration::from_secs(9),
        "it waited for beta: {took:?}"
    );
    let refused = refused.unwrap();
    assert!(!refused.ok && refused.message.contains("beta does not answer"));
    std::fs::remove_file(beta.with_extension("hold")).unwrap();
}

/// A merge that failed is not tried again: none is tried while git is silent.
#[tokio::test]
async fn the_rules_wait_for_a_silent_repository() {
    const OTHER: &str = "33333333-2222-4333-8444-555555555555";
    let rules = "return { auto_merge_repos = { '{REPO}' }, \
                 auto_merge = function() return true, 'any' end }";
    let world = start_ruled(LONG, SHORT, false, Some(rules));
    let both = |mine, other| {
        let sessions = vec![world.session(ID, mine), world.session(OTHER, other)];
        world.harness.set(sessions);
    };
    let (_client, mut updates) = world.interface().await;
    both(AgentState::Working, AgentState::Working);
    let joined = async { while read(updates.recv().await.unwrap()).agents.len() < 2 {} };
    let joined = tokio::time::timeout(Duration::from_secs(60), joined).await;
    joined.expect("the other one shows");
    world.says("Stop", AFTER + 100, "Done.");
    both(AgentState::Idle, AgentState::Working);
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    until(&mut updates, silent_since).await;
    both(AgentState::Idle, AgentState::Idle);
    // Long enough for git to be given up on for both.
    tokio::time::sleep(SHORT * 6).await;
    assert!(!world.has_landed());
    world.let_git_go();
    for _ in 0..TRIES {
        if world.has_landed() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never merged once git answers");
}

/// Claude Code does not say which sessions run: the daemon says no before whoever
/// asked gives up waiting.
#[tokio::test]
async fn no_mission_ends_while_nothing_says_who_runs() {
    let world = start_with(Duration::from_millis(300), LONG, false);
    let (client, _updates) = world.interface().await;
    let stalled = world.harness.stall_listings();
    let asked = client.call::<RecordsEnding>(EndingParams {
        mission: Some("invoices".to_owned()),
        leaves: Some(Vec::new()),
        ..EndingParams::ends(ID)
    });
    let said = tokio::time::timeout(Duration::from_secs(10), asked).await;
    let refused = said.expect("an answer in time").unwrap_err().to_string();
    assert!(refused.contains("did not say"), "{refused}");
    assert!(refused.contains("try again"), "{refused}");
    drop(stalled);
}

#[tokio::test]
async fn a_listing_that_fails_keeps_the_state_and_what_git_said() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.hold_git();
    world.harness.fail(true);
    let failed = async {
        loop {
            let snapshot = read(updates.recv().await.unwrap());
            if snapshot.error.is_some() {
                return snapshot;
            }
        }
    };
    let failed = tokio::time::timeout(Duration::from_secs(60), failed).await;
    let failed = failed.expect("the failure is said, git or not");
    let agent = one(&failed);
    assert!(works(agent));
    assert_eq!(agent.branch.as_deref(), Some("feat/invoices"));
    assert_eq!(agent.changes.map(|c| c.ahead), Some(1));
    world.let_git_go();
}

/// What it did before may not be what it does now.
#[tokio::test]
async fn nothing_is_merged_while_the_sessions_cannot_be_listed() {
    let world = start();
    let (_client, mut updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    until(&mut updates, |agent| agent.finished).await;
    world.harness.fail(true);
    let failed = async { while read(updates.recv().await.unwrap()).error.is_none() {} };
    let failed = tokio::time::timeout(Duration::from_secs(60), failed).await;
    failed.expect("the failure is said");
    let refused = world.merge().await;
    assert!(!refused.ok && !world.has_landed());
    let refused = refused.message;
    assert!(refused.contains("cannot list sessions"), "{refused}");
    assert!(refused.contains("try again"), "{refused}");
    world.harness.fail(false);
    let done = world.merge().await;
    assert!(done.ok, "{done:?}");
}

#[tokio::test]
async fn a_start_shows_who_is_there_before_git_answers() {
    let world = start_with(LONG, LONG, true);
    let mut client = common::client(&world.socket).await;
    let mut updates = client.take_notifications().unwrap();
    let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    assert!(works(one(&first)) && one(&first).branch.is_none());
    // Its state goes on without git, though git was never read.
    world.stops(AFTER + 100, "Done.");
    let shown = until(&mut updates, rests).await;
    assert!(!one(&shown).finished && one(&shown).branch.is_none());
    world.let_git_go();
    let shown = until(&mut updates, |agent| agent.finished).await;
    assert_eq!(one(&shown).branch.as_deref(), Some("feat/invoices"));
}

const ANY: &str = "return { auto_merge_repos = { '{REPO}' }, \
                   auto_merge = function() return true, 'any' end }";

/// What the Journal has of the works once it has something: not what a first start says
/// of the settings.
async fn journal(client: &Client) -> Vec<JournalLine> {
    for _ in 0..TRIES {
        let params = JournalParams {
            before: None,
            limit: 50,
        };
        let mut said = client.call::<JournalList>(params).await.unwrap().entries;
        said.retain(|line| line.kind != "setting");
        if !said.is_empty() {
            return said;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the Journal says nothing");
}

async fn left_open(client: &Client) -> Vec<String> {
    let agent = AgentRef {
        session_id: ID.to_owned(),
    };
    client.call::<WorkGet>(agent).await.unwrap().open_points
}

impl World {
    async fn lands(&self) {
        for _ in 0..TRIES {
            if self.has_landed() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("never merged");
    }

    /// The work is finished, and what the rules allow is held: what the Journal says, and
    /// the first line of what the screen of the work shows as left open. Still so, once
    /// it was looked at again.
    async fn is_held(&self) -> (String, String) {
        let (client, mut updates) = self.interface().await;
        self.stops(AFTER + 100, "Done.");
        until(&mut updates, |agent| agent.finished).await;
        journal(&client).await;
        tokio::time::sleep(Duration::from_secs(6)).await;
        let said = journal(&client).await;
        assert_eq!(said.len(), 1, "once for a tip and a reason: {said:?}");
        assert!(!said[0].ok && said[0].automatic && !self.has_landed());
        let shown = client.call::<UiSubscribe>(Empty {}).await.unwrap();
        assert!(one(&shown).finished, "it is still there to be read");
        let open = left_open(&client).await.remove(0);
        (said[0].message.clone(), open)
    }
}

/// A file nobody committed is not in what is merged: volee does not merge by itself
/// before somebody says what becomes of it.
#[tokio::test]
async fn the_rules_wait_for_what_is_not_committed() {
    let world = start_ruled(LONG, LONG, false, Some(ANY));
    let stray = world.worktree.join("notes \u{1b}[31mred.txt");
    std::fs::write(&stray, "to sort\n").unwrap();
    let (said, open) = world.is_held().await;
    let files = "1 file is not committed in the worktree of billing.";
    let nothing = "Not merged automatically, nothing changed";
    assert!(said.starts_with(&format!("{nothing}: {files}")), "{said}");
    assert!(!said.contains("notes"), "the repository chose that name");
    assert_eq!(open, format!("Not merged automatically: {files}"));
    std::fs::remove_file(stray).unwrap();
    // On the same tip: being held was no attempt.
    world.lands().await;
    let client = common::client(&world.socket).await;
    let open = left_open(&client).await;
    assert!(!open.iter().any(|point| point.contains("automatically")));
}

#[tokio::test]
async fn an_ignored_file_holds_no_merge() {
    let world = start_ruled(LONG, LONG, false, Some(ANY));
    std::fs::write(world.repo.join(".git/info/exclude"), "*.log\n").unwrap();
    std::fs::write(world.worktree.join("build.log"), "built\n").unwrap();
    let (client, _updates) = world.interface().await;
    world.stops(AFTER + 100, "Done.");
    world.lands().await;
    let kinds: Vec<_> = journal(&client).await.into_iter().map(|e| e.kind).collect();
    assert_eq!(kinds, ["merge"]);
}

#[tokio::test]
async fn the_rules_merge_nothing_that_cannot_be_read_again() {
    let world = start_ruled(LONG, LONG, false, Some(ANY));
    let broken = world.worktree.with_extension("broken");
    std::fs::write(&broken, "").unwrap();
    let (said, open) = world.is_held().await;
    assert!(
        said.contains("the work of billing could not be read again (") && said.contains("it broke"),
        "{said}"
    );
    assert!(
        open.contains("this work could not be read again ("),
        "{open}"
    );
    std::fs::remove_file(broken).unwrap();
    world.lands().await;
}

/// The rules merge by themselves, with nobody to see that the work goes on.
#[tokio::test]
async fn the_rules_merge_nothing_while_another_one_works_in_the_folder() {
    const OTHER: &str = "33333333-2222-4333-8444-555555555555";
    let rules = "return { auto_merge_repos = { '{REPO}' }, \
                 auto_merge = function() return true, 'any' end }";
    let world = start_ruled(LONG, LONG, false, Some(rules));
    let both = |mine, other| {
        let sessions = vec![world.session(ID, mine), world.session(OTHER, other)];
        world.harness.set(sessions);
    };
    let (client, mut updates) = world.interface().await;
    both(AgentState::Working, AgentState::Working);
    let joined = async { while read(updates.recv().await.unwrap()).agents.len() < 2 {} };
    let joined = tokio::time::timeout(Duration::from_secs(60), joined).await;
    joined.expect("the other one shows");
    world.says("Stop", AFTER + 100, "Done.");
    both(AgentState::Idle, AgentState::Working);
    until(&mut updates, |agent| agent.finished).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!world.has_landed(), "the other one still works there");
    let said = journal(&client).await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0]
            .message
            .contains(": billing is working. volee looks again")
    );
    let first = async || left_open(&client).await.remove(0);
    let nothing = "Not merged automatically: billing";
    assert_eq!(first().await, format!("{nothing} is working."));

    // It waits for the person, and so does the merge: it says so too.
    let request = InputRequest::Permission { tool: None };
    both(AgentState::Idle, AgentState::NeedsInput { request });
    let mut asks = None;
    for _ in 0..TRIES {
        let said = journal(&client).await;
        asks = said.into_iter().find(|entry| entry.kind == "held-asks");
        if asks.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let asks = asks.expect("the Journal says why").message;
    assert!(asks.contains(": billing waits for an answer."), "{asks}");
    let said = first().await;
    assert_eq!(said, format!("{nothing} waits for an answer."));
    assert!(!world.has_landed());

    // A merge that failed is not tried again: none was.
    both(AgentState::Idle, AgentState::Idle);
    for _ in 0..TRIES {
        if world.has_landed() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never merged once both rest");
}

/// `/clear`: the same program, in another session, while git is read.
#[tokio::test]
async fn one_that_goes_on_in_another_session_is_not_there_twice() {
    const NEXT: &str = "22222222-2222-4333-8444-555555555555";
    let world = start();
    let program = Some(common::a_process());
    let of = |id: &str, state| ListedSession {
        pid: program,
        ..world.session(id, state)
    };
    world.harness.set(vec![of(ID, AgentState::Working)]);
    let (_client, mut updates) = world.interface().await;
    world.hold_git();
    world.harness.set(vec![of(NEXT, AgentState::Idle)]);
    let came = async {
        loop {
            let snapshot = read(updates.recv().await.unwrap());
            if snapshot.agents.iter().any(|agent| agent.session_id == NEXT) {
                return snapshot;
            }
        }
    };
    let came = tokio::time::timeout(Duration::from_secs(60), came).await;
    let came = came.expect("the new session shows, git or not");
    let alive: Vec<_> = came.agents.iter().filter(|agent| agent.alive).collect();
    assert_eq!(alive.len(), 1, "{alive:?}");
    assert_eq!(alive[0].session_id, NEXT);
    world.let_git_go();
}

/// Only the one that moved waits for git.
#[tokio::test]
async fn the_finished_work_of_one_stays_when_another_one_moves() {
    const OTHER: &str = "33333333-2222-4333-8444-555555555555";
    let world = start();
    let both = |state| {
        let other = ListedSession {
            cwd: world.repo.clone(),
            ..world.session(OTHER, state)
        };
        vec![world.session(ID, AgentState::Idle), other]
    };
    let (_client, mut updates) = world.interface().await;
    world.says("Stop", AFTER + 100, "Done.");
    world.harness.set(both(AgentState::Idle));
    until(&mut updates, |agent| agent.finished).await;
    world.hold_git();
    world.harness.set(both(AgentState::Working));
    let moved = async {
        loop {
            let snapshot = read(updates.recv().await.unwrap());
            let mut agents = snapshot.agents.iter();
            if agents.any(|agent| agent.session_id == OTHER && works(agent)) {
                return snapshot;
            }
        }
    };
    let moved = tokio::time::timeout(Duration::from_secs(60), moved).await;
    let moved = moved.expect("the other one shows at work");
    assert!(one(&moved).finished && rests(one(&moved)));
    world.let_git_go();
}

/// A close reads this list before it stops anybody.
#[tokio::test]
async fn the_worktrees_say_where_git_did_not_answer() {
    let world = start_with(LONG, Duration::from_secs(2), false);
    let (client, _updates) = world.interface().await;
    let list = || client.call::<WorktreesList>(ListWorktrees::default());
    let mut answered = list().await.unwrap();
    for _ in 0..TRIES {
        // On a loaded machine git may take that long.
        if answered.silent.is_empty() {
            break;
        }
        answered = list().await.unwrap();
    }
    assert!(answered.silent.is_empty(), "{answered:?}");
    assert_eq!(answered.rows.len(), 2);
    world.hold_git();
    let silent = list().await.unwrap();
    assert_eq!(silent.silent, std::slice::from_ref(&world.repo));
    world.let_git_go();
}

/// git never answered since the daemon started: no card names a repository, and the
/// list says all the same that it does not know this one.
#[tokio::test]
async fn a_repository_git_never_answered_for_is_not_left_out_of_the_list() {
    let world = start_with(LONG, Duration::from_secs(2), true);
    let client = common::client(&world.socket).await;
    let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    assert!(one(&first).branch.is_none());
    let list = client.call::<WorktreesList>(ListWorktrees::default());
    let silent = list.await.unwrap().silent;
    assert_eq!(silent, std::slice::from_ref(&world.repo));
    world.let_git_go();
}
