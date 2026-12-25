use std::os::unix::fs::{PermissionsExt as _, symlink};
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

/// A checkout with ignored files, and a worktree of it.
fn repository() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("main");
    fs::create_dir(&main).unwrap();
    git(&main, &["init", "-q", "-b", "main"]);
    fs::write(main.join(".gitignore"), ".env*\n*.local\nsecret/\n").unwrap();
    fs::write(main.join("tracked"), "x").unwrap();
    git(&main, &["add", "."]);
    git(&main, &["commit", "-qm", "x"]);
    let tree = dir.path().join("tree");
    git(
        &main,
        &["worktree", "add", "-q", "--detach", tree.to_str().unwrap()],
    );
    (dir, main, tree)
}

fn carry(main: &Path, tree: &Path, name: &str) -> Carried {
    let mut done = GitCli::new().carry(main, tree, &[name.to_owned()]).unwrap();
    done.remove(0).1
}

#[test]
fn production_keys_and_what_leaves_the_project_are_refused_by_name() {
    for name in [
        ".env.production",
        ".env.production.local",
        ".ENV.PROD",
        "config/prod.json",
        "production/.env",
        "apps/api/.env.preprod",
        ".env.staging",
        ".env.prd",
        ".env.uat",
        ".env.stg.local",
        "apps/api/.env-live",
        ".env_uat",
        "staging.env",
        ".env.live.local",
        "server.key",
        "tls/cert.pem",
        ".env.keys",
        "id_ed25519",
        "gcp-service-account.json",
        ".aws/credentials",
        "../other/.env",
        "/etc/passwd",
        "apps/../../.env",
        ".git/config",
        ".env*",
        "",
        ".",
    ] {
        assert!(refused(name).is_some(), "{name}");
    }
    for name in [
        ".env",
        ".env.local",
        "apps/api/.env.development.local",
        "settings.local",
    ] {
        assert_eq!(refused(name), None, "{name}");
    }
}

#[test]
fn a_chosen_file_is_copied_with_its_rights_and_never_replaces_one() {
    let (_dir, main, tree) = repository();
    fs::create_dir_all(main.join("apps/api")).unwrap();
    let from = main.join("apps/api/.env.local");
    fs::write(&from, "A=1").unwrap();
    fs::set_permissions(&from, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(carry(&main, &tree, "apps/api/.env.local"), Carried::Copied);
    let to = tree.join("apps/api/.env.local");
    assert_eq!(fs::read_to_string(&to).unwrap(), "A=1");
    assert_eq!(
        fs::metadata(&to).unwrap().permissions().mode() & 0o777,
        0o600
    );
    fs::write(&to, "mine").unwrap();
    assert_eq!(carry(&main, &tree, "apps/api/.env.local"), Carried::There);
    assert_eq!(fs::read_to_string(&to).unwrap(), "mine");
    assert_eq!(carry(&main, &tree, ".env.none"), Carried::Missing);
}

#[test]
fn links_are_refused_on_both_sides() {
    let (dir, main, tree) = repository();
    let outside = dir.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join(".env"), "S=1").unwrap();
    symlink(outside.join(".env"), main.join(".env.link")).unwrap();
    symlink(&outside, main.join("linked")).unwrap();
    assert!(matches!(
        carry(&main, &tree, ".env.link"),
        Carried::Refused(_)
    ));
    assert!(matches!(
        carry(&main, &tree, "linked/.env"),
        Carried::Refused(_)
    ));
    // The folder is a link in the worktree only.
    fs::create_dir(main.join("sub")).unwrap();
    fs::write(main.join("sub/.env"), "S=1").unwrap();
    symlink(&outside, tree.join("sub")).unwrap();
    fs::remove_file(outside.join(".env")).unwrap();
    assert!(carry_refused_or_err(&main, &tree, "sub/.env"));
    assert!(!outside.join(".env").exists());
    // A link that points nowhere is there all the same.
    fs::write(main.join(".env"), "S=1").unwrap();
    symlink(dir.path().join("nowhere"), tree.join(".env")).unwrap();
    assert_eq!(carry(&main, &tree, ".env"), Carried::There);
}

/// git itself refuses to look beyond a link.
fn carry_refused_or_err(main: &Path, tree: &Path, name: &str) -> bool {
    GitCli::new()
        .carry(main, tree, &[name.to_owned()])
        .map_or(true, |done| matches!(done[0].1, Carried::Refused(_)))
}

#[test]
fn a_file_git_would_show_as_new_is_refused() {
    let (_dir, main, tree) = repository();
    fs::write(main.join("notes"), "x").unwrap();
    assert!(matches!(carry(&main, &tree, "notes"), Carried::Refused(_)));
    assert!(!tree.join("notes").exists());
}

#[test]
fn only_what_may_be_copied_is_offered() {
    let (_dir, main, _tree) = repository();
    fs::create_dir_all(main.join("apps/web")).unwrap();
    for name in [".env.local", ".env.production", "apps/web/.env", "x.local"] {
        fs::write(main.join(name), "x").unwrap();
    }
    assert_eq!(
        GitCli::new().local_settings(&main).unwrap(),
        [".env.local", "apps/web/.env", "x.local"]
    );
}
