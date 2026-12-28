---
title: Environment variables
description: The variables volee reads, and those it sets in your agents.
---

You need none of these. The background part of volee, the daemon, keeps the variables of the command
that started it: after a change, run `volee daemon stop`. The next `volee` starts it again, with the new value.

For example, a second volee that shares nothing with the first one:

```sh
export VOLEE_CONFIG_DIR=~/volee-trial/config
export VOLEE_STATE_DIR=~/volee-trial/state
volee
```

Without a [port](settings.md#hooks) of its own in its settings, it finds a free one.

## Where volee keeps its files

| Variable | Default | What it is |
| --- | --- | --- |
| `VOLEE_CONFIG_DIR` | `~/.config/volee` | Your settings |
| `VOLEE_STATE_DIR` | `~/.local/state/volee/daemon` | What volee remembers, and its logs |
| `VOLEE_SOCKET` | `volee.sock`, in the folder above | How the screen and the daemon talk to each other |

`XDG_CONFIG_HOME` and `XDG_STATE_HOME` are followed too.

## How it behaves

| Variable | What it does |
| --- | --- |
| `VOLEE_LOG` | How much the daemon writes in its logs: `info` if you say nothing, `debug` for more |
| `VOLEE_COMMAND` | The name of the command, when you start volee by a script of another name: volee then suggests commands you can type |
| `VOLEE_SETUP_MODEL` | The model of the AI that helps at the first start, when it is opened from the screen |
| `VOLEE_BIRDS_AFTER_MS` | For a trial: when the birds come, in milliseconds |
| `VOLEE_AGENT_REGISTRY` | A file that says who works for whom, [written by another tool](#external-agent-registry) |

## What volee sets in your agents

| Variable | What it is |
| --- | --- |
| `VOLEE_LAUNCH` | The number of the launch, in every agent volee starts and in what that agent starts |
| `VOLEE_REVIEW` | `1` in the sessions volee opens for a review or a description |
| `VOLEE_HOOK` | `1` in the lines volee writes in the settings of your agent, to know them again |

Do not set them yourself.

## What volee reads from the others

| Variable | What for |
| --- | --- |
| `CLAUDE_CONFIG_DIR` | Where Claude Code keeps its files, if not in `~/.claude` |
| `CLAUDE_CODE_SESSION_ID` | Which agent typed a command |
| `TMUX`, `TMUX_PANE` | The pane, in tmux |
| `REX_BLOCK`, `REX_SERVER` | The pane, in Rex. `REX_BIN` names another Rex command |
| `TUIOS_PANE_ID`, `TUIOS_SESSION`, `TUIOS_SERVER`, `TUIOS_SOCKET` | The pane, in tuios |
| `HERDR_PANE_ID`, `HERDR_SOCKET_PATH` | The pane, in herdr |
| `COLORFGBG` | Whether your terminal is dark, when it does not say |
| `NO_COLOR` | Shows volee without colors |
| `FORCE_HYPERLINK` | `0` turns off the links your agents print |

## External agent registry

If another tool starts agents on your machine, it can say who works for whom in a JSON file, and
`VOLEE_AGENT_REGISTRY` gives its path. volee only reads it. What volee started itself always wins.

```json
{
  "leads": { "<pane>": { "claude_session": "<session id>" } },
  "missions": {
    "<key>": {
      "name": "checkout",
      "objective": "Refunds on the checkout page",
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

- `<pane>` is the id of a Rex pane, its `REX_BLOCK`. The session is enough when you have it.
- A mission is open when `status` is `"open"` or is not there. Any other word closes it.
- A worker belongs to the mission it names, or to the lead of its `lead_block`.
- Every field can be left out. What volee does not understand is ignored.
