# Installation

volee is in [beta](../introduction.md#beta): read the [CHANGELOG](https://github.com/volee-org/volee/blob/main/CHANGELOG.md) before an update.

## Requirements

- macOS (Apple Silicon or Intel) or Linux (x86_64 or ARM64).
- [Claude Code](https://code.claude.com) 2.1.330 or later (`claude update`).
- git 2.40 or later.
- Optional: the [GitHub CLI](https://cli.github.com) (`gh`), signed in with
  `gh auth login`, for pull requests, their checks and merging through GitHub.
  volee never sees a token.
- Optional: [delta](https://github.com/dandavison/delta) for reading diffs
  (`less` otherwise).
- Optional: Rex, tmux, tuios or herdr, see [Multiplexers](multiplexers.md).

`volee doctor` prints what a first run needs (Claude Code, `git`, `gh`, the
configuration) and what is missing, says whether volee's hooks are in place and
whether the daemon answers. It writes nothing. See [Hooks](#hooks).

## With the installer

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

The installer ends with `Type volee to start`: that is the whole next step,
the [guided start](getting-started.md) takes it from there.

The script picks the archive for your machine, checks its SHA-256 checksum and
installs the `volee` command into `~/.local/bin` (or `$XDG_BIN_HOME` when it is
set). If that directory is not on your `PATH`, the script adds it to your shell
profile: open a new terminal afterwards.

To choose the directory, or to leave your shell profile alone:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh \
  | VOLEE_CLI_INSTALL_DIR="$HOME/tools/bin" VOLEE_CLI_NO_MODIFY_PATH=1 sh
```

You can also download an archive from the
[releases page](https://github.com/volee-org/volee/releases), check it against
its `.sha256` file and put `volee` anywhere on your `PATH`:

| Platform | Archive |
| --- | --- |
| macOS, Apple Silicon | `volee-cli-aarch64-apple-darwin.tar.xz` |
| macOS, Intel | `volee-cli-x86_64-apple-darwin.tar.xz` |
| Linux, x86_64 | `volee-cli-x86_64-unknown-linux-gnu.tar.xz` |
| Linux, ARM64 | `volee-cli-aarch64-unknown-linux-gnu.tar.xz` |

The Linux binaries need glibc 2.35 or later (Ubuntu 22.04, Debian 12,
Fedora 36 or newer). On other systems, such as Alpine, build from source.

## From source

With Rust 1.90 or later:

```sh
cargo install --locked --git https://github.com/volee-org/volee volee-cli
```

## Test the installer without a release

`scripts/install-local.sh [--command NAME] PREFIX`, from a checkout, builds the
release archive for this machine with [dist](https://opensource.axo.dev/cargo-dist/)
and runs the real installer against it, served from `127.0.0.1`, into
`PREFIX/bin`. Nothing is downloaded from GitHub and nothing is published.

With `--command NAME`, it also writes `PREFIX/bin/NAME`, a wrapper that runs
that binary as a second volee: its configuration and state are in
`PREFIX/home` (`VOLEE_LOCAL_HOME` moves them), and `VOLEE_COMMAND` is `NAME`.
Give that installation its own `hooks.port` in `config.lua`.

## Where volee keeps its files

| What | Default | Override |
| --- | --- | --- |
| Configuration: `config.lua`, `rules.lua`, `repos.json`, `tui.json`, `sound.json` | `~/.config/volee` | `VOLEE_CONFIG_DIR`, `XDG_CONFIG_HOME` |
| State: database, hook token, logs, `view.json` (the tree or the list, its level, what is folded), `tree` (the shape of the [oak](birds.md#a-tree-that-stays-the-same) of the birds), `sides.json` (the side of each mission on the tree and on the oak) and its lock `sides.lock` | `~/.local/state/volee/daemon` | `VOLEE_STATE_DIR`, `XDG_STATE_HOME` |
| Daemon socket | `<state>/volee.sock` | `VOLEE_SOCKET` |

With its own directories, and its own `hooks.port` in `config.lua`, a second
volee runs beside the first. When a wrapper script does that, set
`VOLEE_COMMAND` in it to the wrapper's name, so that the commands volee prints
and proposes are ones you can type.

## Hooks

Claude Code reports to volee through hooks, set up the way Rex does it: once,
for the account.

| Command | What it does |
| --- | --- |
| `volee agents setup` | adds volee's hooks to the settings of each agent found, at account level (`~/.claude/settings.json`) |
| `volee agents status` | says, for each agent, whether it is found and its hooks are `current`, `missing` or `outdated` |
| `volee agents remove` | takes volee's hooks out, and nothing else |
| `--agent claude`, `--project [DIR]`, `--dry-run` | one agent; one project's `.claude/settings.local.json` instead of the account's; say what would be done |

Each hook is a command, `<path of volee> hook <Event>`, for each of 18 events
(`SessionStart`, `PermissionRequest`, `Stop`...). The command reads the event,
finds the daemon of its home by itself and relays it: no port and no token are
written in the agent's files. It prints the daemon's answer to a permission
request, exits 0 at once when no daemon answers, and never starts one, so a
session is never blocked. volee leaves every other setting and hook as it is,
running it again changes nothing, and Codex and OpenCode are reported found or
not, `unsupported` for this version.

Claude Code reads its settings again as a session goes: a session that was open
takes the hooks at its next turn. The [guided start](getting-started.md#the-first-run)
does the same, and asks first. See [ADR 0022](../adr/0022-agents-hooks-at-account-level.md).

## Shell completions

```sh
volee completions fish > ~/.config/fish/completions/volee.fish
volee completions zsh > "${fpath[1]}/_volee"      # or any directory on your fpath
volee completions bash > ~/.local/share/bash-completion/completions/volee
```

bash, elvish, fish, PowerShell and zsh are supported. Run it again after an
upgrade, so that new commands complete too.

## Update

Run the installer again, or `cargo install` again, then `volee daemon stop`:
a daemon keeps running the version that started it, and the next command
starts the new one. `volee daemon stop` returns once the daemon is gone. (Up to
0.22.0 it returns before: when agents work, follow
[this order](https://github.com/volee-org/volee/blob/main/RELEASING.md#install-while-agents-work).)
A terminal window that was open during the update keeps
the old code and says so on its second line (`STALE`): press `q` and run
`volee` again. When the daemon is what is old, that line, and the commands the
old daemon does not know, give `volee daemon stop && volee daemon start`: your
agents keep running.

### Going back to an older version

A newer volee may upgrade the database the first time it opens it (0.22.0, 0.23.0,
0.24.0, 0.26.0, 0.30.0 and 0.32.0 do), and an older one then refuses to start: `the database schema is version
19, newer than the version 17 this volee supports`. 0.24.1 to 0.25.0 do not: 0.24.0 opens
their database, and 0.26.0 opens that of 0.27.0, 0.28.0 and 0.29.0. No version before 0.30.0 opens the one of 0.30.0;
0.30.0 opens that of 0.31.0 (version 17), and neither opens the one of 0.32.0 (version 19).
Copy your state before the new daemon starts once: an older volee does not open an upgraded database. Avoid going back to a version before 0.25.0 while missions are open: they may lose their actions,
and an agent it launches in one has none there. To be able to go back, copy the state **before** you install, with
the daemon stopped and the windows of volee closed:

```sh
volee daemon stop
cp -Rp ~/.local/state/volee/daemon ~/volee-state-before
cp -Rp ~/.config/volee ~/volee-config-before
```

To go back, stop the daemon, put both folders back in place of the current
ones, and run the installer of the version you want
(`https://github.com/volee-org/volee/releases/download/v0.23.1/volee-cli-installer.sh`).
What volee recorded since the copy is lost; your agents, repositories and
branches are not touched. An older volee also ignores a whole `config.lua` that
has a key it does not know, such as `prepare`, `disk` or `mouse` for 0.23.1,
`birds_after`, `claude.best`, `claude.light` and `repos.<name>.versions` for 0.24.3,
or `sound.remind_after`, `sound.quiet_hours` and `sound.notify_unfocused` for 0.25.0.

0.23.0 also erases hook events older than 14 days, a minute after its first
start. To keep them, write `history = { days = 0 }` in `config.lua` before.

## Uninstall

Take volee's hooks out of Claude Code's settings (everything else in the file
stays), and out of each repository where you ran `volee agents setup --project`
(or `volee doctor` before 0.23, which wrote them there):

```sh
volee agents remove                                # the account's settings
volee doctor --remove                              # in the repository
volee doctor --remove --project ~/code/api
volee doctor --user --remove                       # only if you ever used --user
```

Then stop the daemon, remove the login entry if you added it, and remove the
command:

```sh
volee daemon stop
volee daemon uninstall
rm ~/.local/bin/volee          # installed with the installer
cargo uninstall volee-cli      # installed with cargo
```

Last, remove volee's configuration and state:

```sh
rm -r ~/.config/volee ~/.local/state/volee/daemon
```

Your repositories, worktrees and branches are not touched.
