//! `volee prepare`: what prepares each new worktree of a project before its
//! agent (ADR 0053). The daemon refuses an agreement that comes from an agent.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use volee_proto::blocking;
use volee_proto::methods::Method;
use volee_proto::prepare::{
    Choice, ChooseParams, LaunchRef, LookParams, Preparation, PrepareAbandon, PrepareCancel,
    PrepareChoose, PrepareLook, Proposal,
};
use volee_tui::launch::{self, Setup};

use super::launch::{running, setup, start_daemon};
use crate::connect::paths;
use crate::text::{one_line, printable};

const WAIT: Duration = Duration::from_secs(60);

#[derive(Debug, clap::Subcommand)]
pub(crate) enum PrepareCommand {
    /// What would prepare a project, and what you chose. Runs nothing.
    Show {
        /// A repository of the configuration, or a directory; this one without.
        project: Option<String>,
    },
    /// Agree to what prepares a project: its commands then run in each new
    /// worktree before the agent. Refused to an agent. volee asks again when any
    /// of it changes.
    Agree {
        /// A repository of the configuration, or a directory; this one without.
        project: Option<String>,
        /// Run this instead of what volee found; repeatable, in order.
        #[arg(long = "run", value_name = "COMMAND")]
        commands: Vec<String>,
        /// Copy this file, that git ignores, from the main checkout; by exact
        /// name, repeatable. Production files and keys are refused.
        #[arg(long = "copy", value_name = "FILE")]
        copies: Vec<String>,
        /// What changed in the worktree of this agent, which waits; it goes on.
        #[arg(long, value_name = "AGENT")]
        agent: Option<String>,
    },
    /// Never prepare a project: its agents start as they are.
    Never {
        /// A repository of the configuration, or a directory; this one without.
        project: Option<String>,
    },
    /// Try again for an agent that did not start.
    Retry {
        /// The agent.
        agent: String,
    },
    /// Start an agent without its preparation.
    Skip {
        /// The agent.
        agent: String,
    },
    /// Stop the preparation of an agent. It does not start.
    Stop {
        /// The agent.
        agent: String,
    },
    /// Give up an agent that did not start. Its worktree goes only when nothing
    /// was done in it.
    GiveUp {
        /// The agent.
        agent: String,
    },
}

fn call<M: Method>(setup: &Setup, params: M::Params) -> Result<M::Output> {
    blocking::call::<M>(&setup.socket, params, WAIT).map_err(Into::into)
}

fn folder(setup: &Setup, project: Option<&str>) -> Result<PathBuf> {
    let here = std::env::current_dir().context("cannot read the current directory")?;
    match project {
        None => Ok(here),
        Some(name) => launch::repo_named(setup, name, &here)
            .map(|repo| repo.path)
            .map_err(anyhow::Error::msg),
    }
}

/// The preparation of the agent called `name`.
fn waiting(name: &str) -> Result<Preparation> {
    let snapshot = running()?;
    let mut found = snapshot.agents.into_iter().filter_map(|agent| {
        let named = agent.name.as_deref() == Some(name)
            || agent
                .launch
                .as_deref()
                .is_some_and(|id| id.starts_with(name));
        agent.preparation.filter(|_| named)
    });
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => bail!("several agents called {name} are prepared"),
        (None, _) => bail!("no agent called {name} waits for its worktree"),
    }
}

/// A preparation of an agent: what is said of it.
fn acted(acted: &volee_proto::act::Acted) -> Result<String> {
    if !acted.ok {
        bail!("{}", printable(&acted.message));
    }
    Ok(printable(&acted.message).into_owned())
}

