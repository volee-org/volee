//! The branch of a mission: made with its worktree, moved forward by its
//! workers, never over somebody's changes (ADR 0050).
#![allow(clippy::unwrap_used)] // Tests: a panic is the failure.

use std::fs;
use std::path::PathBuf;
use std::thread;

use volee_git::{AdvanceRefusal, Advanced, Git, GitCli};

use crate::fixture::Sandbox;

const BRANCH: &str = "mission/refunds";

/// A mission's worktree, and one of a second worker, started at its tip.
struct Mission {
    sandbox: Sandbox,
    repo: PathBuf,
    shared: PathBuf,
    second: PathBuf,
}

impl Mission {
    fn new() -> Self {
        Self::in_sandbox(Sandbox::new())
    }

    fn in_sandbox(sandbox: Sandbox) -> Self {
        let repo = sandbox.repo("alpha");
        sandbox.commit(&repo, "a.rs", "a\n", "a");
        let shared = sandbox.path("wt/refunds");
        sandbox
            .cli()
            .add_worktree(&repo, &shared, BRANCH, "main")
            .unwrap();
        let second = sandbox.worktree(&repo, "wt/two", "worktree-two", BRANCH);
        Self {
            sandbox,
            repo,
            shared,
            second,
        }
    }

    fn deliver(&self) -> Result<Advanced, AdvanceRefusal> {
        let cli = self.sandbox.cli();
        let tip = cli.branch_tip(&self.repo, "worktree-two").unwrap().unwrap();
        cli.advance(&self.shared, BRANCH, &tip)
    }

    /// The tip of the mission's branch and the state of its worktree.
    fn state(&self) -> (Option<String>, String) {
        let out = self
            .sandbox
            .try_git(&self.shared, &["status", "--porcelain=v2", "-uall"]);
        (
            self.sandbox.cli().branch_tip(&self.repo, BRANCH).unwrap(),
            String::from_utf8(out.stdout).unwrap(),
        )
    }

    /// The refusal, after which nothing changed.
    fn refused(&self) -> AdvanceRefusal {
        let before = self.state();
        let why = self.deliver().unwrap_err();
        assert_eq!(self.state(), before);
        why
    }
}

#[test]
fn a_delivery_moves_the_branch_and_the_files_and_keeps_other_changes() {
    for sandbox in [Sandbox::new(), Sandbox::hostile()] {
        let mission = Mission::in_sandbox(sandbox);
        assert_eq!(mission.deliver().unwrap(), Advanced::Already);
        let write = |path: PathBuf, text: &str| fs::write(path, text).unwrap();
        write(mission.shared.join("a.rs"), "being changed\n");
        mission
            .sandbox
            .commit(&mission.second, "b.rs", "b\n", "add b");
        mission
            .sandbox
            .commit(&mission.second, "c.rs", "c\n", "add c");
        assert_eq!(
            mission.deliver().unwrap(),
            Advanced::Moved {
                commits: 2,
                files: vec!["b.rs".to_owned(), "c.rs".to_owned()],
            }
        );
        let read = |name: &str| fs::read_to_string(mission.shared.join(name)).unwrap();
        assert_eq!(
            (read("b.rs"), read("a.rs")),
            ("b\n".into(), "being changed\n".into())
        );
        assert_eq!(mission.deliver().unwrap(), Advanced::Already);
    }
}

#[test]
fn the_one_who_delivers_second_rebases() {
    let mission = Mission::new();
    mission.sandbox.commit(&mission.second, "b.rs", "b\n", "b");
    mission.sandbox.commit(&mission.shared, "c.rs", "c\n", "c");
    assert!(matches!(mission.refused(), AdvanceRefusal::Behind));
    let rebased = mission
        .sandbox
        .try_git(&mission.second, &["rebase", BRANCH]);
    assert!(rebased.status.success());
    assert!(matches!(
        mission.deliver().unwrap(),
        Advanced::Moved { commits: 1, .. }
    ));
}

