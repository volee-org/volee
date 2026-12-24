//! `volee doctor` is a diagnosis: it writes nothing, whatever it finds, and
//! says which command would. Every directory is a temporary one.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Home {
    root: tempfile::TempDir,
    repository: PathBuf,
}

impl Home {
    fn new() -> Self {
        let root = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
        let repository = root.path().join("shop");
        fs::create_dir(&repository).unwrap();
        let home = Self { root, repository };
        assert!(home.run("git", &["init", "--quiet"]).status.success());
        home
    }

    fn run(&self, program: &str, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .env_clear()
            .env("HOME", self.root.path())
            .env("PATH", "/usr/bin:/bin")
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
        assert!(before == home.everything(), "{args:?} wrote something");
    }
}

#[test]
fn it_writes_nothing_in_a_project_the_account_already_covers() {
    let home = Home::new();
    home.volee(&["agents", "setup", "--agent", "claude"]);
    let before = home.everything();
    let said = home.volee(&["doctor"]);
    assert!(said.contains("cover every session"), "{said}");
    assert!(before == home.everything(), "it wrote something");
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
