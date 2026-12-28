//! `Git::worktrees`, `Git::default_branch` and `Git::remove_worktree`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use volee_git::{Git, GitCli, GitError, RemovalRefusal, WorktreeInfo, main_checkout};

use crate::fixture::{Sandbox, path_str};

#[test]
fn worktrees_lists_the_main_checkout_first_then_every_linked_worktree() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let head = sandbox.head(&repo);
    let feat = sandbox.worktree(&repo, "wt/feat", "feat/x", "main");
    let detached = sandbox.path("wt/detached");
    sandbox.git(
        &repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            path_str(&detached),
            "main",
        ],
    );
    sandbox.git(
        &repo,
        &[
            "worktree",
            "lock",
            "--reason",
            "on a usb disk",
            path_str(&detached),
        ],
    );
    let gone = sandbox.worktree(&repo, "wt/gone", "gone", "main");
    fs::remove_dir_all(&gone).unwrap();

    let worktrees = sandbox.cli().worktrees(&repo).unwrap();
    assert_eq!(worktrees.len(), 4, "{worktrees:#?}");
    assert_eq!(
        worktrees[0],
        WorktreeInfo {
            path: repo.clone(),
            head: Some(head.clone()),
            branch: Some("main".into()),
            ..WorktreeInfo::default()
        }
    );
    // git sorts linked worktrees by path.
    let find = |path: &Path| {
        worktrees
            .iter()
            .find(|worktree| worktree.path == path)
            .unwrap_or_else(|| panic!("{} is not listed", path.display()))
    };
    assert_eq!(find(&feat).branch.as_deref(), Some("feat/x"));
    assert_eq!(
        *find(&detached),
        WorktreeInfo {
            path: detached.clone(),
            head: Some(head),
            detached: true,
            locked: Some("on a usb disk".into()),
            ..WorktreeInfo::default()
        }
    );
    let gone = find(&gone);
    assert_eq!(gone.branch.as_deref(), Some("gone"));
    assert!(gone.prunable.is_some());
}

#[test]
fn worktrees_reads_the_same_list_from_any_worktree() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let feat = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    let cli = sandbox.cli();
    assert_eq!(cli.worktrees(&feat).unwrap(), cli.worktrees(&repo).unwrap());
}

#[test]
fn a_bare_repository_lists_itself_as_bare() {
    let sandbox = Sandbox::new();
    let bare = sandbox.bare("volee.git");
    assert_eq!(
        sandbox.cli().worktrees(&bare).unwrap(),
        [WorktreeInfo {
            path: bare,
            bare: true,
            ..WorktreeInfo::default()
        }]
    );
}

#[test]
fn the_default_branch_is_the_one_origin_head_points_to() {
    let sandbox = Sandbox::new();
    let (clone, origin) = sandbox.cloned("volee");
    sandbox.git(&clone, &["push", "--quiet", "origin", "main:develop"]);
    sandbox.git(&origin, &["symbolic-ref", "HEAD", "refs/heads/develop"]);
    sandbox.git(&clone, &["remote", "set-head", "origin", "--auto"]);
    // A local `main` exists, but the remote's default wins.
    assert_eq!(
        sandbox.cli().default_branch(&clone).unwrap().as_deref(),
        Some("develop")
    );
}

#[test]
fn without_origin_head_the_default_branch_is_main_then_master_then_develop() {
    let sandbox = Sandbox::new();
    let cli = sandbox.cli();

    let repo = sandbox.repo("with-main");
    sandbox.git(&repo, &["branch", "develop"]);
    sandbox.git(&repo, &["branch", "master"]);
    assert_eq!(cli.default_branch(&repo).unwrap().as_deref(), Some("main"));

    sandbox.git(&repo, &["branch", "--move", "main", "trunk"]);
    assert_eq!(
        cli.default_branch(&repo).unwrap().as_deref(),
        Some("master")
    );

    sandbox.git(&repo, &["branch", "--delete", "master"]);
    assert_eq!(
        cli.default_branch(&repo).unwrap().as_deref(),
        Some("develop")
    );

    sandbox.git(&repo, &["branch", "--delete", "develop"]);
    assert_eq!(cli.default_branch(&repo).unwrap(), None);
}

