use std::path::Path;
use std::process::Command;

use super::*;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    fs::write(
        dir.path().join(".gitignore"),
        "target/\nlab/\n.env\n*.pyc\n",
    )
    .unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "root"]);
    dir
}

#[test]
fn a_clean_worktree_holds_nothing_sensitive() {
    let dir = repo();
    assert_eq!(inspect(dir.path(), Some("main")), Sensitive::default());
}

#[test]
fn build_outputs_are_not_sensitive_but_an_ignored_lab_is() {
    let dir = repo();
    fs::create_dir_all(dir.path().join("target/debug")).unwrap();
    fs::write(dir.path().join("target/debug/big"), vec![0u8; 5000]).unwrap();
    fs::create_dir_all(dir.path().join("lab/runs")).unwrap();
    fs::write(dir.path().join("lab/runs/a.bin"), vec![0u8; 3000]).unwrap();
    fs::write(dir.path().join("lab/notes.md"), "ideas").unwrap();
    fs::write(dir.path().join(".env"), "KEY=1").unwrap();
    let found = inspect(dir.path(), Some("main"));
    let paths: Vec<_> = found.ignored.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, [".env", "lab/"]);
    let lab = &found.ignored[1];
    assert_eq!((lab.files, lab.bytes, lab.capped), (2, 3005, false));
    assert_eq!(
        found.ignored_words(),
        ".env (1 file, 5 B), lab/ (2 files, 3.0 KB)"
    );
}

#[test]
fn the_pages_mdbook_builds_are_not_sensitive_but_another_book_is() {
    let dir = repo();
    let at = |path: &str| dir.path().join(path);
    fs::write(at(".gitignore"), "book/\nsite/\n").unwrap();
    for folder in ["docs/book", "novel/book", "guide/book", "guide/site"] {
        fs::create_dir_all(at(folder)).unwrap();
        fs::write(at(folder).join("index.html"), "x").unwrap();
    }
    fs::write(at("docs/book.toml"), "[book]\ntitle = \"volee\"\n").unwrap();
    fs::write(at("novel/notes.md"), "x").unwrap();
    let elsewhere = "[build]\nbuild-dir = \"site\" # not book\n";
    fs::write(at("guide/book.toml"), elsewhere).unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-q", "-m", "books"]);
    let found = inspect(dir.path(), None);
    let paths: Vec<_> = found.ignored.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, ["guide/book/", "novel/book/"]);
}

#[test]
fn commits_the_remote_base_has_are_not_counted_when_the_local_one_is_behind() {
    let dir = repo();
    git(dir.path(), &["switch", "-q", "-c", "work"]);
    for name in ["a", "b"] {
        fs::write(dir.path().join(name), "x").unwrap();
        git(dir.path(), &["add", name]);
        git(dir.path(), &["commit", "-q", "-m", name]);
    }
    assert_eq!(inspect(dir.path(), Some("main")).ahead, 2);
    git(
        dir.path(),
        &["update-ref", "refs/remotes/origin/main", "HEAD~1"],
    );
    assert_eq!(inspect(dir.path(), Some("main")).ahead, 1);
}

#[test]
fn what_is_not_committed_is_counted_and_its_first_files_named() {
    let dir = repo();
    fs::write(dir.path().join(".gitignore"), "target/\nlab/\n.env\nmore\n").unwrap();
    for name in ["a.txt", "b.txt", "c.txt", "d.txt"] {
        fs::write(dir.path().join(name), "x").unwrap();
    }
    let found = inspect(dir.path(), Some("main"));
    assert_eq!(found.modified, 1, ".gitignore changed");
    assert_eq!(found.untracked_total, 4);
    assert_eq!(found.untracked, ["a.txt", "b.txt", "c.txt"]);
    assert_eq!(
        found.changes_words(),
        "1 modified, 4 untracked (a.txt, b.txt, c.txt, and 1 more)"
    );
}

#[test]
fn commits_the_base_does_not_have_are_counted() {
    let dir = repo();
    git(dir.path(), &["switch", "-q", "-c", "work"]);
    fs::write(dir.path().join("a.txt"), "x").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-q", "-m", "one"]);
    assert_eq!(inspect(dir.path(), Some("main")).ahead, 1);
}

#[test]
fn sizes_read_like_a_person_would() {
    assert_eq!(human(512), "512 B");
    assert_eq!(human(19_000_000_000), "19.0 GB");
}
