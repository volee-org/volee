use std::fs;
use std::process::Command;

use super::*;

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "{done:?}");
}

struct World {
    _dir: tempfile::TempDir,
    repo: PathBuf,
    tree: PathBuf,
    other: PathBuf,
}

/// A Rust and npm project with two worktrees, each with its builds.
fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().canonicalize().unwrap().join("app");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    fs::write(
        repo.join(".gitignore"),
        "target\nnode_modules\n.env\nnotes\n",
    )
    .unwrap();
    fs::write(repo.join("Cargo.toml"), "").unwrap();
    fs::write(repo.join("package.json"), "{}").unwrap();
    fs::write(repo.join("package-lock.json"), "{}").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "first"]);
    let trees = repo.join(".claude/worktrees");
    for name in ["one", "two"] {
        let tree = trees.join(name);
        git(
            &repo,
            &["worktree", "add", "-q", "-b", name, tree.to_str().unwrap()],
        );
        for folder in ["target", "node_modules", "notes"] {
            fs::create_dir(tree.join(folder)).unwrap();
            fs::write(tree.join(folder).join("f"), vec![1; 300_000]).unwrap();
        }
    }
    let (tree, other) = (trees.join("one"), trees.join("two"));
    World {
        _dir: dir,
        repo,
        tree,
        other,
    }
}

impl World {
    fn facts(&self, live: &[(&Path, &str)]) -> Facts {
        Facts {
            repos: std::iter::once((self.repo.clone(), None)).collect(),
            live: live
                .iter()
                .map(|(dir, name)| ((*dir).to_owned(), (*name).to_owned(), None))
                .collect(),
            merged: BTreeSet::new(),
            made: Vec::new(),
            missions: Vec::new(),
            bases: crate::trees::Bases::default(),
        }
    }

    fn clean(&self, facts: &Facts, path: &Path, folders: &[&str]) -> Cleaned {
        let params = CleanParams {
            repo: self.repo.clone(),
            path: path.to_owned(),
            folders: folders.iter().map(|&folder| folder.to_owned()).collect(),
        };
        remove(&GitCli::new(), facts, &params, || Ok(Vec::new()))
    }

    fn places(&self) -> Vec<PathBuf> {
        vec![self.repo.clone(), self.tree.clone(), self.other.clone()]
    }
}

#[test]
fn a_worktree_weighs_its_files_and_says_what_can_go() {
    let world = world();
    let (git, places) = (GitCli::new(), world.places());
    let row = |path: &Path, main: bool| WorktreeRow {
        path: path.to_owned(),
        main,
        ..WorktreeRow::default()
    };
    let used = used(&places).unwrap();
    let tree = weigh_one(&git, &row(&world.tree, false), &places, Some(&used));
    let folders: Vec<&str> = tree.builds.iter().map(|b| b.folder.as_str()).collect();
    // `notes` is ignored too, and no tool makes it again.
    assert_eq!(folders, ["node_modules", "target"]);
    assert!(tree.bytes >= 900_000 && !tree.capped, "{tree:?}");
    assert!(tree.builds.iter().all(|build| build.bytes >= 300_000));
    // The main checkout without the worktrees that are inside it, and nothing
    // of it can go.
    let main = weigh_one(&git, &row(&world.repo, true), &places, Some(&used));
    assert!(main.bytes < 300_000 && main.builds.is_empty(), "{main:?}");
}

#[test]
fn packages_that_share_their_files_are_not_offered() {
    let world = world();
    fs::write(world.tree.join("bun.lock"), "").unwrap();
    let offered = offered(&GitCli::new(), &world.tree, &world.places(), &[]).unwrap();
    assert_eq!(offered, ["target"]);
}

