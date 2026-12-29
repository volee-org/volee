---
title: Installation
description: What volee needs, the ways to install it, where it keeps its files, and how to remove it.
---

One command installs volee:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

**You will see** `Type volee to start`. Open a new terminal, then follow the [First
steps](first-steps.md): they connect your agent too. The rest of this page is there if you need it.

## What you need

| Program | Version | To check |
| --- | --- | --- |
| macOS, or Linux | On Linux, the system library glibc 2.35 or later: Ubuntu 22.04, Debian 12, Fedora 36. Apple Silicon, Intel, x86_64 and ARM64 | On Linux, `ldd --version` |
| [Claude Code](https://code.claude.com) | 2.1.330 or later | `claude --version` |
| git | 2.40 or later | `git --version` |

On Windows, volee does not run.

These are optional. volee uses them if they are there:

| Program | What it adds |
| --- | --- |
| [`gh`](https://cli.github.com), signed in with `gh auth login` | Merging a project that is on GitHub, and the number of its pull requests |
| [delta](https://github.com/dandavison/delta) | Diffs with the code in color |
| [lazygit](https://github.com/jesseduffield/lazygit) | A second way to look at a change |
| [Rex, tmux, tuios or herdr](../reference/multiplexers.md) | Going to the pane of an agent |

## What the installer does

It picks the program for your machine, and puts it in `~/.local/bin`. If that folder is not on your
`PATH`, it adds a line to your shell files. It starts nothing, and does not touch your agent.

**It checks that the download arrived whole**, with the command `sha256sum`. Some Macs do not have it.
The installer then says `skipping sha256 checksum verification`, and installs volee without that
check. To check it yourself, install [by hand](#by-hand).

**To read it first**, replace `sh` at the end of the command with `less`.

**To choose the folder, and leave your shell files alone:**

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh \
  | VOLEE_CLI_INSTALL_DIR="$HOME/tools/bin" VOLEE_CLI_NO_MODIFY_PATH=1 sh
```

## Other ways to install

### By hand

Take the archive of your machine on the
[releases page](https://github.com/volee-org/volee/releases), and the `.sha256` file beside it. The two
must give the same long number:

```sh
shasum -a 256 volee-cli-aarch64-apple-darwin.tar.xz
cat volee-cli-aarch64-apple-darwin.tar.xz.sha256
```

Then open the archive, and put `volee` in a folder of your `PATH`.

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

`volee doctor` says what is there and what is missing, and changes nothing. Before the first start,
some lines are missing, **and that is normal**. Here are the ones to read, shortened:

```text
  ok       claude 2.1.346 (Claude Code)
  ok       git 2.50.1
  optional gh: not found. ...
  hooks    not set up for the account ...
  daemon   not answering on 127.0.0.1:47835 ...
```

After the first start, the last two have changed:

```text
  hooks    the account's hooks cover every session ...
  daemon   hook server answers on 127.0.0.1:47835
```

*hooks* is the connection to your agent, and *daemon* the part of volee that listens in the background.
Only a line that says `MISSING` stops volee from working.

## Connect your agent

<!-- remove with the next release: where to type volee the first time. The session of the AI starts in an empty
folder of volee's own. -->

**There is nothing to do here**: [the first time you type `volee`](first-start.md), it does this with you. Type it in
an empty folder: [the commands to copy](first-steps.md#open-volee-for-the-first-time).

If you skipped it, or for a script, by hand:

```sh
# Says what would be written:
volee agents setup --dry-run
# Writes it:
volee agents setup
```

It adds volee's own lines to your agent's settings, and keeps the rest. A session that is already
open takes them at its next turn. [What it writes, exactly](../reference/agents.md#what-volee-writes-in-its-settings)

## Complete the commands with tab

Run the two lines of your shell, and the second one again after an update, so that new commands complete
too:

```sh
# fish
mkdir -p ~/.config/fish/completions
volee completions fish > ~/.config/fish/completions/volee.fish

# zsh
mkdir -p ~/.zfunc
volee completions zsh > ~/.zfunc/_volee

# bash
mkdir -p ~/.local/share/bash-completion/completions
volee completions bash > ~/.local/share/bash-completion/completions/volee
```

**With zsh**, also put this at the top of `~/.zshrc`, once, then open a new terminal:

```sh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit && compinit
```

**With bash**, it needs the `bash-completion` package.

`elvish` and `powershell` work too.

## Where volee keeps its files

| What | Where |
| --- | --- |
| Your settings | `~/.config/volee` |
| Its memory: what it saw, what you decided, its logs | `~/.local/state/volee/daemon` |
| The program | `~/.local/bin/volee`, or where `XDG_BIN_HOME` or `XDG_DATA_HOME` says if you set one. `command -v volee` tells |

[A variable](../reference/environment.md) moves each of the first two. That is also how a second
volee runs beside the first one, without sharing anything with it.

## Update, go back, remove

- **Update**: run the installer again. [The whole procedure](../reference/update.md), with the way
  back to an older version.
- **Remove**: [everything volee wrote](security.md#remove-everything), what the installer left
  included. Your projects and your branches stay as they are.

## Next

- [First steps](first-steps.md): from a first look to a first merge.
- [The first start](first-start.md): how volee finds your projects, and what it reads.
