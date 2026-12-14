# Multiplexer verification: tmux and herdr

What every command of [section 8 of the framing](tui-framing.md) really does,
run on 2026-12-14 on throwaway servers, for the stage 4 adapters. Versions:
**tmux 3.8**, **herdr 0.8.2**, macOS. Raw outputs are in `mux-fixtures/`.

Marks: **verified** (run, result seen), **not verified** (not run, or read in
documentation only), **impossible** (no way found to do it).

## What the adapters must do differently

1. **tmux cuts a command at a trailing `;`**, even in argument-list form.
   `send-keys -l -- 'echo a;'` types `echo a`; a lone `;` types nothing; an
   argument of `new-pane -- ...` ending in `;` turns the following arguments
   into a second tmux command. Rule: in every argument given to tmux that ends
   in `;`, insert `\` before that final `;`.
2. **A single command argument goes through a shell** in `new-pane` and
   `new-window`; two or more are executed directly. Never pass exactly one.
3. **`herdr pane run` is a shell line**, not an argument list: arguments are
   joined with spaces and typed, so `'a b'` splits, `$HOME` expands and `;`
   separates. The adapter must quote each argument for the shell itself.
4. **A newline in typed text runs it**, in both (`send-keys -l`,
   `pane send-text`). `Run::Typed` must refuse or strip newlines.
5. **herdr has no `pane focus <id>` in its CLI, but its socket has
   `pane.focus`**, which works, across workspaces, and the attached client
   follows. Without it, only tabs, workspaces, recognised agents and
   neighbouring panes can be focused.
6. **Target tmux sessions by id (`#{session_id}`, `$0`)**, never by name: a
   name may contain `:` and then cannot be targeted, and `-t pro` also matches
   a session named `proj`.
7. **List panes with `tmux -u` and tab separators**: paths hold spaces, and in
   a C locale without `-u` tmux replaces each tab with `_`.
8. **Pane ids are reused** after a tmux server restart (`%0` again), and herdr
   restores `w1:p1` after a restart with a new `terminal_id`. A pane id from a
   variable is valid only if its shell process is an ancestor of the agent's
   process: check that, not only that the pane exists.
9. **The variables must include the socket**: for herdr, `HERDR_PANE_ID` alone
   is ambiguous between named sessions, so the hook should also send
   `HERDR_SOCKET_PATH`. For tmux, `TMUX` starts with the socket path: use
   `tmux -S <socket>`.
10. **A float that fails to start is silent**: `new-pane -- /nope/bin x`
    answers exit 0 with a pane id, and the pane is gone.

## Method and isolation

- Every command ran under `env -i`, with a temporary `HOME`: no `REX_*`,
  `TMUX*` or `HERDR_*` inherited, no user configuration.
- tmux: `TMUX_TMPDIR=<tmp> tmux -L volee-probe -f /dev/null`, written `tmux`
  below. Attached clients were real `tmux attach` processes in pseudo
  terminals.
- herdr: `HOME=<tmp> XDG_CONFIG_HOME=<tmp>/.config herdr --session
  volee-probe`, written `herdr` below. `herdr status` showed the socket under
  `<tmp>` before any pane command. The attached client was a `herdr` process
  inside a pane of the private tmux server, read with `capture-pane`.
- Both servers were stopped and no process was left. The real
  `~/.config/herdr` listing was identical before and after; no herdr server of
  the user was running.
- In the fixtures, the temporary directory reads `/tmp/volee-probe`, the
  temporary `HOME` reads `~`, host and user names are replaced.

To isolate herdr, `--session <name>` alone gives a separate socket
(`~/.config/herdr/sessions/<name>/herdr.sock`) but shares the configuration;
a temporary `HOME` separates both.

## tmux 3.8

### Listing and finding

| What | argv | Result | Mark |
| --- | --- | --- | --- |
| Version | `tmux -V` | `tmux 3.8` | verified |
| List panes | `tmux list-panes -a -F '#{pane_id} #{pane_pid} #{pane_current_path} #{session_name}:#{window_index}'` | `%2 24535 /tmp/volee-probe/with space proj:0` (a path with a space: not parseable by spaces) | verified |
| List panes, tabs | same with tabs between fields, `pane_current_path` last | one tab-separated line per pane | verified |
| Same, C locale | `LANG=C LC_ALL=C tmux list-panes ...` | `%0_/tmp/volee-probe/alpha`; with `-u`, the tab is kept | verified |
| No server | `tmux list-panes -a` | exit 1, `error connecting to .../volee-probe (No such file or directory)`; after `kill-server`: `no server running on ...` | verified |
| Other socket | `env -i tmux -S <socket> list-panes -a -F ...` | same list | verified |
| Gone pane | `tmux list-panes -t %99` | exit 1, `can't find pane: %99` | verified |
| Gone pane, `display-message` | `tmux display-message -p -t %99 '#{pane_id}'` | exit 0, empty line: **not usable as an existence check** | verified |
| By variable | `env \| grep ^TMUX` in a pane | `TMUX=<socket>,<server pid>,<session>` and `TMUX_PANE=%0` (and `TMUX_TMPDIR`, ours) | verified |
| By process id | `ps -o ppid=` walked up from a grandchild | `25879 sleep`, `25878 sh`, `25876 sh`, `24525 -sh` (= `pane_pid` of `%0`), `24524 tmux` | verified |