#[test]
fn only_what_was_asked_goes_and_the_rest_stays() {
    let world = world();
    let done = world.clean(&world.facts(&[]), &world.tree, &["target"]);
    assert!(done.acted.ok, "{:?}", done.acted);
    assert!(done.acted.message.starts_with("Removed target of one."));
    assert!(!done.packages);
    assert!(!world.tree.join("target").exists());
    assert!(world.tree.join("node_modules/f").exists());
    assert!(world.other.join("target/f").exists());
    let done = world.clean(&world.facts(&[]), &world.tree, &["node_modules", "notes"]);
    assert!(!done.acted.ok && done.packages, "{:?}", done.acted);
    assert!(
        done.acted
            .message
            .contains("Kept notes: it is not a folder")
    );
    assert!(world.tree.join("notes/f").exists());
}

#[test]
fn nothing_goes_where_someone_works_nor_from_a_main_checkout() {
    let world = world();
    fs::create_dir(world.repo.join("target")).unwrap();
    let kept = |facts: &Facts, path: &Path, folder: &str| {
        let done = world.clean(facts, path, &[folder]);
        assert!(
            !done.acted.ok && done.removed.is_empty(),
            "{:?}",
            done.acted
        );
        done.acted.message
    };
    let inside = world.tree.join("src");
    let busy = world.facts(&[(&inside, "billing")]);
    assert_eq!(kept(&busy, &world.tree, "target"), "Kept: billing is in it");
    let free = world.facts(&[]);
    assert!(kept(&free, &world.repo, "target").contains("main checkout"));
    assert!(kept(&free, &world.tree, "../two/target").contains("Kept ../two"));
    assert!(kept(&free, Path::new("/tmp"), "target").contains("not a worktree"));
    let params = CleanParams {
        repo: world.repo.clone(),
        path: world.tree.clone(),
        folders: vec!["target".to_owned()],
    };
    let unread = remove(&GitCli::new(), &free, &params, || {
        Err("no answer".to_owned())
    });
    assert!(
        unread.acted.message.contains("could not read"),
        "{:?}",
        unread.acted
    );
    for folder in [&world.repo, &world.tree, &world.other] {
        assert!(folder.join("target").is_dir());
    }
}

#[cfg(unix)]
#[test]
fn a_build_another_worktree_uses_stays_wherever_its_link_is() {
    let world = world();
    fs::create_dir_all(world.other.join("apps/deep")).unwrap();
    let link = world.other.join("apps/deep/shared");
    std::os::unix::fs::symlink(world.tree.join("target"), link).unwrap();
    let done = world.clean(&world.facts(&[]), &world.tree, &["target"]);
    assert!(!done.acted.ok, "{:?}", done.acted);
    assert!(world.tree.join("target/f").exists());
    // Named by the cargo configuration of a folder above.
    let above = world.repo.parent().unwrap().join(".cargo");
    fs::create_dir(&above).unwrap();
    fs::write(
        above.join("config.toml"),
        "[build]\ntarget-dir = \"app/.claude/worktrees/two/target\"\n",
    )
    .unwrap();
    let done = world.clean(&world.facts(&[]), &world.other, &["target"]);
    assert!(!done.acted.ok, "{:?}", done.acted);
    assert!(world.other.join("target/f").exists());
}

#[test]
fn a_worktree_inside_a_build_keeps_it() {
    let world = world();
    let nested = world.tree.join("target/trial");
    git(
        &world.repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "trial",
            nested.to_str().unwrap(),
        ],
    );
    let done = world.clean(&world.facts(&[]), &world.tree, &["target"]);
    assert!(!done.acted.ok, "{:?}", done.acted);
    assert!(nested.is_dir());
}

#[test]
fn what_an_installed_link_points_at_is_used() {
    let world = world();
    let bin = world.repo.parent().unwrap().join("bin");
    fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(world.tree.join("target/f"), bin.join("app")).unwrap();
    let used = linked_files(&BTreeSet::from([bin, "/not/there".into()]));
    let git = GitCli::new();
    let offered = |path: &Path| offered(&git, path, &world.places(), &used).unwrap();
    assert!(!offered(&world.tree).contains(&"target".to_owned()));
    assert!(offered(&world.other).contains(&"target".to_owned()));
}
