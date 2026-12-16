# Getting started

This takes a few minutes. You need volee installed
([Installation](installation.md)) and a repository where you run Claude Code.

To look before touching anything:

```sh
volee demo
```

It shows the interface on invented agents, with no daemon, no Claude Code and
no cost. `q` leaves.

## The first run

```sh
volee
```

With no `config.lua`, volee opens its **setup** once. It first looks at the
machine, read only and instantly, then goes through three numbered steps and a
last screen. The status line at the bottom says where you are.

1. **Found** (`1 of 3`). What it saw: the version of Claude Code, its
   permission mode, the hooks already there, the multiplexer you are in, the
   sessions running, the repositories they work in (and their neighbours),
   `git`, `gh`, `delta` and your editors. Nothing is changed. `+` adds a
   repository by its path, `c` looks again, `s` sets up with Claude's help (see
   below), `D` opens the demo, `↵` goes on.
2. **Colors** (`2 of 3`). The list of themes, previewed on the whole screen.
   `↵` keeps one, `b` paints the theme's background, `←` goes back.
3. **Proposal** (`3 of 3`). What it would write, one line each: a `config.lua`
   when there is none, with one line per repository under it, the colors you
   chose, the automatic AI review of finished work (it uses your Claude
   quota), and volee's hooks in each repository. Repositories are ticked only
   where a session runs, where you started volee, or where you typed the path;
   `space` ticks or unticks a line, `o` reads a change in full (the file opens
   as a viewer: any key closes it). `↵` then `y` writes; `esc` writes nothing.
4. **Done**. What was written and how to undo it (`volee agents remove`; for
   a project, `volee agents remove --project <repository>`).

`esc` closes it at any step, `S` opens it again later: once a `config.lua`
exists, `S` lists your repositories, where `+` adds one, `space` turns its
hooks on or off and `x` forgets one.

**Claude Code reads its settings again as a session goes**, so a session that
was already open takes the hooks at its next turn: there is nothing to restart.
Until then volee only lists it.

## With Claude's help

```sh
volee setup
```

It prints what it found and asks: with AI, a Claude Code session opens, reads
what volee detected, asks you a few questions and types each change as a
command in a pane of its own, **which you run with Enter**. It runs in manual
permission mode, has no editing tools and uses your Claude account (Sonnet,
or `--model`). Answer `n` for the same setup without AI, or run
`volee setup --detect` to only see what volee finds.

## See it work

Start `claude` in one of the repositories you ticked, in a permission mode
that asks. **In Claude Code's `auto` mode, which is the default for many
people, Claude Code decides permissions itself and none ever reaches volee.**
To see a request in volee, start the session with

```sh
claude --permission-mode default
```

(or set `permissions.defaultMode` to `default` in your Claude Code settings;
the setup's first screen shows the mode it found). Then ask for something that
needs a permission, such as running a shell command. In volee:

- the agent appears within seconds, **working**, then waiting;
- select it: the panel at the bottom shows the request. `y` allows it once,
  `n` denies it, `o` reads all of it;
- the agent goes on, and you did not touch its terminal. `↵` shows you its
  screen if you want to see.

When an agent has committed on a branch and stops, it shows as **finished**.
`o` opens the work: what was done, its risk, the files, the review. `d` reads
the diff and `m` merges. See
[decisions and finished work](decisions.md).

## Hand out work

`+` starts a **worker** (one task, one repository, its own branch), a
**mission** (one goal over several repositories) or a **lead** (a session you
talk to, which starts the others). See [Concepts](concepts.md).

## Tune it

Nothing here is required, and the defaults are cautious. A `rules.lua` says
what is risky in your repositories:

```lua
-- ~/.config/volee/rules.lua
return {
  sensitive_paths = { "src/payments/**", "infra/**" },
  auto_merge = true,                        -- only in the repositories listed below
  auto_merge_repos = { "/home/me/code/docs" }, -- full paths
}
```

See [rules](../reference/rules.md) and [configuration](configuration.md).
