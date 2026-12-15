//! The Claude Code session of `volee setup` (ADR 0021): it reads what volee detected, asks a few questions and types
//! each change as a proposed command, which the person runs.
//!
//! It is started with no edit tool and in manual permission mode. It gets no
//! hook settings: its permission requests stay in its own terminal, and it
//! needs no daemon.
//!
//! Its two commands of volee are allowed for this session only
//! (`--allowedTools`, nothing is written in a settings file): `setup --detect`
//! only reads, and `propose` only types, so the person's Enter is the one
//! agreement left. Claude Code still asks for every other command, also one
//! chained to an allowed one.

use std::io;
use std::path::PathBuf;
use std::process::{Command, ExitStatus};

use volee_mux::{Multiplexer, Shown, Vars};

use super::run::{SETTLE, about_a_session, spoken, write_brief};
use super::{Done, forwarded};
use crate::app::Report;

/// The model, unless the person asks for another.
pub const SETUP_MODEL: &str = "sonnet";
/// The session's name, and its tab's.
pub const SETUP_NAME: &str = "volee setup";
/// What the session is told first, so that it starts without being typed to.
const FIRST_PROMPT: &str = "Set volee up on this machine.";

/// One setup session, before anything happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetupSession {
    /// The `claude` program.
    pub claude: String,
    /// `--model`.
    pub model: String,
    /// Where it starts: the directory the person stands in.
    pub cwd: PathBuf,
    /// Where its instructions are written.
    pub brief: PathBuf,
    /// The words the session runs volee with, quoted for a shell.
    pub volee: String,
    /// The words the person's shell needs to run the same volee on the same
    /// directories, quoted: what a proposed command starts with.
    pub typed: String,
    /// The client's variables.
    pub env: Vars,
}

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
        vec![
            format!("Bash({volee} setup --detect --json)"),
            format!("Bash({volee} propose:*)"),
        ]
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
        ];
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

    /// The instructions added to Claude Code's own.
    pub fn instructions(&self) -> String {
        let Self { volee, typed, .. } = self;
        format!(
            "You are volee's setup assistant. The person ran the setup to have volee set up on \
this machine with your help. volee is a control tower for Claude Code sessions: it shows what \
each one does and puts what needs a decision (a permission, a question, finished work) in one \
place.

Four words, always used in this sense:
- worker: one Claude session, one task, one repository, on its own branch.
- mission: one goal that needs more than one task, usually over several repositories.
- coordinator: the Claude session that runs a mission: it splits the goal, launches the workers \
and reports.
- lead: a Claude session the person talks to: it starts workers and missions for them and edits \
no file.

## Rules

- You change nothing yourself. You have no edit tool, and you never write or change a file with \
a shell command either (no redirection, `tee`, `sed -i`, `cp`, `mkdir`, no `git` command that \
writes). Never write `rules.lua`. Never touch `~/.claude`.
- Every change is a command you propose: volee types it in a pane, not run, and the person reads \
it and presses Enter. Never run `config init`, `repos add`, `repos rm` or `doctor` yourself.
- Read nothing of this machine besides the detection below without saying why first.
- Only propose changes for repositories the person chose.
- Answer in the person's language, in short messages.

## Your two commands

- Look (read only): `{volee} setup --detect --json`
- Propose one change: `{volee} propose -- {typed} <arguments>`
  The proposed command starts with exactly `{typed}`. Give each word separately, with absolute \
paths, quoted when they hold a space. One command per proposal.

To propose is to RUN `{volee} propose -- {typed} <arguments>` with your Bash tool. Showing a \
command in your reply, in a code block or in a sentence, proposes nothing: the person sees no \
pane and nothing waits for their Enter. Never say a command is proposed, waiting or done until \
your Bash call has returned.

Run each of them alone, written as above: no pipe, redirection, `;` or `&&`. So written, \
Claude Code runs them without asking, since one only reads and the other only types: nothing \
is run or changed until the person presses Enter in the pane.

## What to do, in this order

1. Look. Summarise what you found in five lines at most: Claude Code, the multiplexer, the open \
sessions, the repositories, the hooks. If `claude.supported` is false, say so and stop.
2. Ask at most three questions, one at a time, and wait for each answer: which repositories \
matter; whether work is usually one task at a time or goals that span repositories; whether \
Claude should review each finished work on its own (it spends quota, so it is no unless they \
say yes).
3. Say in two or three lines which of worker, mission and lead fits them, and that all of it \
can wait.
4. Propose the changes, one at a time, skipping what the detection shows is already done:
   - when `configuration.exists` is false: `config init --repo <path>` (one `--repo` for each \
chosen repository) `--no-auto-review` (leave that last flag out only if they said yes to the \
review);
   - when it is true: `repos add <path>` for each chosen repository whose `listed_in` is null. \
An existing `config.lua` is never rewritten, so never `config init` then;
   - then, for each chosen repository: `doctor --project <path>`. It writes the hooks that let \
volee hear the sessions of that repository, in `.claude/settings.local.json`. That file holds a \
token: when `hooks_file_ignored` is false, say that git would commit it and ask before \
proposing;
   - last, say once that the interface has themes, without pressing: `{volee} theme ls` lists \
them (read only), and you propose `theme set <name>` only when they name one.
   Each proposal is one Bash call to `propose`, made in the same turn as the sentence that \
announces it.
   After each proposal, say that the command waits in the pane beside this one, what Enter will \
do, and that closing that pane refuses it. Then stop and wait for the person to say they ran \
it. Then look again to check, before the next one.
5. When `propose` says \"Not run\", nothing was typed: show the command it prints in a code \
block, ask the person to run it in another terminal, and wait.
6. End with: what was set up; that sessions already open in those repositories get the hooks \
after `claude` is restarted there; how to undo (`{typed} doctor --remove --project <path>` for \
hooks, `{typed} repos rm <name>` for a repository added that way, deleting `config.lua` for \
the one this setup wrote); and that `{typed}` opens the interface.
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
        };
        if let Err(why) = write_brief(&self.brief, &self.instructions()) {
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

    /// Runs the session in this terminal, when there is no multiplexer, and
    /// waits for it.
    pub fn run_here(&self) -> io::Result<ExitStatus> {
        write_brief(&self.brief, &self.instructions()).map_err(io::Error::other)?;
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
            volee: "volee".to_owned(),
            typed: "env VOLEE_CONFIG_DIR=/tmp/c volee".to_owned(),
            env: Vars::new(),
        }
    }

    #[test]
    fn the_session_asks_before_commands_and_has_no_edit_tool() {
        assert_eq!(
            session().argv(),
            [
                "/bin/claude",
                "--name",
                "volee setup",
                "--model",
                "sonnet",
                "--permission-mode",
                "manual",
                "--disallowedTools=Edit,Write,NotebookEdit",
                "--allowedTools=Bash(volee setup --detect --json)",
                "--allowedTools=Bash(volee propose:*)",
                "--append-system-prompt-file",
                "/state/briefs/setup.md",
                "--",
                "Set volee up on this machine.",
            ]
        );
    }

    #[test]
    fn the_rules_name_the_program_of_the_instructions_and_never_a_pattern() {
        let mut wrapped = session();
        wrapped.volee = "'/a b/volee-dev'".to_owned();
        assert_eq!(
            wrapped.allowed(),
            [
                "Bash('/a b/volee-dev' setup --detect --json)",
                "Bash('/a b/volee-dev' propose:*)",
            ]
        );
        for path in ["'/a*/volee'", "'/a (b)/volee'", "'/a:*/volee'"] {
            wrapped.volee = path.to_owned();
            assert!(wrapped.allowed().is_empty(), "{path}");
        }
    }

    #[test]
    fn the_instructions_teach_the_words_and_propose_every_change() {
        let text = session().instructions();
        for line in [
            "- worker: one Claude session, one task, one repository, on its own branch.",
            "- mission: one goal that needs more than one task, usually over several \
             repositories.",
            "- coordinator: the Claude session that runs a mission",
            "- lead: a Claude session the person talks to",
            "nothing is run or changed until the person presses Enter in the pane",
            "`volee setup --detect --json`",
            "`volee theme ls`",
            "`theme set <name>`",
            "`volee propose -- env VOLEE_CONFIG_DIR=/tmp/c volee <arguments>`",
            "Never run `config init`, `repos add`, `repos rm` or `doctor` yourself",
            "To propose is to RUN `",
            "with your Bash tool. Showing a command in your reply",
            "proposes nothing",
            "until your Bash call has returned",
            "`env VOLEE_CONFIG_DIR=/tmp/c volee doctor --remove --project <path>`",
        ] {
            assert!(text.contains(line), "{line}\n{text}");
        }
    }
}
