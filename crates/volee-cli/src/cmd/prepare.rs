//! `volee prepare`: what prepares each new worktree of a project before its
//! agent (ADR 0053). The daemon refuses an agreement that comes from an agent.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use volee_proto::blocking;
use volee_proto::methods::Method;
use volee_proto::prepare::{
    Choice, ChooseParams, LaunchRef, LookParams, MAY_RUN, NO_SCRIPTS, NOT_WATCHED, Preparation,
    PrepareAbandon, PrepareCancel, PrepareChoose, PrepareLook, Proposal, ScriptLine, TRUST,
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
        /// What the worktree of this agent, which waits, would get.
        #[arg(long, value_name = "AGENT")]
        agent: Option<String>,
    },
    /// Agree to what prepares a project: its commands then run in each new
    /// worktree before the agent. The first call shows it and keeps nothing;
    /// `--shown` with what it gives agrees to that. Refused to an agent. volee
    /// asks again when any of it changes.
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
        /// What you read: the code given with it. Without it, it is only shown.
        #[arg(long, value_name = "CODE")]
        shown: Option<String>,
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

/// The project asked about, and the launch that waits when an agent is named.
fn place(
    setup: &Setup,
    project: Option<&str>,
    agent: Option<&str>,
) -> Result<(PathBuf, Option<String>)> {
    let waits = agent.map(waiting).transpose()?;
    let repo = match (&waits, project) {
        (Some(waits), None) => waits.repo.clone(),
        _ => folder(setup, project)?,
    };
    Ok((repo, waits.map(|waits| waits.launch)))
}

/// A preparation of an agent: what is said of it.
fn acted(acted: &volee_proto::act::Acted) -> Result<String> {
    if !acted.ok {
        bail!("{}", printable(&acted.message));
    }
    Ok(printable(&acted.message).into_owned())
}

