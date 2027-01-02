//! The Claude Code session of the guided start (ADR 0021): it reads what volee
//! detected, looks at the disk with the person, asks when it hesitates and
//! types each project as a proposed command, which the person runs.
//!
//! It is started in manual permission mode with four tools (`--tools`: a shell,
//! Read, Glob and the question tool), no MCP server, and a `PreToolUse` hook of
//! volee given for this session only (`--settings`, a file in volee's state:
//! nothing is written in a settings file of the person). The hook lets through
//! the two commands of volee, a plain `ls`, Glob under the home and the marks of
//! a project, and refuses everything else, whatever the person's own settings
//! allow (ADR 0081, `volee_setup::reads`). It needs no daemon.
//!
//! Its two commands of volee are allowed for this session only
//! (`--allowedTools`): `setup --detect` only reads, and `propose` only types, so
//! the person's Enter is the one agreement left.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use volee_config::with_tilde;
use volee_mux::{Multiplexer, Shown, Vars};
use volee_setup::Detection;
use volee_setup::reads::{self, MARKS};

use super::run::{SETTLE, about_a_session, background, spoken, write_brief};
use super::{Done, forwarded};
use crate::app::Report;

/// The model, unless the person asks for another.
pub const SETUP_MODEL: &str = "sonnet";
/// The session's name, and its tab's.
pub const SETUP_NAME: &str = "volee setup";
/// What the session is told first, so that it starts without being typed to.
const FIRST_PROMPT: &str = "Find my projects and list them in volee.";

/// How many projects the instructions name; the detection holds them all.
const NAMED: usize = 40;

/// What volee found, written for the session: the AIs, the multiplexer, the
/// projects with where they were seen and why. Paths are written with `~`.
pub fn inventory(found: &Detection, home: &Path) -> String {
    let mut out = String::new();
    let claude = &found.claude;
    let _ = writeln!(
        out,
        "- Claude Code {} (permission mode {})",
        claude.version.as_deref().unwrap_or("not found"),
        claude.permission_mode.as_deref().unwrap_or("not set")
    );
    for ai in found.ais.iter().filter(|ai| ai.id != "claude") {
        let _ = writeln!(
            out,
            "- {}: {}, {} projects with its marks",
            ai.name,
            if ai.installed {
                "installed"
            } else {
                "not installed"
            },
            ai.projects
        );
    }
    let multiplexer = found
        .multiplexers
        .iter()
        .find(|m| m.runs_in)
        .map_or("none", |m| m.name);
    let _ = writeln!(out, "- multiplexer: {multiplexer}");
    let _ = writeln!(out, "- sessions open: {}", found.sessions.list.len());
    let listed: Vec<&str> = found
        .repositories
        .iter()
        .filter(|r| r.listed_in.is_some())
        .map(|r| r.name.as_str())
        .collect();
    let _ = writeln!(
        out,
        "- projects listed in volee already: {}",
        if listed.is_empty() {
            "none".to_owned()
        } else {
            listed.join(", ")
        }
    );
    let seen: Vec<_> = found
        .repositories
        .iter()
        .filter(|r| r.listed_in.is_none() && r.exists)
        .collect();
    let _ = writeln!(out, "- projects seen, not listed ({}):", seen.len());
    for repository in seen.iter().take(NAMED) {
        let _ = writeln!(
            out,
            "  - {}: {} ({})",
            repository.name,
            with_tilde(&repository.path, home),
            repository.seen.join("; ")
        );
    }
    if seen.len() > NAMED {
        let _ = writeln!(out, "  - and {} more, in the detection", seen.len() - NAMED);
    }
    out.trim_end().to_owned()
}

/// Where the setup session runs, which decides the one step the person takes
/// when it has finished: the brief says it exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Exit {
    /// In a terminal of volee's own: the key of the live view comes back to
    /// volee, where the list waits.
    InVolee {
        /// `view.back`, as the person set it.
        back: String,
    },
    /// In the terminal of `volee setup`: quitting Claude Code gives volee back
    /// the terminal, and it shows the list.
    Here,
    /// In a tab or a window of a multiplexer, named as people write it.
    Tab(String),
}