#[test]
fn a_file_somebody_is_changing_or_that_git_ignores_is_never_replaced() {
    let mission = Mission::new();
    mission
        .sandbox
        .commit(&mission.second, "a.rs", "two\n", "a");
    mission
        .sandbox
        .commit(&mission.second, "new.rs", "two\n", "n");
    fs::write(mission.shared.join("a.rs"), "one\n").unwrap();
    fs::write(mission.shared.join("new.rs"), "one\n").unwrap();
    match mission.refused() {
        AdvanceRefusal::Uncommitted(files) => assert_eq!(files, ["a.rs", "new.rs"]),
        other => panic!("{other:?}"),
    }
    // Ignored there, committed by the other: only git's own check sees it.
    mission
        .sandbox
        .try_git(&mission.shared, &["checkout", "a.rs"]);
    let exclude = mission.repo.join(".git/info/exclude");
    fs::write(exclude, "new.rs\n").unwrap();
    assert!(matches!(mission.refused(), AdvanceRefusal::Refused(_)));
    let kept = fs::read_to_string(mission.shared.join("new.rs")).unwrap();
    assert_eq!(kept, "one\n");
}

#[test]
fn nothing_moves_while_something_is_under_way() {
    let mission = Mission::new();
    let git = |args: &[&str]| mission.sandbox.try_git(&mission.shared, args);
    mission.sandbox.commit(&mission.second, "b.rs", "b\n", "b");
    // Staged for a commit whose hook may be running the tests.
    fs::write(mission.shared.join("c.rs"), "c\n").unwrap();
    git(&["add", "c.rs"]);
    assert!(matches!(
        mission.refused(),
        AdvanceRefusal::UnderWay("a commit")
    ));
    git(&["rm", "-q", "--cached", "c.rs"]);
    fs::remove_file(mission.shared.join("c.rs")).unwrap();
    let dir = git(&["rev-parse", "--absolute-git-dir"]).stdout;
    let dir = PathBuf::from(String::from_utf8(dir).unwrap().trim());
    for (name, what) in [
        ("index.lock", "a git command"),
        ("MERGE_HEAD", "a merge"),
        ("rebase-merge", "a rebase"),
    ] {
        fs::write(dir.join(name), "").unwrap();
        match mission.deliver().unwrap_err() {
            AdvanceRefusal::UnderWay(seen) => assert_eq!(seen, what),
            other => panic!("{other:?}"),
        }
        fs::remove_file(dir.join(name)).unwrap();
    }
    git(&["checkout", "-q", "--detach"]);
    assert!(matches!(mission.refused(), AdvanceRefusal::NotOnBranch));
}

/// The first worker commits while the second delivers: whoever is second is
/// refused, and no commit is lost.
#[test]
fn a_commit_and_a_delivery_at_the_same_time_lose_nothing() {
    let mission = Mission::new();
    let mut delivered = 0;
    for round in 0..12 {
        mission
            .sandbox
            .try_git(&mission.second, &["rebase", BRANCH]);
        let two = format!("two{round}.rs");
        mission.sandbox.commit(&mission.second, &two, "2\n", &two);
        let one = format!("one{round}.rs");
        fs::write(mission.shared.join(&one), "1\n").unwrap();
        thread::scope(|scope| {
            let commit = scope.spawn(|| {
                let git = |args: &[&str]| mission.sandbox.try_git(&mission.shared, args);
                // An agent whose commit is refused by a lock runs it again.
                let done = (0..200).any(|_| {
                    git(&["add", &one]).status.success()
                        && git(&["commit", "-qm", &one]).status.success()
                });
                assert!(done, "{one} is committed");
            });
            delivered += usize::from(mission.deliver().is_ok());
            commit.join().unwrap();
        });
        // What is not delivered now is after a rebase.
        mission
            .sandbox
            .try_git(&mission.second, &["rebase", BRANCH]);
        mission.deliver().unwrap();
        let (_, status) = mission.state();
        assert_eq!(status, "", "round {round}");
        for name in [one, two] {
            assert!(mission.shared.join(&name).exists(), "{name}");
        }
    }
    let log = mission
        .sandbox
        .try_git(&mission.shared, &["rev-list", "--count", "main..HEAD"]);
    assert_eq!(String::from_utf8(log.stdout).unwrap().trim(), "24");
    println!("{delivered} of 12 deliveries went before the commit");
}

