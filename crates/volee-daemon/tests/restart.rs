//! A daemon that starts, with agents that ended before it in its store.

// In tests, a failed unwrap is a failed test with a clear location.
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::FakeHarness;
use tokio::net::UnixListener;
use volee_daemon::{AgentsViewConfig, Config, Daemon, EvidenceSources, ManualClock};
use volee_harness::Harness;
use volee_proto::client::Client;
use volee_proto::methods::Empty;
use volee_proto::paths::Paths;
use volee_proto::records::LaunchRecord;
use volee_proto::ui::{Place, Snapshot, UiSubscribe};
use volee_store::{NewHookEvent, Store};

/// A worktree of `repo` with one commit on a branch of its own, and the agent a closed
/// mission left there, whose session ended long ago.
fn left(repo: &Path, store: &Store, name: &str) {
    let folder = repo.join(".claude/worktrees").join(name);
    let at = folder.to_str().unwrap();
    common::git(
        repo,
        &["worktree", "add", "--quiet", "-b", name, at, "main"],
    );
    std::fs::write(folder.join(name), "x\n").unwrap();
    common::git(&folder, &["add", name]);
    common::git(&folder, &["commit", "--quiet", "-m", name]);
    let record = LaunchRecord {
        id: name.to_owned(),
        kind: Place::Worker,
        name: name.to_owned(),
        session_id: Some(name.to_owned()),
        left_by: Some("refunds".to_owned()),
        cwd: folder.clone(),
        ..LaunchRecord::default()
    };
    let body = serde_json::to_string(&record).unwrap();
    store.put_launch(name, &body, 1).unwrap();
    store
        .append_hook_event(&NewHookEvent {
            received_at: 2,
            event: "SessionEnd".to_owned(),
            session_id: Some(name.to_owned()),
            cwd: Some(at.to_owned()),
            payload: format!(
                r#"{{"hook_event_name":"SessionEnd","session_id":"{name}","cwd":"{at}","reason":"other"}}"#
            ),
        })
        .unwrap();
}

/// Listed, as `volee ls` reads it: it runs, or the daemon keeps it.
fn listed(snapshot: &Snapshot) -> Vec<&str> {
    let agents = snapshot.agents.iter().filter(|a| a.alive || a.kept);
    agents.map(|a| a.session_id.as_str()).collect()
}

/// Reading git takes seconds, and until then nothing says that the work of an agent that
/// ended is in the base: it does not come back to the list meanwhile.
#[tokio::test]
async fn agents_that_ended_do_not_come_back_until_git_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let paths = Paths::rooted(root.join("volee"));
    std::fs::create_dir_all(&paths.state_dir).unwrap();
    let database = paths.database();
    let repo = root.join("alpha");
    common::repository(&repo);
    let store = Store::open(&database).unwrap();
    left(&repo, &store, "landed");
    left(&repo, &store, "unmerged");
    // The daemon of before saw its commit, which proves the merge once it is in the base.
    let tip = common::git(&repo, &["rev-parse", "landed"]);
    let at = repo.to_string_lossy();
    store
        .set_unmerged_tip(&at, "landed", Some(tip.trim()), 1)
        .unwrap();
    common::git(
        &repo,
        &["merge", "--quiet", "--no-ff", "--no-edit", "landed"],
    );
    // git refuses this one: nothing proves what became of its work.
    left(&repo, &store, "refused");
    let refused = repo.join(".claude/worktrees/refused/.git");
    std::fs::write(refused, "gitdir: /nowhere\n").unwrap();
    drop(store);
    let slow_git = root.join("slow-git");
    std::fs::write(&slow_git, "#!/bin/sh\nsleep 0.1\nexec git \"$@\"\n").unwrap();
    std::fs::set_permissions(&slow_git, std::fs::Permissions::from_mode(0o755)).unwrap();

    let listener = UnixListener::bind(&paths.socket).unwrap();
    let socket = paths.socket.clone();
    let git = volee_git::GitCli::with_program(&slow_git)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    let config = Config {
        paths,
        clock: Arc::new(ManualClock::at(10_000)),
        harnesses: vec![],
        harness: Some(Arc::new(FakeHarness::default()) as Arc<dyn Harness>),
        evidence: EvidenceSources {
            git: Some(Arc::new(git)),
            callers: common::typed,
            ..EvidenceSources::default()
        },
        hook_server: None,
        agents_view: Some(AgentsViewConfig {
            poll_interval: Duration::from_millis(100),
            database,
        }),
    };
    tokio::spawn(Daemon::serve(listener, config));

    let mut client = Client::connect(&socket).await.unwrap();
    let mut updates = client.take_notifications().unwrap();
    let first = client.call::<UiSubscribe>(Empty {}).await.unwrap();
    // git was not read yet: nothing says what became of their work.
    assert!(
        first.agents.iter().all(|a| a.changes.is_none()),
        "{first:?}"
    );
    assert_eq!(listed(&first), Vec::<&str>::new());
    // Then those that have something left, or that git cannot read, are there, and the
    // other never is.
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let notification = updates.recv().await.expect("the daemon is there");
            let snapshot: Snapshot = serde_json::from_value(notification.params).unwrap();
            assert!(!listed(&snapshot).contains(&"landed"), "{snapshot:?}");
            let mut there = listed(&snapshot);
            there.sort_unstable();
            if there == ["refused", "unmerged"] {
                return;
            }
        }
    })
    .await
    .expect("the work that is not proven merged is listed once git was read");
}
