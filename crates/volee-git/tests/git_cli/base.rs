//! `Git::base_of`: the branch another branch was really created from.

use volee_git::{BaseGuess, BaseSource, Git};

use crate::fixture::{Sandbox, path_str};

#[allow(clippy::unnecessary_wraps)] // Compared with `base_of`, which returns an option.
fn guess(branch: &str, source: BaseSource) -> Option<BaseGuess> {
    Some(BaseGuess {
        branch: branch.to_owned(),
        source,
    })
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
        sandbox.cli().base_of(&repo, "feat").unwrap(),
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
        sandbox.cli().base_of(&repo, "feat").unwrap(),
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
    let found = sandbox.cli().base_of(&clone, "feat").unwrap().unwrap();
    assert_eq!(found.branch, "main");
    assert_ne!(found.source, BaseSource::Upstream);
}

#[test]
fn without_a_usable_reflog_the_nearest_branch_wins_over_the_default() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    // Made from HEAD while develop was checked out: the reflog only says
    // "HEAD".
    sandbox.git(&repo, &["switch", "--quiet", "develop"]);
    sandbox.git(&repo, &["switch", "--quiet", "-c", "feat"]);
    sandbox.commit(&repo, "feat.rs", "feat\n", "Add feat");
    assert_eq!(
        sandbox.cli().base_of(&repo, "feat").unwrap(),
        guess("develop", BaseSource::Nearest)
    );
}

#[test]
fn a_tie_between_branches_goes_to_the_default_branch() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    sandbox.git(&repo, &["branch", "other"]);
    sandbox.git(&repo, &["switch", "--quiet", "-c", "feat"]);
    sandbox.commit(&repo, "feat.rs", "feat\n", "Add feat");
    assert_eq!(
        sandbox.cli().base_of(&repo, "feat").unwrap(),
        guess("main", BaseSource::Nearest),
        "main and other are equally near"
    );
}

#[test]
fn the_default_branch_has_no_base() {
    let sandbox = Sandbox::new();
    let repo = with_develop(&sandbox);
    assert_eq!(
        sandbox.cli().base_of(&repo, "main").unwrap(),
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
        sandbox.cli().base_of(&repo, "topic").unwrap(),
        guess("main", BaseSource::Default),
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
        sandbox.cli().base_of(&repo, "feat").unwrap(),
        guess("main", BaseSource::Default)
    );
    assert_eq!(
        sandbox.cli().base_of(&repo, "sibling").unwrap(),
        guess("main", BaseSource::Default)
    );
}

#[test]
fn a_branch_that_does_not_exist_falls_back_to_the_default() {
    let sandbox = Sandbox::new();
    let repo = sandbox.repo("volee");
    assert_eq!(
        sandbox.cli().base_of(&repo, "nowhere").unwrap(),
        guess("main", BaseSource::Default)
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
