//! `volee setup --detect`: what volee finds on this machine, printed. It
//! writes nothing and starts no daemon.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::{Context, Result};
use volee_config::with_tilde;
use volee_harness::SystemRunner;
use volee_setup::{Detection, Input, Repository, SettingsFile};

use super::repos::home;
use crate::connect::paths;
use crate::table::align;
use crate::text::{one_line, printable};

pub(crate) fn detect(json: bool) -> Result<()> {
    let input = Input {
        env: volee_mux::process_env(),
        cwd: std::env::current_dir().context("cannot read the current directory")?,
        config_file: paths()?.config_file(),
        command: super::name(),
    };
    let found = volee_setup::detect(&input, &SystemRunner);
    if json {
        println!("{}", serde_json::to_string_pretty(&found)?);
    } else {
        print!("{}", render(&found, &home()));
    }
    Ok(())
}

/// A name or a path as a table cell: they come from the machine.
fn cell(text: &str) -> String {
    one_line(text).into_owned()
}

/// One line of the head: its label, then what was found.
fn line(out: &mut String, label: &str, text: &str) {
    // Writing to a `String` cannot fail.
    let _ = writeln!(out, "{label:<14} {}", printable(text));
}

fn render(found: &Detection, home: &Path) -> String {
    let mut out = String::from("Read only: nothing was written, no AI was used.\n\n");
    machine(&mut out, found, home);
    sessions(&mut out, found, home);
    repositories(&mut out, found, home);
    if !found.problems.is_empty() {
        let _ = writeln!(out, "\nNOT READ");
        for problem in &found.problems {
            let _ = writeln!(out, "  {}", printable(problem));
        }
    }
    out
}

/// Claude Code, the multiplexer, the tools and volee's configuration.
fn machine(out: &mut String, found: &Detection, home: &Path) {
    let claude = &found.claude;
    match &claude.version {
        None => line(out, "Claude Code", &format!("MISSING: {}", claude.how)),
        Some(version) if !claude.supported => line(
            out,
            "Claude Code",
            &format!(
                "{version}  ({}): too old, {} or later is needed (`claude update`)",
                claude.how, claude.minimum
            ),
        ),
        Some(version) => line(out, "Claude Code", &format!("{version}  ({})", claude.how)),
    }
    let mode = claude.permission_mode.as_deref().map_or_else(
        || "not set".to_owned(),
        |mode| {
            if mode == "auto" {
                "auto, so permission requests are rare".to_owned()
            } else {
                mode.to_owned()
            }
        },
    );
    line(
        out,
        "",
        &format!("permission mode: {mode}  (permissions.defaultMode in ~/.claude/settings.json)"),
    );
    let multiplexers: Vec<_> = found
        .multiplexers
        .iter()
        .filter(|m| m.runs_in || m.installed)
        .collect();
    if multiplexers.is_empty() {
        line(out, "multiplexer", "none found");
    }
    for (index, m) in multiplexers.iter().enumerate() {
        let label = if index == 0 { "multiplexer" } else { "" };
        let here = if m.runs_in { ", volee runs in it" } else { "" };
        line(out, label, &format!("{}{here}  ({})", m.name, m.how));
    }
    let tools: Vec<String> = found
        .tools
        .iter()
        .map(|tool| match (&tool.version, tool.found) {
            (Some(version), _) => format!("{} {version}", tool.name),
            (None, true) => tool.name.clone(),
            (None, false) => format!("{} not found", tool.name),
        })
        .collect();
    line(out, "tools", &format!("{}  (PATH)", tools.join(" · ")));
    let editors: Vec<String> = found
        .editors
        .iter()
        .map(|editor| {
            if editor.found {
                editor.name.clone()
            } else {
                format!("{} not found", editor.name)
            }
        })
        .collect();
    let editors = if editors.is_empty() {
        "none found".to_owned()
    } else {
        editors.join(" · ")
    };
    line(out, "editors", &editors);
    let configuration = &found.configuration;
    let file = with_tilde(Path::new(&configuration.file), home);
    line(
        out,
        "configuration",
        &if configuration.exists {
            file
        } else {
            format!("{file}: not there, defaults are used")
        },
    );
    line(
        out,
        "your hooks",
        &format!(
            "{}  (~/.claude/settings.json)",
            hooks_summary(std::slice::from_ref(&found.user_settings))
        ),
    );
}

fn sessions(out: &mut String, found: &Detection, home: &Path) {
    let sessions = &found.sessions;
    let _ = writeln!(out, "\nSESSIONS ALREADY OPEN  ({})", sessions.how);
    if let Some(problem) = &sessions.problem {
        let _ = writeln!(out, "  not listed: {}", printable(problem));
    } else if sessions.list.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        let mut rows = vec![["NAME", "DIRECTORY", "STATUS", "VOLEE'S HOOKS"].map(str::to_owned)];
        for session in &sessions.list {
            rows.push([
                cell(session.name.as_deref().unwrap_or("-")),
                cell(&with_tilde(Path::new(&session.directory), home)),
                session.status.to_owned(),
                session.hooks.to_owned(),
            ]);
        }
        out.push_str(&align(&rows));
    }
}

fn repositories(out: &mut String, found: &Detection, home: &Path) {
    let _ = writeln!(out, "\nREPOSITORIES");
    if found.repositories.is_empty() {
        let _ = writeln!(out, "  none seen");
    } else {
        let mut rows = vec![
            [
                "NAME",
                "PATH",
                "LISTED IN",
                "DEFAULT BRANCH",
                "HOOKS",
                "HOOKS FILE",
                "SEEN BECAUSE",
            ]
            .map(str::to_owned),
        ];
        for repo in &found.repositories {
            rows.push([
                cell(&repo.name),
                cell(&with_tilde(&repo.path, home)),
                repo.listed_in.unwrap_or("-").to_owned(),
                cell(&branch(repo)),
                hooks_summary(&repo.settings),
                ignored(repo).to_owned(),
                cell(&repo.seen.join(", ")),
            ]);
        }
        out.push_str(&align(&rows));
    }
}

fn branch(repo: &Repository) -> String {
    match (&repo.default_branch, repo.default_branch_from) {
        (Some(branch), Some(from)) => format!("{branch} ({from})"),
        _ if !repo.exists => "missing".to_owned(),
        _ => "-".to_owned(),
    }
}

fn ignored(repo: &Repository) -> &'static str {
    match repo.hooks_file_ignored {
        Some(true) => "ignored by git",
        Some(false) => "NOT ignored",
        None => "-",
    }
}

/// `volee's (port 47835), 2 others`.
fn hooks_summary(files: &[SettingsFile]) -> String {
    let mut parts = Vec::new();
    let posted: BTreeSet<u16> = files
        .iter()
        .flat_map(|file| file.volee_ports.iter().copied())
        .collect();
    if files.iter().any(|file| file.volee > 0) {
        let listed: Vec<String> = posted.iter().map(u16::to_string).collect();
        parts.push(format!("volee's (port {})", listed.join(", ")));
    }
    let others: usize = files.iter().map(|file| file.others).sum();
    if others > 0 {
        parts.push(format!(
            "{others} other{}",
            if others == 1 { "" } else { "s" }
        ));
    }
    if files.iter().any(|file| file.problem.is_some()) {
        parts.push("unreadable".to_owned());
    }
    if parts.is_empty() {
        "none".to_owned()
    } else {
        parts.join(", ")
    }
}
