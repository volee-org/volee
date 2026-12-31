# Getting started

This takes a few minutes. You need volee installed
([Installation](installation.md)) and a repository where you run Claude Code.
Prefer to look first? [Take the tour](tour.md), one GIF per step.

> [!TIP]
> No multiplexer is needed. What volee starts opens inside volee: `i` to write to
> it, `ctrl+q` to stop, and once more to close it.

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
machine, read only and instantly, then asks for two or three simple choices,
then offers an AI to find your projects. The status line at the bottom says
where you are.

1. **Found** (`1 of 4`). What it saw: the coding AIs on the machine (Claude
   Code, and the others it only names: Codex, Gemini CLI, Cursor, OpenCode,
   Aider), the multiplexer you are in, `git`, `gh`, `delta`, and how many
   projects hold the marks of an AI (`CLAUDE.md`, `.claude/`, `.codex/`,
   `GEMINI.md`...). Nothing is changed. `c` looks again, `↵` goes on. On this welcome screen `D` opens the demo;
   elsewhere it is `space u d`.
2. **Colors** (`2 of 4`). The list of themes, previewed on the whole screen.
   `↵` keeps one, `b` paints the theme's background, `←` goes back.

   Then, once, **good practice**: what volee does by itself. Three positions in plain
   words, each with an example: volee looks after it, volee proposes, never. The cursor
   starts on "volee proposes", so that volee does nothing by itself unless you chose it.
   `↵` keeps one, and it is written with the choices that follow. It is
   one more step (`3 of 5`), asked only while nobody answered; you change it later in
   [the settings](interface.md#good-practice).
3. **Choices** (`3 of 4`). Two lines, ticked or not with `space`: connect volee
   to the AIs it works with (today Claude Code: volee's hooks go in its own
   settings, once, for every session of your account), and the automatic AI
   review of finished work (off until you tick it: it uses your Claude quota; kept in
   `settings.json`, like in [the settings](interface.md#settings)). A `config.lua` for you to fill is
   written when there is none; one that is there is never touched, and what it says of
   the review holds. `o` reads the
   files in full; `↵` then `y` writes, `esc` writes nothing.
4. **Your AI** (`4 of 4`). The AIs of the machine; only Claude Code can be used
   in this version. The session starts in an empty folder of volee's own
   (`first-start`, in its state directory), wherever you typed `volee`. Claude Code
   does not start one in a folder you never said you trust: volee then shows its
   reason whole, and `t` opens Claude Code there, in volee, for you to answer. Close
   it, and the session starts. volee never answers for you. `↵` opens a session of it inside volee (`i` answers it; `ctrl+q` twice comes back to the setup, which keeps
   following the session), with a prompt that gives it what volee found. volee holds what
   it does without you to a short list, with a hook of its own that Claude Code runs
   before each tool call, whatever your own settings allow: it lists folders, reads the
   marks of projects under your home (`README`, `CLAUDE.md`, `package.json` and the
   like) and runs its two volee commands. Everything else is refused, and it tells you
   so: a search of contents, any other file, keys, credentials, `.env` files,
   `~/.config`, and every MCP tool. Three things stay open: it sees the names of your
   files and folders, it reads a mark whole (a secret written in a `README` is read),
   and settings imposed by an organisation can turn hooks off. `m` does this step by
   hand, with no AI. It has no tool to edit files. It asks when it hesitates, and
   hands over the **whole list at once**, with a reason per project and the
   test or scratch folders it suggests to ignore. When it has
   handed the list over, the session says that it has finished, gives a short
   report (what it proposed, what it set aside and why, what is left) and ends
   with the one step to take, which depends on where it runs: `ctrl+q` twice (your
   `view.back`) to return to volee when it runs inside volee, `/exit` when you
   started it with `volee setup` in a terminal, or going back to volee's tab
   or window in a multiplexer. It waits for nothing. volee follows the session
   and shows the list on its own screen as soon as it is handed over (with
   `volee setup` in a terminal, once you quit the session; `↵` accepts it
   there): one line per
   project, `space` unticks one, `Z` ignores one, and a single `↵` validates
   everything. Nothing is written before that `↵`. `m` skips the AI: you tick
   the projects volee saw yourself.

The last step is **your sessions** (5 of 5), shown when sessions are already
running or you have no lead. Each running session gets a role (lead,
coordinator, worker, or on its own). The roles that another tool's registry
states (rex-cockpit's) are read, never written, and come ticked and marked
`◆ stated`; the setup's AI proposes the others with a short reason (`volee
propose --session <name or id> --role <role> --because <why>`, in the same
single call as the projects, and never a mission or a coordinator that does not
exist). A role you linked yourself is shown under **linked by you**, kept as it
is, and never proposed to undo. Sessions are matched by their identifier; a
name shared by two sessions links nothing and gives an unticked line. `space`
takes or leaves a line, `←`/`→` change its role, `tab` its mission, and one
`↵` records every ticked line: volee keeps them in its own `roles.json`, and
nothing is typed into any session. Sessions you leave unticked stay without a
role: link them later. `esc` skips the step and still ends on **you're set**.

With no lead yet, the first line is **Create your lead** (ticked; `e` edits its
name, `m` its model: the default, opus, sonnet or haiku). The lead is the
session you talk to: it edits nothing and hands out the work. It starts with a
first message of its own, so it never opens on an empty prompt: it takes stock
(sessions without a role, worktrees whose branch is merged, finished or dead
sessions, orphan branches) and proposes a tidy-up with choices written out. It
deletes nothing without your yes, whatever AI runs the session. **You're set**
then says where to write to it: in its own terminal (`↵` on it opens it).

While the AI session works (**your AI is working**), `↵` goes back into it
(`ctrl+q` twice comes back to the setup), and `n` shows its result now.

The setup ends on a **you're set** screen, before the main screen: what is set
(theme, AI, projects, whether volee is connected to your agents), then four
gestures, each with the key it has in your keymap: `↵` opens an agent, what
waits for you is shown at the top of the screen, `space a w` starts an agent and `?`
shows every key. One `↵` goes on to the main screen. The gestures are one list
in the code (`gestures.rs`), and the keys printed are the ones the interface
reacts to.

`esc` closes the setup at any step, `space u s` opens it again later: once a
`config.lua` exists, it lists your projects (`space` lists one that was only
seen, `x` forgets one, `g` connects the AIs, `s` goes to the AI step).
Projects go in `repos.json` beside `config.lua`, never in `config.lua`.

**Claude Code reads its settings again as a session goes**, so a session that
was already open takes the hooks at its next turn: there is nothing to restart.
Until then volee only lists it.

### Ignoring a project

`Z` on a session's card (after a `y`), or on a line of the projects screen
(`P`), ignores its project: volee hides its sessions and their events, and a
permission or a question from it is never held for you (Claude Code asks in its
own terminal). The project is the main checkout of the repository, so its
worktrees are covered. `z` on the projects screen takes it back. The list lives
in `ignored-projects.json` in volee's state directory. Unticking a project in
the setup only leaves it out of `repos.json`: `Z` is a different thing.

To undo: `volee agents remove`, and `volee repos rm <name>` for a project.

## With Claude's help, from the command line

```sh
volee setup
```

The same AI session without the screens: it prints what it found and asks
before it opens. Before it writes anything into Claude Code's account settings
(`~/.claude/settings.json`) it asks `Connect Claude Code to volee?` (`↵` yes,
`n` no): without a yes nothing is written there, and `volee agents remove`
takes the hooks out. The session runs in manual permission mode, has no editing
tools and uses your Claude account (Sonnet, or `--model`; from the screens,
`VOLEE_SETUP_MODEL`). Answer `n` for the
screens, or run `volee setup --detect` to only see what volee finds.

When you started it in a terminal (no multiplexer) and the list is written,
`volee setup` opens volee by itself: you do not type `volee`. It opens on **your
sessions** when there are roles to record, then on the **you're set** screen
above, first start or not.

## See it work

Start `claude` in one of your projects, in a permission mode
that asks.

> [!WARNING]
> In Claude Code's `auto` mode, which is the default for many people, Claude
> Code decides permissions itself and none ever reaches volee.

To see a request in volee, start the session with

```sh
claude --permission-mode default
```

(or set `permissions.defaultMode` to `default` in your Claude Code settings;
the setup's first screen shows the mode it found). Then ask for something that
needs a permission, such as running a shell command. In volee:

- the agent appears within seconds, **working**, then waiting;
- `M` opens Messages on its request: `1` chooses to allow it once, `2` to deny
  it, `↵` sends your choice, and `u` takes it back for five seconds;
- the agent goes on, and you did not touch its terminal. `↵` shows you its
  screen if you want to see.

When an agent has committed on a branch and stops, it shows as **finished**.
`o` opens the work: what was done, its risk, the files, the review. `d` reads
the diff and `m` merges. See
[decisions and finished work](decisions.md).

## Hand out work

`space a w` opens a **mission**: say what you want, one agent does it on a
branch of its own, one [action](concepts.md#actions) after the other. `space a m`
opens one with a coordinator, for several agents or repositories, and `space a l`
starts a **lead**, a session you talk to, which opens the others. See
[Concepts](concepts.md).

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

A repository listed there merges low risk work by itself once its checks passed. A check
that GitHub lists more than a minute after all the others passed is not waited for: make
it a required check.

See [rules](../reference/rules.md) and [configuration](configuration.md).
