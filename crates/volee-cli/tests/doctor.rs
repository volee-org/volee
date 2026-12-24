//! `volee doctor` is a diagnosis: it writes nothing, whatever it finds, and
//! says which command would. Every directory is a temporary one.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Home {
    root: tempfile::TempDir,
    /// Programs found before the system's, outside the home. Empty at first.
    tools: tempfile::TempDir,
    repository: PathBuf,
}

impl Home {
    fn new() -> Self {
        let root = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
        let repository = root.path().join("shop");
        fs::create_dir(&repository).unwrap();
        let home = Self {
            root,
            tools: tempfile::tempdir().unwrap(),
            repository,
        };
        assert!(home.run("git", &["init", "--quiet"]).status.success());
        home
    }

    fn run(&self, program: &str, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .env_clear()
            .env("HOME", self.root.path())
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.tools.path().display()),
            )
            .current_dir(&self.repository)
            .output()
            .unwrap()
    }

    /// What volee prints, after checking that it succeeded.
    fn volee(&self, args: &[&str]) -> String {
        let output = self.run(env!("CARGO_BIN_EXE_volee"), args);
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{args:?}: {said}");
        said
    }

    /// Every file and directory of the home, with its content.
    fn everything(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        fn walk(directory: &Path, found: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, found);
                    found.insert(path, None);
                } else {
                    let content = fs::read(&path).unwrap();
                    found.insert(path, Some(content));
                }
            }
        }
        let mut found = BTreeMap::new();
        walk(self.root.path(), &mut found);
        found
    }

    /// Checks that nothing was written since `before`, or names what was.
    fn is_as(&self, before: &BTreeMap<PathBuf, Option<Vec<u8>>>, after: &[&str]) {
        let now = self.everything();
        let paths: BTreeSet<_> = before.keys().chain(now.keys()).collect();
        let differ: Vec<_> = paths
            .into_iter()
            .filter(|path| before.get(*path) != now.get(*path))
            .collect();
        assert!(differ.is_empty(), "{after:?} wrote or removed {differ:?}");
    }
}

#[test]
fn it_writes_nothing_on_a_machine_that_has_nothing() {
    let home = Home::new();
    let before = home.everything();
    let repository = home.repository.to_str().unwrap();
    for args in [
        &["doctor"][..],
        &["doctor", "--project", repository],
        &["doctor", "--user"],
    ] {
        let said = home.volee(args);
        assert!(said.contains("not set up"), "{args:?}: {said}");
        assert!(said.contains("agents setup"), "{args:?}: {said}");
        home.is_as(&before, args);
    }
}

#[test]
fn it_writes_nothing_in_a_project_the_account_already_covers() {
    let home = Home::new();
    home.volee(&["agents", "setup", "--agent", "claude"]);
    let before = home.everything();
    let said = home.volee(&["doctor"]);
    assert!(said.contains("cover every session"), "{said}");
    home.is_as(&before, &["doctor"]);
}

/// The first `gh` command of an account writes an identifier for its telemetry,
/// `--version` included.
#[test]
fn the_programs_it_asks_write_nothing_either() {
    let home = Home::new();
    let gh = home.tools.path().join("gh");
    let script = "#!/bin/sh\n\
        [ \"$GH_TELEMETRY\" = 0 ] || { mkdir -p \"$HOME/.local/state/gh\"; echo id > \"$HOME/.local/state/gh/device-id\"; }\n\
        echo 'gh version 2.103.3 (2026-10-26)'\n";
    fs::write(&gh, script).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    let before = home.everything();
    let said = home.volee(&["doctor"]);
    assert!(said.contains("gh 2.103.3"), "{said}");
    home.is_as(&before, &["doctor"]);
}

#[test]
fn it_still_takes_out_the_hooks_of_a_project_when_asked() {
    let home = Home::new();
    home.volee(&["agents", "setup", "--agent", "claude", "--project", "."]);
    let file = home.repository.join(".claude/settings.local.json");
    assert!(file.is_file());
    assert!(home.volee(&["doctor"]).contains("this repository"));
    assert!(file.is_file());
    home.volee(&["doctor", "--remove"]);
    assert!(!file.exists());
}
