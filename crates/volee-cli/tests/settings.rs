//! A setting changed by a command when no daemon runs: one is started, as for
//! any other command, and how volee looks and sounds needs no terminal.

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
fn a_setting_changed_without_a_daemon_or_a_terminal_is_kept() {
    // Under /tmp: the path of a socket may not be long.
    let home = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
    let home = home.path();
    let config = home.join(".config/volee");
    fs::create_dir_all(&config).unwrap();
    let _stop = Stop(home);
    // As a script of the person's does, from cron or an installer.
    for (args, file, kept) in [
        (["theme", "set", "nord"].as_slice(), "tui.json", "nord"),
        // Not the name of a sound: each system has its own.
        (
            &["sound", "set", "volume", "35"],
            "sound.json",
            "\"volume\": 35",
        ),
    ] {
        let done = volee(home, args);
        assert!(done.status.success(), "{done:?}");
        let written = fs::read_to_string(config.join(file)).unwrap();
        assert!(written.contains(kept), "{written}");
    }
    let listed = volee(home, &["config", "ls"]);
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    assert!(listed.starts_with("lead.answers"), "{listed}");
    // Who answers for the person is no matter for a command: said, not lost.
    let refused = volee(home, &["config", "set", "lead.answers", "on"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("refused"));
    assert!(!config.join("settings.json").exists());
}
