//! The `volee` command.
//!
//! A command-line program talks to its user through stdout and stderr, so
//! printing is allowed in this crate and only here.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod cmd;
mod connect;
mod hook_token;
mod resolve;
mod table;
mod text;

use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use volee_core::AgentId;
use volee_core::message::MessageKind;
use volee_core::mission::MissionKind;

/// See what your coding agents did and decide, with as little reading as the
/// risk allows.
#[derive(Debug, Parser)]
#[command(name = "volee", version = volee_core::LONG_VERSION, about, long_about = None)]
struct Cli {
    /// Without one, the terminal interface opens.
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show, create or check the configuration file.
    #[command(subcommand)]
    Config(ConfigCommand),
    /// Try the interface on an invented machine: the same screens and keys,
    /// with no daemon, no Claude Code and no quota. Nothing is written.
    Demo,
    /// Set volee up with the help of a Claude Code session: it asks how you
    /// work and proposes each change, which you run.
    Setup {
        /// Only print what was found: Claude Code, the multiplexer, the open
        /// sessions, the repositories and the hooks. Nothing is written.
        #[arg(long)]
        detect: bool,
        /// As JSON.
        #[arg(long, requires = "detect")]
        json: bool,
        /// The model of the session.
        #[arg(long, conflicts_with = "detect", default_value = volee_tui::launch::SETUP_MODEL)]
        model: String,
    },
    /// List, add or remove the repositories volee knows.
    #[command(subcommand)]
    Repos(ReposCommand),
    /// Start, stop or inspect the background daemon.
    #[command(subcommand)]
    Daemon(DaemonCommand),
    /// List the agents of the interface, the ones that need you first.
    Ls {
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// List the Claude Code sessions the daemon sees: state, repository,
    /// branch, how far the branch is from its base, and finished work with
    /// its diff summary.
    Agents {
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
        /// Include sessions whose process ended.
        #[arg(long)]
        all: bool,
    },
    /// Open the web interface (the decision inbox) in the browser.
    ///
    /// It prints a link whose fragment carries the access token, so the page
    /// can talk to the daemon. The link only works on this machine.
    Ui {
        /// Print the link without opening the browser.
        #[arg(long)]
        no_open: bool,
    },
    /// Show an agent's changes against the branch it started from.
    Diff {
        /// The agent: its name, short id or id.
        agent: String,
        /// The full patch instead of a summary by file.
        #[arg(long)]
        full: bool,
    },
    /// Write the hook settings that make Claude Code post its events to the
    /// daemon, and check that the daemon answers.
    Doctor {
        /// The git repository to write `.claude/settings.local.json` in;
        /// when absent, the current directory if it is a repository's root.
        #[arg(long, value_name = "DIR", conflicts_with = "user")]
        project: Option<std::path::PathBuf>,
        /// Write `~/.claude/settings.json` instead: every Claude Code session
        /// of this user then reports to the daemon.
        #[arg(long)]
        user: bool,
        /// Remove volee's hooks from that file instead of writing them.
        #[arg(long)]
        remove: bool,
    },
    /// List the hook events the daemon stored, oldest first.
    Events {
        /// Only this Claude Code session.
        #[arg(long, value_name = "ID")]
        session: Option<String>,
        /// Only the newest N events.
        #[arg(long, value_name = "N")]
        limit: Option<u32>,
        /// Print JSON, with each raw payload, instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Stop listing an agent that no longer runs; its sessions, worktree and
    /// branch stay as they are.
    Forget {
        /// The agent: its name, short id or id.
        agent: String,
    },
    /// Remove the worktree of an agent whose work landed; its branch is kept.
    Tidy {
        /// The agent: its name, short id or id.
        #[arg(required_unless_present = "all", conflicts_with = "all")]
        agent: Option<String>,
        /// Every agent volee launched whose evidence allows it.
        #[arg(long)]
        all: bool,
        /// Only say what would be removed and what kept.
        #[arg(long)]
        dry_run: bool,
    },
    /// Send messages to agents.
    #[command(subcommand)]
    Msg(MsgCommand),
    /// Summarize a mission's thread, or your thread with an agent, with a
    /// model. Off unless `summaries = true` under `[messages]`.
    Summary {
        /// A mission (title, short id or id) or an agent (name, short id or
        /// id).
        target: String,
    },
    /// Start, follow, abort or close missions across repositories.
    #[command(subcommand)]
    Mission(MissionCommand),
    /// Serve the MCP tools of an agent over stdio. Harnesses start this:
    /// with --agent for the agents volee launches, with --join to bring an
    /// agent of another harness (Codex CLI, Gemini CLI...) into volee.
    Mcp {
        /// The agent the server speaks for.
        #[arg(long, required_unless_present = "join", conflicts_with = "join")]
        agent: Option<AgentId>,
        /// Join volee as an agent of another harness, under this name. The
        /// same name, harness and directory find the same agent again.
        #[arg(long, value_name = "NAME")]
        join: Option<String>,
        /// With --join: the harness it runs in, such as codex or gemini-cli.
        #[arg(long, requires = "join", default_value = "other")]
        harness: String,
        /// With --join: an open mission to take part in (its title, short id
        /// or id), so that its members and this agent can write to each
        /// other.
        #[arg(long, requires = "join", conflicts_with = "agent")]
        mission: Option<String>,
    },
    /// Print the completion script of a shell (bash, elvish, fish,
    /// powershell or zsh); the installation guide says where to put it.
    Completions {
        /// The shell.
        shell: clap_complete::Shell,
    },
    /// Start a worker, a mission or a lead: in a new tab of the multiplexer
    /// this runs in, else in Claude Code's background.
    #[command(subcommand)]
    Launch(LaunchCommand),
    /// List the themes of the terminal interface, or choose one.
    #[command(subcommand)]
    Theme(ThemeCommand),
    /// Open a command in a pane beside this one, typed at a shell's prompt
    /// and not run: the person presses Enter.
    Propose {
        /// The command: one quoted line, or its words after `--`.
        #[arg(required = true, trailing_var_arg = true)]
        command: Vec<String>,
    },
    /// Called by the hooks of agents volee launched. Not for people.
    #[command(hide = true)]
    Hook {
        /// The hook event in kebab case, or `wait`.
        event: String,
        /// The agent the hook belongs to.
        #[arg(long)]
        agent: AgentId,
        /// For `wait`: how long to wait for a message, in seconds.
        #[arg(long, default_value_t = 3_600)]
        timeout: u64,
    },
}

#[derive(Debug, Subcommand)]
enum ThemeCommand {
    /// List the themes, the one in use marked with `*`.
    Ls,
    /// Choose a theme, as `T` does in the interface.
    Set {
        /// A theme of `theme ls`.
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum LaunchCommand {
    /// One task in one repository, in a worktree of its own.
    Worker {
        /// A repository of the configuration, or a directory.
        repository: String,
        /// The session's name and its worktree's.
        name: String,
        /// What it is asked to do.
        task: String,
        /// The mission it works for.
        #[arg(long)]
        mission: Option<String>,
        /// Claude Code's `--model`.
        #[arg(long)]
        model: Option<String>,
        /// Claude Code's `--effort`.
        #[arg(long)]
        effort: Option<String>,
    },
    /// An objective over several repositories, led by a coordinator.
    Mission {
        name: String,
        objective: String,
        /// A repository of the configuration, or a directory; repeatable.
        #[arg(long = "repo", value_name = "REPOSITORY", required = true)]
        repos: Vec<String>,
        /// The coordinator's model.
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        effort: Option<String>,
        /// The model of the workers it launches.
        #[arg(long)]
        worker_model: Option<String>,
        #[arg(long)]
        worker_effort: Option<String>,
    },
    /// The agent that hands out the work.
    Lead {
        name: String,
        /// What it starts with, if anything.
        task: Option<String>,
        /// Where it runs: a repository or a directory; this one when absent.
        #[arg(long = "repo", value_name = "REPOSITORY")]
        repo: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        effort: Option<String>,
        /// The model it gives what it launches; its own choice when absent.
        #[arg(long)]
        worker_model: Option<String>,
        #[arg(long)]
        worker_effort: Option<String>,
    },
}

impl From<LaunchCommand> for cmd::launch::Asked {
    fn from(command: LaunchCommand) -> Self {
        use volee_tui::launch::Kind;
        let asked = |kind, name, task| Self {
            kind,
            name,
            task,
            repos: Vec::new(),
            mission: None,
            model: None,
            effort: None,
            worker_model: None,
            worker_effort: None,
        };
        match command {
            LaunchCommand::Worker {
                repository,
                name,
                task,
                mission,
                model,
                effort,
            } => Self {
                repos: vec![repository],
                mission,
                model,
                effort,
                ..asked(Kind::Worker, name, task)
            },
            LaunchCommand::Mission {
                name,
                objective,
                repos,
                model,
                effort,
                worker_model,
                worker_effort,
            } => Self {
                repos,
                model,
                effort,
                worker_model,
                worker_effort,
                ..asked(Kind::Mission, name, objective)
            },
            LaunchCommand::Lead {
                name,
                task,
                repo,
                model,
                effort,
                worker_model,
                worker_effort,
            } => Self {
                repos: repo.into_iter().collect(),
                model,
                effort,
                worker_model,
                worker_effort,
                ..asked(Kind::Lead, name, task.unwrap_or_default())
            },
        }
    }
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    /// Print the path of the configuration file.
    Path,
    /// Write a commented example, unless the file exists. With --repo or
    /// --no-auto-review, write a file that says just that.
    Init {
        /// A repository to list; repeatable.
        #[arg(long = "repo", value_name = "DIR")]
        repos: Vec<std::path::PathBuf>,
        /// Do not review finished work on its own: it spends quota.
        #[arg(long)]
        no_auto_review: bool,
    },
    /// Check the file and summarize what it sets.
    Check,
}

#[derive(Debug, Subcommand)]
enum ReposCommand {
    /// List the repositories, and which file each one comes from.
    Ls,
    /// Add a repository to repos.json, beside config.lua.
    Add {
        /// A directory of the repository; its main checkout is listed.
        path: std::path::PathBuf,
    },
    /// Forget a repository added with `add`. One of config.lua stays.
    Rm {
        /// Its name, as `ls` prints it.
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum DaemonCommand {
    /// Run the daemon in the foreground.
    Run,
    /// Start the daemon in the background, if it is not running.
    Start,
    /// Stop the running daemon.
    Stop,
    /// Show whether the daemon runs, and its counters.
    Status,
    /// Start the daemon at login (a launchd agent on macOS, a systemd user
    /// unit on Linux), so that agents a reboot interrupted come back on
    /// their own.
    Install {
        /// Only print the file and where it would go.
        #[arg(long)]
        print: bool,
    },
    /// Stop starting the daemon at login.
    Uninstall,
}

#[derive(Debug, Subcommand)]
enum MsgCommand {
    /// Send a message from you to an agent.
    Send {
        /// The recipient: an agent's name, its short id (as the `ls` command prints it) or its id.
        to: String,
        /// The message.
        body: String,
        /// What the message is for.
        #[arg(long, value_enum, default_value_t = Kind::Note)]
        kind: Kind,
    },
    /// List the questions agents asked you that you have not answered, with
    /// the answers each one offers.
    Questions,
    /// Answer a question an agent asked you.
    Answer {
        /// The question: its id as `msg questions` prints it, or the agent
        /// that asked it.
        question: String,
        /// Your answer: the number or the words of one of the answers the
        /// question offers, or your own words.
        answer: String,
    },
}

#[derive(Debug, Subcommand)]
enum MissionCommand {
    /// Start a mission: one goal, carried out across one or more repositories.
    New {
        /// A short title.
        title: String,
        /// The goal, as the coordinator will read it.
        goal: String,
        /// A repository: a name from the configuration, or a directory.
        /// Repeat the option or separate names with commas.
        #[arg(long = "repo", short, required = true, value_delimiter = ',')]
        repos: Vec<String>,
        /// What the mission delivers.
        #[arg(long, value_enum, default_value_t = MissionKindArg::Change)]
        kind: MissionKindArg,
    },
    /// List the open missions of the interface.
    Ls {
        /// Include closed missions.
        #[arg(long)]
        all: bool,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Show a mission: its agents, the verdicts on its workers, and its thread.
    Show {
        /// The mission: its title, short id or id.
        mission: String,
    },
    /// Abort a mission. Its agents are told to stop; nothing is deleted.
    Abort {
        /// The mission: its title, short id or id.
        mission: String,
        /// Why, told to the agents.
        #[arg(long)]
        reason: Option<String>,
    },
    /// Close a mission once every worker delivered.
    Close {
        /// The mission: its title, short id or id.
        mission: String,
        /// Close it even if some workers have not delivered.
        #[arg(long)]
        force: bool,
    },
}

/// What a mission delivers.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum MissionKindArg {
    /// Branches and pull requests.
    Change,
    /// Reports.
    Analysis,
}

impl From<MissionKindArg> for MissionKind {
    fn from(kind: MissionKindArg) -> Self {
        match kind {
            MissionKindArg::Change => Self::Change,
            MissionKindArg::Analysis => Self::Analysis,
        }
    }
}

/// Message kinds a person sends from the command line.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum Kind {
    Note,
    Question,
    Answer,
    Contract,
    Alert,
}

impl From<Kind> for MessageKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Note => Self::Note,
            Kind::Question => Self::Question,
            Kind::Answer => Self::Answer,
            Kind::Contract => Self::Contract,
            Kind::Alert => Self::Alert,
        }
    }
}

/// The command line, called as the person calls it: in the usage lines,
/// `--help` and `--version`.
fn cli(name: &str) -> clap::Command {
    <Cli as CommandFactory>::command()
        .name(name.to_owned())
        .bin_name(name.to_owned())
}

fn main() -> ExitCode {
    let mut matches = cli(&cmd::name()).get_matches();
    let cli = match Cli::from_arg_matches_mut(&mut matches) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    };
    let Some(command) = cli.command else {
        return cmd::tui::run();
    };
    match command {
        // Hooks run dozens of times per turn: no async runtime, no logging setup.
        Command::Hook {
            event,
            agent,
            timeout,
        } => cmd::hook::run(&event, agent, timeout),
        Command::Config(command) => report(match command {
            ConfigCommand::Path => cmd::config::path(),
            ConfigCommand::Init {
                repos,
                no_auto_review,
            } => cmd::config::init(&repos, !no_auto_review),
            ConfigCommand::Check => cmd::config::check(),
        }),
        Command::Demo => cmd::tui::demo(),
        Command::Setup {
            detect,
            json,
            model,
        } => report(if detect {
            cmd::setup::detect(json)
        } else {
            cmd::setup::open(model)
        }),
        Command::Repos(command) => report(match command {
            ReposCommand::Ls => cmd::repos::list(),
            ReposCommand::Add { path } => cmd::repos::add(&path),
            ReposCommand::Rm { name } => cmd::repos::remove(&name),
        }),
        Command::Doctor {
            project,
            user,
            remove,
        } => report(cmd::doctor::run(&cmd::doctor::Options {
            project,
            user,
            remove,
        })),
        Command::Events {
            session,
            limit,
            json,
        } => report(cmd::events::run(session, limit, json)),
        Command::Ui { no_open } => report(cmd::ui::run(no_open)),
        Command::Launch(command) => cmd::launch::run(command.into()),
        Command::Propose { command } => cmd::launch::propose(&command),
        Command::Theme(ThemeCommand::Ls) => report(cmd::theme::list()),
        Command::Theme(ThemeCommand::Set { name }) => report(cmd::theme::set(&name)),
        command => async_main(command),
    }
}

/// Runs a command on a multi-threaded runtime and reports how it ended.
fn block_on(command: impl Future<Output = anyhow::Result<()>>) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{}: cannot start the async runtime: {error}", cmd::name());
            return ExitCode::FAILURE;
        }
    };
    report(runtime.block_on(command))
}

