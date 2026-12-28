# Environment variables

Everything works with none of these set. The daemon keeps the environment of
the command that started it: after changing a variable the daemon reads, run
`volee daemon stop`.

## Where volee keeps its files

| Variable | Default | Meaning |
| --- | --- | --- |
| `VOLEE_CONFIG_DIR` | `$XDG_CONFIG_HOME/volee`, else `~/.config/volee` | `config.lua`, `rules.lua`, `settings.json`, `repos.json`, `tui.json`, `sound.json`. |
| `VOLEE_STATE_DIR` | `$XDG_STATE_HOME/volee/daemon`, else `~/.local/state/volee/daemon` | The database, the hook token, the logs. |
| `VOLEE_SOCKET` | `volee.sock` in the state directory | The daemon's socket. |

To run a second, separate daemon, set both directories and give it another
[`hooks.port`](../guide/configuration.md#hooks).

## Behaviour

| Variable | Meaning |
| --- | --- |
| `VOLEE_LOG` | The daemon's log filter, such as `debug`. The default is `info`. |
| `VOLEE_COMMAND` | The name volee writes in the commands it suggests or types. A second installation behind a wrapper of another name sets it to that name; the default is `volee`. |
| `VOLEE_BIRDS_AFTER_MS` | For trials: how long the [birds](../guide/birds.md#by-themselves) wait before they come, in milliseconds; `0` for never. A choice of "never" stays never. |
| `VOLEE_AGENT_REGISTRY` | The path of an [external agent registry](#external-agent-registry). Unset or empty: none is read. |

volee sets `VOLEE_REVIEW=1` in the Claude Code sessions of its own reviews and
descriptions.

It sets `VOLEE_LAUNCH` to the id of its launch record in every agent it
launches. What the agent starts inherits it, even a script detached from the
agent. A session started in Claude Code's background gets it from a settings
file of its own, in volee's state directory. It is a hint, not a proof of which agent a running program comes from:
Claude Code's background service can hand it to a session you start yourself.
Do not set it yourself. The daemon never carries it.

## Read from Claude Code, the terminal and the multiplexer

| Variable | Used for |
| --- | --- |
| `CLAUDE_CONFIG_DIR` | Where Claude Code keeps its files, when not `~/.claude`. |
| `CLAUDE_CODE_SESSION_ID` | Set by Claude Code: an agent that runs `volee launch` is recorded as the one that asked. |
| `REX_BLOCK`, `REX_SERVER` | The Rex pane and server a command runs in. |
| `REX_BIN` | Another Rex command. |
| `TMUX`, `TMUX_PANE` | The tmux server and pane. |
| `TUIOS_PANE_ID`, `TUIOS_SESSION`, `TUIOS_SERVER`, `TUIOS_SOCKET` | The tuios pane, session and server. A tuios pane also has `HERDR_*` variables that lead back to tuios: volee knows it and takes the pane for a tuios one. |
| `HERDR_PANE_ID`, `HERDR_SOCKET_PATH` and the other `HERDR_*` | The herdr pane, workspace and socket. |
| `COLORFGBG` | The background of the terminal, when it does not answer the query. |
| `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `HOME`, `PATH` | As usual. |

## External agent registry

volee records the leads, missions and workers it launches. If another tool
launches agents on the same machine, it can write a JSON file that says who
works for whom, and `VOLEE_AGENT_REGISTRY` points the daemon at it. volee only
reads that file; what volee launched itself always wins.

```json
{
  "leads":    { "<pane>": { "claude_session": "<session id>" } },
  "missions": {
    "<key>": {
      "name": "checkout",
      "objective": "Sell things",
      "status": "open",
      "coordinator_session": "<session id>",
      "coordinator_block": "<pane>",
      "lead_block": "<pane>"
    }
  },
  "workers": {
    "<pane>": { "claude_session": "<session id>", "mission": "checkout", "lead_block": "<pane>" }
  }
}
```

A `<pane>` is the id of the Rex pane a session runs in (its `REX_BLOCK`). A
lead or a worker is recognised by `claude_session`, else by that pane; a
coordinator by `coordinator_session`, else by `coordinator_block`. The pane is
only known for a session volee's hooks reported.

A mission is open when `status` is absent or `"open"`; any other value closes
it, and it then links nobody. A coordinator reports to the lead of its
`lead_block`; a worker names its mission by `name` and reports to that
mission's coordinator, else to the lead of its own `lead_block`. Every section
and field is optional and holds strings. What is missing, of another type or
unknown is ignored, and a file that is not JSON links nobody.