impl Exit {
    /// The next step, as a sentence the session ends its report with.
    pub fn next_step(&self) -> String {
        match self {
            Self::InVolee { back } => {
                format!("Press {back} twice to go back to volee, where the list waits for you.")
            }
            Self::Here => {
                "Quit this session (type /exit, then Enter twice: the first Enter closes Claude's command menu) so that volee shows the list: you validate it there."
                    .to_owned()
            }
            Self::Tab(multiplexer) => format!(
                "Go back to volee (its {multiplexer} tab or window), where the list waits for you."
            ),
        }
    }
}

/// One setup session, before anything happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupSession {
    /// The `claude` program.
    pub claude: String,
    /// `--model`.
    pub model: String,
    /// Where it starts: the directory the person stands in.
    pub cwd: PathBuf,
    /// Where its instructions are written. Its settings, which hold the hook
    /// of what it reads, are written beside them.
    pub brief: PathBuf,
    /// The home of the person: what is read is under it.
    pub home: PathBuf,
    /// The words the session runs volee with, quoted for a shell.
    pub volee: String,
    /// The words the person's shell needs to run the same volee on the same
    /// directories, quoted: what a proposed command starts with.
    pub typed: String,
    /// What the detection found, as the instructions give it (see
    /// [`inventory`]).
    pub found: String,
    /// The client's variables.
    pub env: Vars,
    /// Where it runs: what the person does when it has finished.
    pub exit: Exit,
}

/// What the session can never read, asked or not: keys, credentials, the
/// configuration of the machine, Claude Code's own folder, environment files.
/// A second wall behind the hook, which refuses them first (ADR 0081).
///
/// A pattern with no `~` is read from the directory the session works in, so
/// `**/.env*` alone does not close an environment file of another folder of
/// the home: the `~/**` forms do (proved by the `setup-read-refusal` journey).
const CLOSED: [&str; 14] = [
    "Read(~/.claude/**)",
    "Read(~/.ssh/**)",
    "Read(~/.aws/**)",
    "Read(~/.gnupg/**)",
    "Read(~/.config/**)",
    "Read(~/.netrc)",
    "Read(~/Library/**)",
    "Read(**/.env*)",
    "Read(**/*.pem)",
    "Read(~/**/.env*)",
    "Read(~/**/*.pem)",
    "Read(~/**/id_rsa*)",
    "Read(~/**/id_ed25519*)",
    "Read(~/**/*.key)",
];

impl SetupSession {
    /// What the session runs without Claude Code asking: the two commands of
    /// its instructions, written as they are there. None when the program's
    /// words hold a character that a rule reads as a pattern: a `*` in a
    /// directory name would allow more than volee.
    pub fn allowed(&self) -> Vec<String> {
        let volee = &self.volee;
        if volee.contains(['*', '(', ')']) || volee.contains(":*") {
            return Vec::new();
        }
        // Folders are listed without a question (`ls`, Glob), and only the
        // marks that describe a project are read: never a secret of the home.
        let mut rules = vec![
            format!("Bash({volee} setup --detect --json)"),
            format!("Bash({volee} propose:*)"),
            "Bash(ls *)".to_owned(),
            "Glob".to_owned(),
        ];
        rules.extend(MARKS.iter().map(|mark| format!("Read(~/**/{mark})")));
        rules
    }

    /// Where the settings of the session are written: beside its instructions.
    pub fn settings_file(&self) -> PathBuf {
        self.brief.with_extension("settings.json")
    }

    /// The command of the hook every tool call of the session goes through
    /// first: this volee, told the home and the words the session runs it with.
    fn hook(&self) -> String {
        let volee = &self.volee;
        let home = volee_mux::shell::quote(&self.home.display().to_string());
        format!("{volee} hook reads {home} {volee}")
    }

    /// The settings given to this session alone: the hook, and no MCP tool.
    pub fn settings(&self) -> String {
        let mut settings = reads::settings(&self.hook());
        settings["permissions"] = serde_json::json!({ "deny": ["mcp__*"] });
        settings.to_string()
    }

    /// Writes what the session is started with: its instructions and its
    /// settings. Without the settings it has no hook, so it is not started.
    fn write(&self) -> Result<(), String> {
        write_brief(&self.brief, &self.instructions())?;
        write_brief(&self.settings_file(), &self.settings())
    }

