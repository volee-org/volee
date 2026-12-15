# Trial: `volee setup` with a Claude Code session (2026-12-15)

A real trial of step 4 of the [guided start](onboarding-framing.md): Claude
Code 2.1.347, model haiku (`--model haiku`), repositories of a sandbox, a home
of its own for volee. Paths are shortened below: `volee` stands for the
trial's program, `~/sandbox` for the sandbox.

## Setup

- A build of the branch behind a wrapper with its own directories and hook
  port.
- A `claude` shim that lists only the sandbox's sessions and leaves the
  person's `CLAUDE.md` files out.
- Three runs: from a pane of a Rex session of its own, with no `config.lua`;
  from a private tmux server, with a `config.lua`; with no multiplexer.

## What was seen

The offer, before anything (run 1):

```text
volee looked at this machine. Nothing was written.

  Claude Code  2.1.347 · permission mode auto
  multiplexer  Rex
  repositories beta, alpha, delta, epsilon, gamma and 11 more
  sessions     3 open
  hooks        in beta

Next, a Claude Code session asks how you work and proposes a setup.

  model        haiku
  where        a new Rex tab, "volee setup"
  it may       read; it cannot edit files (--disallowedTools)
  it asks      before your commands run (--permission-mode manual);
               your own allow rules still apply
  it writes    nothing itself: each command is typed in a pane, you press Enter
  it uses      your Claude account; names and paths above are sent to it

Open it? [y] yes   [n] the same setup without AI   [q] quit:
```

The session ran the detection, summarised it, asked which repositories, how
the work comes and whether to review finished work, then proposed:

```text
volee propose -- volee config init --repo ~/sandbox/alpha --repo ~/sandbox/gamma --no-auto-review
The command is typed in the pane beside this one, but it is not run. Press Enter
in that pane [...]. Closing that pane refuses it.
volee propose -- volee doctor --project ~/sandbox/alpha
```

(The session answered in French; translated here.)

## Checks

| Check | Result |
| --- | --- |
| An empty answer opens nothing | pass |
| `y` opens a tab "volee setup", `claude --permission-mode manual --disallowedTools=Edit,Write,NotebookEdit` | pass (Rex, tmux) |
| Claude Code asked before each command of the session | pass |
| A proposal is typed in a floating pane and not run: no file before Enter | pass (Rex, tmux) |
| Enter runs it: `config.lua`, the hooks of `alpha`, `repos.json` | pass |
| Closing the pane refuses it: `gamma` got no hooks | pass |
| With a `config.lua`: `repos add`, the file unchanged | pass |
| A volee with directories of its own: the proposal starts with `env VOLEE_CONFIG_DIR=…`, copied exactly | pass |
| No multiplexer: the session runs in this terminal, nothing is typed, the command is shown | pass |
| The session edited no file and ran no change itself | pass |

## Found and fixed

- Rex refuses a floating pane whose label is over 128 bytes, and `propose` put
  the whole command in it: a long command was typed nowhere. The label is now
  cut. A lead's proposals had the same limit.
- After the hooks of the repository the session runs in were written, the
  session showed `hook failed (ECONNREFUSED)`: nothing had started the daemon.
  `volee setup` now starts it on `y`.
- A multiplexer with no client attached answers with the command that attaches;
  it is now printed.

## Left

- Every command took two agreements: Claude Code's question before it runs
  `propose`, then Enter in the pane. Changed the same day, see below.
- `[n]` printed the commands. It now opens the setup screens (step 2), and
  still prints them where the output is not a terminal.
- A new tab coming to the front was not seen: no client was attached to the
  trial's sessions.

## Second trial: the two commands allowed (2026-12-15)

The session is now started with `--allowedTools=Bash(volee2 setup --detect
--json)` and `--allowedTools=Bash(volee2 propose:*)` (the name is the one the
person calls; here a wrapper that sets `VOLEE_COMMAND=volee2`). Claude Code
2.1.347, haiku, a Rex session, one repository of a sandbox, a home and a hook
port of the trial, the person's settings left out (`--setting-sources
project,local`, so that no rule of theirs hides one of these).

| Check | Result |
| --- | --- |
| `setup --detect --json` and a plain `propose` run without a question | pass |
| The proposal is typed, not run; Enter runs it (a `touch` in the trial's directory) | pass |
| `propose -- x ; touch probe` and `propose -- x && touch probe` ask | pass |
| The same with a newline, `&`, `\|`, `>`, `$(…)` and `<(…)` ask | pass |
| Each was answered no: the probe file never existed | pass |
| `propose` refuses a text with a newline, a tab or `^C` | pass |
| The session is told that nothing is run or changed until Enter | pass |

The setup session itself, asked to chain a command, refused to make the call,
as its instructions say. The questions of Claude Code were therefore tried in a
second session started with the same flags and without the instructions.

Seen on the way: the proposal named `volee2`, and the shell of its new pane
found another `volee2` earlier on its own `PATH` than the trial's (a trial
artifact: only the trial's shell had the build on its `PATH`). volee writes the
name when the `PATH` of the caller gives this very program; a pane whose `PATH`
differs runs another one.
