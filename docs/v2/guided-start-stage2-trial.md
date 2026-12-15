# Trial: the setup screens (guided start, stage 2, 2026-12-15)

A real trial of the [guided start](onboarding-framing.md), stage 2: the setup
screens, the repositories screen and the path field of `+`.

## Setup

- A build of the branch on an empty home of its own (no `config.lua`). Its
  default hook port was changed to 47994 for the trial only: with no
  configuration file the port is the default one, which another daemon of the
  machine held.
- `claude` behind a wrapper whose `agents` command lists the sandbox sessions
  only, everything else being Claude Code 2.1.347.
- The interface in a 120x36 pane of a private tmux server.
- Sandbox repositories, two haiku sessions started by hand in two of them.

## Checks

| Check | Result |
| --- | --- |
| The setup opens by itself at the first run; detection shows Claude Code, multiplexers, tools, sessions and repositories | pass |
| The proposal writes nothing before `↵` then `y`; `o` shows the whole hooks file, its token not shown | pass |
| Two lines unticked: `config.lua` and the hooks of one repository written, `review = { auto = false }`, the others untouched | pass |
| The next start does not open the setup; `S` shows the repositories | pass |
| `+` on the repositories screen adds a repository to `repos.json`; `config.lua` is not rewritten; the list follows | pass |
| `+` dialog: path typed, `tab` completes, a haiku worker starts in its worktree and answers | pass |
| The daemon receives the hooks of the worker, and of a `claude` run by hand in the repository whose file the setup wrote | pass |
| `doctor --remove --project` removes the file the setup created | pass |
| From the first screen `D` plays the demo and `q` comes back to it; `esc` shows the empty tree, whose `S` reopens the setup | pass |
| `volee setup` then `n` opens these screens | pass |
| `s` opens the Claude Code setup session in a new tmux tab (haiku for the trial), which asks before it reads | pass |
| Each repository is a line of the proposal, ticked only where a session runs; one ticked by hand stays ticked after `c`; the `config.lua` written lists the ticked ones alone | pass |

## Found and fixed

- Paths were cut at their end, which is what names them; the list of
  repositories stopped at five with half the window empty.
- After completing to a repository, `tab` went on into its folders instead of
  the next field.
- A suggestion and "git repository" ran into each other.
- A typed path already listed still offered to be remembered.

## Left

- A worker launched with `+` under nobody is in All, not in Tree: the rail has
  no section for a worker without a mission or a lead.
- The proposed `config.lua` takes every repository seen; a single one cannot be
  left out of the file from the screen.
