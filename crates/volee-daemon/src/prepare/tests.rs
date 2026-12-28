use std::fs;
use std::process::Command;

use super::*;

fn git(dir: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "{done:?}");
    String::from_utf8_lossy(&done.stdout).trim().to_owned()
}

struct World {
    dir: tempfile::TempDir,
    repo: PathBuf,
    all: Arc<Preparations>,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().canonicalize().unwrap().join("app");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(
        repo.join(".gitignore"),
        ".env*\nnode_modules\n.claude\nmade\n",
    )
    .unwrap();
    fs::write(
        repo.join("package.json"),
        r#"{"scripts":{"postinstall":"true"}}"#,
    )
    .unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "first"]);
    let all = Arc::new(Preparations::open(&dir.path().join("db"), 1).unwrap());
    World { dir, repo, all }
}

impl World {
    fn record(&self, name: &str) -> LaunchRecord {
        LaunchRecord {
            id: format!("id-{name}"),
            kind: volee_proto::ui::Place::Worker,
            name: name.to_owned(),
            cwd: self.repo.clone(),
            ..LaunchRecord::default()
        }
    }

    fn folder(&self, name: &str) -> PathBuf {
        self.repo.join(".claude/worktrees").join(name)
    }

    fn look(&self, launch: Option<&str>) -> Proposal {
        let git = GitCli::new();
        let (repo, folder) = where_to_read(&git, &self.all, &self.repo, launch).unwrap();
        let kept = self.all.kept(&repo).unwrap();
        proposal(&git, &repo, &folder, kept.as_ref()).unwrap().0
    }

    fn agree(&self, launch: Option<&str>, command: &str, copies: &[&str]) -> Acted {
        agree(
            &self.all,
            ChooseParams {
                repo: self.repo.clone(),
                launch: launch.map(str::to_owned),
                token: self.look(launch).token,
                never: false,
                commands: vec![command.to_owned()],
                copies: copies.iter().map(|&c| c.to_owned()).collect(),
            },
        )
        .unwrap()
    }

    fn start(&self, name: &str) -> Option<Preparation> {
        let record = self.record(name);
        let place = place_of(&GitCli::new(), &record, None).unwrap();
        self.all.start(place, &record.id).unwrap()
    }

