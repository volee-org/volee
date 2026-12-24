//! The programs of the machine: which are there, and where volee runs.

use std::path::Path;

use serde::Serialize;
use volee_config::{Config, split_command};
use volee_core::state::AgentState;
use volee_harness::{CommandRunner, Invocation};
use volee_mux::Vars;

use crate::TIMEOUT;

/// Editors looked for besides the configured ones.
const EDITORS: &[&str] = &["nvim", "vim", "hx", "code", "cursor", "zed", "webstorm"];

/// Multiplexers, the innermost first: tmux, herdr, tuios and Zellij run inside
/// a terminal, and Rex is the terminal. Each with the variable it sets in its
/// panes.
const MULTIPLEXERS: &[(&str, &str, &str)] = &[
    ("tmux", "tmux", "TMUX"),
    ("herdr", "herdr", "HERDR_PANE_ID"),
    ("tuios", "tuios", "TUIOS_PANE_ID"),
    ("Zellij", "zellij", "ZELLIJ"),
    ("Rex", "rex", "REX_BLOCK"),
];

/// One multiplexer.
#[derive(Clone, Debug, Serialize)]
pub struct Multiplexer {
    /// Its name.
    pub name: &'static str,
    /// Whether volee runs in one of its panes.
    pub runs_in: bool,
    /// Whether it is on this machine.
    pub installed: bool,
    /// How that was found.
    pub how: String,
}

/// One program.
#[derive(Clone, Debug, Serialize)]
pub struct Tool {
    /// Its name.
    pub name: String,
    /// Whether it is on the `PATH`.
    pub found: bool,
    /// Its version, when it was asked.
    pub version: Option<String>,
    /// How that was found.
    pub how: String,
}

pub(crate) fn multiplexers(env: &Vars, home: &Path) -> Vec<Multiplexer> {
    let mut found: Vec<Multiplexer> = MULTIPLEXERS
        .iter()
        .map(|&(name, program, variable)| {
            // tuios sets herdr's variables too, for a herdr of its own.
            let runs_in = env.contains_key(variable)
                && !(program == "herdr" && volee_mux::tuios::speaks_for_herdr(env));
            let on_path = volee_mux::find_program(program, env).is_some();
            // Rex's command is inside its application, not on the PATH.
            let app = !on_path
                && program == "rex"
                && volee_mux::rex::Rex::detect(home, &|name| env.get(name).cloned()).is_some();
            let mut how = Vec::new();
            if runs_in {
                how.push(format!("{variable} is set"));
            }
            if on_path {
                how.push("on the PATH".to_owned());
            } else if app {
                how.push("inside its application".to_owned());
            }
            Multiplexer {
                name,
                runs_in,
                installed: on_path || app,
                how: how.join(", "),
            }
        })
        .collect();
    // Those volee runs in come first, innermost first.
    found.sort_by_key(|multiplexer| !multiplexer.runs_in);
    found
}

/// An invocation of `program` with the person's home.
pub(crate) fn invocation(env: &Vars, program: &Path) -> Invocation {
    let mut invocation = Invocation::new(program, TIMEOUT);
    for name in ["HOME", "PATH"] {
        if let Some(value) = env.get(name) {
            invocation = invocation.env(name, value);
        }
    }
    invocation
}

/// The first line a program prints, when it succeeds.
pub(crate) fn first_line(runner: &dyn CommandRunner, invocation: &Invocation) -> Option<String> {
    let output = runner
        .run(invocation)
        .ok()
        .filter(volee_harness::Output::is_success)?;
    let text = String::from_utf8_lossy(&output.stdout);
    Some(text.lines().next()?.trim().to_owned())
}

pub(crate) fn tools(env: &Vars, runner: &dyn CommandRunner) -> Vec<Tool> {
    // lazygit is only offered to those who have it: it is not missed.
    let lazygit = volee_mux::find_program("lazygit", env).map(|_| "lazygit");
    ["git", "gh", "delta"]
        .into_iter()
        .chain(lazygit)
        .map(|name| {
            let program = volee_mux::find_program(name, env);
            // "git version 2.50.1", "gh version 2.80.0 (...)", "delta 0.18.2".
            let version = program.as_ref().and_then(|program| {
                let line = first_line(runner, &invocation(env, program).arg("--version"))?;
                volee_harness::Version::find_in(&line).map(|version| version.to_string())
            });
            Tool {
                name: name.to_owned(),
                found: program.is_some(),
                version,
                how: if program.is_some() {
                    "on the PATH".to_owned()
                } else {
                    "not on the PATH".to_owned()
                },
            }
        })
        .collect()
}

/// The editors of the configuration, found or not, then the common ones that
/// are there.
pub(crate) fn editors(env: &Vars, config: &Config) -> Vec<Tool> {
    let mut editors = Vec::new();
    let configured = config.editors.iter().filter_map(|editor| {
        let program = split_command(&editor.open).ok()?.into_iter().next()?;
        Some((program, true))
    });
    let common = EDITORS.iter().map(|name| ((*name).to_owned(), false));
    for (name, listed) in configured.chain(common) {
        if editors.iter().any(|tool: &Tool| tool.name == name) {
            continue;
        }
        let found = volee_mux::find_program(&name, env).is_some();
        if !found && !listed {
            continue;
        }
        let place = if found {
            "on the PATH"
        } else {
            "not on the PATH"
        };
        editors.push(Tool {
            how: if listed {
                format!("in config.lua, {place}")
            } else {
                place.to_owned()
            },
            name,
            found,
            version: None,
        });
    }
    editors
}

pub(crate) fn status(state: &AgentState) -> &'static str {
    match state {
        AgentState::Launching | AgentState::Working => "working",
        AgentState::NeedsInput { .. } => "waits for you",
        AgentState::Idle | AgentState::Done => "idle",
        AgentState::Failed | AgentState::Stopped | AgentState::Lost => "ended",
    }
}
