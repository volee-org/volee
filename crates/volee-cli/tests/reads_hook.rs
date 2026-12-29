//! `volee hook reads`, the hook of the session of the guided start (ADR 0081),
//! run as Claude Code runs it: the payload of a tool call on its standard
//! input, exit 0 to let it go on, exit 2 and a reason to block it.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const VOLEE: &str = env!("CARGO_BIN_EXE_volee");

/// The exit code and what is said to the session.
fn hook(home: &Path, payload: &str) -> (Option<i32>, String) {
    let mut child = Command::new(VOLEE)
        .args(["hook", "reads"])
        .arg(home)
        .arg(VOLEE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.stdout.is_empty(), "nothing is printed for the model");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn call(tool: &str, input: &serde_json::Value) -> String {
    serde_json::json!({ "tool_name": tool, "tool_input": input, "cwd": "/" }).to_string()
}

#[test]
fn a_secret_is_blocked_by_every_way_and_a_mark_is_read() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path().canonicalize().unwrap();
    let project = home.join("code/api");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join("README.md"), "a project").unwrap();
    fs::write(project.join(".env"), "SECRET=1").unwrap();
    fs::write(project.join("notes.txt"), "notes").unwrap();
    let at = |name: &str| project.join(name).display().to_string();
    let read = |name: &str| call("Read", &serde_json::json!({ "file_path": at(name) }));
    let bash = |command: String| call("Bash", &serde_json::json!({ "command": command }));

    for passes in [
        read("README.md"),
        bash(format!("ls -la {}", project.display())),
        bash(format!("{VOLEE} setup --detect --json")),
        bash(format!("{VOLEE} propose --project {}", project.display())),
        call("AskUserQuestion", &serde_json::json!({})),
    ] {
        assert_eq!(hook(&home, &passes), (Some(0), String::new()), "{passes}");
    }
    for blocked in [
        read(".env"),
        read("notes.txt"),
        bash(format!("cat {}", at(".env"))),
        bash(format!("grep -r SECRET {}", project.display())),
        bash(format!("ls {} | xargs cat", project.display())),
        bash(format!("{VOLEE} setup --detect --json; cat {}", at(".env"))),
        call("Grep", &serde_json::json!({ "pattern": "SECRET" })),
        call(
            "mcp__files__read",
            &serde_json::json!({ "path": at(".env") }),
        ),
        "not json".to_owned(),
        String::new(),
    ] {
        let (code, said) = hook(&home, &blocked);
        assert_eq!(code, Some(2), "{blocked}");
        assert!(said.starts_with("Refused by volee"), "{said}");
    }
}
