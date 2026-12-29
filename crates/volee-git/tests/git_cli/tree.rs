//! The tree of the files of a worktree, and of a commit (ADR 0079, 5.4).
#![allow(clippy::unwrap_used)] // Tests: a panic is the failure.

use std::fs;
use std::time::Duration;

use crate::fixture::Sandbox;

const LIMIT: Duration = Duration::from_secs(20);

#[test]
fn the_tree_of_clean_files_is_the_tree_of_their_commit() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("alpha");
    let git = sandbox.cli();
    let scratch = sandbox.path("scratch/index");
    fs::create_dir_all(scratch.parent().unwrap()).unwrap();
    let files = git.files_tree(&repo, &scratch, LIMIT).unwrap().unwrap();
    assert_eq!(files.root, repo);
    assert_eq!(Some(files.tree), git.tree_of(&repo, "HEAD").unwrap());
    assert_eq!(git.tree_of(&repo, "no-such-branch").unwrap(), None);
    assert!(!scratch.exists());
}

#[test]
fn uncommitted_and_new_files_are_in_it_and_nothing_of_the_agent_moves() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("alpha");
    let git = sandbox.cli();
    let scratch = sandbox.path("index");
    let tree = |sandbox: &Sandbox| {
        let _ = sandbox;
        git.files_tree(&repo, &scratch, LIMIT)
            .unwrap()
            .unwrap()
            .tree
    };
    let clean = tree(&sandbox);
    sandbox.write(&repo.join(".gitignore"), "target/\n");
    sandbox.git(&repo, &["add", ".gitignore"]);
    sandbox.commit(&repo, "a.rs", "a\n", "a");
    let committed = tree(&sandbox);
    assert_ne!(clean, committed);
    // A change, a staged file, a new file and an ignored one.
    sandbox.write(&repo.join("a.rs"), "b\n");
    sandbox.write(&repo.join("staged.rs"), "s\n");
    sandbox.git(&repo, &["add", "staged.rs"]);
    sandbox.write(&repo.join("new.rs"), "n\n");
    sandbox.write(&repo.join("target/out"), "built\n");
    let status = sandbox.git(&repo, &["status", "--porcelain"]);
    let index = fs::read(repo.join(".git/index")).unwrap();
    let dirty = tree(&sandbox);
    assert_ne!(dirty, committed);
    // The same from a folder below, and twice.
    let below = git.files_tree(&repo.join("target"), &scratch, LIMIT);
    assert_eq!(below.unwrap().unwrap().tree, dirty);
    // Nothing of the agent's moved: its index, and what git says of its files.
    assert_eq!(fs::read(repo.join(".git/index")).unwrap(), index);
    assert_eq!(sandbox.git(&repo, &["status", "--porcelain"]), status);
    // An ignored file changes nothing; committing all of it gives that tree.
    sandbox.write(&repo.join("target/out"), "built again\n");
    assert_eq!(tree(&sandbox), dirty);
    sandbox.git(&repo, &["add", "--all"]);
    sandbox.git(&repo, &["commit", "--quiet", "--message", "all"]);
    assert_eq!(git.tree_of(&repo, "HEAD").unwrap(), Some(dirty.clone()));
    assert_eq!(tree(&sandbox), dirty);
    // Three files differ from the commit before: a.rs, staged.rs, new.rs.
    assert_eq!(
        git.files_that_differ(&repo, &committed, &dirty).unwrap(),
        Some(3)
    );
    assert_eq!(
        git.files_that_differ(&repo, &dirty, &dirty).unwrap(),
        Some(0)
    );
    let gone = "0123456789012345678901234567890123456789";
    assert_eq!(git.files_that_differ(&repo, gone, &dirty).unwrap(), None);
    assert_eq!(
        git.files_that_differ(&repo, "--help", &dirty).unwrap(),
        None
    );
}

#[test]
fn a_linked_worktree_has_its_own_tree() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("alpha");
    let other = sandbox.worktree(&repo, "wt/two", "two", "main");
    let git = sandbox.cli();
    let scratch = sandbox.path("index");
    sandbox.write(&other.join("only-here.rs"), "x\n");
    let main = git.files_tree(&repo, &scratch, LIMIT).unwrap().unwrap();
    let linked = git.files_tree(&other, &scratch, LIMIT).unwrap().unwrap();
    assert_eq!(linked.root, other);
    assert_ne!(main.tree, linked.tree);
    assert_eq!(Some(main.tree), git.tree_of(&other, "main").unwrap());
}

#[test]
fn outside_a_worktree_and_in_the_middle_of_a_merge_there_is_none() {
    let sandbox = Sandbox::new();
    let git = sandbox.cli();
    let scratch = sandbox.path("index");
    let nowhere = sandbox.dir("plain");
    assert_eq!(git.files_tree(&nowhere, &scratch, LIMIT).unwrap(), None);
    let repo = sandbox.repo("alpha");
    sandbox.git(&repo, &["checkout", "--quiet", "-b", "side"]);
    sandbox.commit(&repo, "README.md", "side\n", "side");
    sandbox.git(&repo, &["checkout", "--quiet", "main"]);
    sandbox.commit(&repo, "README.md", "main\n", "main");
    assert!(!sandbox.try_git(&repo, &["merge", "side"]).status.success());
    assert_eq!(git.files_tree(&repo, &scratch, LIMIT).unwrap(), None);
    sandbox.git(&repo, &["merge", "--abort"]);
    assert!(git.files_tree(&repo, &scratch, LIMIT).unwrap().is_some());
}
