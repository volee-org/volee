# Terminal interface, stage 3: the trial

Date: 2026-12-14. Claude Code 2.1.346, `--model haiku`.

## Setup

- An isolated daemon: its own `VOLEE_CONFIG_DIR`, `STATE_DIR`, `DATA_DIR`,
  socket and hook port (47931), `held_question_timeout = 45`.
- Real agents in `cockpit-sandbox/volee-journeys`, one worktree each, hooks
  passed with `--settings`. Neither `~/.claude.json` nor the user settings were
  written.
- A private tmux server (`tmux -L volee-test3`) and a Rex session made for the
  trial (`volee-test-s3`). Every process started with `env -i`, so no `REX_*`,
  `TMUX*` or `HERDR_*` was inherited; a multiplexer's own variables were given
  back only to the interface running inside it.

## Results: 26 of 26, one only after a fix

| # | What was done | Proof |
| --- | --- | --- |
| 1 | Held requests show live | three "waits for you" in the header and cards |
| 2 | The half second guard | a `y` sent at once after selecting did nothing |
| 3 | Allow with `y` | the file the command makes, 42 ms after the key |
| 4 | Deny with a reason | transcript: the reason is the tool's error; no file |
| 5 | Deny with `n` | transcript: `Denied by the user in volee.`; commit unchanged |
| 6 | A command cut on screen | first `y` only opened it, the second allowed |
| 7 | Allow always (`a`) | `Bash(git tag *)` written by Claude Code; the next tag ran unasked |
| 8 | Leave to the terminal (`t`) | the dialog stayed in the agent's terminal; no file |
| 9 | Answered in the terminal first | the card left the interface |
| 10 | A question nobody answers | after the hold, the terminal showed its own dialog |
| 11 | A choice | tool result `"Which color?"="blue"` |
| 12 | A free text, typed slowly | tool result `"Which name?"="zebra, ya"`; the hold was extended and `y`, `a` decided nothing |
| 13 | An `ask_human` question | the agent read `postgres` with `read_messages` |
| 14 | Finished work | summary, risk with its reason, files, commits |
| 15 | The diff with `delta` or `less` | **failed first**, passed after the fix (below) |
| 16 | An editor outside a multiplexer | `nvim` in volee's terminal, the interface back after `:qa!` |
| 17 | AI review | "running", then "found nothing" after about 15 s |
| 18 | A fix request | "delivered (socket)"; the agent committed `eb4fe97` |
| 19 | Merge | `git log`: `5a9d367 Merge branch 's3-work'` |
| 20 | Journal | each decision, the fix request, the merge, the tidy |
| 21 | Tidy a merged worktree | the worktree is gone, the branch `s3-work` is kept |
| 22 | The diff in a Rex floating pane | a second block in `volee-test-s3`, capture below |
| 23 | The editor in a Rex floating pane | a second block running `nvim`, capture below |
| 24 | Diff and editor in a tmux split | a second pane running `git`, then `nvim` |
| 25 | Paste into the launch dialog | the name filled, nothing launched |
| 26 | The web page | still answers `200` (not opened in a browser this time) |

Rows 24 and 25 were run after the rebase on stage 4, with the merged build.
Rows 1 to 23 and 26 ran on the build before it.

### The diff in a Rex floating pane

```text
README.md
────────────────────────────────────────────────────────────────────────────────
───┐
1: │
───┘
# volee-journeys
Throwaway repository owned by the volee journeys. Reset at the start of every ru
n.
a trial line
(END)
```

### The editor in a Rex floating pane

```text
╭────────────── Explorer ──────────────╮│          ██╗      █████╗ ███████╗██╗
│                                 4/4 ││          ██║     ██╔══██╗╚══███╔╝╚██╗
╰──────────────────────────────────────╯│          ██║     ███████║  ███╔╝  ╚███
 󰝰 s3-perm                              │          ██║     ██╔══██║ ███╔╝    ╚██
 ├╴󰴉 src                                │          ███████╗██║  ██║███████╗   ██
 ├╴ README.md                        ○ │          ╚══════╝╚═╝  ╚═╝╚══════╝   ╚═
 └╴󰦪 allowed.txt                      ? │
                                        │
                                        │
                                        │  Find File
```

### The diff in a tmux split

```text
README.md
───────────────────────────────────────────────────────────────────────────────────────────────
───┐
1: │
───┘
# volee-journeys
Throwaway repository owned by the volee journeys. Reset at the start of every run.
a trial line
:
```

## What the trial found

- **Fixed.** A diff that fits on one screen closed at once: git sets
  `LESS=FRX`. The `q` typed to leave it then quit the interface. The pager now
  runs with `LESS=R`.
- **Fixed.** A held question was summed up by its raw JSON.
- **Fixed.** The Worktrees and Journal views offered the permission keys, which
  do nothing there.
- **Not fixed, older than this stage.** In a repository with no remote, once a
  branch is merged, the daemon may guess a sibling branch as its base and show
  it as ahead again (`s3-work` showed `+2` against `s3-ask`). The guess is in
  `volee-git`; the web page shows the same. A `base` in `config.lua` avoids it.
- A fix request reaches the agent framed by Claude Code as a message from
  another session. It says it comes from the person, and the agent followed it.

## Not tried for real

Covered by tests only, or not at all: a multi-select question, `lazygit` and
Diffview as the diff tool, an editor with its own window (`where = "app"`),
`ask_human` with no option.
