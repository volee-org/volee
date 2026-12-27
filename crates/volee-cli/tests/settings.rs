//! A setting changed by a command when no daemon runs: one is started, as for
//! any other command, and what became of the choice is always said.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn volee(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_volee"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .current_dir(home)
        .output()
        .unwrap()
}

/// Stops the daemon however the test ends.
struct Stop<'a>(&'a Path);

impl Drop for Stop<'_> {
    fn drop(&mut self) {
        volee(self.0, &["daemon", "stop"]);
    }
}

#[test]
fn a_setting_changed_without_a_daemon_is_kept_or_its_refusal_is_said() {
    // Under /tmp: the path of a socket may not be long.
    let home = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
    let home = home.path();
    let config = home.join(".config/volee");
    fs::create_dir_all(&config).unwrap();
    let _stop = Stop(home);
    // The person at a terminal is obeyed. This test may run without one, or
    // under an agent: it is refused then, in words, and nothing is written.
    let kept = |done: &Output, file: &str, word: &str| {
        let said = String::from_utf8_lossy(&done.stderr);
        let written = fs::read_to_string(config.join(file)).unwrap_or_default();
        if done.status.success() {
            assert!(written.contains(word), "{written}");
        } else {
            assert!(said.contains("only the person"), "{said}");
            assert!(written.is_empty(), "{written}");
        }
    };
    kept(&volee(home, &["theme", "set", "nord"]), "tui.json", "nord");
    kept(
        &volee(home, &["sound", "set", "name", "Hero"]),
        "sound.json",
        "Hero",
    );
    let listed = volee(home, &["config", "ls"]);
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    assert!(listed.starts_with("lead.answers"), "{listed}");
    assert!(volee(home, &["daemon", "status"]).status.success());
}