#[test]
fn remove_worktree_removes_a_clean_worktree_and_keeps_its_branch() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    let work = sandbox.commit(&path, "work.rs", "fn work() {}\n", "Do the work");

    cli.remove_worktree(&repo, &path).unwrap();
    assert!(!path.exists());
    assert_eq!(sandbox.rev(&repo, "refs/heads/feat"), work);
    assert_eq!(cli.worktrees(&repo).unwrap().len(), 1);
}

#[test]
fn remove_worktree_never_forces() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");

    sandbox.write(&path.join("README.md"), "changed\n");
    assert_refused(
        cli.remove_worktree(&repo, &path),
        &RemovalRefusal::UncommittedChanges {
            changed: 1,
            untracked: 0,
        },
    );
    sandbox.git(&path, &["checkout", "--quiet", "--", "README.md"]);

    sandbox.write(&path.join("new.txt"), "new\n");
    assert_refused(
        cli.remove_worktree(&repo, &path),
        &RemovalRefusal::UncommittedChanges {
            changed: 0,
            untracked: 1,
        },
    );
    fs::remove_file(path.join("new.txt")).unwrap();

    sandbox.git(
        &repo,
        &["worktree", "lock", "--reason", "in use", path_str(&path)],
    );
    assert_refused(
        cli.remove_worktree(&repo, &path),
        &RemovalRefusal::Locked {
            reason: "in use".into(),
        },
    );
    assert!(path.join("README.md").is_file());

    assert_refused(
        cli.remove_worktree(&repo, &repo),
        &RemovalRefusal::MainCheckout,
    );
    assert_refused(
        cli.remove_worktree(&repo, &sandbox.dir("elsewhere")),
        &RemovalRefusal::NotAWorktree,
    );
}

#[test]
fn remove_worktree_sees_untracked_files_that_status_would_hide() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    sandbox.git(&repo, &["config", "status.showUntrackedFiles", "no"]);
    sandbox.write(&path.join("notes/draft.md"), "unsaved work\n");
    assert_refused(
        cli.remove_worktree(&repo, &path),
        &RemovalRefusal::UncommittedChanges {
            changed: 0,
            untracked: 1,
        },
    );
    assert!(path.join("notes/draft.md").is_file());
}

#[test]
fn remove_worktree_keeps_a_detached_head_that_nothing_else_contains() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    sandbox.git(&path, &["checkout", "--quiet", "--detach"]);
    let lonely = sandbox.commit(&path, "lonely.rs", "lonely\n", "Commit on no branch");

    assert_refused(
        cli.remove_worktree(&repo, &path),
        &RemovalRefusal::UnreachableCommits {
            head: lonely.clone(),
        },
    );
    assert!(path.exists());

    // Neither a tag nor what origin had at the last fetch keeps it for sure.
    sandbox.git(&repo, &["tag", "kept", &lonely]);
    sandbox.git(
        &repo,
        &["update-ref", "refs/remotes/origin/pushed", &lonely],
    );
    assert!(cli.remove_worktree(&repo, &path).is_err());

    // Once a branch here has the commit, removing loses nothing.
    sandbox.git(&repo, &["branch", "kept", &lonely]);
    cli.remove_worktree(&repo, &path).unwrap();
    assert!(!path.exists());
}

#[test]
fn remove_worktree_allows_a_detached_head_that_a_branch_contains() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.path("wt/detached");
    sandbox.git(
        &repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            path_str(&path),
            "main",
        ],
    );
    cli.remove_worktree(&repo, &path).unwrap();
    assert!(!path.exists());
}

#[test]
fn remove_worktree_deletes_ignored_files_with_the_worktree() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    sandbox.commit(&path, ".gitignore", "target/\n", "Ignore build output");
    sandbox.write(&path.join("target/debug/app"), "binary\n");
    cli.remove_worktree(&repo, &path).unwrap();
    assert!(!path.exists());
}

