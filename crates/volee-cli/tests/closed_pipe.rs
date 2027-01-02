//! A reader that stops early (`volee mission ls | head`) is no reason to
//! panic, whatever the command. Every directory is a temporary one, and so is
//! the daemon.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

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
        &["usage"],
        &["usage", "--json"],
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

/// A home whose daemon can be kept from ending, by a `claude agents` that
/// takes 10 s.
struct Slow {
    home: Home,
    bin: PathBuf,
}

impl Slow {
    fn new() -> Self {
        use std::os::unix::fs::PermissionsExt;
        let home = Home::new();
        let bin = home.root.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let program = format!(
            "#!/bin/sh\n[ \"$1\" = --version ] && echo '9.9.9 (Claude Code)' && exit\n\
             [ -e '{at}/slow' ] || {{ echo '[]'; exit; }}\n: > '{at}/asked'\nexec sleep 10\n",
            at = home.root.path().display(),
        );
        std::fs::write(bin.join("claude"), program).unwrap();
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(bin.join("claude"), mode).unwrap();
        Self { home, bin }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = self.home.volee(args);
        command.env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()));
        command
    }

    fn said(&self, args: &[&str]) -> (bool, String) {
        let out = self.command(args).output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (
            out.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    }

    fn pid(&self) -> String {
        let (_, status) = self.said(&["daemon", "status"]);
        let pid = status
            .split_once("(pid ")
            .and_then(|(_, rest)| rest.split_once(')'));
        pid.map(|(pid, _)| pid.to_owned()).expect("a pid")
    }

    /// Starts a daemon that will take 10 s to end; its pid.
    fn held(&self) -> String {
        self.said(&["daemon", "start"]);
        let pid = self.pid();
        let root = self.home.root.path();
        std::fs::write(root.join("slow"), "").unwrap();
        while !root.join("asked").exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        pid
    }
}

/// Waits until the daemon that was told to stop listens no more.
fn deaf(slow: &Slow) {
    while slow.home.root.path().join("state/volee.sock").exists() {
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn runs(pid: &str) -> bool {
    let ps = Command::new("ps").args(["-p", pid]).output().unwrap();
    ps.status.success()
}

#[test]
fn a_stopped_daemon_is_gone_and_the_next_one_waits_for_it() {
    let slow = Slow::new();
    let first = slow.held();
    std::thread::scope(|scope| {
        let stopped = scope.spawn(|| {
            let (ok, text) = slow.said(&["daemon", "stop"]);
            assert!(ok && text.contains("Stopped"), "{text}");
            assert!(!runs(&first), "it said so too early");
            assert!(text.contains("Another one runs"), "{text}");
        });
        // Meanwhile an agent runs a command: never two daemons at once.
        deaf(&slow);
        std::fs::remove_file(slow.home.root.path().join("slow")).unwrap();
        assert!(runs(&first), "the test proves nothing");
        let (ok, text) = slow.said(&["repos", "ls"]);
        assert!(ok, "{text}");
        let (ok, text) = slow.said(&["daemon", "start"]);
        assert!(ok, "{text}");
        assert!(!runs(&first), "two daemons on one database: {text}");
        stopped.join().unwrap();
    });
    assert_ne!(slow.pid(), first);
}

#[test]
fn a_second_stop_waits_for_the_daemon_the_first_one_left() {
    let slow = Slow::new();
    let first = slow.held();
    let mut gave_up = slow.command(&["daemon", "stop"]).spawn().unwrap();
    deaf(&slow);
    gave_up.kill().unwrap();
    gave_up.wait().unwrap();
    assert!(runs(&first), "the test proves nothing");
    let (ok, text) = slow.said(&["daemon", "stop"]);
    assert!(ok && text.contains(&format!("(pid {first})")), "{text}");
    assert!(!runs(&first), "{text}");
    let (ok, text) = slow.said(&["daemon", "stop"]);
    assert!(ok && text.contains("not running"), "{text}");
}

/// The one that does not stay must not leave its own port behind: `volee hook`
/// would call nobody.
#[test]
fn two_daemons_started_together_leave_the_port_of_the_one_that_stays() {
    let home = Home::new();
    let at = |name: &str| home.root.path().join(name);
    std::fs::remove_file(at("config/config.lua")).unwrap();
    std::fs::create_dir(at("state")).unwrap();
    // A port remembered from before, never the default one of the machine.
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port().to_string();
    drop(free);
    std::fs::write(at("state/hook-port"), format!("{port} free\n")).unwrap();
    let said = |args: &[&str]| home.volee(args).output().unwrap();
    assert!(said(&["daemon", "start"]).status.success());
    assert!(!said(&["daemon", "run"]).status.success());
    for file in ["state/hook-port", "state/hook-listening"] {
        let kept = std::fs::read_to_string(at(file)).unwrap();
        assert_eq!(kept.split_whitespace().next(), Some(&*port), "{file}");
    }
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

/// What `volee daemon stop` says of a daemon that answers its stop with `answer`, or
/// closes without a word; and whether its process still ran when the command returned.
/// That process ends once volee says that it waits for it, never after a delay: a volee
/// that waits for nothing finds it running, however slow the machine.
fn told_to_stop(answer: Option<serde_json::Value>) -> (bool, String, bool) {
    use std::io::{BufRead, BufReader, Write};
    let home = Home::new();
    let state = home.root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let listener = std::os::unix::net::UnixListener::bind(state.join("volee.sock")).unwrap();
    let mut process = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = process.id();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut write = stream.try_clone().unwrap();
        for line in BufReader::new(stream).lines() {
            let request: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
            let mut said = serde_json::json!({"jsonrpc": "2.0", "id": request["id"]});
            if request["method"] == "daemon.status" {
                said["result"] = serde_json::json!({
                    "version": "0.25.0", "protocol": volee_proto::PROTOCOL_VERSION, "pid": pid,
                    "started_at": 0, "harnesses": []
                });
                writeln!(write, "{said}").unwrap();
                continue;
            }
            assert_eq!(request["method"], "daemon.shutdown");
            if let Some(error) = &answer {
                said["error"] = error.clone();
                writeln!(write, "{said}").unwrap();
            }
            break;
        }
    });
    let mut stop = home
        .volee(&["daemon", "stop"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut text = String::new();
    for line in BufReader::new(stop.stdout.take().unwrap()).lines() {
        let line = line.unwrap();
        if line.starts_with("It finishes what it was doing") {
            process.kill().unwrap();
            process.wait().unwrap();
        }
        text.push_str(&line);
        text.push('\n');
    }
    let out = stop.wait_with_output().unwrap();
    let there = runs(&pid.to_string());
    // Already ended when volee waited for it.
    let _ = process.kill();
    process.wait().unwrap();
    daemon.join().unwrap();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text, there)
}

/// The daemons before 0.26 may do so: the end of the process says that it stopped.
#[test]
fn a_daemon_that_closes_without_an_answer_is_stopped_once_its_process_is_gone() {
    let (ok, text, there) = told_to_stop(None);
    assert!(ok && text.contains("Stopped the volee daemon."), "{text}");
    assert!(!there, "it said so too early");
}

#[test]
fn a_daemon_that_refuses_to_stop_is_not_said_stopped() {
    let refusal = serde_json::json!({"code": -32000, "message": "not now"});
    let (ok, text, there) = told_to_stop(Some(refusal));
    assert!(!ok && text.contains("not now"), "{text}");
    assert!(!text.contains("Stopped"), "{text}");
    assert!(there, "nothing was waited for");
}
