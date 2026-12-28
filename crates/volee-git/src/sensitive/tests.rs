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
    committed(dir.path(), "Cargo.toml");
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

/// Writes a file and commits it.
fn committed(dir: &Path, path: &str) {
    fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
    fs::write(dir.join(path), "").unwrap();
    git(dir, &["add", path]);
    git(dir, &["commit", "-q", "-m", path]);
}

/// Writes a file git ignores, in folders made for it.
fn dropped(dir: &Path, path: &str) {
    fs::create_dir_all(dir.join(path).parent().unwrap()).unwrap();
    fs::write(dir.join(path), "x").unwrap();
}

fn lost(dir: &Path) -> Vec<String> {
    let found = inspect(dir, None);
    assert_eq!((found.untracked_total, found.modified), (0, 0), "{found:?}");
    assert_eq!(found.unknown(), None);
    found.ignored.into_iter().map(|one| one.path).collect()
}

/// A name proves nothing: a folder filled by hand under the name of a build is
/// said, until something shows which tool makes it.
#[test]
fn a_folder_with_the_name_of_a_build_goes_unsaid_only_with_its_sign() {
    let every = [
        ("target", "Cargo.toml"),
        ("node_modules", "package.json"),
        ("dist", "package.json"),
        ("build", "pyproject.toml"),
        ("out", "next.config.mjs"),
        ("coverage", "vitest.config.ts"),
        (".cache", "gatsby-config.js"),
        (".venv", "requirements.txt"),
        ("venv", "venv/pyvenv.cfg"),
        ("target", "target/CACHEDIR.TAG"),
        ("build", "build/CMakeCache.txt"),
        ("book", "book.toml"),
    ];
    for (name, sign) in every {
        let dir = repo();
        let at = dir.path();
        fs::write(at.join(".gitignore"), format!("{name}\n")).unwrap();
        git(at, &["commit", "-qam", "ignore"]);
        committed(at, "app/main");
        dropped(at, &format!("app/{name}/notes.md"));
        assert_eq!(lost(at), [format!("app/{name}/")], "{name} by hand");
        // Beside another folder, it says nothing of this one.
        if sign.contains('/') {
            dropped(at, &format!("app/{sign}"));
        } else {
            committed(at, sign);
            assert_eq!(lost(at), [format!("app/{name}/")], "{name} elsewhere");
            committed(at, &format!("app/{sign}"));
        }
        assert_eq!(lost(at), [""; 0], "{name} with {sign}");
    }
}

#[test]
fn what_only_its_tool_writes_never_asks() {
    let dir = repo();
    let at = dir.path();
    let ignored = ".DS_Store\n*.pyc\n__pycache__/\n.pytest_cache/\n.next/\n.turbo\nempty/\n";
    fs::write(at.join(".gitignore"), ignored).unwrap();
    git(at, &["commit", "-qam", "ignore"]);
    for path in [
        ".DS_Store",
        "docs/.DS_Store",
        "a.pyc",
        "lib/__pycache__/b.cpython-313.pyc",
        ".pytest_cache/README.md",
        ".next/BUILD_ID",
        ".turbo/log",
    ] {
        dropped(at, path);
    }
    fs::create_dir_all(at.join("empty/of/files")).unwrap();
    assert_eq!(lost(at), [""; 0]);
    // A folder by the name of a file, or a file by the name of a folder.
    committed(at, "b/main");
    committed(at, "c/main");
    dropped(at, "b/.DS_Store/notes.md");
    dropped(at, "c/.turbo");
    assert_eq!(lost(at), ["b/.DS_Store/", "c/.turbo"]);
}

/// git gives a folder whole, then what is in it, when the pattern is about its
/// content or when the tool wrote a `.gitignore` in it.
#[test]
fn a_folder_is_said_once_and_what_is_in_a_build_is_not() {
    let dir = repo();
    let at = dir.path();
    fs::write(at.join(".gitignore"), "/target/*\n/lab/*\n*.pyc\n.env\n").unwrap();
    git(at, &["commit", "-qam", "ignore"]);
    committed(at, "Cargo.toml");
    for path in ["target/debug/x", "target/kept-by-hand", "lab/a", "lab/b/c"] {
        dropped(at, path);
    }
    dropped(at, ".venv/pyvenv.cfg");
    fs::write(at.join(".venv/.gitignore"), "*\n").unwrap();
    assert_eq!(lost(at), ["lab/"]);
    // A folder that holds nothing else is said by what a build did not make.
    dropped(at, "tools/a.pyc");
    dropped(at, "tools/.env");
    assert_eq!(lost(at), ["lab/", "tools/.env"]);
    fs::remove_dir_all(at.join("tools")).unwrap();
    // One git tracks a file of is no build: what it ignores there is said.
    git(at, &["add", "-f", "target/kept-by-hand"]);
    git(at, &["commit", "-qm", "kept"]);
    assert_eq!(lost(at), ["lab/", "target/debug/"]);
}

#[test]
fn a_link_is_never_followed_and_one_named_as_a_build_loses_nothing() {
    use std::os::unix::fs::symlink;
    let dir = repo();
    let at = dir.path();
    fs::write(at.join(".gitignore"), "node_modules\nout\ndata\n").unwrap();
    git(at, &["commit", "-qam", "ignore"]);
    let elsewhere = tempfile::tempdir().unwrap();
    fs::write(elsewhere.path().join("big"), vec![0u8; 90_000]).unwrap();
    for name in ["node_modules", "out", "data"] {
        symlink(elsewhere.path(), at.join(name)).unwrap();
    }
    let found = inspect(at, None);
    let [data] = &found.ignored[..] else {
        panic!("{found:?}");
    };
    assert_eq!((data.path.as_str(), data.files), ("data", 1));
    assert!(data.bytes < 9_000, "{data:?}");
}

/// What cannot be read is unknown, never empty. git does not even list a folder
/// it cannot open, and `git worktree remove` stops halfway on one.
#[test]
fn a_folder_that_cannot_be_read_is_unknown() {
    use std::os::unix::fs::PermissionsExt as _;
    let open = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    };
    for shut in ["lab", "lab/runs", "target", "notes"] {
        let dir = repo();
        let at = dir.path();
        committed(at, "Cargo.toml");
        dropped(at, &format!("{shut}/file"));
        open(&at.join(shut), 0o000);
        let found = inspect(at, None);
        let words = found.lost_words();
        open(&at.join(shut), 0o755);
        assert_eq!(
            words.as_deref(),
            Some(
                format!("volee could not read {shut}/ in it, so what it holds is not known")
                    .as_str()
            )
        );
        assert_eq!(words, found.unknown());
        assert_eq!(found.ignored, [], "{shut}");
    }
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
