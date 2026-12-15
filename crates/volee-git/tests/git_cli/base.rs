//! `Git::base_of`: the one rule for the base of a branch (ADR 0046).

use volee_git::{BaseGuess, BaseSource, Git};

use crate::fixture::{Sandbox, path_str};

#[allow(clippy::unnecessary_wraps)] // Compared with `base_of`, which returns an option.
fn guess(branch: &str, source: BaseSource) -> Option<BaseGuess> {
    Some(BaseGuess {
        branch: branch.to_owned(),
        source,
    })
}

fn base_of(
    sandbox: &Sandbox,
    repo: &std::path::Path,
    branch: &str,
) -> Result<Option<BaseGuess>, volee_git::GitError> {
    sandbox.cli().base_of(repo, Some(branch), None)
}

/// A repository with `main`, and `develop` two commits ahead of it.
fn with_develop(sandbox: &Sandbox) -> std::path::PathBuf {
    let repo = sandbox.repo("volee");
    sandbox.git(&repo, &["branch", "develop"]);
    sandbox.git(&repo, &["switch", "--quiet", "develop"]);
    sandbox.commit(&repo, "one.rs", "one\n", "Add one");
    sandbox.commit(&repo, "two.rs", "two\n", "Add two");
    sandbox.git(&repo, &["switch", "--quiet", "main"]);
    repo
}

#[test]
fn a_branch_made_with_a_start_point_says_so_in_its_reflog() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    let tree = sandbox.path("wt/feat");
    sandbox.git(
        &repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "feat",
            path_str(&tree),
            "develop",
        ],
    );
    sandbox.commit(&tree, "feat.rs", "feat\n", "Add feat");
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("develop", BaseSource::Reflog),
        "not main, which is the default branch"
    );
}

#[test]
fn the_branch_a_branch_tracks_comes_before_anything_else() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    // Created from main, then made to track develop.
    sandbox.git(&repo, &["branch", "feat", "main"]);
    sandbox.git(&repo, &["branch", "--set-upstream-to=develop", "feat"]);
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("develop", BaseSource::Upstream)
    );
}

#[test]
fn a_branch_that_tracks_its_own_copy_on_the_remote_says_nothing() {
    let sandbox = Sandbox::new();
    let (clone, _origin) = sandbox.cloned("volee");
    sandbox.git(&clone, &["switch", "--quiet", "-c", "feat"]);
    sandbox.commit(&clone, "feat.rs", "feat\n", "Add feat");
    sandbox.git(
        &clone,
        &["push", "--quiet", "--set-upstream", "origin", "feat"],
    );
    let found = base_of(&sandbox, &clone, "feat").unwrap().unwrap();
    assert_eq!(found.branch, "main");
    assert_ne!(found.source, BaseSource::Upstream);
}

#[test]
fn when_nothing_says_the_nearest_branch_is_guessed() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    // Made from HEAD while develop was checked out: the reflog only says
    // "HEAD".
    sandbox.git(&repo, &["switch", "--quiet", "develop"]);
    sandbox.git(&repo, &["switch", "--quiet", "-c", "feat"]);
    sandbox.commit(&repo, "feat.rs", "feat\n", "Add feat");
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("develop", BaseSource::Guess)
    );
}

#[test]
fn a_tie_between_guessed_branches_goes_to_the_default_branch() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    sandbox.git(&repo, &["branch", "other"]);
    sandbox.git(&repo, &["switch", "--quiet", "-c", "feat"]);
    sandbox.commit(&repo, "feat.rs", "feat\n", "Add feat");
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("main", BaseSource::Guess),
        "main and other are equally near"
    );
}

#[test]
fn the_default_branch_has_no_base() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    assert_eq!(
        base_of(&sandbox, &repo, "main").unwrap(),
        None,
        "main is what the others are made from, even with develop ahead of it"
    );
}