fn async_main(command: Command) -> ExitCode {
    block_on(async {
        match command {
            Command::Daemon(DaemonCommand::Run) => cmd::daemon::run().await,
            Command::Daemon(DaemonCommand::Start) => cmd::daemon::start().await,
            Command::Daemon(DaemonCommand::Stop) => cmd::daemon::stop().await,
            Command::Daemon(DaemonCommand::Status) => cmd::daemon::status().await,
            Command::Daemon(DaemonCommand::Install { print }) => cmd::login::install(print),
            Command::Daemon(DaemonCommand::Uninstall) => cmd::login::uninstall(),
            Command::Ls { json } => cmd::ls::run(json).await,
            Command::Agents { json, all } => cmd::agents::run(json, all).await,
            Command::Diff { agent, full } => cmd::agent::diff(&agent, full).await,
            Command::Forget { agent } => cmd::agent::forget(&agent).await,
            Command::Tidy {
                agent,
                all,
                dry_run,
            } => cmd::tidy::run(agent.as_deref(), all, dry_run).await,
            Command::Msg(MsgCommand::Send { to, body, kind }) => {
                cmd::msg::send(&to, body, kind.into()).await
            }
            Command::Msg(MsgCommand::Questions) => cmd::msg::questions().await,
            Command::Msg(MsgCommand::Answer { question, answer }) => {
                cmd::msg::answer(&question, &answer).await
            }
            Command::Mission(command) => mission(command).await,
            Command::Summary { target } => cmd::summary::run(&target).await,
            Command::Mcp {
                agent,
                join,
                harness,
                mission,
            } => match (agent, join) {
                (Some(agent), _) => cmd::mcp::run(agent).await,
                (None, Some(name)) => cmd::mcp::join(&name, &harness, mission.as_deref()).await,
                (None, None) => unreachable!("clap requires --agent or --join"),
            },
            Command::Completions { shell } => match completions(shell, &mut std::io::stdout()) {
                // The reader stopped early (`| head`): nothing to report.
                Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
                result => result.map_err(Into::into),
            },
            Command::Hook { .. }
            | Command::Demo
            | Command::Config(_)
            | Command::Setup { .. }
            | Command::Repos(_)
            | Command::Doctor { .. }
            | Command::Ui { .. }
            | Command::Launch(_)
            | Command::Propose { .. }
            | Command::Theme(_)
            | Command::Events { .. } => {
                unreachable!("these commands run without the async runtime")
            }
        }
    })
}

