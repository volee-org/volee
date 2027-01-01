<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="volee" src="assets/brand/wordmark-light.svg" width="360">
  </picture>
</h1>

**The control tower for your coding agents: a coding agent orchestrator for your terminal that shows who needs you.**

[![CI](https://github.com/volee-org/volee/actions/workflows/ci.yml/badge.svg)](https://github.com/volee-org/volee/actions/workflows/ci.yml)
[![Docs](https://img.shields.io/badge/docs-volee--org.github.io-8839ef)](https://volee-org.github.io/volee/)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![MSRV](https://img.shields.io/badge/MSRV-1.90-orange)](https://github.com/volee-org/volee/blob/main/Cargo.toml)
[![Status: beta](https://img.shields.io/badge/status-beta-yellow)](#beta)

</div>

You run several Claude Code agents at once, across repositories. The scarce
resource is no longer typing, it is attention: every agent produces work to
read, questions to answer and permissions to grant, at moments you do not
choose. volee watches them all, shows who works for whom, and puts what needs
you one key away. It works in a plain terminal: Rex, tmux, tuios and herdr are
optional adapters.

<a id="beta"></a>
**volee is in beta.** It is used for real every day, but nothing is final.

- Screens, keys, settings and commands may change from one version to the next. There are defects, and each version says its known limits in the [CHANGELOG](CHANGELOG.md).
- Keep your work in git, read before you merge, read the CHANGELOG before an update, and [say what breaks](https://github.com/volee-org/volee/issues).
- The safety promises do not change: they are what [SECURITY.md](SECURITY.md) and the [docs](https://volee-org.github.io/volee/) say, no more.

<p align="center">
  <img src="docs/src/images/tour/hero.gif" alt="volee demo: the tree of agents, the list, a filter, Messages" width="860">
</p>

That is `volee demo`: the real interface on invented agents, with no setup,
no daemon and nothing of yours behind it. Try it right after installing.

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

Then type `volee`. The first time, it looks at your machine, shows what it
found and proposes what to write: a configuration file, and its hooks in
Claude Code's settings. Nothing is written before you agree, and
`volee agents remove` takes the hooks out.

## The tour

Every GIF below is recorded on `volee demo`; the
[full tour](https://volee-org.github.io/volee/guide/tour.html) has all nine
steps.

### 1. See every agent, who works for whom

<img src="docs/src/images/tour/screen.gif" alt="the tree, the list, the three windows, then the levels of the tree" width="860">

Leads, missions, workers and subagents as a tree, or one line each with the
most urgent first (`v`). Windows open over it: `M` is what waits for you, `R` the
finished work to review, `J` the journal of what was decided, `W` the worktrees.

### 2. Open an agent, and come back

<img src="docs/src/images/tour/open.gif" alt="the card of an agent, then its conversation" width="860">

`o` opens everything volee knows of an agent. `↵` opens its conversation in a
window: read, move in the history, go to the next agent. `i` writes to it, `ctrl+q`
stops writing, `q` closes.

### 3. Decide without leaving the screen

<img src="docs/src/images/tour/question.gif" alt="a permission allowed, a question answered" width="860">

`M` opens Messages, where everything that waits for you is answered. A digit or an
arrow chooses, `↵` sends, `i` answers in your own words, and `u` takes the answer
back for five seconds. Claude Code shows its own dialog too: the first answer wins.

### 4. Hand out work

<img src="docs/src/images/tour/launch.gif" alt="the new worker, mission and lead dialogs" width="860">

All work is a mission: say what you want with `space a w`, and one agent does it.
`a m` starts a coordinator for several agents or repositories, `a l` a lead you
talk to. Each dialog shows the exact command first.

### 5. Read finished work, then merge it

<img src="docs/src/images/tour/merge.gif" alt="finished work, its AI review, the merge" width="860">

`o` opens the summary, the risk, the files and what was left open. `r` asks
for a read-only AI review, `m` then `y` merges the commit you read.

### 6. Nothing to learn by heart

<img src="docs/src/images/tour/menu.gif" alt="the space menu" width="860">

`space` opens a menu with a line of help per entry; `?` lists the keys of the
screen you are on.

volee **observes** Claude Code through its hooks, `claude agents --json`, git
and `gh`. The daemon never starts an agent and never holds a terminal. Rules
(what is risky, what may merge by itself) are Lua.

## Keys

| Key | |
| --- | --- |
| `?` | every key of the screen you are on |
| `v`, `M` `R` `J` `W` | tree or list; Messages, To review, Journal, Worktrees over it |
| `n` | the next request that waits for you |
| `↑↓←→` or `hjkl` | move |
| `↵`, `i` | open the agent's conversation to read it, or to write (`ctrl+q` stops writing, then closes) |
| `p` | show it in Rex, tmux, tuios or herdr, when volee runs in one: its pane, else a new tab |
| `o` | open: the whole request, or the finished work |
| `1` to `9`, then `↵` | in Messages: choose an answer, then send it (`u` takes it back for five seconds) |
| `space a w` `a m` `a l` | new mission, mission with a coordinator, or lead |
| `space u s` | setup and repositories |
| `q` | quit (the daemon keeps running) |

## Documentation

[volee-org.github.io/volee](https://volee-org.github.io/volee/):
[the tour](https://volee-org.github.io/volee/guide/tour.html),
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