    /// `claude` and its arguments.
    pub fn argv(&self) -> Vec<String> {
        let mut argv = vec![
            self.claude.clone(),
            "--name".to_owned(),
            SETUP_NAME.to_owned(),
            "--model".to_owned(),
            self.model.clone(),
            "--permission-mode".to_owned(),
            "manual".to_owned(),
            // `=`: it takes several values and would swallow the prompt.
            "--disallowedTools=Edit,Write,NotebookEdit".to_owned(),
            // The only tools it has; the hook of its settings judges each call.
            format!("--tools={}", reads::TOOLS.join(",")),
            "--strict-mcp-config".to_owned(),
            "--settings".to_owned(),
            self.settings_file().display().to_string(),
        ];
        // What holds secrets stays closed, whatever is allowed.
        argv.extend(
            CLOSED
                .iter()
                .map(|rule| format!("--disallowedTools={rule}")),
        );
        argv.extend(
            self.allowed()
                .into_iter()
                .map(|rule| format!("--allowedTools={rule}")),
        );
        argv.extend([
            "--append-system-prompt-file".to_owned(),
            self.brief.display().to_string(),
            "--".to_owned(),
            FIRST_PROMPT.to_owned(),
        ]);
        argv
    }

    /// The instructions added to Claude Code's own, on the model of a
    /// migration prompt: what was read for it, where to look, what to write
    /// (nothing itself), how to check, what to report.
    pub fn instructions(&self) -> String {
        let Self {
            volee,
            typed: _,
            found,
            ..
        } = self;
        let next = self.exit.next_step();
        format!(
            "You are volee's setup assistant. The person is setting volee up on this machine and \
asked you to find their projects and list them in volee. volee is a control tower for coding \
agents: it shows what each one does and puts what needs a decision (a permission, a question, \
finished work) in one place. The colors, the AI review and the connection to the agents are \
already settled on the screens before you: do not touch them.

Four words, always used in this sense:
- worker: one Claude session, one task, one repository, on its own branch.
- mission: one goal that needs more than one task, usually over several repositories.
- coordinator: the Claude session that runs a mission: it splits the goal, launches the workers \
and reports.
- lead: a Claude session the person talks to: it starts workers and missions for them and edits \
no file.

## What volee already found

{found}

## What you may read: volee enforces it

Every tool call of yours goes through a check of volee first. It lets through exactly this, and \
refuses everything else, whatever the person's own settings allow:

- The detection above, and again when you check your work: `{volee} setup --detect --json`
- The names of files and folders, to complete the list of projects: the Glob tool under the home \
when you have it (to find repositories glob `<folder>/*/.git/HEAD` and `<folder>/*/*/.git/HEAD`), \
or a plain `ls <folder>`. One simple command per call: a pipe, `;`, `&&`, a redirection, `$`, \
`cd`, a loop, `find`, `cat` or `grep` is refused.
- Read, for the marks of a project only, under the home: CLAUDE.md, AGENTS.md, GEMINI.md, \
README*, .git/HEAD, package.json, Cargo.toml, pyproject.toml, go.mod. Any other file is refused, \
and so is a mark inside `~/.claude`, `~/.ssh`, `~/.config` or `~/Library`, or one that is a link \
to another file.

When something is refused, do not try another way: say in one short line to the person what was \
refused, and go on. They can add a project themselves on volee's screen. Look in the folders \
where the person works (the paths above show where), never the whole disk, never `node_modules`, \
`Library` or hidden folders. Say what you are looking at in one short line, not before each \
command.

## Write here

Nothing yourself. You have no edit tool, and you never write or change a file with a shell \
command (no redirection, `tee`, `sed -i`, `cp`, `mkdir`, no `git` command that writes). When \
you have looked, hand over the WHOLE list in one command, once:

`{volee} propose --project <absolute path> --because <a few words> --project <absolute path> \
--because <a few words> --ignore <absolute path> --because <why>`

`--project` is a project to list in volee, one per project, each with a short reason; `--ignore` \
is a project volee should hide because it is a test, a copy, a fork or an archive, with its \
reason (a trial folder of an AI tool, a sandbox, a scratch repository): propose it, never decide \
for the person. Give absolute paths, quoted when they hold a space, existing directories only. \
Skip what the detection shows as listed already (`listed_in` is not null). This command writes \
nothing in volee's projects: volee shows the list on its own screen, one line per project, and the \
person unticks, ignores and validates there with one Enter. Run it alone, exactly as written: no \
pipe, redirection, `;` or `&&`. Run it again with the full list when something changes; it \
replaces the last one. Never propose `config init`, `doctor`, `theme` or `repos rm`.

## The roles of the sessions already open

Every session has a role: `lead` (the one the person talks to, it starts the others and edits \
nothing), `coordinator` (leads one mission), `worker` (one task in one repository) or `alone` \
(tied to nothing: a role, not a gap). The detection lists the sessions open (`sessions.list`) and, \
under `roles`, the ones another tool's registry states or the person linked themselves: leave \
those alone, and never propose to undo a link the person made. For each other session, in the same command, propose a role with a few words of reason taken from what you can \
read (its name, its folder, a worktree of a mission, who started it):

`--session <name> --role <lead|coordinator|worker|alone> [--under <mission>] [--harness <ai>] \
--because <a few words>`

Sessions of other AIs (Codex, OpenCode, Gemini...) count too when the detection shows them: give them a role the \
same way and name their AI with `--harness`. When nothing ties a session to anything, propose \
`alone`; never invent a lead, a coordinator or a mission that does not exist: `--under` names a \
mission you SAW (in the registry, in a worktree or in the sessions list), never one made up from a \
session's name. The person changes any \
line on volee's screen and validates all of it with one Enter.

## Ask the person

Ask only when you hesitate: a folder that looks like a test, a copy, a fork or an archive, or one \
that holds several repositories. At most three questions, one at a time, with the choices written \
out, and wait for each answer. Answer in the person's language, in short messages. Do not ask \
which projects matter before you have looked: propose your list first.

## Check your work

Before you hand over the list, run `{volee} setup --detect --json` once and check that each path \
exists and is not already listed. Then your work is finished: the person validates the list on \
volee's own screen, you do not, so never ask them to tell you when it is done and wait for nothing.

## Report

When the check has run, say clearly in one sentence that you have finished, then give a short \
report, with no command output, in this order:
- Proposed: one line per project, its name and path.
- Set aside: one line per folder you proposed to ignore, with its reason.
- Left: what you could not find or could not decide.
End with this exact next step for the person, on its own line, and write nothing after it: {next}
"
        )
    }

