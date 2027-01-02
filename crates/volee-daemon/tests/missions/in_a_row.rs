//! One agent does four actions in a row under a lead that is open and rests (ADR 0094,
//! point 4): the daemon, its socket and the socket of each session, no agent.

use volee_proto::weight::CacheState;

use super::*;

/// A stop settles and its report is looked at before the next action is given: each
/// action has its own report, which volee holds or not.
const PACE: volee_daemon::Pace = volee_daemon::Pace {
    settle: Duration::from_millis(300),
    group: Duration::from_millis(300),
    cut: Duration::from_millis(300),
    resume: Duration::from_millis(300),
    reports: Duration::from_millis(300),
    missions: Duration::from_secs(2),
    facts: Duration::from_secs(1),
};

/// The program of the lead, which ends with the test.
struct Program(std::process::Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What wakes the lead, which takes it as an agent does: its prompt, then its rest.
fn wakes(world: &World, lead: u32) -> Arc<Mutex<Vec<String>>> {
    let path = world
        .repo
        .parent()
        .unwrap()
        .join(format!("socks/{lead}.sock"));
    let own = std::os::unix::net::UnixListener::bind(&path).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let woken = Arc::new(Mutex::new(Vec::new()));
    let (all, addr, repo) = (Arc::clone(&woken), world.addr, world.repo.clone());
    std::thread::spawn(move || {
        for stream in own.incoming().flatten() {
            let mut line = String::new();
            std::io::BufReader::new(stream)
                .read_line(&mut line)
                .unwrap();
            let sent: serde_json::Value = serde_json::from_str(&line).unwrap();
            let words = sent["message"]["content"].as_str().unwrap().to_owned();
            for (event, said) in [("UserPromptSubmit", words.as_str()), ("Stop", "Read.")] {
                let message = hook_of(addr, "boss", &repo, event, said);
                let mut stream = std::net::TcpStream::connect(addr).unwrap();
                stream.write_all(message.as_bytes()).unwrap();
                let _ = std::io::Read::read_to_end(&mut stream, &mut Vec::new());
            }
            all.lock().unwrap().push(words);
        }
    });
    woken
}

/// The last answer of the lead was `ago`: its cache lives an hour.
fn answered(world: &World, ago: Duration) {
    let at = chrono::Utc::now() - ago;
    let line = serde_json::json!({
        "type": "assistant", "timestamp": at.to_rfc3339(), "message": {
            "model": "claude-opus-5-6",
            "usage": {"input_tokens": 2, "cache_read_input_tokens": 50_000,
                      "cache_creation": {"ephemeral_1h_input_tokens": 50}},
        },
    });
    let dir = world.projects.join("shop");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("boss.jsonl"), format!("{line}\n")).unwrap();
}

/// The worker does the action `id`, from its prompt to its rest.
async fn does(world: &World, folder: &Path, id: u32) {
    let (agent, said) = (world.process.id(), format!("Result {id}"));
    world.list("cart", folder, AgentState::Working, agent);
    let works = |a: &UiAgent| a.session_id == "cart" && a.state == Some(AgentState::Working);
    world.snapshot(|s| s.agents.iter().any(works)).await;
    {
        let _by = common::run_by(agent);
        let done = world.done(&said, &[], Some(("cart", id))).await;
        assert!(done.ok, "{done:?}");
    }
    world.hook_with("cart", "Stop", &said).await;
    world.list("cart", folder, AgentState::Idle, agent);
}

/// Four actions in a row: who leads is woken once, by the last, and reads the results of
/// all four then. It answered `ago`, and its cache is then in `state`.
async fn four(ago: Duration, state: CacheState) {
    let every = Duration::from_millis(100);
    let machine = volee_mux::programs::read_machine;
    let world = start_at(every, common::typed, machine, Some(PACE)).await;
    let quiet = Some(volee_core::practice::QUIET_REPORTS);
    world.practice(quiet, Position::LookAfter).await;
    let lead = Program(
        std::process::Command::new("sleep")
            .arg("600")
            .spawn()
            .unwrap(),
    );
    let boss = world.lead_as("boss", lead.0.id()).await;
    let woken = wakes(&world, boss);
    answered(&world, ago);
    let is = |a: &UiAgent| a.session_id == "boss" && a.cache.is_some_and(|c| c.state == state);
    world.snapshot(|s| s.agents.iter().any(is)).await;
    let folder = {
        let _by = common::run_by(boss);
        let given = world
            .launched("cart", Some("boss"), world.process.id())
            .await;
        for words in ["Two", "Three", "Four"] {
            let asked = world.act("cart", ask(words)).await;
            assert!(asked.ok && asked.launch.is_none(), "{asked:?}");
        }
        given.seat.unwrap().folder
    };
    world.hook("cart", "UserPromptSubmit").await;
    for id in 1..=4 {
        if id > 1 {
            world.heard(&format!("action {id} of your mission")).await;
        }
        assert_eq!(woken.lock().unwrap().len(), 0, "woken before action {id}");
        does(&world, &folder, id).await;
    }
    let last = || {
        let woken = woken.lock().unwrap();
        woken.iter().any(|words| words.contains("Result 4"))
    };
    for _ in 0..TRIES {
        if last() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // Nothing more comes after the last one.
    tokio::time::sleep(Duration::from_secs(2)).await;
    let woken = woken.lock().unwrap();
    assert_eq!(woken.len(), 1, "{woken:#?}");
    for id in 1..=4 {
        let result = format!("Result {id}");
        assert!(woken[0].contains(&result), "{}", woken[0]);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn four_actions_in_a_row_wake_a_warm_lead_once() {
    four(Duration::from_secs(60), CacheState::Warm).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn four_actions_in_a_row_wake_a_cold_lead_once() {
    four(Duration::from_secs(7_200), CacheState::Cold).await;
}