#[test]
fn a_branch_that_contains_the_branch_is_never_its_base() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    // `develop` is one commit past the first commit, `main` three.
    sandbox.git(&repo, &["branch", "develop"]);
    sandbox.git(&repo, &["switch", "--quiet", "develop"]);
    sandbox.commit(&repo, "one.rs", "one\n", "Add one");
    sandbox.git(&repo, &["switch", "--quiet", "main"]);
    for name in ["a", "b", "c"] {
        sandbox.commit(&repo, &format!("{name}.rs"), "x\n", &format!("Add {name}"));
    }
    // `topic` sits on the first commit: both branches are ahead of it, and
    // the reflog names no branch.
    sandbox.git(&repo, &["branch", "topic", "main~3"]);
    assert_eq!(
        base_of(&sandbox, &repo, "topic").unwrap(),
        guess("main", BaseSource::MainCheckout),
        "develop is ahead of topic: it is not what topic was made from"
    );
}

#[test]
fn a_merged_branch_keeps_the_default_branch_as_its_base_beside_a_sibling() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    // Two agents' branches made from the same commit; one has its commit
    // merged into `main`.
    sandbox.git(&repo, &["branch", "sibling", "HEAD"]);
    sandbox.git(&repo, &["switch", "--quiet", "-c", "feat"]);
    sandbox.commit(&repo, "feat.rs", "feat\n", "Add feat");
    sandbox.git(&repo, &["switch", "--quiet", "main"]);
    sandbox.git(&repo, &["merge", "--quiet", "--no-ff", "--no-edit", "feat"]);
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("main", BaseSource::MainCheckout)
    );
    assert_eq!(
        base_of(&sandbox, &repo, "sibling").unwrap(),
        guess("main", BaseSource::MainCheckout)
    );
}

#[test]
fn a_branch_that_does_not_exist_is_a_guess_of_the_default() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    assert_eq!(
        base_of(&sandbox, &repo, "nowhere").unwrap(),
        guess("main", BaseSource::Guess)
    );
}

/// A worktree on a new branch forked from the commit `main` is at, as
/// `claude -w` does it (the reflog names a commit, not a branch), with one
/// commit of its own.
fn worker(sandbox: &Sandbox, repo: &std::path::Path, branch: &str) {
    let tree = sandbox.path(&format!("wt/{branch}"));
    let commit = sandbox.git(repo, &["rev-parse", "HEAD"]);
    sandbox.git(
        repo,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            path_str(&tree),
            commit.trim(),
        ],
    );
    sandbox.commit(
        &tree,
        &format!("{branch}.md"),
        "x\n",
        &format!("Add {branch}"),
    );
}

/// Three branches from the same `main`, one of them old and unrelated, and
/// one sibling of the other two already merged.
fn after_a_sibling_was_merged(sandbox: &Sandbox) -> std::path::PathBuf {
    let repo = sandbox.repo("volee");
    for branch in ["old", "beta-notes", "todo"] {
        worker(sandbox, &repo, branch);
    }
    sandbox.git(&repo, &["merge", "--quiet", "--no-ff", "--no-edit", "todo"]);
    repo
}

#[test]
fn a_sibling_merged_into_main_does_not_hand_the_base_to_an_old_branch() {
    let sandbox = Sandbox::new();
    let repo = after_a_sibling_was_merged(&sandbox);
    for branch in ["beta-notes", "old", "todo"] {
        assert_eq!(
            base_of(&sandbox, &repo, branch).unwrap(),
            guess("main", BaseSource::MainCheckout),
            "{branch}"
        );
    }
}

#[test]
fn even_a_guess_keeps_main_after_a_sibling_was_merged() {
    let sandbox = Sandbox::new();
    let repo = after_a_sibling_was_merged(&sandbox);
    sandbox.git(&repo, &["switch", "--quiet", "--detach"]);
    assert_eq!(
        base_of(&sandbox, &repo, "beta-notes").unwrap(),
        guess("main", BaseSource::Guess)
    );
}