#[test]
fn remove_worktree_refuses_a_worktree_whose_directory_is_gone() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    fs::remove_dir_all(&path).unwrap();
    let error = cli.remove_worktree(&repo, &path).unwrap_err();
    assert!(
        matches!(
            &error,
            GitError::RemovalRefused {
                reason: RemovalRefusal::Prunable { .. },
                ..
            }
        ),
        "{error:?}"
    );
}

#[cfg(unix)]
#[cfg(unix)]
fn assert_refused(result: Result<(), GitError>, expected: &RemovalRefusal) {
    match result {
        Err(GitError::RemovalRefused { reason, .. }) => assert_eq!(&reason, expected),
        other => panic!("expected a refusal ({expected}), got {other:?}"),
    }
}

#[test]
fn delete_branch_deletes_only_the_commit_it_was_given() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    let first = sandbox.rev(&repo, "refs/heads/feat");
    let kept = |tip: &str| {
        cli.delete_branch(&repo, "feat", tip)
            .unwrap_err()
            .to_string()
    };

    assert!(kept(&first).contains("it is checked out in"));
    let work = sandbox.commit(&path, "work.rs", "fn work() {}\n", "Do the work");
    cli.remove_worktree(&repo, &path).unwrap();
    assert!(kept(&first).contains("it moved to"));
    assert!(kept("").contains("not a full commit id"));
    assert!(kept(&work[..12]).contains("not a full commit id"));
    assert_eq!(sandbox.rev(&repo, "refs/heads/feat"), work);

    cli.delete_branch(&repo, "feat", &work).unwrap();
    assert_eq!(cli.branch_tip(&repo, "feat").unwrap(), None);
    assert!(kept(&work).contains("it is gone"));
    // What the journal says brings it back.
    sandbox.git(&repo, &["branch", "feat", &work]);
    assert_eq!(cli.branch_tip(&repo, "feat").unwrap(), Some(work));
}

#[test]
fn the_repository_of_a_folder_is_known_without_git() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let linked = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    fs::create_dir_all(linked.join("src/deep")).unwrap();
    for folder in [&repo, &linked, &linked.join("src/deep")] {
        let found = main_checkout(folder);
        assert_eq!(found.as_deref(), Some(repo.as_path()), "{folder:?}");
    }
    assert_eq!(main_checkout(&sandbox.dir("elsewhere")), None);
    // One whose folder is gone, inside the repository all the same.
    assert_eq!(main_checkout(&repo.join("gone/away")), Some(repo));
}

/// Neither goes without an answer of git given at that moment.
#[cfg(unix)]
#[test]
fn a_git_that_is_silent_deletes_neither_a_branch_nor_a_worktree() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    let tip = sandbox.rev(&repo, "refs/heads/feat");
    let program = sandbox.script("bin/silent-git", "#!/bin/sh\nexec sleep 30\n");
    let silent = GitCli::with_program(program)
        .timeout(Duration::from_millis(200))
        .write_timeout(Duration::from_millis(200));
    let silent = sandbox.cli_with(silent);
    let removed = silent.remove_worktree(&repo, &path);
    assert!(
        matches!(removed, Err(GitError::TimedOut { .. })),
        "{removed:?}"
    );
    assert!(path.is_dir());

    sandbox.cli().remove_worktree(&repo, &path).unwrap();
    let deleted = silent.delete_branch(&repo, "feat", &tip);
    assert!(
        matches!(deleted, Err(GitError::TimedOut { .. })),
        "{deleted:?}"
    );
    assert_eq!(sandbox.rev(&repo, "refs/heads/feat"), tip);
}

#[test]
fn a_branch_says_when_it_was_created() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    sandbox.worktree(&repo, "wt/feat", "feat", "main");
    assert!(cli.branch_created_at(&repo, "feat").unwrap().unwrap() > 0);
    assert_eq!(cli.branch_created_at(&repo, "nothing").unwrap(), None);
    // Without a reflog, nothing says it.
    sandbox.git(
        &repo,
        &["reflog", "expire", "--expire=all", "refs/heads/feat"],
    );
    assert_eq!(cli.branch_created_at(&repo, "feat").unwrap(), None);
}