async fn mission(command: MissionCommand) -> anyhow::Result<()> {
    match command {
        MissionCommand::New {
            title,
            goal,
            repos,
            kind,
        } => {
            cmd::mission::new(cmd::mission::NewMission {
                title,
                goal,
                kind: kind.into(),
                repos,
            })
            .await
        }
        MissionCommand::Ls { all, json } => cmd::mission::list(all, json).await,
        MissionCommand::Show { mission } => cmd::mission::show(&mission).await,
        MissionCommand::Abort { mission, reason } => cmd::mission::abort(&mission, reason).await,
        MissionCommand::Close { mission, force } => cmd::mission::close(&mission, force).await,
    }
}

fn report(result: anyhow::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A refusal from the daemon is meant for people: its code is not.
            // Both texts may quote names and messages that agents wrote.
            let name = cmd::name();
            let said = match error.downcast_ref::<volee_proto::client::ClientError>() {
                Some(volee_proto::client::ClientError::Rpc(refusal)) => refusal.message.clone(),
                _ => format!("{error:#}"),
            };
            eprintln!("{name}: {}", text::printable(&said));
            ExitCode::FAILURE
        }
    }
}

/// Writes the completion script of `shell` for every command and option.
/// It is built in memory first: `clap_complete` panics on a failed write,
/// such as a pipe closed by `head`.
fn completions(shell: clap_complete::Shell, out: &mut dyn std::io::Write) -> std::io::Result<()> {
    let name = cmd::name();
    let mut command = cli(&name);
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut command, name, &mut script);
    out.write_all(&script)
}

