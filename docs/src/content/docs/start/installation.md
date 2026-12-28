---
title: Installation
description: What volee needs, the ways to install it, where it keeps its files, and how to remove it.
---

One command installs volee:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

It ends with `Type volee to start`. Open a new terminal, then follow the [First steps](first-steps.md).

## What you need

| | Version | To check |
| --- | --- | --- |
| macOS, or Linux with glibc 2.35 | Apple Silicon, Intel, x86_64 or ARM64 | Ubuntu 22.04, Debian 12 and Fedora 36 are recent enough |
| [Claude Code](https://code.claude.com), the agent volee supports today | 2.1.330 or later | `claude --version` |
| git | 2.40 or later | `git --version` |

On Windows, volee does not run.

These are optional. volee uses them if they are there:

| | What it adds |
| --- | --- |
| [`gh`](https://cli.github.com), signed in with `gh auth login` | Merging a project that is on GitHub, and the number of its pull requests |
| [delta](https://github.com/dandavison/delta) | Diffs with the code in color |
| [lazygit](https://github.com/jesseduffield/lazygit) | A second way to look at a change |
| [Rex, tmux, tuios or herdr](../reference/multiplexers.md) | Going to the pane of an agent |

## What the installer does

It picks the program for your machine, and puts it in `~/.local/bin`. If that folder is not on your
`PATH`, it adds a line to your shell files. It checks that the download arrived whole when your
machine has `sha256sum`.

It starts nothing, and does not touch your agent.

**To read it first**, replace `sh` at the end of the command with `less`.

**To choose the folder, and leave your shell files alone:**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh \
  | VOLEE_CLI_INSTALL_DIR="$HOME/tools/bin" VOLEE_CLI_NO_MODIFY_PATH=1 sh
```

## Other ways to install

### By hand

Take the archive of your machine on the
[releases page](https://github.com/volee-org/volee/releases). Check it against the `.sha256` file
beside it, and put `volee` in a folder of your `PATH`.

| Your machine | The archive |
| --- | --- |
| macOS, Apple Silicon | `volee-cli-aarch64-apple-darwin.tar.xz` |
| macOS, Intel | `volee-cli-x86_64-apple-darwin.tar.xz` |
| Linux, x86_64 | `volee-cli-x86_64-unknown-linux-gnu.tar.xz` |
| Linux, ARM64 | `volee-cli-aarch64-unknown-linux-gnu.tar.xz` |

### From the source

With Rust 1.90 or later. It is also the way for a Linux with an older glibc, or without it, such as
Alpine:

```sh
cargo install --locked --git https://github.com/volee-org/volee volee-cli
```

## Check that it works

```sh
volee --version
volee doctor
```

`volee doctor` says what is there and what is missing: Claude Code, git, `gh`, your settings, the
connection to your agent. It changes nothing, and names the command that puts each thing right.

## Connect your agent

The first time you type `volee`, it offers to do this for you. You can also do it by hand:

```sh
volee agents setup --dry-run   # says what would be written
volee agents setup             # writes it
```

It adds volee's own lines to your agent's settings, and keeps the rest. A session that is already
open takes them at its next turn. [What it writes, exactly](../reference/agents.md#what-volee-writes-in-its-settings)

## Complete the commands with tab

Run the line of your shell, and run it again after an update, so that new commands complete too:

```sh
volee completions fish > ~/.config/fish/completions/volee.fish
volee completions zsh > "${fpath[1]}/_volee"
volee completions bash > ~/.local/share/bash-completion/completions/volee
```

`elvish` and `powershell` work too.

## Where volee keeps its files

| What | Where |
| --- | --- |
| Your settings | `~/.config/volee` |
| Its memory: what it saw, what you decided, its logs | `~/.local/state/volee/daemon` |
| The program | `~/.local/bin/volee` |

[A variable](../reference/environment.md) moves each of the first two. That is also how a second
volee runs beside the first one, without sharing anything with it.

## Update, go back, remove

- **Update**: run the installer again. [The whole procedure](../reference/update.md), with the way
  back to an older version.
- **Remove**: [everything volee wrote](security.md#remove-everything), in five commands. Your
  projects and your branches stay as they are.

## Next

[First steps](first-steps.md): from a first look to a first merge.