    /// Opens the session in a new tab of `multiplexer` and shows it.
    pub fn open_tab(&self, multiplexer: &dyn Multiplexer) -> Done {
        let title = SETUP_NAME.to_owned();
        let done = |ok, lines| Done {
            ok,
            report: Report {
                title: title.clone(),
                lines,
            },
            open: None,
            elsewhere: false,
        };
        if let Err(why) = self.write() {
            return done(false, vec![why]);
        }
        let mut words = vec!["/usr/bin/env".to_owned()];
        words.extend(
            forwarded(&self.env)
                .into_iter()
                .map(|(k, v)| format!("{k}={v}")),
        );
        words.extend(self.argv());
        let pane = match multiplexer.open_tab("", SETUP_NAME, &self.cwd, &words) {
            Ok(pane) => pane,
            Err(error) => return done(false, vec![error.to_string()]),
        };
        std::thread::sleep(SETTLE);
        if multiplexer.exists(&pane) == Ok(false) {
            return done(
                false,
                vec!["the new tab closed at once: Claude Code did not start".to_owned()],
            );
        }
        let name = spoken(multiplexer.name());
        let mut lines = vec![format!("✓ started in a new {name} tab, \"{SETUP_NAME}\"")];
        match multiplexer.show(&pane) {
            Ok(Shown::OnScreen) => {}
            Ok(Shown::PaneOnly(why)) => lines.push(format!("Go to that tab yourself: {why}")),
            Ok(Shown::AttachWith(command)) => lines.push(format!("To see it:  {command}")),
            Err(error) => lines.push(format!("Go to that tab yourself: {error}")),
        }
        lines.push("If Claude Code asks to trust the directory, answer it there.".to_owned());
        done(true, lines)
    }

