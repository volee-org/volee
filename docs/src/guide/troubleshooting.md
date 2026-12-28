# Troubleshooting

Start with `volee daemon status` and `volee doctor`: they say what is missing.
The daemon's log is `~/.local/state/volee/daemon/logs/daemon.log`;
`VOLEE_LOG=debug` makes a daemon started with it say more.

## An agent does not appear

volee shows what `claude agents --json` lists: check that the session is there.
A `claude -p` run is not an agent. A session that ended is hidden: `.` shows
what ended.

## An agent appears, but its permissions and questions stay in its terminal

Its hooks are missing, or are of the earlier format and post to another port
than the daemon listens on. When volee can tell, the panel of the waiting agent
says which, with the command: `volee agents setup`. Run it: the session takes
the hooks at its next turn, no restart. `volee agents status` says what is in
place. Sessions that volee launched carry the hooks by themselves.

## A question shows only "running PreToolUse hooks" in the terminal

The connection to Claude Code was written by volee 0.19.1 or earlier, whose
hook holds a question and draws nothing in the terminal for up to ten minutes.
volee offers to update it when it starts (`Enter`); if you said `n`, run
`volee agents setup`. `volee agents status` says `outdated` until you do. After
the update the question shows in the terminal and in volee at the same time,
and the first answer wins.

## volee says "too late", but the question is still in the terminal

A known limit. When you send a message in the terminal of an agent while its
question is on the screen, volee may take the question for answered: it leaves
Messages, and an answer from volee is refused. Your message is not lost, and
the agent still waits. Answer in its own terminal.

## The second line says `STALE`

This window is older than the daemon or the installed program: volee was
updated while it stayed open, and it still runs the old code (a fixed bug is
still in it). Press `q` and run `volee` again. If it comes back right after,
the command you type is not the one that was updated: `command -v volee` says
which file runs, and `volee --version` its version. The window never restarts
itself.

When the line names the daemon instead, the window is fine and the daemon is
from before the update. Run the command it shows, `volee daemon stop && volee
daemon start`, in another terminal: your agents keep running, a permission or a
question volee was holding is asked in its agent's terminal, and the window
comes back by itself. A command that says "the daemon that runs is older than
this volee" wants the same.

## `↵` does not open the agent's screen

The [live view](interface.md#the-live-view) works for agents in Rex and tmux
panes found for sure, and for sessions of Claude Code's background (it runs
`claude attach` in a terminal of its own). volee says where the agent is
otherwise: a session typed in a bare terminal tab opens once you press `←` on
its empty prompt. A session that
started before the hooks were installed is found by its process or guessed from
its directory until its next turn brings the hooks.

## `copied`, but there is nothing to paste

- `copied (by the terminal)` or `copied (by tmux)`: volee asked your terminal to
  copy, and a terminal never answers. Some refuse by default:
  [the table](interface.md#with-your-terminals-own-selection) says which.
- `not copied: ...` names the program that failed. [`mouse.copy`](configuration.md#mouse)
  sets another one.

## There is no sound for a question

Run `volee doctor`: it names the sound player it found and the sound of each
kind. No player means no sound: install `afplay` (macOS has it), `paplay`,
`pw-play` or `canberra-gtk-play`, or name yours with `sound.player` in
`config.lua`. Then `volee sound test` plays the question's sound once. Check
that `sound.enabled` is not `false` and the volume is not `0`, and that a
question you answered in the terminal at once rings nothing by design.

## The daemon does not start

The log says why. `the database schema is version ..., newer than ...` means a
newer volee already opened this database: install that version again, or
[go back](installation.md#going-back-to-an-older-version) with the copy you
made. Without a `hooks.port`, volee takes `47835` or, when it is
taken, a free port and remembers it (`volee doctor` says which, and why). When
you set [`hooks.port`](configuration.md#hooks) yourself, `cannot listen for
hooks on 127.0.0.1:...` means that port is taken: set another and run
`volee agents setup` again only if you wrote the earlier `http` hooks (`volee doctor` says so). `cannot find a port` means no
port at all could be bound on `127.0.0.1`.

`another volee daemon is already running` with no daemon that answers means
that the one before still finishes something, such as a merge: `volee daemon
stop` waits for it, 2 minutes at most, and names its pid.

## `config.lua` is ignored

The daemon says so in its log and uses the defaults when the file fails, or is a link that leads nowhere (a dotfiles folder that
moved).
`volee config check` shows the file and line.

The defaults apply meanwhile, to everything the file says (reports, reviews and
sound come back on if you had turned them off), but no history is erased.
`volee daemon status` says when the running daemon does not use the file. The
daemon reads it when it starts: fix it, then stop and start the daemon.

## A rules file is broken

volee then gives every change the safest answer (high risk, no automatic
merge) and says so. `volee doctor` shows the file and line.

## A merge is refused

The message says why. The common cases: no open pull request at the branch's
tip (push and open one); the main checkout is not on the base branch or has
uncommitted changes (for a repository without GitHub); a guessed base that is
not the one you want ([set it](configuration.md#the-base-branch)).

## volee refuses you as if you were an agent

What only you do (write as yourself, merge, decide, set aside) is refused when
volee cannot tell that it is you, and the message says why
([ADR 0059](../adr/0059-in-doubt-it-is-not-the-person.md)):

- *Typed with `!` in Claude Code*: the command is the agent's there. The message
  gives it to you, to run in a terminal.
- *From a program with no terminal* (a scheduled job, a launcher, an editor):
  run it in a terminal.
- *An agent it does not list*: a session just started or resumed. Wait a few
  seconds, then try again.

- *Its environment names an agent*: your terminal, or the multiplexer it is in, was
  opened by an agent and kept its name. Waiting changes nothing: put `env -u
  CLAUDE_CODE_SESSION_ID` before the command, as in `env -u CLAUDE_CODE_SESSION_ID
  volee tell api "go on"`. The interface is not concerned.

What you wrote is not lost: the interface gives it back, and `volee tell` prints
a message it read from its standard input.

## A worktree cannot be removed

Worktrees says why: an agent is in it, it has uncommitted changes, it is locked,
a program runs in it, git could not read it, or nothing proves its work landed.
A dimmed row is still being read: the title says how many are left. volee does
not force it; `git worktree remove` is yours to run.

# Questions

**Does volee read my code or send it anywhere?** volee runs on your machine and
listens on the loopback interface only. It runs your `git` and `gh`, and Claude
Code for reviews, resumed sessions and the
[one-line description](configuration.md#descriptions) of each agent, which use
your account as usual. For a description it sends the agent's task, or your
first requests to it, to a small model; `descriptions = { model = false }` turns
that off.

**Does it change my Claude Code settings?** Only with `volee agents setup`
(or when you agree to it in the setup), and only its own entries. `volee
doctor` only looks.

**Do agents have to be started by volee?** No. Every Claude Code session of the
machine is listed. Those volee launched also know their place (worker, mission,
lead).

**What happens if volee is not running?** Claude Code behaves as usual: a hook
that cannot reach the daemon does not block it.

**Can agents of other AIs use it?** They can
[ask you a question](../reference/mcp.md). volee does not observe them
otherwise.

**Does quitting the interface stop anything?** No: the daemon keeps running,
and agents are not volee's processes. What you did right before is
[waited for](interface.md#what-you-did-right-before-quitting).