pub(crate) fn run(command: PrepareCommand) -> Result<()> {
    let paths = paths()?;
    start_daemon()?;
    let setup = setup(&paths)?;
    let resume = |launch: &str, without| {
        launch::prepare::resume(&setup, launch, without).map_err(anyhow::Error::msg)
    };
    let said = match command {
        PrepareCommand::Show { project } => {
            let repo = folder(&setup, project.as_deref())?;
            shown(&call::<PrepareLook>(
                &setup,
                LookParams { repo, launch: None },
            )?)
        }
        PrepareCommand::Agree {
            project,
            commands,
            copies,
            agent,
        } => {
            let waits = agent.as_deref().map(waiting).transpose()?;
            let repo = match (&waits, &project) {
                (Some(waits), None) => waits.repo.clone(),
                _ => folder(&setup, project.as_deref())?,
            };
            let launch = waits.map(|waits| waits.launch);
            let look = LookParams {
                repo,
                launch: launch.clone(),
            };
            let seen = call::<PrepareLook>(&setup, look)?;
            let mut said = shown(&seen);
            let params = ChooseParams {
                repo: seen.repo,
                launch: launch.clone(),
                token: seen.token,
                never: false,
                commands: if commands.is_empty() {
                    seen.commands
                } else {
                    commands
                },
                copies: if copies.is_empty() {
                    seen.copies
                } else {
                    copies
                },
            };
            let kept = acted(&call::<PrepareChoose>(&setup, params)?)?;
            let _ = write!(said, "\n\n{kept}");
            if let Some(launch) = launch {
                let _ = write!(said, "\n{}", resume(&launch, false)?);
            }
            said
        }
        PrepareCommand::Never { project } => {
            let params = ChooseParams {
                repo: folder(&setup, project.as_deref())?,
                never: true,
                ..ChooseParams::default()
            };
            acted(&call::<PrepareChoose>(&setup, params)?)?
        }
        PrepareCommand::Retry { agent } => resume(&waiting(&agent)?.launch, false)?,
        PrepareCommand::Skip { agent } => resume(&waiting(&agent)?.launch, true)?,
        PrepareCommand::Stop { agent } => {
            let launch = waiting(&agent)?.launch;
            acted(&call::<PrepareCancel>(&setup, LaunchRef { launch })?)?
        }
        PrepareCommand::GiveUp { agent } => {
            let launch = waiting(&agent)?.launch;
            let params = LaunchRef {
                launch: launch.clone(),
            };
            let said = acted(&call::<PrepareAbandon>(&setup, params)?)?;
            launch::prepare::forget(&setup, &launch);
            said
        }
    };
    println!("{said}");
    Ok(())
}

/// `volee launch-prepared`: see [`launch::prepare::wait`].
pub(crate) fn wait(launch: &str) -> Result<()> {
    let setup = setup(&paths()?)?;
    let adapters = super::launch::adapters(&setup);
    launch::prepare::wait(&setup, launch, &adapters).map_err(anyhow::Error::msg)
}

/// The proposal, in words.
fn shown(seen: &Proposal) -> String {
    let mut out = format!("{} · {}", one_line(&seen.name), seen.repo.display());
    let mut part = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            let _ = write!(out, "\n\n{title}");
            for line in lines {
                let _ = write!(out, "\n  {}", one_line(&line));
            }
        }
    };
    let chosen = match &seen.choice {
        Choice::Unasked => "You have not said yet: its agents start without a preparation.",
        Choice::Agreed => "You agreed: this runs in each new worktree before its agent.",
        Choice::Changed(_) => "You agreed, and it changed since: its next agent waits for you.",
        Choice::Never => "You said never: its agents start as they are.",
    };
    part("WHAT YOU CHOSE", vec![chosen.to_owned()]);
    if let Choice::Changed(names) = &seen.choice {
        part("WHAT CHANGED", names.clone());
    }
    let commands = if seen.commands.is_empty() {
        vec!["(nothing: volee recognises no lock file)".to_owned()]
    } else {
        seen.commands.clone()
    };
    part("COMMANDS", commands);
    part(
        "SCRIPTS OF THE PROJECT THAT RUN WITH THEM",
        seen.scripts
            .iter()
            .map(|script| format!("{} · {}: {}", script.file, script.name, script.command))
            .collect(),
    );
    part("SETTINGS THEY OBEY", seen.settings.clone());
    let files = seen.offered.iter().chain(
        seen.copies
            .iter()
            .filter(|copy| !seen.offered.contains(*copy)),
    );
    part(
        "LOCAL FILES (git ignores them; names only)",
        files
            .map(|name| {
                let what = if seen.copies.contains(name) {
                    "copied"
                } else {
                    "not copied"
                };
                format!("{name} · {what}")
            })
            .collect(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_proposal_says_what_runs_and_only_names_files() {
        let text = shown(&Proposal {
            name: "app".to_owned(),
            commands: vec!["bun install\u{1b}[2J".to_owned()],
            offered: vec![".env.local".to_owned(), ".env".to_owned()],
            copies: vec![".env".to_owned()],
            choice: Choice::Changed(vec!["postinstall in package.json".to_owned()]),
            ..Proposal::default()
        });
        assert!(text.contains("WHAT CHANGED\n  postinstall in package.json"));
        assert!(text.contains("COMMANDS\n  bun install[2J"), "{text}");
        assert!(text.contains(".env.local · not copied\n  .env · copied"));
    }
}
