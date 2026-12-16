//! `GitCli` under a hostile git configuration, and with paths that contain
//! spaces: what volee reads must not change.

use std::path::PathBuf;

use volee_core::delivery::Delivery;
use volee_git::{DeliveryQuery, Git, GitError, RemovalRefusal};

use crate::fixture::Sandbox;

const FEAT: DeliveryQuery<'static> = DeliveryQuery {
    branch: "feat",
    base: "main",
    unmerged_tip: None,
};

/// A worktree with a committed change, an uncommitted change and untracked
/// files, one of them in a new directory.
fn busy_worktree(sandbox: &Sandbox, root: &str) -> PathBuf {
    let repo = sandbox.repo(root);
    let worktree = sandbox.worktree(&repo, &format!("{root}-worktrees/feat"), "feat", "main");
    sandbox.commit(&worktree, "src/lib.rs", "committed line\n", "Add lib");
    sandbox.write(&worktree.join("README.md"), "# Sample\nuncommitted line\n");
    sandbox.write(&worktree.join("todo.txt"), "untracked line\n");
    sandbox.write(&worktree.join("docs/guide.md"), "untracked guide\n");
    worktree
}

/// The evidence of the same work, built in `sandbox`.
fn observe(sandbox: &Sandbox) -> Delivery {
    let worktree = busy_worktree(sandbox, "volee");
    // From a subdirectory, where `diff.relative` would narrow the count.
    let mut delivery = sandbox
        .cli()
        .delivery(&worktree.join("src"), &FEAT)
        .expect("read the delivery evidence")
        .delivery;
    // Commits differ between sandboxes, since their dates differ.
    delivery.tip = None;
    delivery.unmerged_tip = None;
    delivery
}

#[test]
fn a_hostile_configuration_changes_nothing_volee_reads() {
    let plain = observe(&Sandbox::new());
    let delivery = observe(&Sandbox::hostile());
    assert_eq!(delivery, plain);
    assert!(delivery.dirty);
    assert_eq!(delivery.commits, 1);
    assert_eq!(delivery.diff.files, 2);
}

#[test]
fn removal_sees_untracked_files_under_a_hostile_configuration() {
    let sandbox = Sandbox::hostile();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let path = sandbox.worktree(&repo, "wt/feat", "feat", "main");
    sandbox.write(&path.join("draft.md"), "unsaved work\n");
    let error = cli.remove_worktree(&repo, &path).unwrap_err();
    assert!(
        matches!(
            &error,
            GitError::RemovalRefused {
                reason: RemovalRefusal::UncommittedChanges {
                    changed: 0,
                    untracked: 1
                },
                ..
            }
        ),
        "{error:?}"
    );
    assert!(path.join("draft.md").is_file());
}

#[test]
fn paths_with_spaces_work_everywhere() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("my repos/the volee");
    let cli = sandbox.cli();
    let worktree = sandbox.worktree(&repo, "work trees/feat x", "feat", "main");

    let info = cli.repo_info(&worktree).unwrap().unwrap();
    assert_eq!(info.top_level, worktree);
    assert_eq!(info.main_checkout, repo);
    assert_eq!(info.name, "the volee");
    assert!(
        cli.worktrees(&repo)
            .unwrap()
            .iter()
            .any(|listed| listed.path == worktree)
    );

    sandbox.commit(&worktree, "a file.rs", "a\n", "Add a file");
    sandbox.write(&worktree.join("new dir/new file.txt"), "new\n");
    let report = cli.delivery(&worktree, &FEAT).unwrap();
    assert_eq!(report.delivery.commits, 1);
    assert!(report.delivery.dirty);
    std::fs::remove_dir_all(worktree.join("new dir")).unwrap();
    cli.remove_worktree(&repo, &worktree).unwrap();
    assert!(!worktree.exists());
}