A process whose parent shell exited is reparented to pid 1 and cannot be
walked up to any pane.

### Show

| What | argv | Result | Mark |
| --- | --- | --- | --- |
| Clients | `tmux list-clients -F '#{client_name} #{client_session} #{window_index} #{pane_id} #{client_activity} #{client_flags}'` | `/dev/ttys018 proj 0 %0 1797220220 attached,focused,UTF-8` | verified |
| No client | `tmux list-clients` | exit 0, empty | verified |
| Move one client | `tmux switch-client -c <client> -t %3` | the client shows `%3`: other window, and from another session too | verified |
| From outside, no `-c` | `tmux switch-client -t %3` | moves the most recently active client | verified |
| From inside a pane, no `-c` | `tmux switch-client -t %2` | moves the client of that pane's session, even when another is more recent | verified |
| No client | `tmux switch-client -t %3` | exit 1, `no current client` | verified |
| Bad target | `-t %99`, `-c /dev/nope` | exit 1, `can't find pane: %99`, `can't find client: /dev/nope` | verified |
| Attach on a pane (`AttachWith`) | `tmux attach -t %5` | the new client opens on the window of `%5` | verified |

`switch-client -t <pane>` alone selects the session, window and pane: the
`select-window` and `select-pane` of the framing are not needed. The current
window and pane belong to the **session**, so every client on that session
follows.

With a non-default socket, the `AttachWith` sentence needs it:
`tmux -S <socket> attach -t %5`.

### Floating panes, tabs

| What | argv | Result | Mark |
| --- | --- | --- | --- |
| Float | `tmux new-pane -d -P -F '#{pane_id}' -t %0 -c <dir>` | `%4`, `#{pane_floating_flag}` = 1; with `-d` the client keeps its pane | verified |
| Float, focused | same without `-d` | the attached client's active pane is the new one and draws it | verified |
| Focus back and forth | `tmux select-pane -t %0`, `-t %3` | works on a floating pane | verified |
| Typed | `tmux send-keys -t %4 -l -- 'touch typed-marker'` | text at the prompt, the file does not exist | verified |
| Typed at once | `send-keys` right after `new-pane` | the text is kept (echoed once before the prompt) | verified |
| Trailing `;` | `send-keys -l -- 'echo a;'` / `'echo b\;'` / `';'` | types `echo a` / `echo b;` / nothing | verified |
| Newline | `send-keys -l -- $'touch newline-marker\n'` | **runs** | verified |
| Run | `tmux new-pane ... -- sh -c '...' sh 'a b' '$HOME' 'x;y' 'end;' 'last'` | arguments arrive literally up to `end`, then `no last window`, exit 1 | verified |
| Run, escaped | `... -- sh -c '...' sh 'end\;'` | receives `end;` | verified |
| Run, one argument | `... -- 'echo "$((1+1))" > one.txt'` | run by a shell: `2` | verified |
| Run, after exit | `list-panes` | the pane is gone | verified |
| Run, missing program | `... -- /nope/bin x` | exit 0, a pane id | verified |
| Without floating | `tmux split-window -d -P -F '#{pane_id}' -t %0 -c <dir>` then `send-keys -l` | typed, not run | verified |
| Tab | `tmux new-window -d -P -F '#{pane_id}' -t '$0:' -n 'my tab' -c <dir> -- sleep 300` | new window, client not moved | verified |
| Tab, session by name | `-t pro:` with only `proj` | the window is created in `proj` | verified |
| Tab, exact name | `-t =pro:` | exit 1, `can't find session: pro` | verified |
| Tab, no session | `tmux new-session -d -s group -n first -c <dir> -P -F '#{pane_id}'` | pane id; again: `duplicate session: group` | verified |
| Name with `:` | `new-session -s my.repo:x`, then `-t =my.repo:x:` | created, then `can't find session: my.repo`; `-t '$0:'` works | verified |

### Oldest version

Source: the `CHANGES` file shipped with tmux 3.8. "Not stated" means the file
does not say when it appeared; only 3.8 was run.

| Feature | Since | `CHANGES` section |
| --- | --- | --- |
| Pane ids, `TMUX_PANE` | 1.5 | 1.4 to 1.5 |
| `list-panes -a` | 1.5 | 1.4 to 1.5 |
| `new-window -P`, `split-window -P` | 1.5 | 1.4 to 1.5 (`-F` with them: not stated) |
| `list-panes -F` | 1.7 | 1.6 to 1.7 |
| `send-keys -l` | 1.7 | 1.6 to 1.7 |
| `new-window -c`, `new-session -c`, `#{pane_current_path}` | 1.9 | 1.8 to 1.9 |
| `switch-client -t <window>` | 1.9 | 1.8 to 1.9 (a pane target: not stated) |
| Commands as several arguments | 2.0 | 1.9a to 2.0 |
| `new-pane` (floating) | **3.7** | 3.6b to 3.7 (3.7c fixes a crash when the window is zoomed) |
| `#{pane_pid}`, `switch-client -c`, `#{client_activity}` | not stated | |

