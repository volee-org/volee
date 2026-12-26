//! All work is a mission (ADR 0061): what a launch opens, its actions and the
//! versions, over the real socket and real hook requests, with a stand-in for
//! the socket of a session and one for `claude`.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::BufRead as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{FakeHarness, TRIES, git};
use tokio::net::{TcpStream, UnixListener};
use volee_core::harness::SessionKey;
use volee_core::reconcile::ListedSession;
use volee_core::state::AgentState;
use volee_daemon::{
    AgentsViewConfig, Config, Daemon, EvidenceSources, FixSources, HoldSettings, HookServerConfig,
    ManualClock, UiFiles,
};
use volee_harness::Harness;
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::paths::Paths;
use volee_proto::records::{CloseParams, LaunchRecord, RecordsClose};
use volee_proto::roles::{LinkParams, Role, RoleSource, RolesLink};
use volee_proto::trees::MissionSeat;
use volee_proto::ui::{MissionCard, Place, Snapshot, UiSubscribe};
use volee_proto::work::{Asker, Step};
use volee_store::Store;

const TOKEN: &str = "missions-test-token";

/// A session the harness lists.
#[derive(Clone)]
struct Session {
    id: String,
    dir: PathBuf,
    state: AgentState,
    pid: u32,
}

struct World {
    client: Client,
    repo: PathBuf,
    harness: Arc<FakeHarness>,
    sessions: Mutex<Vec<Session>>,
    /// The process that stands for the agents that get messages.
    process: std::process::Child,
    store: Store,
    _dir: tempfile::TempDir,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl World {
    /// Lists `id`, in `dir`, in `state`.
    fn list(&self, id: &str, dir: &Path, state: AgentState, pid: u32) {
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|s| s.id != id);
        sessions.push(Session {
            id: id.to_owned(),
            dir: dir.to_owned(),
            state,
            pid,
        });
        let listed = sessions.iter().map(|s| ListedSession {
            alive: true,
            name: Some(s.id.clone()),
            pid: Some(s.pid),
            ..ListedSession::new(SessionKey::claude(&s.id), &s.dir, s.state.clone())
        });
        self.harness.set(listed.collect());
    }

