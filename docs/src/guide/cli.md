# Command line

`volee` with no command opens the [interface](interface.md). `volee --help` and
`volee <command> --help` list the options. Commands that need the daemon start
it when none runs. `--version` prints the version and the commit it was built
from.

## Setup

```sh
volee setup                       # look, then set up with a Claude Code session, or without AI
volee setup --model haiku         # the model of that session (default: sonnet)
volee setup --detect [--json]     # only print what was found; writes nothing
volee demo                        # the interface on invented agents
```

```sh
volee repos ls                    # the repositories, and which file each comes from
volee repos add <path>            # add one to repos.json
volee repos rm <name>             # forget one added that way
```

```sh
volee config init [--repo <dir>]... [--no-auto-review]
volee config check
volee config path
```

## Connecting Claude Code

```sh
volee doctor                  # hooks into ./.claude/settings.local.json, at a repository's root
volee doctor --project DIR    # ... into another repository
volee doctor --user           # ... into ~/.claude/settings.json: every session of this user
volee doctor --remove         # take volee's entries out again (with --project or --user too)
```

`volee doctor` first checks Claude Code, git, `gh` and the configuration. It
then adds volee's hook entries to **one** settings file, keeps everything else
in it, replaces its own entries when run again, and never overwrites a file
that is not valid JSON. A repository's file is written only inside a git
repository, and without `--project` only at its root. `--remove` deletes a file
it had created when nothing else is left in it.

The entries hold the daemon's token: keep `.claude/settings.local.json` out of
version control, as Claude Code does by default. Run `doctor` again after
changing `hooks.port`, `hooks.permission_timeout` or
`held_question_timeout`. Claude Code reads hooks when a session starts.

## The daemon

```sh
volee daemon start        # in the background, if it is not running
volee daemon status       # what runs, what it found: Claude Code, gh
volee daemon stop
volee daemon run          # in the foreground, logs on the terminal
volee daemon install      # start it at login (launchd on macOS, systemd on Linux)
volee daemon install --print
volee daemon uninstall
```

A permission or a question held when the daemon stops goes back to the
terminal.

## What volee sees

```sh
volee ls [--json]                  # the agents, those that need you first
volee agents [--all] [--json]      # Claude Code's sessions: repository, branch, distance from the base
volee mission ls [--all] [--json]  # the open missions; --all adds the closed ones
volee events [--session <id>] [--limit <n>] [--json]
```

`volee events` reads the database, so it works with the daemon stopped.

## Launching

```sh
volee launch worker <repository> <name> "<task>" [--mission M] [--model M] [--effort E]
volee launch mission <name> "<objective>" --repo <repository> [--repo ...]
volee launch lead <name> ["<first task>"] [--repo <repository>]
```

`mission` and `lead` also take `--model`, `--effort`, `--worker-model` and
`--worker-effort`. A `<repository>` is a name volee knows or a directory.

A name is never used twice: nothing starts, the reason is printed and the exit
code is not zero when the name of a worker is a live worker's in that repository
(or its worktree exists), when a mission is already open under that name, or
when a live lead has it. The message ends with a free name, such as `cart-2`,
to run again with.

The session opens in a new tab of the multiplexer the command runs in, else as
a background session. A lead and a coordinator are told to launch with these
commands, so that what they start lands beside them.

```sh
volee propose -- git push -u origin my-branch
```

types the command at the prompt of a shell in a pane beside yours and **does
not run it**: go to the pane and press Enter. The pane does not take the
keyboard.

## Themes and completions

```sh
volee theme ls
volee theme set nord
volee completions fish    # bash, elvish, fish, powershell, zsh
```

## For agents

```sh
volee mcp --join <name> [--harness <kind>]
```

The [MCP server](../reference/mcp.md) that lets an agent of any harness ask you
a question. It is started by the harness, not by you.
