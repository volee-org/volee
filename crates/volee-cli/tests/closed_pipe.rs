//! A reader that stops early (`volee mission ls | head`) is no reason to
//! panic, whatever the command. Every directory is a temporary one, and so is
//! the daemon.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Home {
    root: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for name in ["home", "config", "work"] {
            std::fs::create_dir(root.path().join(name)).unwrap();
        }
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        std::fs::write(
            root.path().join("config/config.lua"),
            format!("return {{ hooks = {{ port = {port} }} }}\n"),
        )
        .unwrap();
        Self { root }
    }

    fn volee(&self, args: &[&str]) -> Command {
        let at = |name: &str| -> PathBuf { self.root.path().join(name) };
        let mut command = Command::new(env!("CARGO_BIN_EXE_volee"));
        command
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", at("home"))
            .env("VOLEE_CONFIG_DIR", at("config"))
            .env("VOLEE_STATE_DIR", at("state"))
            .current_dir(at("work"))
            .stdin(Stdio::null());
        command
    }

    /// What `args` says on stderr, when nobody reads what it prints. Then the
    /// same with nobody reading either.
    fn unread(&self, args: &[&str]) {
        let closed = || {
            let (reader, writer) = std::io::pipe().unwrap();
            drop(reader);
            writer
        };
        let out = self
            .volee(args)
            .stdout(closed())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(!said.contains("panicked"), "{args:?}: {said}");
        assert_ne!(out.status.code(), Some(101), "{args:?}: {said}");
        let status = self
            .volee(args)
            .stdout(closed())
            .stderr(closed())
            .status()
            .unwrap();
        assert_ne!(status.code(), Some(101), "{args:?}");
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = self
            .volee(&["daemon", "stop"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

/// Every subcommand, read from the help itself so that a new one is tested.
fn subcommands(home: &Home, of: &[String], found: &mut BTreeSet<Vec<String>>) {
    let mut args: Vec<&str> = of.iter().map(String::as_str).collect();
    args.push("--help");
    let help = home.volee(&args).output().unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    found.insert(of.to_vec());
    let Some((_, list)) = help.split_once("\nCommands:\n") else {
        return;
    };
    for line in list.lines().take_while(|line| !line.is_empty()) {
        let name = line.strip_prefix("  ").filter(|l| !l.starts_with(' '));
        let Some(name) = name.and_then(|line| line.split_whitespace().next()) else {
            continue;
        };
        if name != "help" {
            let mut deeper = of.to_vec();
            deeper.push(name.to_owned());
            subcommands(home, &deeper, found);
        }
    }
}

#[test]
fn the_help_of_every_subcommand_may_go_unread() {
    let home = Home::new();
    let mut found = BTreeSet::new();
    subcommands(&home, &[], &mut found);
    for known in [
        &["mission", "ls"][..],
        &["sound", "test"],
        &["daemon", "status"],
    ] {
        assert!(
            found.iter().any(|path| path == known),
            "{known:?}: {found:?}"
        );
    }
    for path in &found {
        let mut args: Vec<&str> = path.iter().map(String::as_str).collect();
        args.push("--help");
        home.unread(&args);
    }
}

#[test]
fn what_a_command_prints_may_go_unread() {
    let home = Home::new();
    for args in [
        &["config", "path"][..],
        &["config", "check"],
        &["config", "init"],
        &["repos", "ls"],
        &["repos", "add", "nowhere"],
        &["theme", "ls"],
        &["sound", "status"],
        &["sound", "ls"],
        &["events"],
        &["events", "--json"],
        &["agents", "status"],
        &["doctor"],
        &["setup", "--detect"],
        &["setup", "--detect", "--json"],
        &["completions", "zsh"],
        &["hook", "Stop"],
        &["no-such-command"],
        // From here on a daemon runs.
        &["daemon", "start"],
        &["daemon", "status"],
        &["ls"],
        &["ls", "--json"],
        &["anomalies"],
        &["anomalies", "--json"],
        &["agents"],
        &["agents", "--json"],
        &["mission", "ls"],
        &["mission", "ls", "--all", "--json"],
        &["mission", "close", "nothing"],
        &["events"],
        &["daemon", "stop"],
    ] {
        home.unread(args);
    }
}

#[test]
fn the_status_says_that_a_broken_configuration_is_not_used() {
    let home = Home::new();
    let file = home.root.path().join("config/config.lua");
    let good = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, good.replace("}\n", ", no_such_key = 1 }\n")).unwrap();
    let said = |args: &[&str]| {
        let out = home.volee(args).output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    // The port of the file is not read either: a free one is taken.
    said(&["daemon", "start"]);
    let status = said(&["daemon", "status"]);
    said(&["daemon", "stop"]);
    assert!(status.contains("config   not used:"), "{status}");
    assert!(status.contains("no history is erased"), "{status}");
}

/// A daemon that waits for a slow `claude agents` when it is asked to stop.
#[test]
fn a_stopped_daemon_is_gone_and_the_next_one_waits_for_it() {
    use std::os::unix::fs::PermissionsExt;
    let home = Home::new();
    let bin = home.root.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    let slow = home.root.path().join("slow");
    let asked = home.root.path().join("asked");
    std::fs::write(
        bin.join("claude"),
        format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && echo '9.9.9 (Claude Code)' && exit\n\
             [ -e '{slow}' ] || {{ echo '[]'; exit; }}\n: > '{asked}'\nexec sleep 10\n",
            slow = slow.display(),
            asked = asked.display()
        ),
    )
    .unwrap();
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(bin.join("claude"), mode).unwrap();
    let said = |args: &[&str]| {
        let path = format!("{}:/usr/bin:/bin", bin.display());
        let out = home.volee(args).env("PATH", path).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        (
            out.status.success(),
            text + &String::from_utf8_lossy(&out.stderr),
        )
    };
    let runs = |pid: &str| {
        let ps = Command::new("ps").args(["-p", pid]).output().unwrap();
        ps.status.success()
    };
    let pid = || {
        let (_, status) = said(&["daemon", "status"]);
        let pid = status
            .split_once("(pid ")
            .and_then(|(_, rest)| rest.split_once(')'));
        pid.map(|(pid, _)| pid.to_owned()).expect("a pid")
    };
    said(&["daemon", "start"]);
    let first = pid();
    std::fs::write(&slow, "").unwrap();
    while !asked.exists() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::scope(|scope| {
        let stopped = scope.spawn(|| {
            let (ok, text) = said(&["daemon", "stop"]);
            assert!(ok && text.contains("Stopped"), "{text}");
            assert!(!runs(&first), "it said so too early");
            assert!(text.contains("Another one runs"), "{text}");
        });
        // Meanwhile an agent runs a command: never two daemons at once.
        std::thread::sleep(std::time::Duration::from_secs(1));
        std::fs::remove_file(&slow).unwrap();
        assert!(runs(&first), "the test proves nothing");
        let (ok, text) = said(&["repos", "ls"]);
        assert!(ok, "{text}");
        let (ok, text) = said(&["daemon", "start"]);
        assert!(ok, "{text}");
        assert!(!runs(&first), "two daemons on one database");
        stopped.join().unwrap();
    });
    assert_ne!(pid(), first);
}

#[test]
fn a_command_with_an_effect_goes_to_its_end_unread() {
    let home = Home::new();
    let repository = home.root.path().join("work/api");
    let made = Command::new("git")
        .args(["init", "-q"])
        .arg(&repository)
        .status()
        .unwrap();
    assert!(made.success());
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = home
        .volee(&["repos", "add", "api"])
        .stdout(writer)
        .status()
        .unwrap();
    assert!(status.success(), "{status}");
    let listed = home.volee(&["repos", "ls"]).output().unwrap();
    assert!(String::from_utf8_lossy(&listed.stdout).contains("api"));
}