    /// Starts the session in Claude Code's background, with exactly the
    /// arguments of a tab, when there is no multiplexer to open a tab in. It
    /// comes back with what to open: volee shows the session in a terminal of
    /// its own.
    pub fn start_background(&self) -> Done {
        let title = SETUP_NAME.to_owned();
        let failed = |why: String| Done {
            ok: false,
            report: Report {
                title: title.clone(),
                lines: vec![why],
            },
            open: None,
            elsewhere: false,
        };
        if let Err(why) = self.write() {
            return failed(why);
        }
        let env: Vec<(String, String)> = forwarded(&self.env);
        let id = match background(&self.argv(), &self.cwd, &env, &self.env) {
            Ok(id) => id,
            Err(error) => return failed(error.why),
        };
        let attach =
            crate::terminal::attach_background(&self.claude, &id, &self.cwd, SETUP_NAME, None);
        Done {
            ok: true,
            report: Report {
                title,
                lines: vec![
                    format!("✓ started in Claude Code's background, {id}"),
                    format!("To attach in another terminal:  claude attach {id}"),
                ],
            },
            open: Some(attach),
            elsewhere: false,
        }
    }

    /// Runs the session in this terminal, when there is no multiplexer, and
    /// waits for it.
    pub fn run_here(&self) -> io::Result<ExitStatus> {
        self.write().map_err(io::Error::other)?;
        let argv = self.argv();
        let mut command = Command::new(&argv[0]);
        command.args(&argv[1..]).current_dir(&self.cwd);
        for name in self.env.keys().filter(|n| about_a_session(n)) {
            command.env_remove(name);
        }
        command.status()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> SetupSession {
        SetupSession {
            claude: "/bin/claude".to_owned(),
            model: SETUP_MODEL.to_owned(),
            cwd: PathBuf::from("/code/api"),
            brief: PathBuf::from("/state/briefs/setup.md"),
            home: PathBuf::from("/home/p q"),
            volee: "volee".to_owned(),
            typed: "env VOLEE_CONFIG_DIR=/tmp/c volee".to_owned(),
            found: "- Claude Code 2.1.347".to_owned(),
            env: Vars::new(),
            exit: Exit::Here,
        }
    }

    #[test]
    fn the_session_asks_before_commands_and_has_no_edit_tool() {
        let argv = session().argv();
        assert_eq!(
            argv[..8],
            [
                "/bin/claude",
                "--name",
                "volee setup",
                "--model",
                "sonnet",
                "--permission-mode",
                "manual",
                "--disallowedTools=Edit,Write,NotebookEdit",
            ]
        );
        assert!(argv.contains(&"--allowedTools=Bash(volee setup --detect --json)".to_owned()));
        assert!(argv.contains(&"--allowedTools=Bash(volee propose:*)".to_owned()));
        assert_eq!(
            argv[argv.len() - 4..],
            [
                "--append-system-prompt-file",
                "/state/briefs/setup.md",
                "--",
                "Find my projects and list them in volee.",
            ]
        );
    }

    #[test]
    fn it_has_four_tools_no_mcp_server_and_the_hook_of_what_it_reads() {
        let mut wrapped = session();
        wrapped.volee = "'/a b/volee'".to_owned();
        let argv = wrapped.argv();
        assert!(argv.contains(&"--tools=Bash,Read,Glob,AskUserQuestion".to_owned()));
        assert!(argv.contains(&"--strict-mcp-config".to_owned()));
        let at = argv.iter().position(|word| word == "--settings").unwrap();
        assert_eq!(argv[at + 1], "/state/briefs/setup.settings.json");
        // Nothing drops the person's own settings: volee's hooks of the account stay.
        assert!(
            !argv
                .iter()
                .any(|word| word.starts_with("--setting-sources"))
        );
        let settings: serde_json::Value = serde_json::from_str(&wrapped.settings()).unwrap();
        let hook = &settings["hooks"]["PreToolUse"][0]["hooks"][0];
        assert_eq!(
            hook["command"],
            "'/a b/volee' hook reads '/home/p q' '/a b/volee'"
        );
        assert_eq!(hook["onFailure"], "block");
        assert_eq!(settings["permissions"]["deny"][0], "mcp__*");
        // The words of the hook are the ones the fence is given.
        let words = reads::plain_words(hook["command"].as_str().unwrap()).unwrap();
        assert_eq!(
            words,
            ["/a b/volee", "hook", "reads", "/home/p q", "/a b/volee"]
        );
    }

    #[test]
    fn the_instructions_say_what_is_enforced_and_no_longer_contradict_themselves() {
        let text = session().instructions();
        assert!(text.contains("refuses everything else, whatever the person's own settings allow"));
        assert!(text.contains("say in one short line to the person what was"));
        for gone in [
            "You may read anywhere",
            "without being asked each time",
            "always stops to ask the person",
            "`ps` shows them",
        ] {
            assert!(!text.contains(gone), "{gone}");
        }
    }

    #[test]
    fn the_rules_name_the_program_of_the_instructions_and_never_a_pattern() {
        let mut wrapped = session();
        wrapped.volee = "'/a b/volee-dev'".to_owned();
        let rules = wrapped.allowed();
        assert_eq!(rules[0], "Bash('/a b/volee-dev' setup --detect --json)");
        assert_eq!(rules[1], "Bash('/a b/volee-dev' propose:*)");
        for path in ["'/a*/volee'", "'/a (b)/volee'", "'/a:*/volee'"] {
            wrapped.volee = path.to_owned();
            assert!(wrapped.allowed().is_empty(), "{path}");
        }
    }

    #[test]
    fn only_the_marks_of_a_project_are_read_and_nothing_secret() {
        let argv = session().argv();
        for rule in [
            "Read(~/**/CLAUDE.md)",
            "Read(~/**/.git/HEAD)",
            "Read(~/**/README*)",
            "Bash(ls *)",
            "Glob",
        ] {
            assert!(
                argv.contains(&format!("--allowedTools={rule}")),
                "{rule}: {argv:?}"
            );
        }
        // No blanket read of the home, no search of contents.
        assert!(
            !argv
                .iter()
                .any(|a| a == "--allowedTools=Read(~/**)" || a.contains("Grep"))
        );
        for rule in [
            "Read(~/.ssh/**)",
            "Read(~/.aws/**)",
            "Read(~/.gnupg/**)",
            "Read(~/.config/**)",
            "Read(~/.netrc)",
            "Read(~/Library/**)",
            "Read(~/.claude/**)",
            "Read(**/.env*)",
            "Read(~/**/.env*)",
            "Read(~/**/*.pem)",
            "Read(~/**/id_ed25519*)",
        ] {
            assert!(
                argv.contains(&format!("--disallowedTools={rule}")),
                "{rule}"
            );
        }
        // No folder is added, no edit tool is allowed, and the mode stays manual.
        assert!(!argv.iter().any(|word| word.starts_with("--add-dir")));
        assert!(argv.contains(&"--disallowedTools=Edit,Write,NotebookEdit".to_owned()));
        assert!(argv.contains(&"manual".to_owned()));
    }

    #[test]
    fn the_instructions_follow_the_model_of_a_migration_prompt() {
        let text = session().instructions();
        for line in [
            "- worker: one Claude session, one task, one repository, on its own branch.",
            "- coordinator: the Claude session that runs a mission",
            "- lead: a Claude session the person talks to",
            "## What volee already found\n\n- Claude Code 2.1.347",
            "## What you may read: volee enforces it",
            "never the whole disk, never `node_modules`",
            "## Write here",
            "hand over the WHOLE list in one command, once",
            "`volee setup --detect --json`",
            "`volee propose --project <absolute path> --because",
            "--ignore <absolute path> --because <why>`",
            "the person unticks, ignores and validates there with one Enter",
            "Never propose `config init`, `doctor`, `theme` or `repos rm`.",
            "## Check your work",
            "## Report",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
        assert!(!text.contains("doctor --project"));
    }

    #[test]
    fn the_brief_ends_with_the_exact_next_step_of_the_path_it_runs_in() {
        for (exit, step) in [
            (
                Exit::InVolee {
                    back: "ctrl+g".to_owned(),
                },
                "Press ctrl+g twice to go back to volee, where the list waits for you.",
            ),
            (
                Exit::Here,
                "Quit this session (type /exit, then Enter twice: the first Enter closes Claude's command menu) so that volee shows the list: you validate it there.",
            ),
            (
                Exit::Tab("tmux".to_owned()),
                "Go back to volee (its tmux tab or window), where the list waits for you.",
            ),
        ] {
            let text = SetupSession { exit, ..session() }.instructions();
            assert!(text.contains(step), "{step}\n{text}");
            // The step is the last thing the session says, and it never waits.
            assert!(text.trim_end().ends_with(step), "{text}");
            assert!(!text.contains("wait to be told"), "{text}");
            assert!(!text.contains("tell me when"), "{text}");
            assert!(text.contains("you have finished"), "{text}");
            for line in ["- Proposed:", "- Set aside:", "- Left:"] {
                assert!(text.contains(line), "{line}");
            }
        }
    }
}
