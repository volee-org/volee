<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="volee" src="assets/brand/wordmark-light.svg" width="360">
  </picture>
</h1>

**A control tower for your coding agents, in your terminal.**

[![CI](https://github.com/volee-org/volee/actions/workflows/ci.yml/badge.svg)](https://github.com/volee-org/volee/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-volee--org.github.io-8839ef)](https://volee-org.github.io/volee/)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![MSRV](https://img.shields.io/badge/MSRV-1.90-orange)](https://github.com/volee-org/volee/blob/main/Cargo.toml)

</div>

You run several Claude Code agents at once, across repositories. The scarce
resource is no longer typing, it is attention: every agent produces work to
read, questions to answer and permissions to grant, at moments you do not
choose. volee watches them all, shows who works for whom, and puts what needs
you one key away.

```text
  VOLEE   [1 Tree]  2 All   3 Messages   4 Journal   5 Worktrees                                             demo
──────────────────────────────────────────────────────────────────────────────────────────────────────────────────
╭─ RAIL ─────────────────╮ ┏━ TREE · lead ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
│ ▾ LEADS ────────────── │ ┃   ◆ lead                                             lead      ⠴ working     31%  ┃
│   ◆ lead             ◉ │ ┃   ├─ ◆ refunds                                       mission   ⠴ working     22%  ┃
│                        │ ┃ ▸ │  ├─ ● refunds-api                                worker    ◉ permission  48%  ┃
│ ▾ MISSIONS ─────────── │ ┃   │  │  ╰─ ◆ Explore: how orders are paid                              ⠴ 3 min   ┃
│   ◆ refunds          ◉ │ ┃   │  ╰─ ⠴ refunds-web                                worker    ⠴ working     27%  ┃
│                        │ ┃   ╰─ ● docs-fix                                      worker    ✓ finished     9%  ┃
│ ▾ ON THEIR OWN ─────── │ ┃                                                                                   ┃
│   ○ notes            ○ │ ┃  A worker under a mission is launched by its coordinator.                         ┃
│   ◉ search-spike     ◉ │ ┃  docs-fix is finished: select it and press o to read it.                          ┃
╰─ ? keys ───────────────╯ ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
╭─ ▸ worker · refunds-api · permission ───────────────────────────────────────────────────────────────────────────╮
│ Bash  make migrate                                                                                              │
│       Apply the refunds table to the local database                                                             │
│ y allow once  a always  n deny  r reason  t terminal  o whole                                                   │
╰─────────────────────────────────────────────────────────────────────────────────────────────────────────────────╯
```

This is `volee demo`: the interface on invented agents, with no setup.

## What you get

- **Every agent on one screen.** Leads, missions, workers and subagents as a
  tree, or one line each with the most urgent first: state, branch, changes,
  model, context used.
- **Decisions without leaving the screen.** Allow or deny a permission, answer
  a question, read finished work with its risk and an AI review, then merge or
  ask for a fix.
- **An agent's screen inside volee.** `↵` opens its Rex or tmux pane, your
  keys go to it, `ctrl+q` comes back.
- **Work handed out from the same place.** `space a w`, `space a m` and `space a l` start a worker, a mission or a
  lead, each on its own branch.
- **Your rules, in Lua.** What is risky, who reviews it, what may merge by
  itself.

volee **observes** Claude Code through its hooks, `claude agents --json`, git
and `gh`. The daemon never starts an agent and never holds a terminal.

## Install

macOS or Linux, with [Claude Code](https://code.claude.com) 2.1.330 or later
and git 2.40 or later.

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

Or from source, with Rust 1.90 or later:

```sh
cargo install --locked --git https://github.com/volee-org/volee volee-cli
```

## First run

```sh
volee
```

The first time, volee looks at your machine, shows what it found and proposes
what to write: a configuration file, and its hooks in the repositories you
pick. Nothing is written before you agree. Sessions that were open take the
hooks at their next turn: there is nothing to restart.

`volee setup` does the same with a Claude Code session that asks you a few
questions, and `volee demo` shows the interface without touching anything.

## Keys

| Key | |
| --- | --- |
| `?` | every key of the screen you are on |
| `1` to `5` | Tree, All, Messages, Journal, Worktrees |
| `↑↓←→` or `hjkl` | move |
| `↵` | view the agent inside volee (`ctrl+q` back) |
| `p` | go to its pane in Rex or tmux |
| `o` | open: the whole request, or the finished work |
| `y` `a` `n` | allow once, always, deny |
| `space a w` `a m` `a l` | new worker, mission or lead |
| `space u s` | setup and repositories |
| `q` | quit (the daemon keeps running) |

## Documentation

[volee-org.github.io/volee](https://volee-org.github.io/volee/):
[getting started](https://volee-org.github.io/volee/guide/getting-started.html),
[the interface](https://volee-org.github.io/volee/guide/interface.html),
[configuration](https://volee-org.github.io/volee/guide/configuration.html),
[rules](https://volee-org.github.io/volee/reference/rules.html),
[architecture](https://volee-org.github.io/volee/architecture/overview.html)
and [design decisions](https://volee-org.github.io/volee/adr/README.html).

## Contributing

Contributions are welcome, including ones written with coding agents. Start
with [CONTRIBUTING.md](CONTRIBUTING.md); agents read [AGENTS.md](AGENTS.md).
By participating you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.