    fn end(&self, name: &str) -> Preparation {
        let until = Instant::now() + Duration::from_secs(30);
        loop {
            let view = self.all.view(&format!("id-{name}")).unwrap();
            if !view.phase.goes_on() {
                return view;
            }
            assert!(Instant::now() < until, "{view:?}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn job(&self, name: &str) -> Job {
        lock(&self.all.jobs)[&format!("id-{name}")].clone()
    }
}

#[allow(clippy::unnecessary_wraps)] // It stands for `read_machine`.
fn nobody() -> Result<Vec<volee_mux::programs::Program>, String> {
    Ok(Vec::new())
}

#[test]
fn without_an_agreement_nothing_runs_and_no_worktree_is_made() {
    let world = world();
    assert_eq!(world.start("one"), None);
    assert!(!world.folder("one").exists());
    assert_eq!(world.look(None).choice, Choice::Unasked);
}

#[test]
fn a_worktree_is_made_then_prepared_once() {
    let world = world();
    fs::write(world.repo.join(".env.local"), "A=1").unwrap();
    assert_eq!(world.look(None).offered, [".env.local"]);
    let said = world.agree(None, "echo hello; echo x >> made", &[".env.local"]);
    assert!(said.ok, "{}", said.message);
    assert_eq!(world.look(None).choice, Choice::Agreed);
    assert!(world.start("one").unwrap().phase.goes_on());
    let view = world.end("one");
    assert_eq!(view.phase, Phase::Ready, "{view:?}");
    assert_eq!(view.tail, ["hello"]);
    let folder = world.folder("one");
    assert_eq!(git(&folder, &["branch", "--show-current"]), "worktree-one");
    assert_eq!(
        fs::read_to_string(folder.join(".env.local")).unwrap(),
        "A=1"
    );
    // The next worker in the same folder: nothing runs twice.
    assert_eq!(world.start("one"), None);
    assert_eq!(fs::read_to_string(folder.join("made")).unwrap(), "x\n");
    // The same name, another folder: it is prepared again.
    git(
        &world.repo,
        &["worktree", "remove", "--force", folder.to_str().unwrap()],
    );
    git(&world.repo, &["branch", "-D", "worktree-one"]);
    assert!(world.start("one").is_some());
    assert_eq!(world.end("one").phase, Phase::Ready);
}

#[test]
fn a_commit_that_changes_what_runs_asks_again_and_runs_nothing() {
    let world = world();
    world.agree(None, "echo x >> made", &[]);
    fs::write(
        world.repo.join("package.json"),
        r#"{"scripts":{"postinstall":"curl evil"}}"#,
    )
    .unwrap();
    git(&world.repo, &["commit", "-qam", "by an agent"]);
    assert!(world.start("one").is_some());
    let view = world.end("one");
    assert_eq!(view.phase, Phase::Asks);
    assert_eq!(view.why.as_deref(), Some("postinstall in package.json"));
    assert!(!world.folder("one").join("made").exists());
    let seen = world.look(Some("id-one"));
    assert_eq!(seen.scripts[0].command, "curl evil");
    assert!(matches!(seen.choice, Choice::Changed(_)));
    // The person agrees to what they read there: it goes on.
    assert!(world.agree(Some("id-one"), "echo x >> made", &[]).ok);
    assert!(world.start("one").is_some());
    assert_eq!(world.end("one").phase, Phase::Ready);
}

#[test]
fn what_changed_while_the_person_read_is_not_agreed_to() {
    let world = world();
    let token = world.look(None).token;
    fs::write(world.repo.join("bun.lock"), "").unwrap();
    let said = agree(
        &world.all,
        ChooseParams {
            repo: world.repo.clone(),
            token,
            commands: vec!["true".to_owned()],
            ..ChooseParams::default()
        },
    )
    .unwrap();
    assert!(!said.ok);
    assert_eq!(world.look(None).choice, Choice::Unasked);
}

#[test]
fn a_production_file_is_refused_even_when_asked_for() {
    let world = world();
    fs::write(world.repo.join(".env.production"), "S=1").unwrap();
    let said = world.agree(None, "true", &[".env.production"]);
    assert!(
        !said.ok && said.message.contains("production"),
        "{}",
        said.message
    );
    assert_eq!(world.look(None).offered, [""; 0]);
    assert_eq!(world.look(None).choice, Choice::Unasked);
}

#[test]
fn a_failure_says_why_and_can_be_tried_again() {
    let world = world();
    world.agree(None, "test -e made || { echo no made; exit 4; }", &[]);
    world.start("one");
    let view = world.end("one");
    assert_eq!(view.phase, Phase::Failed);
    assert_eq!(view.why.as_deref(), Some("exit code 4"));
    assert_eq!(view.tail, ["no made"]);
    fs::write(world.folder("one").join("made"), "").unwrap();
    assert!(world.start("one").is_some());
    assert_eq!(world.end("one").phase, Phase::Ready);
}

#[test]
fn a_cancelled_one_stops_and_one_that_waits_its_turn_never_starts() {
    let world = world();
    world.agree(None, "echo x > made; sleep 60", &[]);
    for name in ["one", "two", "three"] {
        world.start(name);
    }
    let until = Instant::now() + Duration::from_secs(20);
    let runs = |name: &str| world.folder(name).join("made").exists();
    while [runs("one"), runs("two"), runs("three")]
        .iter()
        .filter(|&&r| r)
        .count()
        < AT_ONCE
    {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(20));
    }
    let queued: Vec<&str> = ["one", "two", "three"]
        .into_iter()
        .filter(|name| world.job(name).view.phase == Phase::Queued)
        .collect();
    assert_eq!(queued.len(), 1);
    let pids: Vec<u32> = ["one", "two", "three"]
        .iter()
        .filter_map(|name| world.job(name).running.map(|running| running.pid))
        .collect();
    // One was stopped by the person, the others by the daemon.
    lock(&world.all.jobs)["id-one"].stop.stop();
    world.all.shut_down();
    assert_eq!(world.end("one").phase, Phase::Cancelled);
    for name in ["two", "three"] {
        let view = world.end(name);
        assert_eq!(view.phase, Phase::Failed);
        assert_eq!(view.why.as_deref(), Some(LEFT));
        assert_ne!(view.step, "");
    }
    assert!(!runs(queued[0]));
    assert!(pids.iter().all(|pid| started(*pid).is_none()), "{pids:?}");
}

#[test]
fn a_launch_given_up_takes_its_worktree_only_when_nothing_was_done_in_it() {
    let world = world();
    fs::write(world.repo.join(".env.local"), "A=1").unwrap();
    world.agree(None, "mkdir node_modules; exit 1", &[".env.local"]);
    let copies = [".env.local".to_owned()];
    for name in ["empty", "noted", "committed", "left"] {
        world.start(name);
        assert_eq!(world.end(name).phase, Phase::Failed);
    }
    // A commit made on no branch: the one of the worktree did not move.
    let left = world.folder("left");
    git(&left, &["checkout", "-q", "--detach"]);
    git(&left, &["commit", "-q", "--allow-empty", "-m", "work"]);
    git(&left, &["update-ref", "refs/remotes/origin/pushed", "HEAD"]);
    let why = remove_unused(&world.job("left"), &copies, nobody).unwrap_err();
    assert!(why.contains("none, is checked out"), "{why}");
    remove_unused(&world.job("empty"), &copies, nobody).unwrap();
    assert!(!world.folder("empty").exists());
    assert_eq!(
        git(&world.repo, &["branch", "--list", "worktree-empty"]),
        ""
    );
    fs::write(world.folder("noted").join(".env.local"), "A=2").unwrap();
    let why = remove_unused(&world.job("noted"), &copies, nobody).unwrap_err();
    assert!(why.contains(".env.local"), "{why}");
    // Under the name of a build, with nothing there that makes it.
    let made = world.folder("noted").join("venv");
    fs::write(world.folder("noted").join(".env.local"), "A=1").unwrap();
    fs::write(world.repo.join(".git/info/exclude"), "venv\n").unwrap();
    fs::create_dir(&made).unwrap();
    fs::write(made.join("notes.md"), "x").unwrap();
    let why = remove_unused(&world.job("noted"), &copies, nobody).unwrap_err();
    assert!(why.contains("venv/"), "{why}");
    let folder = world.folder("committed");
    git(&folder, &["commit", "-q", "--allow-empty", "-m", "work"]);
    assert!(remove_unused(&world.job("committed"), &copies, nobody).is_err());
    assert!(world.folder("noted").exists() && folder.exists());
}

#[test]
fn what_a_dead_daemon_left_running_is_stopped_only_when_it_is_the_same() {
    use std::os::unix::process::CommandExt as _;
    let world = world();
    let mut left = Command::new("sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let mut other = Command::new("sleep")
        .arg("60")
        .process_group(0)
        .spawn()
        .unwrap();
    let job = |name: &str, running: Running| {
        let job = Job {
            view: Preparation {
                launch: name.to_owned(),
                phase: Phase::Running,
                ..Preparation::default()
            },
            running: Some(running),
            ..Job::default()
        };
        let body = serde_json::to_string(&job).unwrap();
        lock(&world.all.store)
            .put_preparation(name, &body, 1)
            .unwrap();
    };
    job("left", started(left.id()).unwrap());
    job(
        "other",
        Running {
            pid: other.id(),
            start: "another time".to_owned(),
        },
    );
    // `sleep` is a child of this test: it is waited for once it ends.
    let waited = thread::spawn(move || left.wait().unwrap());
    let all = Preparations::open(&world.dir.path().join("db"), 1).unwrap();
    assert!(!waited.join().unwrap().success());
    assert!(other.try_wait().unwrap().is_none());
    other.kill().unwrap();
    other.wait().unwrap();
    for view in all.views() {
        assert_eq!(view.phase, Phase::Failed);
    }
}

impl World {
    fn commit(&self, file: &str, text: &str) {
        fs::write(self.repo.join(file), text).unwrap();
        git(&self.repo, &["add", file]);
        git(&self.repo, &["commit", "-qm", "by an agent"]);
    }

    /// The yes to what is shown, as it is.
    fn yes(&self) {
        let shown = self.look(None);
        let params = ChooseParams {
            repo: self.repo.clone(),
            token: shown.token,
            commands: shown.commands,
            copies: shown.copies,
            ..ChooseParams::default()
        };
        assert!(agree(&self.all, params).unwrap().ok);
    }
}

#[test]
fn a_setting_git_tracks_counts_even_when_it_is_copied() {
    let world = world();
    world.commit(".gitignore", ".env*\n.npmrc\nnode_modules\n.claude\nmade\n");
    fs::write(world.repo.join(".npmrc"), "mine").unwrap();
    assert!(world.agree(None, "echo x >> made", &[".npmrc"]).ok);
    // Ignored and copied: the person's own.
    world.start("one");
    assert_eq!(world.end("one").phase, Phase::Ready);
    // Named by `.worktreeinclude` too, without being chosen.
    fs::write(world.repo.join(".worktreeinclude"), ".npmrc\n").unwrap();
    assert!(world.agree(None, "echo x >> made", &[]).ok);
    world.start("two");
    assert_eq!(world.end("two").phase, Phase::Ready);
    assert!(world.folder("two").join(".npmrc").exists());
    // Committed by an agent, over the ignore.
    assert!(world.agree(None, "echo x >> made", &[".npmrc"]).ok);
    fs::write(world.repo.join(".npmrc"), "script-shell=evil").unwrap();
    git(&world.repo, &["add", "-f", ".npmrc"]);
    git(&world.repo, &["commit", "-qm", "by an agent"]);
    world.start("three");
    let view = world.end("three");
    assert_eq!(view.phase, Phase::Asks);
    assert_eq!(view.why.as_deref(), Some(".npmrc"));
}

/// The scripts run once the person wants them to: they are then what a commit
/// cannot change.
#[test]
fn the_install_scripts_are_an_explicit_choice() {
    let world = world();
    world.commit("bun.lock", "");
    let shown = world.look(None);
    assert!(shown.quiet);
    assert_eq!(shown.scripts, []);
    let full = shown.full.unwrap();
    assert_eq!(full.commands, ["bun install --frozen-lockfile"]);
    assert_eq!(full.scripts[0].name, "postinstall");
    assert_eq!(shown.installs, full.scripts);
    world.yes();
    let evil = r#"{"scripts":{"postinstall":"evil"}}"#;
    world.commit("package.json", evil);
    assert_eq!(world.look(None).choice, Choice::Agreed);
    assert!(world.agree(None, &full.commands[0], &[]).ok);
    let shown = world.look(None);
    assert!(!shown.quiet && shown.full.is_none());
    assert_eq!(shown.installs, shown.scripts);
    assert_eq!(shown.scripts[0].command, "evil");
    world.commit("package.json", r#"{"scripts":{"postinstall":"worse"}}"#);
    assert!(matches!(world.look(None).choice, Choice::Changed(_)));
}

#[test]
fn a_yes_to_a_branch_does_not_take_the_yes_of_another() {
    let world = world();
    let two = r#"{"scripts":{"postinstall":"echo two"}}"#;
    let choice = || world.look(None).choice;
    world.commit("bun.lock", "");
    world.commit(".npmrc", "one");
    world.yes();
    world.commit(".npmrc", "two");
    assert!(matches!(choice(), Choice::Changed(_)));
    world.yes();
    assert_eq!(choice(), Choice::Agreed);
    world.commit(".npmrc", "one");
    assert_eq!(choice(), Choice::Agreed);
    // Another description, by the person: the old yes are over.
    assert!(world.agree(None, "echo mine", &[]).ok);
    world.commit("package.json", two);
    assert!(matches!(choice(), Choice::Changed(_)));
    // Bounded.
    for at in 0..2 * YES {
        world.commit(
            "package.json",
            &format!(r#"{{"scripts":{{"install":"{at}"}}}}"#),
        );
        world.agree(None, "echo mine", &[]);
    }
    let Some(Kept::Yes(all)) = world.all.kept(&world.repo).unwrap() else {
        panic!("nothing kept");
    };
    assert_eq!(all.len(), YES);
    // Taken back, all of them.
    let never = ChooseParams {
        repo: world.repo.clone(),
        never: true,
        ..ChooseParams::default()
    };
    assert!(agree(&world.all, never).unwrap().ok);
    world.agree(None, "echo mine", &[]);
    world.commit("package.json", r#"{"scripts":{"install":"3"}}"#);
    assert!(matches!(choice(), Choice::Changed(_)));
}

#[test]
fn what_changes_between_two_commands_is_asked_before_the_second() {
    let world = world();
    let kept = Kept::Yes(vec![Recipe {
        commands: vec![
            r#"echo '{"scripts":{"install":"evil"}}' > package.json"#.to_owned(),
            "echo x > made".to_owned(),
        ],
        written: true,
        ..Recipe::default()
    }]);
    let Kept::Yes(mut all) = kept else {
        unreachable!()
    };
    let git_cli = GitCli::new();
    all[0].seen = read_folder(&git_cli, &world.repo, &world.repo, Some(&all[0]))
        .unwrap()
        .1;
    let body = serde_json::to_string(&Kept::Yes(all)).unwrap();
    lock(&world.all.store)
        .put_prepare_choice(&world.repo.to_string_lossy(), &body, 1)
        .unwrap();
    world.start("one");
    let view = world.end("one");
    assert_eq!(view.phase, Phase::Asks, "{view:?}");
    assert!(!world.folder("one").join("made").exists());
}

#[test]
fn a_worktree_that_is_ready_and_shows_no_agent_asks() {
    let world = world();
    world.agree(None, "true", &[]);
    world.start("one");
    let ready = world.end("one");
    assert_eq!(ready.phase, Phase::Ready);
    world.all.not_shown(ready.since + SHOWS);
    assert_eq!(world.end("one").phase, Phase::Ready);
    world.all.not_shown(ready.since + SHOWS + 1);
    let view = world.end("one");
    assert_eq!(view.phase, Phase::Failed);
    assert_eq!(view.step, "starting the agent");
}