    async fn snapshot(&self, wanted: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let mut last = None;
        for _ in 0..TRIES {
            let snapshot = self.client.call::<UiSubscribe>(Empty {}).await.unwrap();
            if wanted(&snapshot) {
                return snapshot;
            }
            last = Some(snapshot);
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let last = last.unwrap();
        panic!("never as wanted: {:#?} {:#?}", last.missions, last.agents);
    }

    /// The card of the mission `name`, once it is as wanted.
    async fn mission(&self, name: &str, wanted: impl Fn(&MissionCard) -> bool) -> MissionCard {
        let is = |m: &MissionCard| m.name == name && m.closed_on.is_none() && wanted(m);
        let snapshot = self.snapshot(|s| s.missions.iter().any(is)).await;
        snapshot.missions.into_iter().find(is).unwrap()
    }

    /// Lists a lead, and waits until it is one.
    async fn lead(&self, id: &str) -> u32 {
        let pid = common::a_process();
        self.list(id, &self.repo, AgentState::Idle, pid);
        let params = LinkParams {
            session: id.to_owned(),
            role: Role::Lead,
            source: RoleSource::Linked,
            by: None,
        };
        for _ in 0..TRIES {
            if self.client.call::<RolesLink>(params.clone()).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let is = |s: &Snapshot| {
            let mut agents = s.agents.iter();
            agents.any(|a| a.session_id == id && a.place == Place::Lead)
        };
        self.snapshot(is).await;
        pid
    }

    fn worker(&self, name: &str) -> LaunchRecord {
        LaunchRecord {
            id: name.to_owned(),
            kind: Place::Worker,
            name: name.to_owned(),
            session_id: Some(name.to_owned()),
            task: Some(format!("Do {name}\nwith care")),
            cwd: self.repo.clone(),
            ..LaunchRecord::default()
        }
    }

    async fn seat(&self, record: LaunchRecord) -> Result<LaunchRecord, String> {
        let said = self.client.call::<MissionSeat>(record).await;
        said.map_err(|error| error.to_string())
    }

    /// Launches `name` in a mission of its own, and lists it there.
    async fn launched(&self, name: &str, parent: Option<&str>, pid: u32) -> LaunchRecord {
        let given = self
            .seat(LaunchRecord {
                parent: parent.map(str::to_owned),
                ..self.worker(name)
            })
            .await
            .unwrap();
        let folder = given.seat.clone().unwrap().folder;
        self.list(name, &folder, AgentState::Idle, pid);
        self.snapshot(|s| {
            s.agents
                .iter()
                .any(|a| a.session_id == name && a.pid == Some(pid))
        })
        .await;
        given
    }

    fn branches(&self) -> String {
        git(&self.repo, &["branch", "--format=%(refname:short)"])
    }
}

async fn start() -> World {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let (sockets, projects) = (root.join("socks"), root.join("projects"));
    std::fs::create_dir_all(&sockets).unwrap();
    std::fs::create_dir_all(&projects).unwrap();
    let repo = root.join("shop");
    common::repository(&repo);
    let process = std::process::Command::new("sleep")
        .arg("600")
        .spawn()
        .unwrap();
    let path = sockets.join(format!("{}.sock", process.id()));
    let own = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::thread::spawn(move || {
        for stream in own.incoming().flatten() {
            std::io::BufReader::new(stream).lines().for_each(drop);
        }
    });
    let listener = UnixListener::bind(&paths.socket).unwrap();
    let addr = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let harness = Arc::new(FakeHarness::default());
    let mut evidence = EvidenceSources {
        git: Some(Arc::new(volee_git::GitCli::new())),
        ui: UiFiles {
            roles_file: Some(paths.state_dir.join("roles.json")),
            ..UiFiles::default()
        },
        fix: FixSources {
            socket_dir: Some(sockets),
            projects: Some(projects),
            confirm_within: Some(Duration::from_millis(200)),
        },
        callers: common::typed,
        ..EvidenceSources::default()
    };
    evidence.settings.review.enabled = false;
    "false".clone_into(&mut evidence.settings.claude.command);
    let (socket, database) = (paths.socket.clone(), paths.database());
    let config = Config {
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::clone(&harness) as Arc<dyn Harness>),
        evidence,
        hook_server: Some(HookServerConfig {
            addr,
            token: TOKEN.into(),
            database: database.clone(),
            hold: HoldSettings::default(),
        }),
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(100),
            database: database.clone(),
        }),
        paths,
    };
    tokio::spawn(Daemon::serve(listener, config));
    for _ in 0..TRIES {
        if TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    World {
        client: Client::connect(&socket).await.unwrap(),
        repo,
        harness,
        sessions: Mutex::default(),
        process,
        store: Store::open(&database).unwrap(),
        _dir: dir,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_worker_launched_alone_opens_a_mission_and_no_session() {
    let world = start().await;
    let lead = world.lead("boss").await;
    let given = {
        let _by = common::run_by(lead);
        world.launched("cart", Some("boss"), 4_000_001).await
    };
    let seat = given.seat.clone().unwrap();
    assert!(!seat.own, "it works on the branch of the mission");
    assert_eq!(seat.branch, "mission/cart");
    assert_eq!(given.mission.as_deref(), Some("cart"));
    let card = world.mission("cart", |m| m.actions.len() == 1).await;
    assert!(card.no_session);
    assert_eq!(card.parent.as_deref(), Some("boss"));
    assert_eq!(card.objective.as_deref(), Some("Do cart"));
    let action = &card.actions[0];
    assert_eq!((action.id, action.state), (1, Step::Doing));
    assert_eq!(action.agent.as_deref(), Some("cart"));
    assert_eq!(action.by, Asker::agent("boss", "boss"));
    assert!(!card.trees[0].shown, "nothing is on the branch yet");
    let shown = world
        .snapshot(|s| s.agents.iter().any(|a| a.session_id == "cart"))
        .await;
    // Two sessions, and no third one for the mission.
    assert_eq!(shown.agents.len(), 2);
    let mut agents = shown.agents.iter();
    let worker = agents.find(|a| a.session_id == "cart").unwrap();
    assert_eq!(worker.parent.as_deref(), Some("boss"));
    assert_eq!((worker.action, worker.before_missions), (Some(1), false));
    // The name is taken while it is open.
    let again = LaunchRecord {
        id: "again".to_owned(),
        ..world.worker("cart")
    };
    let why = world.seat(again).await.unwrap_err();
    assert!(why.contains("--mission cart"), "{why}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_launch_that_never_came_leaves_nothing() {
    let world = start().await;
    let before = world.branches();
    let close = |id: &str| {
        world
            .client
            .call::<RecordsClose>(CloseParams { id: id.to_owned() })
    };
    world.seat(world.worker("cart")).await.unwrap();
    assert!(world.branches().contains("mission/cart"));
    close("cart").await.unwrap();
    assert_eq!(world.branches(), before);
    assert_eq!(world.store.open_launches().unwrap(), Vec::<String>::new());
    // It can be launched again under the same name, and what it wrote stays.
    let retried = LaunchRecord {
        id: "cart-b".to_owned(),
        ..world.worker("cart")
    };
    let folder = world.seat(retried).await.unwrap().seat.unwrap().folder;
    std::fs::write(folder.join("new.rs"), "1\n").unwrap();
    close("cart-b").await.unwrap();
    let card = world
        .mission("cart", |m| m.actions[0].state == Step::Next)
        .await;
    assert_eq!(card.actions[0].agent, None);
    assert!(folder.join("new.rs").is_file());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_who_leads_a_mission_starts_work_in_it() {
    let world = start().await;
    let boss = world.lead("boss").await;
    let other = world.lead("other").await;
    let cart = common::a_process();
    {
        let _by = common::run_by(boss);
        world.launched("cart", Some("boss"), cart).await;
    }
    let second = |id: &str| LaunchRecord {
        mission: Some("cart".to_owned()),
        // What a client says of who is above is not read.
        parent: Some("other".to_owned()),
        ..world.worker(id)
    };
    for no in [other, cart] {
        let _by = common::run_by(no);
        let why = world.seat(second("tests")).await.unwrap_err();
        assert!(why.contains("refused"), "{why}");
    }
    assert_eq!(world.mission("cart", |_| true).await.actions.len(), 1);
    let given = {
        let _by = common::run_by(boss);
        world.seat(second("tests")).await.unwrap()
    };
    assert_eq!(given.parent.as_deref(), Some("boss"));
    assert_eq!(given.action, Some(2));
    assert!(given.seat.unwrap().own, "the first has the mission's");
    world.mission("cart", |m| m.actions.len() == 2).await;
}