So: **2.0 or later** for the adapter, **3.7 or later** for a floating pane,
`split-window` below.

## herdr 0.8.2

Ids are `w1` (workspace), `w1:t1` (tab), `w1:p1` (pane). Commands answer one
line of JSON; errors go to stderr as JSON with exit 1, usage errors exit 2.

### Listing and finding

| What | argv | Result | Mark |
| --- | --- | --- | --- |
| Status | `herdr status` | text: server `running` or `not running`, socket path | verified |
| Sessions | `herdr session list --json` | name, `running`, `socket_path` | verified |
| List panes | `herdr pane list` | `pane_id`, `tab_id`, `workspace_id`, `cwd`, `foreground_cwd`, `focused`, `terminal_id`, `agent`; **no pid** | verified |
| One pane | `herdr pane get w1:p3`; `w1:p99` | pane; exit 1, `pane_not_found` | verified |
| No server | `herdr pane list` | exit 1, `server_not_running` | verified |
| Process info | `herdr pane process-info --pane w1:p3` (the id is not positional) | `shell_pid`, `foreground_processes` with pid, argv, cwd | verified |
| By process id | `ps -o ppid=` walked up from a grandchild | reaches `shell_pid`, then the herdr server | verified |
| By variable | `env \| grep ^HERDR` in a pane | `HERDR_ENV=1`, `HERDR_PANE_ID`, `HERDR_TAB_ID`, `HERDR_WORKSPACE_ID`, `HERDR_SESSION`, `HERDR_SOCKET_PATH`, `HERDR_BIN_PATH` | verified |
| From outside | `env -i HERDR_SOCKET_PATH=<socket> herdr pane list` | works without `--session` | verified |

By process id takes one `process-info` call per pane.

### Show

| What | argv | Result | Mark |
| --- | --- | --- | --- |
| Tab | `herdr tab focus w1:t2` | `focused: true`; the attached client shows the tab | verified |
| Agent | `herdr agent focus w1:p3` | the client shows it, across workspaces | verified, on an agent declared with `pane report-agent` |
| Agent, pane without one | `herdr agent focus w1:p1` | exit 1, `agent_not_found` | verified |
| Workspace | `herdr workspace focus <id>` | | not verified |
| Pane by id, CLI | `herdr pane focus w1:p1` | only `--direction left\|right\|up\|down` | **impossible** |
| Pane by direction | `herdr pane focus --direction left --pane w1:p3` | focuses `w1:p1` | verified |
| Pane by id, socket | `{"id":"x","method":"pane.focus","params":{"pane_id":"w4:p2"}}` + newline on `HERDR_SOCKET_PATH` | `pane_info` with `focused: true`; the client switched workspace and shows it | verified |
| Two clients | `agent focus` | both follow: the view is shared | verified |
| No client | `agent focus` | succeeds all the same | verified |
| Is a client attached, which one | | no command in the CLI, no method in `herdr api schema` | **impossible** |

So for herdr, `Shown::OnScreen` cannot be told from "nobody is looking":
when volee runs outside herdr, say the pane was focused and give
`herdr session attach <name>`.

### Floating panes, splits, tabs

| What | argv | Result | Mark |
| --- | --- | --- | --- |
| Floating pane | | none in the CLI help; the API lists `popup.close` and no method that opens one | **impossible** |
| Split | `herdr pane split w1:p1 --direction right --cwd <dir> --no-focus` (or `--focus`) | `.result.pane.pane_id`; directions are `right` and `down` | verified |
| Typed | `herdr pane send-text w1:p3 'touch typed-marker'` | text at the prompt, the file does not exist | verified |
| Typed, edge cases | `'echo a;'`, `'--help'`, right after the split | all literal | verified |
| Typed, newline | `$'touch newline-marker\n'` | **runs** | verified |
| Run | `herdr pane run w1:p3 'touch run-marker'` | runs | verified |
| Run, arguments | `herdr pane run w1:p3 printf '"[%s]\n"' 'a b' '$HOME' 'x;y' '>argv.txt'` | a shell line: see point 3 above | verified |
| Tab | `herdr tab create --cwd <dir> --label worker --no-focus` | `.result.tab`, `.result.root_pane.pane_id` | verified |
| Project group | `herdr workspace create --cwd <dir> --label proj --no-focus` | `.result.workspace`, `.result.tab`, `.result.root_pane` | verified |

`Run::Now` in a new pane is `pane split` then `pane run`, with quoting by
volee: there is no way to start a pane on a command.

## Not verified

- Zellij: not installed, nothing run.
- tmux older than 3.8: versions come from `CHANGES` only.
- Nested multiplexers.
- herdr's own detection of a real Claude Code (no agent was started:
  `pane report-agent` stood in for it), and therefore `agent focus` on a
  detected one. `pane.focus` over the socket does not depend on it.
- That the `SessionStart` hook sends these variables: a stage 4 change.