#[allow(clippy::too_many_lines)] // One arm per command.
pub(crate) fn run(command: PrepareCommand) -> Result<()> {
    let paths = paths()?;
    start_daemon()?;
    let setup = setup(&paths)?;
    let resume = |launch: &str, without| {
        launch::prepare::resume(&setup, launch, without).map_err(anyhow::Error::msg)
    };
    let said = match command {
        PrepareCommand::Show { project, agent } => {
            let (repo, launch) = place(&setup, project.as_deref(), agent.as_deref())?;
            let seen = call::<PrepareLook>(&setup, LookParams { repo, launch })?;
            shown(&seen, false)
        }
        PrepareCommand::Agree {
            project,
            commands,
            copies,
            agent,
            shown: code,
        } => {
            let (repo, launch) = place(&setup, project.as_deref(), agent.as_deref())?;
            let look = LookParams {
                repo,
                launch: launch.clone(),
            };
            let mut seen = call::<PrepareLook>(&setup, look)?;
            let unread = !commands.is_empty() && write(&mut seen, &commands);
            if !copies.is_empty() {
                seen.copies.clone_from(&copies);
            }
            let mut said = shown(&seen, unread);
            let now = code_of(&seen);
            if code.as_deref() != Some(now.as_str()) {
                let again = again(
                    project.as_deref(),
                    &commands,
                    &copies,
                    agent.as_deref(),
                    &now,
                );
                let first = if code.is_some() {
                    "This is not what you read before: nothing is agreed to."
                } else {
                    "Nothing is agreed to yet."
                };
                let _ = write!(said, "\n\n{first} If you want exactly this:\n  {again}");
                println!("{said}");
                if code.is_some() {
                    bail!("the project changed since: read it again");
                }
                return Ok(());
            }
            let params = ChooseParams {
                repo: seen.repo,
                launch: launch.clone(),
                token: seen.token,
                never: false,
                commands: seen.commands,
                copies: seen.copies,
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

/// Stands for all that is shown, in a few letters to type again.
fn code_of(seen: &Proposal) -> String {
    let all = format!("{:?}", (&seen.token, &seen.commands, &seen.copies));
    volee_prepare::digest(all.as_bytes())[..12].to_owned()
}

/// The command that agrees to what was just shown.
fn again(
    project: Option<&str>,
    commands: &[String],
    copies: &[String],
    agent: Option<&str>,
    code: &str,
) -> String {
    let mut said = format!("{} prepare agree", super::name());
    if let Some(word) = project {
        let _ = write!(said, " {}", quoted(word));
    }
    let options = commands.iter().map(|word| ("--run", word.as_str()));
    let options = options.chain(copies.iter().map(|word| ("--copy", word.as_str())));
    for (option, word) in options.chain(agent.map(|word| ("--agent", word))) {
        let _ = write!(said, " {option} {}", quoted(word));
    }
    said + " --shown " + code
}

fn scripts(of: &[ScriptLine]) -> Vec<String> {
    of.iter()
        .map(|script| format!("{} · {}: {}", script.file, script.name, script.command))
        .collect()
}

/// A word as the shell takes it.
fn quoted(word: &str) -> String {
    format!("'{}'", one_line(word).replace('\'', "'\\''"))
}

/// Puts the commands the person wrote in the proposal, with what is known of them:
/// `true` when the scripts they run were not read.
fn write(seen: &mut Proposal, commands: &[String]) -> bool {
    if seen.commands == commands {
        return false;
    }
    seen.commands = commands.to_vec();
    if let Some(full) = seen.full.take_if(|full| full.commands == commands) {
        seen.scripts = full.scripts;
        seen.settings = full.settings;
        return false;
    }
    seen.scripts.clear();
    true
}

/// The proposal, in words. `unread`: see [`write()`].
fn shown(seen: &Proposal, unread: bool) -> String {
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
        scripts(&seen.scripts),
    );
    part(
        "FILES THAT CHANGE WHAT RUNS (volee asks again when one changes)",
        seen.settings.clone(),
    );
    let quiet = volee_prepare::run_no_script(&seen.commands);
    if unread && !quiet {
        part(MAY_RUN, scripts(&seen.installs));
    }
    if let Some(full) = seen.full.as_ref().filter(|_| quiet) {
        let mut said = vec![NO_SCRIPTS.to_owned()];
        said.extend(scripts(&full.scripts));
        let commands = full.commands.iter();
        let options: Vec<String> = commands
            .map(|one| format!("--run {}", quoted(one)))
            .collect();
        said.push(format!("To run them too: {}", options.join(" ")));
        part("INSTALL SCRIPTS", said);
    }
    let mut unseen = vec![NOT_WATCHED.to_owned()];
    unseen.extend((!quiet).then(|| TRUST.to_owned()));
    part("NOT WATCHED", unseen);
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
        let seen = Proposal {
            name: "app".to_owned(),
            commands: vec!["bun install\u{1b}[2J".to_owned()],
            offered: vec![".env.local".to_owned(), ".env".to_owned()],
            copies: vec![".env".to_owned()],
            choice: Choice::Changed(vec!["postinstall in package.json".to_owned()]),
            ..Proposal::default()
        };
        let text = shown(&seen, false);
        assert!(text.contains("WHAT CHANGED\n  postinstall in package.json"));
        assert!(text.contains("COMMANDS\n  bun install[2J"), "{text}");
        assert!(text.contains(".env.local · not copied\n  .env · copied"));
    }

    #[test]
    fn a_command_just_written_shows_the_scripts_it_may_run() {
        let one = |word: &str| vec![word.to_owned()];
        let script = ScriptLine {
            file: "package.json".to_owned(),
            name: "postinstall".to_owned(),
            command: "touch it".to_owned(),
        };
        let quiet = "npm ci --ignore-scripts";
        let read = Proposal {
            commands: one(quiet),
            quiet: true,
            installs: vec![script.clone()],
            full: Some(volee_proto::prepare::WithScripts {
                commands: one("npm ci"),
                scripts: vec![script],
                settings: Vec::new(),
            }),
            ..Proposal::default()
        };
        for (command, title) in [
            ("npm ci --no-audit", MAY_RUN),
            ("npm ci", "SCRIPTS OF THE PROJECT THAT RUN WITH THEM"),
            (quiet, "INSTALL SCRIPTS"),
        ] {
            let mut seen = read.clone();
            let unread = write(&mut seen, &one(command));
            let text = shown(&seen, unread);
            let said = text.split_once(title).expect(command).1;
            assert!(said.contains("postinstall: touch it"), "{text}");
        }
    }
}