#[test]
fn a_mission_starts_from_what_is_newest_and_never_from_a_guess() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("alpha");
    let cli = sandbox.cli();
    let start = |base| cli.mission_start(&repo, base).unwrap();
    let is = |name: &str, at: &str| Some((name.to_owned(), at.to_owned()));
    assert_eq!(start(None), is("main", "main"));
    let git = |args: &[&str]| assert!(sandbox.try_git(&repo, args).status.success());
    git(&["update-ref", "refs/remotes/origin/main", "main"]);
    sandbox.commit(&repo, "not-pushed.rs", "", "not pushed");
    assert_eq!(start(None), is("main", "main"));
    let other = sandbox.worktree(&repo, "wt/other", "other", "origin/main");
    let theirs = sandbox.commit(&other, "pushed.rs", "", "pushed by another");
    git(&["update-ref", "refs/remotes/origin/main", &theirs]);
    assert_eq!(start(None), is("main", "origin/main"));
    assert_eq!(start(Some("nowhere")), None);
}

#[test]
fn the_files_of_worktreeinclude_come_and_nothing_is_replaced() {
    let mission = Mission::new();
    let write = |dir: &PathBuf, name: &str, text: &str| {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    let copy = || {
        mission
            .sandbox
            .cli()
            .copy_included(&mission.repo, &mission.shared)
            .unwrap()
    };
    write(&mission.repo, ".env", "secret");
    write(&mission.repo, "conf/.env", "deep");
    write(&mission.repo, "notes.txt", "not ignored");
    write(
        &mission.repo,
        ".git/info/exclude",
        ".env\n.worktreeinclude\n",
    );
    assert_eq!(copy().0, 0, "no list, nothing");
    write(&mission.repo, ".worktreeinclude", ".env\nnotes.txt\n");
    write(&mission.shared, "conf/.env", "mine");
    assert_eq!(copy(), (1, Vec::new()));
    let read = |name: &str| fs::read_to_string(mission.shared.join(name)).ok();
    assert_eq!(read(".env").as_deref(), Some("secret"));
    assert_eq!(read("conf/.env").as_deref(), Some("mine"));
    assert_eq!(read("notes.txt"), None);
    // Named or caught by a pattern, what is for production stays, and is said.
    write(&mission.repo, ".env.production", "live");
    write(&mission.repo, ".env.local", "dev");
    write(
        &mission.repo,
        ".git/info/exclude",
        ".env*\n.worktreeinclude\n",
    );
    write(&mission.repo, ".worktreeinclude", ".env*\n");
    assert_eq!(copy(), (1, vec![".env.production".to_owned()]));
    assert_eq!(read(".env.local").as_deref(), Some("dev"));
    assert_eq!(read(".env.production"), None);
}

/// A commit makes the folder of a copied file a link to somewhere else.
#[test]
fn a_file_of_worktreeinclude_never_goes_through_a_link() {
    use std::os::unix::fs::symlink;
    let mission = Mission::new();
    let (repo, shared) = (&mission.repo, &mission.shared);
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(repo.join("conf")).unwrap();
    fs::write(repo.join("conf/.env"), "secret").unwrap();
    fs::write(repo.join(".git/info/exclude"), ".env\n.worktreeinclude\n").unwrap();
    fs::write(repo.join(".worktreeinclude"), ".env\n").unwrap();
    symlink(outside.path(), shared.join("conf")).unwrap();
    let cli = mission.sandbox.cli();
    assert_eq!(cli.copy_included(repo, shared).unwrap(), (0, Vec::new()));
    assert!(!outside.path().join(".env").exists());
    // A link to nothing at the very place of the file.
    fs::remove_file(shared.join("conf")).unwrap();
    fs::create_dir(shared.join("conf")).unwrap();
    symlink(outside.path().join("new"), shared.join("conf/.env")).unwrap();
    assert_eq!(cli.copy_included(repo, shared).unwrap(), (0, Vec::new()));
    assert!(!outside.path().join("new").exists());
}

#[test]
fn what_a_worker_changed_and_did_not_deliver() {
    let mission = Mission::new();
    let cli = mission.sandbox.cli();
    let of = |dir: &PathBuf| {
        let files = cli.undelivered(dir, BRANCH).unwrap();
        files.into_iter().collect::<Vec<_>>()
    };
    mission.sandbox.commit(&mission.second, "b.rs", "b\n", "b");
    fs::write(mission.second.join("a.rs"), "changed\n").unwrap();
    fs::write(mission.second.join("new.rs"), "new\n").unwrap();
    // A commit in the mission's worktree is delivered.
    mission.sandbox.commit(&mission.shared, "c.rs", "c\n", "c");
    fs::write(mission.shared.join("a.rs"), "too\n").unwrap();
    assert_eq!(of(&mission.second), ["a.rs", "b.rs", "new.rs"]);
    assert_eq!(of(&mission.shared), ["a.rs"]);
}

/// One git for each file took 15 s for a thousand of them.
#[test]
fn a_thousand_files_are_copied_with_a_few_calls_to_git() {
    use std::os::unix::fs::PermissionsExt;
    let mission = Mission::new();
    let repo = &mission.repo;
    fs::write(repo.join(".worktreeinclude"), "modules\nnew.txt\n").unwrap();
    fs::create_dir_all(repo.join("modules")).unwrap();
    for n in 0..1000 {
        fs::write(repo.join(format!("modules/{n}.js")), "x").unwrap();
    }
    fs::write(repo.join("new.txt"), "git would show it").unwrap();
    fs::write(repo.join(".git/info/exclude"), "modules/\n").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (calls, program) = (dir.path().join("calls"), dir.path().join("git"));
    let script = format!(
        "#!/bin/sh\necho x >> '{}'\nexec git \"$@\"\n",
        calls.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let git = GitCli::with_program(&program);
    assert_eq!(git.copy_included(repo, &mission.shared).unwrap().0, 1000);
    assert!(mission.shared.join("modules/999.js").exists());
    assert!(!mission.shared.join("new.txt").exists());
    assert!(fs::read_to_string(&calls).unwrap().lines().count() <= 3);
}

#[test]
fn a_tag_is_on_origin_only_once_pushed_and_a_commit_names_its_published_branch() {
    let sandbox = Sandbox::new();
    let (clone, _) = sandbox.cloned("cloned");
    let cli = sandbox.cli();
    assert_eq!(cli.newest_tags(&clone).unwrap(), []);
    sandbox.git(&clone, &["tag", "v1.0.0"]);
    let tags = cli.newest_tags(&clone).unwrap();
    assert_eq!(tags.len(), 1);
    assert_eq!(tags[0].0, "v1.0.0");
    assert!(!cli.tag_on_origin(&clone, "v1.0.0").unwrap());
    sandbox.git(&clone, &["push", "-q", "origin", "v1.0.0"]);
    assert!(cli.tag_on_origin(&clone, "v1.0.0").unwrap());
    assert!(!cli.tag_on_origin(&clone, "v1.0").unwrap());
    let published = cli.commit_of(&clone, "HEAD").unwrap().unwrap();
    let branch = cli.published_in(&clone, &published).unwrap();
    assert!(branch.is_some_and(|name| name.starts_with("origin")));
    sandbox.commit(&clone, "b.rs", "b\n", "b");
    let own = cli.commit_of(&clone, "HEAD").unwrap().unwrap();
    assert_eq!(cli.published_in(&clone, &own).unwrap(), None);
}

#[test]
fn a_tag_holds_the_work_of_a_branch_by_its_commits_or_its_files() {
    let sandbox = Sandbox::new();
    let (clone, _) = sandbox.cloned("cloned");
    let cli = sandbox.cli();
    let start = cli.commit_of(&clone, "HEAD").unwrap().unwrap();
    sandbox.git(&clone, &["tag", "before"]);
    sandbox.git(&clone, &["switch", "-qc", "work"]);
    let holds = |tag: &str| cli.tag_holds(&clone, tag, "work", &start).unwrap();
    // Nothing done: no tag is its release.
    assert!(!holds("before"));
    sandbox.commit(&clone, "total.rs", "1\n", "total");
    sandbox.commit(&clone, "tax.rs", "1\n", "tax");
    sandbox.git(&clone, &["tag", "merged"]);
    assert!(holds("merged"));
    assert!(!holds("before"));
    assert!(!holds("none"));
    sandbox.git(&clone, &["switch", "-qc", "base", &start]);
    sandbox.commit(&clone, "other.rs", "1\n", "other");
    sandbox.git(&clone, &["tag", "elsewhere"]);
    assert!(!holds("elsewhere"));
    sandbox.git(&clone, &["merge", "-q", "--squash", "work"]);
    sandbox.git(&clone, &["commit", "-qm", "all of it"]);
    sandbox.git(&clone, &["tag", "squashed"]);
    assert!(holds("squashed"));
}
