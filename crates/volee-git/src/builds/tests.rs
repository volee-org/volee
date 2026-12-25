use std::os::unix::fs::symlink;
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

fn repository() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    let ignored = "target\nnode_modules\ndist\ndata\n.next\nbuild\n";
    fs::write(dir.path().join(".gitignore"), ignored).unwrap();
    fs::write(dir.path().join("Cargo.toml"), "").unwrap();
    fs::write(dir.path().join("package.json"), "{}").unwrap();
    git(dir.path(), &["add", "."]);
    git(dir.path(), &["commit", "-qm", "x"]);
    dir
}

fn folder(dir: &Path, path: &str) {
    fs::create_dir_all(dir.join(path)).unwrap();
    fs::write(dir.join(path).join("file"), "x").unwrap();
}

#[test]
fn only_known_ignored_folders_beside_what_makes_them_are_listed() {
    let dir = repository();
    let at = dir.path();
    for path in [
        "target",
        "node_modules",
        ".next",
        "data",
        "docs/dist",
        "apps/web/node_modules",
    ] {
        folder(at, path);
    }
    fs::write(at.join("apps/web/package.json"), "{}").unwrap();
    assert_eq!(
        GitCli::new().builds(at, &[]).unwrap(),
        [".next", "apps/web/node_modules", "node_modules", "target"]
    );
}

#[test]
fn a_folder_with_a_tracked_file_stays() {
    let dir = repository();
    folder(dir.path(), "dist");
    git(dir.path(), &["add", "-f", "dist/file"]);
    assert!(GitCli::new().remove_build(dir.path(), "dist", &[]).is_err());
    assert!(dir.path().join("dist/file").exists());
}

#[test]
fn what_someone_uses_from_elsewhere_is_never_listed() {
    let dir = repository();
    let other = tempfile::tempdir().unwrap();
    folder(dir.path(), "target");
    let git = GitCli::new();
    let used = |places: &[PathBuf], named: &[PathBuf]| {
        git.builds(dir.path(), &used_from_elsewhere(places, named))
            .unwrap()
    };
    let place = [other.path().to_owned()];
    assert_eq!(used(&place, &[]), ["target"]);
    // Named by a variable.
    assert_eq!(used(&[], &[dir.path().join("target")]), [""; 0]);
    // By a cargo configuration.
    fs::create_dir(other.path().join(".cargo")).unwrap();
    let config = format!(
        "[build]\ntarget-dir = \"{}/target\" # shared\n",
        dir.path().display()
    );
    fs::write(other.path().join(".cargo/config.toml"), config).unwrap();
    assert_eq!(used(&place, &[]), [""; 0]);
    fs::remove_file(other.path().join(".cargo/config.toml")).unwrap();
    // By a link.
    symlink(dir.path().join("target"), other.path().join("target")).unwrap();
    assert_eq!(used(&place, &[]), [""; 0]);
    assert!(
        git.remove_build(dir.path(), "target", &used_from_elsewhere(&place, &[]))
            .is_err()
    );
}

#[test]
fn a_link_is_neither_listed_nor_followed() {
    let dir = repository();
    let outside = tempfile::tempdir().unwrap();
    folder(outside.path(), "kept");
    symlink(outside.path().join("kept"), dir.path().join("target")).unwrap();
    folder(dir.path(), "node_modules");
    symlink(
        outside.path().join("kept"),
        dir.path().join("node_modules/link"),
    )
    .unwrap();
    let git = GitCli::new();
    assert_eq!(git.builds(dir.path(), &[]).unwrap(), ["node_modules"]);
    assert!(git.remove_build(dir.path(), "target", &[]).is_err());
    assert!(git.remove_build(dir.path(), "../kept", &[]).is_err());
    git.remove_build(dir.path(), "node_modules", &[]).unwrap();
    assert!(!dir.path().join("node_modules").exists());
    assert!(outside.path().join("kept/file").exists());
}

#[test]
fn a_build_that_holds_a_repository_stays() {
    let dir = repository();
    let at = dir.path();
    folder(at, "target/deep/er");
    git(&at.join("target/deep/er"), &["init", "-q"]);
    folder(at, "dist");
    git(at, &["init", "-q", "--bare", "dist/store.git"]);
    folder(at, "build/linked");
    symlink(at.join("target"), at.join("build/linked/other")).unwrap();
    let cli = GitCli::new();
    for path in ["target", "dist"] {
        let why = cli.remove_build(at, path, &[]).unwrap_err().to_string();
        assert!(why.contains("git repository"), "{why}");
        assert!(at.join(path).join("file").exists() || at.join("target/deep/er/file").exists());
    }
    cli.remove_build(at, "build", &[]).unwrap();
    assert!(
        at.join("target/deep/er/file").exists(),
        "a link is not followed"
    );
}
