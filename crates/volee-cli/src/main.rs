//! The `volee` command.
//!
//! A command-line program talks to its user through stdout and stderr, so
//! printing is allowed in this crate and only here.
#![allow(clippy::print_stdout, clippy::print_stderr)]

/// Prints as the standard macros do, but goes on when nobody reads any more
/// (`volee ls | head`): they panic, and a command would stop halfway through
/// what it does. Declared before the modules, so that all of them use these.
macro_rules! println {
    ($($said:tt)*) => {{
        use ::std::io::Write as _;
        crate::text::printed(::std::writeln!(::std::io::stdout(), $($said)*))
    }};
}
macro_rules! print {
    ($($said:tt)*) => {{
        use ::std::io::Write as _;
        crate::text::printed(::std::write!(::std::io::stdout(), $($said)*))
    }};
}
macro_rules! eprintln {
    ($($said:tt)*) => {{
        use ::std::io::Write as _;
        crate::text::printed(::std::writeln!(::std::io::stderr(), $($said)*))
    }};
}

mod cmd;
mod connect;
mod hook_token;
mod table;
mod text;

use std::process::ExitCode;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use volee_proto::work::Change;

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
    /// work and proposes your projects and the role of each session; nothing is
    /// written until you validate it on the screen (`↵`, then `y`).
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
    /// Record the role of a session: lead, coordinator of a mission, worker,
    /// or on its own. Nothing is typed into the session and it is not moved.
    Link {
        /// The session: its id, the start of its id, or its name.
        session: String,
        #[command(subcommand)]
        role: LinkRole,
    },
    /// Merge the finished work of an agent, as `space g m` then `y` does. An
    /// agent is refused, unless it is a lead, for an agent under it.
    Merge {
        /// The agent: its name, or the start of its session id.
        agent: String,
        /// Check everything, say what would happen, and merge nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Read the change of an agent's branch as a pull request shows it: the
    /// tree of its files in reading order, with its groups and its counts;
    /// with --file, the diff of one of them. It only reads.
    Review(cmd::review::Asked),
    /// The language the AI writes to you in, and how volee knows it: your
    /// choice, or a guess and where it comes from. With a name, choose it;
    /// with --guess, take your choice back. volee itself stays in English.
    Language(cmd::language::LanguageAsked),
    /// Remove a worktree whose work landed, as `c` then `y` does in Worktrees.
    /// Its branch stays. An agent is refused, unless it is a lead, for the
    /// worktree of an agent under it.
    Tidy {
        /// The worktree: its path, its folder or its branch.
        worktree: String,
        /// Check everything, say what would happen, and remove nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Put away the work of stopped agents that nothing proves, as `s` then
    /// `y` does in Worktrees: each worktree goes, its branch always stays, and
    /// the Journal says how to take it up again. Each is judged on its own:
    /// one that is refused stops no other, and the exit code then is not
    /// zero. An agent is refused, unless it is a lead, for what is under it or
    /// under nobody.
    SetAside {
        /// The agents, or their worktrees (path, folder or branch).
        #[arg(required = true)]
        names: Vec<String>,
        /// Check everything, say what would go, and remove nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Move the branch of your mission to your last commit. For a worker that
    /// has a worktree beside the mission's, typed from its own session: nobody
    /// else delivers, and never into another branch. Refused, with what to
    /// do, when somebody delivered before you or is changing the same file.
    Deliver,
    /// Say that only the person's word unblocks you, and what you wait for.
    /// Typed by an agent, from its own session, right before it ends its turn:
    /// the person sees it, hears it, and answers from volee. For an agent that
    /// has no tool to ask a question with, and that volee lists: a session of
    /// Claude Code.
    Waits {
        /// What you wait for, in one line.
        #[arg(
            required_unless_present_any = ["over", "back"],
            conflicts_with_all = ["over", "back"]
        )]
        why: Option<String>,
        /// You no longer wait for what you said.
        #[arg(long, conflicts_with = "back")]
        over: bool,
        /// For the person: show again what this agent seemed to wait for, after
        /// you or volee set it aside. volee does not set that one aside again.
        #[arg(long, value_name = "AGENT")]
        back: Option<String>,
    },
    /// Show the person something and ask what they think, while you go on. Typed
    /// by an agent, from its own session: it returns at once, stops nothing, and
    /// the answer comes as a message. An opinion is never a permission: a push,
    /// a release, a deletion, a cost, or what you cannot go on without, you ask
    /// with your question tool.
    Feedback {
        /// What you show and what you would like to know, in 400 characters at
        /// most: the person may read it hours later.
        #[arg(required_unless_present = "over", conflicts_with = "over")]
        text: Option<String>,
        /// What to look at: an `http` or `https` address, or the path of a file.
        #[arg(long, value_name = "ADDRESS|FILE", conflicts_with = "over")]
        look: Option<String>,
        /// An answer to choose from, repeatable: none, or two to six. The person
        /// can always write their own.
        #[arg(long = "answer", value_name = "ANSWER", conflicts_with = "over")]
        answers: Vec<String>,
        /// A short name for the subject. Asked again on the same one, it
        /// replaces what you had asked; you have three open at most.
        #[arg(long, value_name = "SUBJECT")]
        about: Option<String>,
        /// Take back what you asked, with `--about` when you have several.
        #[arg(long)]
        over: bool,
    },
    /// Say that the action you do is done, and what came of it. Typed by the
    /// agent that does it, from its own session. The next one asked reaches it
    /// by itself; what it proposes waits for the person or the lead above. For
    /// the action of another agent: that lead, or you, with `--action`.
    Done {
        /// What came of it, in a few lines.
        result: String,
        /// A step you propose after it, in one line; repeatable.
        #[arg(long, value_name = "GOAL")]
        next: Vec<String>,
        /// The action: `<mission>/<number>`. Needed once you had several there,
        /// or when it is not your own.
        #[arg(long, value_name = "ACTION")]
        action: Option<String>,
        /// You are stuck on it after two failed tries: the words are what you
        /// tried and what you saw, in a few lines. The action is marked stuck,
        /// not done, and a fresh agent may be proposed with your lines.
        #[arg(long)]
        stuck: bool,
    },
    /// Say what is wrong in a repository, for its next version: it goes in the open
    /// mission of that version, or opens it with one agent. In a repository whose
    /// latest tag is no version, it opens a mission named after its subject.
    /// Any agent may type it, from another repository too: it gives it no other
    /// right there. It is not a fix request, which sends the author of a finished
    /// work back to it (`f` in the interface).
    Fix {
        /// The repository: its name in the configuration, or a path.
        repo: String,
        /// What is wrong, in words that are enough alone.
        words: String,
        /// The model of the agent that does it, when it starts one; chosen from the
        /// words without it.
        #[arg(long)]
        model: Option<String>,
        /// Its effort, the same way.
        #[arg(long)]
        effort: Option<String>,
    },
    /// Say that a worker of a mission is done: its session ends and its own
    /// worktree goes, with the branch volee made for it. Only when everything
    /// it did is in the branch of the mission, it rests, it asks nothing and
    /// nobody looks at it; else nothing is ended, and the reason is said. Its
    /// coordinator, the lead above it or you.
    Release {
        /// The worker: its name, or the start of its session id.
        worker: String,
        /// Only say whether it could be, and what would go.
        #[arg(long)]
        dry_run: bool,
        /// Its work was not delivered: this agent, or this branch, went on with
        /// it. Noted, and its worktree and branch stay. Its coordinator or you.
        #[arg(long, value_name = "WHO")]
        taken_by: Option<String>,
    },
    /// Answer the question an agent asked with its question tool, held in
    /// volee, as in the interface. An agent is refused, unless it is the lead
    /// above the one that asks and you let it (`lead = { answers = true }` in
    /// config.lua). Never a permission, which stays yours.
    Answer {
        /// The agent that asks: its name, or the start of its session id.
        agent: String,
        /// The question, by the id its report gives: an agent must say it.
        #[arg(long)]
        question: Option<String>,
        /// One answer per question, in order: the words, or the number of the
        /// choice.
        #[arg(required = true)]
        answers: Vec<String>,
    },
    /// Write to an agent, or to a mission (its coordinator), without opening
    /// its conversation, and say how far the message got. Nothing is typed in
    /// its terminal: a draft of yours stays there. An agent that works reads
    /// it at its next step, one that asks something once it is answered, and a
    /// stopped one is started again with it. An agent that calls this writes
    /// in its own name, and only to the agents under it.
    Tell {
        /// The agent: its name, or the start of its session id. A mission:
        /// its name, or `mission:<name>`.
        #[arg(required_unless_present_any = ["list", "take_back"])]
        to: Option<String>,
        /// The message; `-` reads it on the standard input.
        #[arg(required_unless_present_any = ["list", "take_back"])]
        message: Vec<String>,
        /// How many seconds to wait for the proof that it arrived.
        #[arg(long, default_value_t = 20)]
        wait: u64,
        /// List the last messages, and where each one is.
        #[arg(long, conflicts_with_all = ["to", "take_back"])]
        list: bool,
        /// With --list: print JSON.
        #[arg(long, requires = "list")]
        json: bool,
        /// Take back the message with this number, while volee still holds it.
        #[arg(long, value_name = "NUMBER", conflicts_with = "to")]
        take_back: Option<i64>,
    },
    /// Resume the agents a restart of the machine or a cut ended, each on its
    /// own conversation, in its directory. Nothing resumes by itself: without
    /// an agent, this lists them and says why each one ended. An agent you
    /// ended, one of a closed mission and finished work that landed are not
    /// there. Only you can call it, not an agent.
    Resume {
        /// The agent: its name, or the start of its session id.
        #[arg(conflicts_with = "all")]
        agent: Option<String>,
        /// Resume all those that were cut for sure; it says how many, and
        /// asks.
        #[arg(long)]
        all: bool,
        /// With --all: do not ask.
        #[arg(long, requires = "all")]
        yes: bool,
        /// Without an agent: print JSON.
        #[arg(long, conflicts_with_all = ["all", "agent"])]
        json: bool,
    },
    #[command(flatten)]
    One(OneAgent),
    /// List the agents of the interface, the ones that need you first.
    Ls {
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// List what volee finds wrong by itself: an agent that stopped with no
    /// report, a message not delivered, a question without an answer, a state
    /// something contradicts. It only looks: nothing is repaired.
    Anomalies {
        /// Print JSON, for a program or an agent that repairs.
        #[arg(long)]
        json: bool,
    },
    /// What each mission and each of its agents used: the tokens read in their
    /// transcripts, by kind and by model, and apart, what they weigh by list
    /// prices, an estimate. Without a mission, the open ones and the agents in
    /// none. Agents that left count; what could not be read is said. The first
    /// line is the share of your subscription that is used, and when it was read.
    Usage {
        /// This mission only, closed or not.
        mission: Option<String>,
        /// Let what waits for the limit of the subscription go on now: that of the
        /// mission, or everything until a window comes near again. For the person.
        #[arg(long, conflicts_with = "json")]
        let_go: bool,
        /// Print JSON, with every number whole.
        #[arg(long)]
        json: bool,
    },
    /// The reports volee makes for the agent above a worker or a coordinator.
    Report {
        #[command(subcommand)]
        action: ReportAction,
    },
    /// List the Claude Code sessions the daemon sees: state, repository,
    /// branch, how far the branch is from its base, and finished work with
    /// its diff summary. `agents setup|status|remove` wires the agents' hooks.
    #[command(args_conflicts_with_subcommands = true)]
    Agents {
        #[command(subcommand)]
        action: Option<AgentsCommand>,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
        /// Include sessions whose process ended.
        #[arg(long)]
        all: bool,
    },
    /// Check what volee needs: the programs, the configuration, Claude Code's
    /// hooks and the daemon. Writes nothing; `agents setup` writes the hooks.
    Doctor {
        /// The git repository whose hooks are checked; when absent, the one
        /// the current directory is in, if any.
        #[arg(long, value_name = "DIR", conflicts_with = "user")]
        project: Option<std::path::PathBuf>,
        /// Only the account's hooks (`~/.claude/settings.json`), no project's.
        #[arg(long)]
        user: bool,
        /// Take volee's hooks out of the project's settings (the account's
        /// with `--user`). The only thing `doctor` writes, when asked.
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
    /// List the missions: one goal over one or more repositories.
    #[command(subcommand)]
    Mission(MissionCommand),
    /// Serve the `ask_human` tool over stdio, for an agent of any harness
    /// (Codex CLI, Gemini CLI...) to ask you a question.
    Mcp {
        /// The name you read next to its questions. The same name, harness
        /// and directory find their answers again.
        #[arg(long, value_name = "NAME")]
        join: String,
        /// The harness it runs in, such as codex or gemini-cli.
        #[arg(long, default_value = "other")]
        harness: String,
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
    /// What prepares each new worktree of a project before its agent: see it,
    /// agree to it, and say what to do when it failed.
    #[command(subcommand)]
    Prepare(cmd::prepare::PrepareCommand),
    /// Waits for the worktree of a launch, then starts its agent; volee starts
    /// this itself.
    #[command(hide = true)]
    LaunchPrepared { launch: String },
    /// List the themes of the terminal interface, or choose one.
    #[command(subcommand)]
    Theme(ThemeCommand),
    /// The sound played when an agent needs you: see it, choose it, try it.
    #[command(subcommand)]
    Sound(SoundCommand),
    /// What volee does of good practice by itself: see it, choose it for
    /// everything, a project or a mission, and see what is no longer said.
    Practice {
        /// See it as it holds in this project.
        #[arg(long, global = true)]
        project: Option<String>,
        /// See it as it holds in this mission.
        #[arg(long, global = true)]
        mission: Option<String>,
        #[command(subcommand)]
        command: Option<PracticeCommand>,
    },
    /// Your own instructions per role (lead, coordinator, worker): where the
    /// files are and how long. They are read at each launch, yours first.
    Instructions {
        #[command(subcommand)]
        command: Option<InstructionsCommand>,
    },
    /// Open a command in a pane beside this one, typed at a shell's prompt
    /// and not run: the person presses Enter. With `--project <path>` (and
    /// `--ignore <path> --because <why>`), the whole list of projects for the
    /// setup screens instead: nothing is written until the person says so.
    Propose {
        /// The command: one quoted line, or its words after `--`.
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// The command an agent's hooks run (`hook <Event>`, written by `agents
    /// setup`); for the hooks of an earlier volee, nothing.
    #[command(hide = true)]
    Hook {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

/// What the hooks commands are asked.
#[derive(Debug, clap::Args)]
struct HooksArgs {
    /// Only this agent: claude, codex or opencode.
    #[arg(long, value_name = "AGENT")]
    agent: Option<String>,
    /// One project's settings instead of the account's: the git repository
    /// (the current directory without a value). Its main checkout's
    /// `.claude/settings.local.json` is the file.
    #[arg(long, value_name = "DIR", num_args = 0..=1, default_missing_value = ".")]
    project: Option<std::path::PathBuf>,
    /// Write nothing: say what would be done.
    #[arg(long)]
    dry_run: bool,
}

#[derive(Debug, Subcommand)]
enum ReportAction {
    /// Send now the reports volee holds for an agent because they ask it
    /// nothing: it is woken to read them, once.
    Now {
        /// The agent the reports are for: its name, or the start of its
        /// session id.
        agent: String,
    },
}

#[derive(Debug, Subcommand)]
enum AgentsCommand {
    /// Add volee's hooks to the settings of every agent found, at account
    /// level: its own entries only, safe to repeat. Running sessions take
    /// them at their next turn.
    Setup(HooksArgs),
    /// Say, for each agent, whether it is found and its hooks are in place.
    Status {
        #[command(flatten)]
        args: HooksArgs,
        /// Print JSON.
        #[arg(long)]
        json: bool,
    },
    /// Take volee's hooks out of the agents' settings, and nothing else.
    Remove(HooksArgs),
}

#[derive(Debug, Subcommand)]
enum ThemeCommand {
    /// List the themes, the one in use marked with `*`.
    Ls,
    /// Choose a theme, as `space u t` does in the interface.
    Set {
        /// A theme of `theme ls`.
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum PracticeCommand {
    /// Choose: `look_after` (volee does it), `propose` or `never`, for
    /// everything, or for `--project` or `--mission`.
    Set {
        /// `look_after`, `propose` or `never`.
        position: String,
        /// Set only this practice apart, by its name.
        #[arg(long)]
        only: Option<String>,
    },
    /// Take a choice away: the scope, or the practice set apart, follows what
    /// is above it again.
    Reset {
        /// Only this practice, by its name.
        #[arg(long)]
        only: Option<String>,
    },
    /// Have an advice said again, by its number in the list.
    GiveBack {
        /// Its number, as `{bin} practice` lists it.
        number: usize,
    },
}

#[derive(Debug, Subcommand)]
enum SoundCommand {
    /// What plays, for what, and which player.
    Status,
    /// List the system sounds you can name.
    Ls,
    /// Play the sound of a kind once, whatever it is switched on or off.
    Test {
        /// `question` (default), `permission`, `opinion` or `finished`.
        kind: Option<String>,
    },
    /// Choose a setting (`config.lua` wins over it): `enabled on|off`,
    /// `volume 0..100`, `name <sound or file>`, and
    /// `<question|permission|opinion|finished>.<enabled|name> <value>`.
    Set {
        /// The setting.
        key: String,
        /// Its value.
        value: String,
    },
}

// Its words in the help are those of the command.
#[derive(Debug, clap::Args)]
struct TuneArgs {
    /// The agent: its name, or the start of its session id.
    agent: String,
    /// Its model, as `claude --model` takes it.
    #[arg(long)]
    model: Option<String>,
    /// Its effort: low, medium, high, xhigh or max.
    #[arg(long)]
    effort: Option<String>,
    /// Its permission mode: manual, acceptEdits, auto or plan.
    #[arg(long, value_name = "MODE")]
    permission_mode: Option<String>,
    /// Whether its lead answers its questions for you.
    #[arg(long, value_name = "general|yes|no", value_parser = lead_answers)]
    lead_answers: Option<volee_proto::tune::Answers>,
    /// Agree to what runs with it and ends when it is stopped.
    #[arg(long)]
    yes: bool,
    /// Let go of the change that waits, or say that an agent not seen since it was
    /// stopped for a change is gone.
    #[arg(long, conflicts_with_all = ["model", "effort", "permission_mode", "lead_answers", "yes", "json"])]
    cancel: bool,
    /// Without a change: print JSON.
    #[arg(long)]
    json: bool,
}

/// `volee tune` (ADR 0067), `volee note` and `volee fresh` (ADR 0080).
async fn fresh(command: OneAgent) -> anyhow::Result<()> {
    match command {
        OneAgent::Tune(args) => tune(args).await,
        OneAgent::Note { words } => cmd::fresh::note(&words).await,
        OneAgent::Fresh { lead, back } => cmd::fresh::run(&lead, back).await,
        OneAgent::Rename { lead, name } => cmd::work::rename_lead(lead, name).await,
    }
}

async fn tune(args: TuneArgs) -> anyhow::Result<()> {
    if args.cancel {
        return cmd::tune::cancel(&args.agent).await;
    }
    let wanted = volee_proto::tune::Wanted {
        model: args.model,
        effort: args.effort,
        permission_mode: args.permission_mode,
        lead_answers: args.lead_answers,
    };
    cmd::tune::run(&args.agent, wanted, args.yes, args.json).await
}

/// What is asked about one agent: its settings, its notes, its conversation.
#[derive(Debug, Subcommand)]
enum OneAgent {
    /// Show the settings of an agent, or change them: it is stopped once it
    /// rests, and goes on with its conversation. A lead changes the model and
    /// the effort of the agents under it; the rest is yours.
    Tune(TuneArgs),
    /// For a lead, from its own session: keep in its notes what the person
    /// decided. The words go in its notes file and nowhere else; they are what
    /// it starts from if its conversation is replaced by a fresh one.
    Note {
        /// What to keep, or "nothing to keep".
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// Give a lead whose conversation has grown heavy a fresh one: same name,
    /// same role, same agents under it, from a handover volee writes. It is
    /// done once it rests and nothing waits; the earlier conversation is
    /// stopped, stays readable, and `--back` returns to it.
    Fresh {
        /// The lead, by its name or the start of its session id.
        lead: String,
        /// Go back to its earlier conversation, which is read again in full.
        #[arg(long)]
        back: bool,
    },
    /// Give a lead another name to show: only you. Its session, its role, its
    /// missions, its messages and its links stay as they are, and every name it
    /// had still means it. The name it was launched with takes the other one
    /// away. On a coordinator, it is its mission that gets the name.
    Rename {
        /// The lead, by any of its names or the start of its session id.
        lead: String,
        /// The new name: up to 40 letters, digits, `-`, `_` or `.`.
        name: String,
    },
}

#[derive(Debug, Subcommand)]
enum InstructionsCommand {
    /// The whole text an agent of that role would get now: yours, then volee's.
    Show {
        /// lead, coordinator or worker.
        role: String,
        /// The project it would work in.
        #[arg(long = "repo", value_name = "PROJECT")]
        repo: Option<String>,
    },
}

// What only the person chooses for an agent (ADR 0067).
#[derive(Debug, clap::Args)]
struct Chosen {
    /// Its permission mode, which only you choose: manual, acceptEdits, auto or plan.
    #[arg(long, value_name = "MODE", value_parser = volee_proto::tune::MODES)]
    permission_mode: Option<String>,
    /// Whether its lead answers its questions for you, which only you choose; as
    /// set for all when absent.
    #[arg(long, value_name = "yes|no", value_parser = yes_or_no)]
    lead_answers: Option<bool>,
    /// For a vague task: it first asks you its questions, each with the answer it
    /// advises, then works. Anybody may ask for this one.
    #[arg(long)]
    questions_first: bool,
}

#[derive(Debug, Subcommand)]
enum LaunchCommand {
    /// One task in one repository: the mission of that name, with one agent. With
    /// `--mission`, one more agent and one more action in an open mission.
    Worker {
        /// A repository of the configuration, or a directory.
        repository: String,
        /// The session's name and its worktree's.
        name: String,
        /// What it is asked to do.
        task: String,
        /// The open mission it works for.
        #[arg(long)]
        mission: Option<String>,
        /// Claude Code's `--model`; chosen from the words of the task without it.
        #[arg(long)]
        model: Option<String>,
        /// Claude Code's `--effort`, the same way.
        #[arg(long)]
        effort: Option<String>,
        /// Why it is another subject than an open mission, when volee is not
        /// sure: the person is asked, and nothing starts before they answer.
        #[arg(long, value_name = "WHY", conflicts_with = "mission")]
        because: Option<String>,
        #[command(flatten)]
        chosen: Chosen,
    },
    /// An objective over several repositories, led by a coordinator.
    Mission {
        /// The mission's name.
        name: String,
        /// What the mission is to achieve, as the coordinator is told it.
        objective: String,
        /// A repository of the configuration, or a directory; repeatable.
        #[arg(long = "repo", value_name = "REPOSITORY", required = true)]
        repos: Vec<String>,
        /// The coordinator's model.
        #[arg(long)]
        model: Option<String>,
        /// The coordinator's effort, Claude Code's `--effort`.
        #[arg(long)]
        effort: Option<String>,
        /// The model of the workers it launches.
        #[arg(long)]
        worker_model: Option<String>,
        /// The effort of the workers it launches.
        #[arg(long)]
        worker_effort: Option<String>,
        /// Why it is another subject than an open mission, when volee is not
        /// sure: the person is asked, and nothing starts before they answer.
        #[arg(long, value_name = "WHY")]
        because: Option<String>,
        #[command(flatten)]
        chosen: Chosen,
    },
    /// The agent that hands out the work.
    Lead {
        /// The lead's name.
        name: String,
        /// What it starts with, if anything.
        task: Option<String>,
        /// Where it runs: a repository or a directory; this one when absent.
        #[arg(long = "repo", value_name = "REPOSITORY")]
        repo: Option<String>,
        /// The lead's model, Claude Code's `--model`.
        #[arg(long)]
        model: Option<String>,
        /// The lead's effort, Claude Code's `--effort`.
        #[arg(long)]
        effort: Option<String>,
        /// The model it gives what it launches; its own choice when absent.
        #[arg(long)]
        worker_model: Option<String>,
        /// The effort it gives what it launches; its own choice when absent.
        #[arg(long)]
        worker_effort: Option<String>,
        /// Its permission mode, which only you choose: manual, acceptEdits, auto or plan.
        #[arg(long, value_name = "MODE", value_parser = volee_proto::tune::MODES)]
        permission_mode: Option<String>,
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
            permission_mode: None,
            lead_answers: None,
            questions_first: false,
            because: None,
        };
        match command {
            LaunchCommand::Worker {
                repository,
                name,
                task,
                mission,
                model,
                effort,
                because,
                chosen,
            } => Self {
                because,
                repos: vec![repository],
                mission,
                model,
                effort,
                permission_mode: chosen.permission_mode,
                lead_answers: chosen.lead_answers,
                questions_first: chosen.questions_first,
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
                because,
                chosen,
            } => Self {
                because,
                repos,
                permission_mode: chosen.permission_mode,
                lead_answers: chosen.lead_answers,
                questions_first: chosen.questions_first,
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
                permission_mode,
            } => Self {
                repos: repo.into_iter().collect(),
                permission_mode,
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
    /// List the settings you can change in volee, their value and where each
    /// comes from.
    Ls,
    /// Choose a setting: `config.lua` wins over it. An agent is refused. What
    /// decides, spends or warns asks for a terminal of yours, and who answers
    /// for you is chosen in the interface only.
    Set {
        /// Its name, as `ls` prints it.
        key: String,
        /// Its value, as `ls` prints it.
        value: String,
    },
    /// Put a setting back to its default.
    Reset {
        /// Its name, as `ls` prints it.
        key: String,
    },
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
    /// Declare the command that says whether work on a repository passes, or
    /// print the one declared. volee never runs it: it sees an agent run it
    /// from the root of its worktree, and says before a merge whether what is
    /// delivered is what it passed on.
    Check {
        /// The name of the repository, as `ls` prints it.
        name: String,
        /// The command, in one argument: "cargo test --workspace".
        command: Option<String>,
        /// Take the declaration back.
        #[arg(long, conflicts_with = "command")]
        none: bool,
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
    /// unit on Linux), so that it receives Claude Code's hooks without
    /// volee being opened first.
    Install {
        /// Only print the file and where it would go.
        #[arg(long)]
        print: bool,
    },
    /// Stop starting the daemon at login.
    Uninstall,
}

/// The roles `volee link` records.
#[derive(Debug, Subcommand)]
enum LinkRole {
    /// A lead: you talk to it, it starts the others.
    Lead,
    /// Linked to nothing; this is also how a session is unlinked.
    Alone,
    /// One task, of a mission (under its coordinator) or straight of a lead.
    #[command(group(clap::ArgGroup::new("of").required(true).args(["lead", "mission"])))]
    Worker {
        /// The lead it works for: its name or session id.
        #[arg(long)]
        lead: Option<String>,
        /// The mission it works for: its name.
        #[arg(long)]
        mission: Option<String>,
    },
    /// The coordinator of a mission, new or not.
    #[command(alias = "coordinator")]
    Mission {
        /// The mission's name.
        name: String,
        /// The lead it reports to: its name or session id.
        #[arg(long)]
        lead: Option<String>,
        /// What the mission is for.
        #[arg(long)]
        objective: Option<String>,
    },
}

impl From<LinkRole> for volee_proto::roles::Role {
    fn from(role: LinkRole) -> Self {
        match role {
            LinkRole::Lead => Self::Lead,
            LinkRole::Alone => Self::Alone,
            LinkRole::Worker { lead, mission } => Self::Worker { mission, lead },
            LinkRole::Mission {
                name,
                lead,
                objective,
            } => Self::Coordinator {
                mission: name,
                objective,
                lead,
            },
        }
    }
}

/// Who does an action.
#[derive(Debug, clap::Args)]
pub(crate) struct Who {
    /// The model that does it: an agent on another one is replaced by a new one,
    /// as the model of a session never changes.
    #[arg(long)]
    model: Option<String>,
    /// The effort, the same way.
    #[arg(long)]
    effort: Option<String>,
    /// It cannot wait: a new agent does it beside the one at work.
    #[arg(long)]
    now: bool,
}

#[derive(Debug, Subcommand)]
enum MissionCommand {
    /// List the open missions.
    Ls {
        /// Include closed missions.
        #[arg(long)]
        all: bool,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Show what a mission has to do: each action, who asked or proposed it, its
    /// state and its result.
    Show {
        /// The mission's name.
        mission: String,
        /// Print the mission as JSON.
        #[arg(long)]
        json: bool,
    },
    /// The launches that wait for you, in one list. Is it another subject than an
    /// open mission? Then open it, or join it to that one. Does it name effort max,
    /// or the strongest model for ordinary work? Then choose. Only you answer.
    #[command(name = "choose", visible_alias = "beside")]
    Beside {
        /// The number of the launch; all of them when absent.
        request: Option<u32>,
        /// What becomes of it: one of the answers it is listed with.
        #[arg(requires = "request")]
        becomes: Option<cmd::beside::Becomes>,
        /// The mission it joins, when there are several.
        #[arg(requires = "becomes")]
        mission: Option<String>,
        /// Print JSON instead.
        #[arg(long)]
        json: bool,
    },
    /// Ask for one more thing in a mission: an action. It starts when its agent
    /// is free. Its coordinator, the lead above it or you.
    Ask {
        /// The mission's name.
        mission: String,
        /// What is wanted: its first line is the goal.
        words: String,
        #[command(flatten)]
        who: Who,
    },
    /// Start an action that waits, asked or proposed. The release of a version
    /// only starts so: the lead above the mission, or you.
    Start {
        /// The mission's name.
        mission: String,
        /// The number of the action.
        action: u32,
        /// Release a version whose tests are not known to pass.
        #[arg(long)]
        untested: bool,
        #[command(flatten)]
        who: Who,
    },
    /// Take an action that is not done out of the list. The release of a version
    /// goes back to waiting, and the list opens again.
    Drop {
        /// The mission's name.
        mission: String,
        /// The number of the action.
        action: u32,
    },
    /// Put an action that did not start before another, or last.
    Move {
        /// The mission's name.
        mission: String,
        /// The number of the action.
        action: u32,
        /// The number of the one it goes before; last without it.
        #[arg(long, value_name = "ACTION")]
        before: Option<u32>,
    },
    /// Hand an agent over to another mission, with the commits it still holds
    /// and that its own mission did not deliver. No commit moves: the agent
    /// becomes a worker of the other mission and delivers them there itself,
    /// by its own delivery. For you, or a lead above both missions.
    Handover {
        /// The agent: its name, its session or the start of it.
        agent: String,
        /// The mission its work goes to. Without one, the only mission of the
        /// same repository that can take it.
        mission: Option<String>,
        /// Take it back: the agent is a worker of its first mission again.
        /// Nothing is undone in git.
        #[arg(long, conflicts_with = "mission")]
        back: bool,
        /// Only say what would be done.
        #[arg(long)]
        dry_run: bool,
    },
    /// Take an action out of its mission: into a mission of its own, or into
    /// another open one of the same project. What volee joined by mistake leaves
    /// this way, and what it opened beside another comes back. Not started, it
    /// moves. At work in a folder of its own, its agent goes along. Mixed with
    /// the work of its mission, the commits are listed and every branch stays as
    /// it is. For you, or a lead above both missions once you agreed.
    Split {
        /// The action: its mission and its number, as in `landing/3`.
        #[arg(value_name = "MISSION/NUMBER")]
        action: String,
        /// The open mission it goes to. Without one, a new mission opens.
        #[arg(long, value_name = "MISSION")]
        into: Option<String>,
    },
    /// Start a fresh coordinator above the agents of a mission that has none:
    /// you, or the lead above it. Nobody is stopped: its agents go on, and are
    /// told once, at their next step, that they report to it. It starts in
    /// Claude Code's background, from what volee knows of the mission.
    Coordinate {
        /// The mission, by any of its names.
        mission: String,
        /// The way back: the mission is again under whoever asked for it. Its
        /// agents are told once; the coordinator is told that it coordinates
        /// nothing any more, and stays until you end it.
        #[arg(long)]
        back: bool,
        /// The coordinator's model, Claude Code's `--model`.
        #[arg(long, conflicts_with = "back")]
        model: Option<String>,
        /// The coordinator's effort, Claude Code's `--effort`.
        #[arg(long, conflicts_with = "back")]
        effort: Option<String>,
    },
    /// Give a mission another name to show: you, or the lead above it. Its agents,
    /// its branch, its folder and its journal stay as they are, and every name it
    /// had still means it. The name it was opened with takes the other one away.
    Rename {
        /// The mission, by any of its names.
        mission: String,
        /// The new name: up to 40 letters, digits, `-`, `_` or `.`.
        name: String,
    },
    /// Change the number of the version a mission prepares, until its release, or
    /// make it the mission of that version when it prepares none: `fix` finds it
    /// then. That is for you or the lead above it. The name and the branch of the
    /// mission stay.
    Version {
        /// The mission's name.
        mission: String,
        /// The number: `x.y.z`.
        number: String,
    },
    /// Close a mission, as `space a c` does: refused while a worker of it is
    /// working or waits for you; its finished agents are stopped, a worker's
    /// worktree is removed only when its work landed, with the local branch
    /// volee created for it; every other branch stays. The programs proven to
    /// be left by its agents are asked to quit.
    Close {
        /// The mission's name.
        name: String,
        /// The line to keep with it; the first line of its objective when
        /// absent.
        #[arg(long)]
        summary: Option<String>,
        /// Say what it would stop, tidy and keep; change nothing.
        #[arg(long)]
        dry_run: bool,
        /// Print JSON.
        #[arg(long)]
        json: bool,
        /// Remove this worktree even though it holds files git ignores that
        /// nothing else keeps (the report names them, with the word to give
        /// here: its folder, branch or a worker's name). Repeatable. Closing
        /// the mission is not consent to lose them.
        #[arg(long = "remove", value_name = "WORKTREE")]
        remove: Vec<String>,
        /// Close past a coordinator that Claude Code lists as working although
        /// it ended its turn and every worker has finished. The refusal says
        /// when this applies; an agent really at work always blocks.
        #[arg(long)]
        frozen: bool,
        /// Drop these actions, asked and not done: their numbers, with commas.
        /// The refusal names them; one that is not named here still blocks.
        #[arg(long, value_name = "NUMBERS", value_delimiter = ',')]
        undone: Vec<u32>,
        /// Close it only when it is entirely over: refuse, and change nothing,
        /// as soon as a worktree would stay, an agent would be left, an action
        /// is not done or a consent is needed. What volee runs when it closes
        /// a finished mission by itself.
        #[arg(long, conflicts_with_all = ["remove", "frozen", "undone"])]
        finished: bool,
        /// With `--finished`: refuse also when an agent would have to be
        /// stopped.
        #[arg(long, requires = "finished")]
        stop_nobody: bool,
        /// With `--finished`: when the mission was last seen to move, in
        /// milliseconds since the Unix epoch. An agent that moved or was written
        /// to since is not stopped. volee gives it.
        #[arg(long, requires = "finished", value_name = "MILLISECONDS", hide = true)]
        quiet_since: Option<i64>,
    },
}

/// The command line, called as the person calls it: in the usage lines,
/// `--help` and `--version`.
fn cli(name: &str) -> clap::Command {
    <Cli as CommandFactory>::command()
        .name(name.to_owned())
        .bin_name(name.to_owned())
}

/// Reads `general`, `yes` or `no`.
fn lead_answers(word: &str) -> Result<volee_proto::tune::Answers, String> {
    use volee_proto::tune::Answers;
    match word {
        "general" => Ok(Answers::General),
        "yes" => Ok(Answers::Yes),
        "no" => Ok(Answers::No),
        _ => Err("general, yes or no".to_owned()),
    }
}

/// Reads `yes` or `no`.
fn yes_or_no(word: &str) -> Result<bool, String> {
    match word {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err("yes or no".to_owned()),
    }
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
        Command::Hook { args } => cmd::hook::run(&args),
        Command::Config(command) => report(match command {
            ConfigCommand::Path => cmd::config::path(),
            ConfigCommand::Init {
                repos,
                no_auto_review,
            } => cmd::config::init(&repos, !no_auto_review),
            ConfigCommand::Check => cmd::config::check(),
            ConfigCommand::Ls => cmd::settings::list(),
            ConfigCommand::Set { key, value } => cmd::settings::set(&key, &value),
            ConfigCommand::Reset { key } => cmd::settings::reset(&key),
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
            ReposCommand::Check {
                name,
                command,
                none,
            } => cmd::repos::check(&name, command.as_deref(), none),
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
        Command::Launch(command) => cmd::launch::run(command.into()),
        Command::Propose { command } => cmd::launch::propose(&command),
        Command::Prepare(command) => report(cmd::prepare::run(command)),
        Command::LaunchPrepared { launch } => report(cmd::prepare::wait(&launch)),
        Command::Theme(ThemeCommand::Ls) => report(cmd::theme::list()),
        Command::Theme(ThemeCommand::Set { name }) => report(cmd::theme::set(&name)),
        Command::Instructions { command: None } => report(cmd::instructions::list()),
        Command::Instructions {
            command: Some(InstructionsCommand::Show { role, repo }),
        } => report(cmd::instructions::show(&role, repo.as_deref())),
        Command::Practice {
            project,
            mission,
            command,
        } => report(
            cmd::practice::scope(project, mission).and_then(|scope| match command {
                None => cmd::practice::show(&scope),
                Some(PracticeCommand::Set { position, only }) => {
                    cmd::practice::set(Some(&position), scope, only)
                }
                Some(PracticeCommand::Reset { only }) => cmd::practice::set(None, scope, only),
                Some(PracticeCommand::GiveBack { number }) => cmd::practice::give_back(number),
            }),
        ),
        Command::Sound(SoundCommand::Status) => report(cmd::sound::status()),
        Command::Sound(SoundCommand::Ls) => {
            cmd::sound::list();
            ExitCode::SUCCESS
        }
        Command::Sound(SoundCommand::Test { kind }) => report(cmd::sound::test(kind.as_deref())),
        Command::Sound(SoundCommand::Set { key, value }) => report(cmd::sound::set(&key, &value)),
        Command::One(command) => block_on(fresh(command)),
        Command::Review(asked) => block_on(cmd::review::run(asked)),
        Command::Language(asked) => report(cmd::language::run(&asked)),
        command => async_main(command),
    }
}

fn hooks_options(args: HooksArgs, json: bool) -> cmd::agent_hooks::Options {
    cmd::agent_hooks::Options {
        agent: args.agent,
        project: args.project,
        dry_run: args.dry_run,
        json,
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

/// `volee mission ...`.
async fn mission(what: MissionCommand) -> anyhow::Result<()> {
    match what {
        MissionCommand::Ls { all, json } => cmd::mission::list(all, json).await,
        MissionCommand::Show { mission, json } => cmd::work::show(mission, json).await,
        MissionCommand::Beside {
            request,
            becomes,
            mission,
            json,
        } => cmd::beside::beside(request, becomes, mission, json).await,
        MissionCommand::Ask {
            mission,
            words,
            who,
        } => {
            let what = Change::Ask {
                words,
                model: who.model,
                effort: who.effort,
                now: who.now,
            };
            cmd::work::act(mission, what).await
        }
        MissionCommand::Start {
            mission,
            action: id,
            untested,
            who,
        } => {
            let what = Change::Start {
                id,
                untested,
                model: who.model,
                effort: who.effort,
                now: who.now,
            };
            cmd::work::act(mission, what).await
        }
        MissionCommand::Drop { mission, action } => {
            cmd::work::act(mission, Change::Drop { id: action }).await
        }
        MissionCommand::Move {
            mission,
            action: id,
            before,
        } => cmd::work::act(mission, Change::Move { id, before }).await,
        MissionCommand::Rename { mission, name } => cmd::work::rename(mission, name).await,
        MissionCommand::Handover {
            agent,
            mission,
            back,
            dry_run,
        } => cmd::mission::handover(agent, mission, back, dry_run).await,
        MissionCommand::Split { action, into } => cmd::work::split(&action, into).await,
        MissionCommand::Coordinate {
            mission,
            back,
            model,
            effort,
        } => cmd::mission::coordinate(mission, back, model, effort).await,
        MissionCommand::Version { mission, number } => {
            cmd::work::act(mission, Change::Version { number }).await
        }
        MissionCommand::Close {
            name,
            summary,
            dry_run,
            json,
            remove,
            frozen,
            undone,
            finished,
            stop_nobody,
            quiet_since,
        } => {
            let finished = finished.then_some(volee_tui::close::finished::Asked {
                stops: !stop_nobody,
                quiet_since,
            });
            let how = cmd::mission::How {
                summary,
                dry_run,
                json,
                remove,
                frozen,
                undone,
                finished,
            };
            cmd::mission::close(name, how).await
        }
    }
}

async fn daemon(what: DaemonCommand) -> anyhow::Result<()> {
    match what {
        DaemonCommand::Run => cmd::daemon::run().await,
        DaemonCommand::Start => cmd::daemon::start().await,
        DaemonCommand::Stop => cmd::daemon::stop().await,
        DaemonCommand::Status => cmd::daemon::status().await,
        DaemonCommand::Install { print } => cmd::login::install(print),
        DaemonCommand::Uninstall => cmd::login::uninstall(),
    }
}

#[allow(clippy::too_many_lines)] // One arm per command.
fn async_main(command: Command) -> ExitCode {
    block_on(async {
        match command {
            Command::Daemon(what) => daemon(what).await,
            Command::Link { session, role } => cmd::link::run(session, role.into()).await,
            Command::Merge { agent, dry_run } => cmd::lead_acts::merge(agent, dry_run).await,
            Command::Tidy { worktree, dry_run } => cmd::lead_acts::tidy(worktree, dry_run).await,
            Command::SetAside { names, dry_run } => cmd::lead_acts::set_aside(names, dry_run).await,
            Command::Release {
                worker,
                dry_run,
                taken_by,
            } => cmd::lead_acts::release(worker, dry_run, taken_by).await,
            Command::Deliver => cmd::lead_acts::deliver().await,
            Command::Fix {
                repo,
                words,
                model,
                effort,
            } => cmd::work::fix(repo, words, model, effort).await,
            Command::Waits { why, back, .. } => cmd::lead_acts::waits(why, back).await,
            Command::Feedback {
                text,
                look,
                answers,
                about,
                over: _,
            } => cmd::feedback::run(text, look, answers, about).await,
            Command::Done {
                result,
                next,
                action,
                stuck,
            } => cmd::work::done(result, next, action, stuck).await,
            Command::Answer {
                agent,
                question,
                answers,
            } => cmd::answer::run(agent, question, answers).await,
            Command::Tell {
                list: true, json, ..
            } => cmd::tell::list(json).await,
            Command::Tell {
                take_back: Some(id),
                ..
            } => cmd::tell::take_back(id).await,
            Command::Tell {
                to, message, wait, ..
            } => cmd::tell::send(to.unwrap_or_default(), message, wait).await,
            Command::Resume {
                agent,
                all,
                yes,
                json,
            } => cmd::resume::run(agent, all, yes, json).await,
            Command::Anomalies { json } => cmd::anomalies::run(json).await,
            Command::Usage {
                mission,
                let_go: true,
                ..
            } => cmd::usage::let_go(mission).await,
            Command::Usage { mission, json, .. } => cmd::usage::run(mission, json).await,
            Command::Report {
                action: ReportAction::Now { agent },
            } => cmd::tell::reports_now(agent).await,
            Command::Ls { json } => cmd::ls::run(json).await,
            Command::Agents {
                action: None,
                json,
                all,
            } => cmd::agents::run(json, all).await,
            Command::Agents {
                action: Some(action),
                ..
            } => match action {
                AgentsCommand::Setup(args) => cmd::agent_hooks::setup(&hooks_options(args, false)),
                AgentsCommand::Status { args, json } => {
                    cmd::agent_hooks::status(&hooks_options(args, json))
                }
                AgentsCommand::Remove(args) => {
                    cmd::agent_hooks::remove(&hooks_options(args, false))
                }
            },
            Command::Mission(what) => mission(what).await,
            Command::Mcp { join, harness } => cmd::mcp::join(&join, &harness).await,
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
            | Command::Launch(_)
            | Command::Propose { .. }
            | Command::Prepare(_)
            | Command::LaunchPrepared { .. }
            | Command::Theme(_)
            | Command::Sound(_)
            | Command::Practice { .. }
            | Command::Instructions { .. }
            | Command::Review(_)
            | Command::Language(_)
            | Command::Events { .. }
            | Command::One(_) => unreachable!("these commands run without the async runtime"),
        }
    })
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
            let inherited = inherited();
            if (inherited || std::env::var_os("CLAUDECODE").is_some())
                && let Some(hint) = in_a_terminal(&said, &name, inherited, std::env::args().skip(1))
            {
                eprintln!("{hint}");
            }
            ExitCode::FAILURE
        }
    }
}

/// What the person does when they typed a command of theirs with `!` in Claude
/// Code, where it is the agent's (ADR 0059): the same one, in a terminal.
/// When it is `inherited`, this is a terminal already, that names an agent.
fn in_a_terminal(
    said: &str,
    name: &str,
    inherited: bool,
    args: impl Iterator<Item = String>,
) -> Option<String> {
    if !said.contains("refused:") || !said.to_lowercase().contains("the person") {
        return None;
    }
    let mut words = vec![name.to_owned()];
    words.extend(args.map(|arg| volee_mux::shell::quote(&arg)));
    let words = text::printable(&words.join(" ")).into_owned();
    if inherited {
        return Some(format!(
            "This terminal names an agent (CLAUDE_CODE_SESSION_ID), as one an agent opened does. \
             If you are the person:\n  env -u CLAUDE_CODE_SESSION_ID {words}"
        ));
    }
    Some(format!(
        "In Claude Code this command is the agent's, also typed with `!`. If you are the person, \
         run it in a terminal of yours:\n  {words}"
    ))
}

/// Whether this runs in a terminal whose environment names an agent. What an
/// agent runs with a tool has the name and no terminal.
fn inherited() -> bool {
    std::env::var_os("CLAUDE_CODE_SESSION_ID").is_some_and(|id| !id.is_empty())
        && std::fs::File::open("/dev/tty").is_ok()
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
    fn a_refusal_inside_claude_code_gives_the_command_for_a_terminal() {
        use crate::in_a_terminal;

        let args = || {
            ["answer", "api", "it's blue"]
                .map(str::to_owned)
                .into_iter()
        };
        let said = "refused: api is not under you. The person writes to any agent";
        let hint = in_a_terminal(said, "volee", false, args()).unwrap();
        assert!(hint.ends_with(r"volee answer api 'it'\''s blue'"), "{hint}");
        let hint = in_a_terminal(said, "volee", true, args()).unwrap();
        assert!(
            hint.contains("\n  env -u CLAUDE_CODE_SESSION_ID volee answer api"),
            "{hint}"
        );
        assert_eq!(
            in_a_terminal("no agent is called api", "volee", false, args()),
            None
        );
    }

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    /// Every subcommand, argument and option, however deep, says what it is
    /// for. Hidden ones are skipped; clap's own `help` and `version` are
    /// generated with text.
    fn undocumented(command: &clap::Command, path: &str, found: &mut Vec<String>) {
        for arg in command.get_arguments() {
            if arg.is_hide_set() || matches!(arg.get_id().as_str(), "help" | "version") {
                continue;
            }
            if arg
                .get_help()
                .is_none_or(|h| h.to_string().trim().is_empty())
            {
                found.push(format!("{path} argument `{}`", arg.get_id()));
            }
        }
        for sub in command.get_subcommands() {
            if sub.is_hide_set() || sub.get_name() == "help" {
                continue;
            }
            let path = format!("{path} {}", sub.get_name());
            if sub
                .get_about()
                .is_none_or(|a| a.to_string().trim().is_empty())
            {
                found.push(format!("{path} (subcommand)"));
            }
            undocumented(sub, &path, found);
        }
    }

    #[test]
    fn every_argument_and_subcommand_has_help_text() {
        let mut found = Vec::new();
        undocumented(&Cli::command(), "volee", &mut found);
        assert!(found.is_empty(), "no help text for:\n{}", found.join("\n"));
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
        let mut command = cli("volee-dev");
        command.build();
        let mut all = String::new();
        helps(&mut command, &mut all);
        assert!(all.contains("Usage: volee-dev doctor"), "{all}");
        assert!(!all.contains("`volee "), "{all}");
        assert!(!all.contains("Usage: volee "), "{all}");
        assert_eq!(
            command.render_version(),
            format!("volee-dev {}\n", volee_core::LONG_VERSION)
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
        for command in ["mission", "repos", "completions"] {
            assert!(script.contains(command), "{command}");
        }
    }

    fn parse(args: &[&str]) -> Command {
        Cli::try_parse_from(args).unwrap().command.unwrap()
    }

    #[test]
    fn review_reads_a_tree_or_one_file() {
        let Command::Review(tree) = parse(&["volee", "review", "invoices", "--all"]) else {
            panic!("not a review");
        };
        assert_eq!(
            (tree.agent.as_str(), tree.file, tree.all, tree.offset),
            ("invoices", None, true, 0)
        );
        let one = [
            "volee", "review", "invoices", "--file", "src/a.rs", "--json", "--offset", "2000",
            "--lines", "0",
        ];
        let Command::Review(file) = parse(&one) else {
            panic!("not a review");
        };
        assert_eq!(
            (file.file.as_deref(), file.json, file.offset, file.lines),
            (Some("src/a.rs"), true, 2000, Some(0))
        );
        // What only means something for one file.
        assert!(Cli::try_parse_from(["volee", "review", "a", "--offset", "3"]).is_err());
        assert!(Cli::try_parse_from(["volee", "review", "a", "--file", "x", "--all"]).is_err());
    }

    #[test]
    fn review_approves_or_takes_it_back_never_both() {
        let Command::Review(approve) = parse(&["volee", "review", "cart-totals", "--approve"])
        else {
            panic!("not a review");
        };
        assert!(approve.approve && !approve.approve_back);
        let Command::Review(back) = parse(&["volee", "review", "cart-totals", "--approve-back"])
        else {
            panic!("not a review");
        };
        assert!(back.approve_back && !back.approve);
        for more in ["--approve-back", "--all", "--parts"] {
            let both = ["volee", "review", "cart-totals", "--approve", more];
            assert!(Cli::try_parse_from(both).is_err(), "{more}");
        }
    }

    #[test]
    fn no_subcommand_opens_the_interface() {
        assert!(Cli::try_parse_from(["volee"]).unwrap().command.is_none());
    }

    #[test]
    fn an_opinion_is_asked_for_or_taken_back() {
        let args = |more: &[&str]| {
            let mut args = vec!["volee", "feedback"];
            args.extend(more);
            Cli::try_parse_from(args)
        };
        let all = "Good? --look a.html --answer yes --answer no --about page";
        let all: Vec<&str> = all.split(' ').collect();
        let Some(Command::Feedback { answers, over, .. }) = args(&all).unwrap().command else {
            panic!("not an opinion");
        };
        assert_eq!((answers.len(), over), (2, false));
        assert!(args(&["--over"]).is_ok());
        assert!(args(&["--over", "--about", "page"]).is_ok());
        assert!(args(&[]).is_err());
        assert!(args(&["Good?", "--over"]).is_err());
        assert!(args(&["--over", "--look", "a.html"]).is_err());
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
    fn a_launch_names_the_mode_and_who_answers() {
        let launch = |more: &[&str]| {
            let mut args = vec!["volee", "launch", "worker", "web", "cart", "go"];
            args.extend(more);
            Cli::try_parse_from(args)
        };
        let cli = launch(&["--permission-mode", "plan", "--lead-answers", "no"]).unwrap();
        let Some(Command::Launch(command)) = cli.command else {
            panic!("not a launch");
        };
        let asked = super::cmd::launch::Asked::from(command);
        assert_eq!(asked.permission_mode.as_deref(), Some("plan"));
        assert_eq!(asked.lead_answers, Some(false));
        assert!(launch(&["--permission-mode", "bypassPermissions"]).is_err());
        assert!(launch(&["--lead-answers", "general"]).is_err());
        // Another subject than an open mission, or one more agent in it: not both.
        assert!(launch(&["--because", "only the words"]).is_ok());
        assert!(launch(&["--because", "only the words", "--mission", "cart"]).is_err());
    }

    #[test]
    fn mcp_joins_under_a_name() {
        assert!(matches!(
            parse(&["volee", "mcp", "--join", "infra"]),
            Command::Mcp { join, harness } if join == "infra" && harness == "other"
        ));
        assert!(Cli::try_parse_from(["volee", "mcp"]).is_err());
    }

    #[test]
    fn hooks_of_an_earlier_volee_are_accepted_whatever_they_say() {
        let hooks: [&[&str]; 2] = [
            &[
                "volee",
                "hook",
                "stop",
                "--agent",
                "ag_01jc5x8m3kq7v2c4b9e0f1g2h3",
            ],
            &["volee", "hook", "wait", "--agent", "x", "--timeout", "3600"],
        ];
        for args in hooks {
            assert!(matches!(parse(args), Command::Hook { .. }), "{args:?}");
        }
    }
}