#[test]
fn a_branch_merged_into_another_is_never_guessed() {
    let sandbox = Sandbox::new();
    // No default branch to prefer: `trunk` is not one of the usual names.
    let repo = sandbox.repo("volee");
    sandbox.git(&repo, &["branch", "--move", "trunk"]);
    for branch in ["feat", "sibling"] {
        worker(&sandbox, &repo, branch);
    }
    sandbox.git(
        &repo,
        &["merge", "--quiet", "--no-ff", "--no-edit", "sibling"],
    );
    sandbox.git(&repo, &["switch", "--quiet", "--detach"]);
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("trunk", BaseSource::Guess),
        "sibling is nearer, but it is part of trunk"
    );
}

#[test]
fn the_configured_base_wins_over_everything() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    worker(&sandbox, &repo, "feat");
    let cli = sandbox.cli();
    assert_eq!(
        cli.base_of(&repo, Some("feat"), Some("develop")).unwrap(),
        guess("develop", BaseSource::Config)
    );
    assert_eq!(
        cli.base_of(&repo, None, Some("develop")).unwrap(),
        guess("develop", BaseSource::Config),
        "a detached HEAD goes there too"
    );
    assert_eq!(
        cli.base_of(&repo, Some("develop"), Some("develop"))
            .unwrap(),
        None,
        "the configured base has no base"
    );
}

#[test]
fn the_main_checkout_says_where_a_worker_was_forked_from() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    sandbox.git(&repo, &["switch", "--quiet", "develop"]);
    worker(&sandbox, &repo, "feat");
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("develop", BaseSource::MainCheckout)
    );
    // `main` does not hold the commit `feat` was forked at: it says nothing.
    sandbox.git(&repo, &["switch", "--quiet", "main"]);
    assert_eq!(
        base_of(&sandbox, &repo, "feat").unwrap(),
        guess("develop", BaseSource::Guess)
    );
}

#[test]
fn the_default_branch_of_the_remote_comes_before_a_guess() {
    let sandbox = Sandbox::new();
    let (clone, _origin) = sandbox.cloned("volee");
    worker(&sandbox, &clone, "feat");
    sandbox.git(&clone, &["switch", "--quiet", "--detach"]);
    assert_eq!(
        base_of(&sandbox, &clone, "feat").unwrap(),
        guess("main", BaseSource::RemoteDefault)
    );
}

#[test]
fn a_fingerprint_changes_with_the_commit_the_branch_and_uncommitted_changes() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    let cli = sandbox.cli();
    let clean = cli.fingerprint(&repo).unwrap().unwrap();
    assert_eq!(clean.branch.as_deref(), Some("main"));
    assert!(!clean.dirty);
    assert_eq!(cli.fingerprint(&repo).unwrap().unwrap(), clean, "stable");

    sandbox.write(&repo.join("notes.txt"), "not added\n");
    let dirty = cli.fingerprint(&repo).unwrap().unwrap();
    assert!(dirty.dirty, "an untracked file counts");
    assert_eq!((&dirty.branch, &dirty.head), (&clean.branch, &clean.head));

    sandbox.git(&repo, &["add", "notes.txt"]);
    sandbox.commit(&repo, "next.rs", "next\n", "Add next");
    let moved = cli.fingerprint(&repo).unwrap().unwrap();
    assert_ne!(moved.head, clean.head);

    sandbox.git(&repo, &["switch", "--quiet", "-c", "feat"]);
    assert_eq!(
        cli.fingerprint(&repo).unwrap().unwrap().branch.as_deref(),
        Some("feat")
    );
}

#[test]
fn a_directory_outside_any_repository_has_no_fingerprint() {
    let sandbox = Sandbox::new();
    let nowhere = sandbox.dir("not-a-repository");
    assert_eq!(sandbox.cli().fingerprint(&nowhere).unwrap(), None);
}