#[cfg(test)]
mod tests {
    use super::{Cli, Command, cli};
    use clap::{CommandFactory, Parser};

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    /// The help of every command, as `name` shows it.
    fn helps(command: &mut clap::Command, all: &mut String) {
        all.push_str(&command.render_long_help().to_string());
        let subcommands: Vec<String> = command
            .get_subcommands()
            .map(|sub| sub.get_name().to_owned())
            .collect();
        for name in subcommands {
            if let Some(sub) = command.find_subcommand_mut(name) {
                helps(sub, all);
            }
        }
    }

    #[test]
    fn help_and_version_name_the_typed_command_and_the_build() {
        let mut command = cli("volee2");
        command.build();
        let mut all = String::new();
        helps(&mut command, &mut all);
        assert!(all.contains("Usage: volee2 doctor"), "{all}");
        assert!(!all.contains("`volee "), "{all}");
        assert!(!all.contains("Usage: volee "), "{all}");
        assert_eq!(
            command.render_version(),
            format!("volee2 {}\n", volee_core::LONG_VERSION)
        );
    }

    #[test]
    fn completions_cover_the_commands() {
        let cli = Cli::try_parse_from(["volee", "completions", "fish"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Completions {
                shell: clap_complete::Shell::Fish
            })
        ));
        let mut script = Vec::new();
        super::completions(clap_complete::Shell::Fish, &mut script).unwrap();
        let script = String::from_utf8(script).unwrap();
        for command in ["mission", "forget", "completions"] {
            assert!(script.contains(command), "{command}");
        }
    }

    fn parse(args: &[&str]) -> Command {
        Cli::try_parse_from(args).unwrap().command.unwrap()
    }

    #[test]
    fn agent_commands_take_an_agent_as_people_type_it() {
        assert!(
            Cli::try_parse_from(["volee"]).unwrap().command.is_none(),
            "no subcommand opens the interface"
        );
        assert!(matches!(
            parse(&["volee", "diff", "alpha"]),
            Command::Diff { agent, full: false } if agent == "alpha"
        ));
        assert!(matches!(
            parse(&["volee", "diff", "alpha", "--full"]),
            Command::Diff { full: true, .. }
        ));
        assert!(Cli::try_parse_from(["volee", "diff"]).is_err());
    }

    #[test]
    fn the_setup_commands_parse() {
        assert!(matches!(
            parse(&["volee", "setup", "--detect", "--json"]),
            Command::Setup {
                detect: true,
                json: true,
                ..
            }
        ));
        assert!(matches!(
            parse(&["volee", "setup"]),
            Command::Setup { detect: false, model, .. } if model == "sonnet"
        ));
        assert!(Cli::try_parse_from(["volee", "setup", "--json"]).is_err());
        assert!(Cli::try_parse_from(["volee", "setup", "--detect", "--model", "haiku"]).is_err());
        assert!(matches!(
            parse(&["volee", "repos", "add", "../web"]),
            Command::Repos(super::ReposCommand::Add { .. })
        ));
        assert!(matches!(
            parse(&["volee", "config", "init", "--repo", "a", "--repo", "b", "--no-auto-review"]),
            Command::Config(super::ConfigCommand::Init { repos, no_auto_review: true })
                if repos.len() == 2
        ));
    }

    #[test]
    fn tidy_takes_one_agent_or_all_of_them() {
        assert!(matches!(
            parse(&["volee", "tidy", "alpha"]),
            Command::Tidy { agent: Some(agent), all: false, dry_run: false } if agent == "alpha"
        ));
        assert!(matches!(
            parse(&["volee", "tidy", "--all", "--dry-run"]),
            Command::Tidy {
                agent: None,
                all: true,
                dry_run: true
            }
        ));
        assert!(Cli::try_parse_from(["volee", "tidy"]).is_err());
        assert!(Cli::try_parse_from(["volee", "tidy", "alpha", "--all"]).is_err());
        assert!(
            Cli::try_parse_from(["volee", "tidy", "alpha", "--force"]).is_err(),
            "there is no way to force a removal"
        );
    }

    #[test]
    fn mcp_serves_an_agent_volee_knows_or_joins_one() {
        let id = "ag_01jc5x8m3kq7v2c4b9e0f1g2h3";
        assert!(matches!(
            parse(&["volee", "mcp", "--agent", id]),
            Command::Mcp {
                agent: Some(_),
                join: None,
                ..
            }
        ));
        assert!(matches!(
            parse(&["volee", "mcp", "--join", "infra"]),
            Command::Mcp { agent: None, join: Some(name), harness, mission: None }
                if name == "infra" && harness == "other"
        ));
        assert!(matches!(
            parse(&[
                "volee", "mcp", "--join", "docs", "--harness", "gemini-cli", "--mission", "Invoicing",
            ]),
            Command::Mcp { join: Some(_), harness, mission: Some(mission), .. }
                if harness == "gemini-cli" && mission == "Invoicing"
        ));
        assert!(
            Cli::try_parse_from(["volee", "mcp"]).is_err(),
            "one or the other"
        );
        assert!(Cli::try_parse_from(["volee", "mcp", "--agent", id, "--join", "x"]).is_err());
        assert!(
            Cli::try_parse_from(["volee", "mcp", "--agent", id, "--mission", "x"]).is_err(),
            "only a joined agent picks its mission"
        );
    }
}
