---
title: Agents
description: What volee needs from your agent, what it writes in its settings, and when it can show you nothing.
---

The agent volee supports today is Claude Code.

## Claude Code

### Version

2.1.330 or later. To see yours: `claude --version`. To update it: `claude update`.

### What volee writes in its settings

With your yes, volee adds its own lines to `~/.claude/settings.json`. Through them,
Claude Code tells volee what happens in a session: it starts, it asks, it ends its turn. The rest
of the file is kept. A session that is already open takes them at its next turn.

Each line is a command, `<path of volee> hook <event>`, for each of 18 events of Claude Code. `VOLEE_HOOK=1` marks
them, so that volee knows its own lines again and removes only those.

| Command | What it does |
| --- | --- |
| `volee agents setup --dry-run` | Says what would be written, and writes nothing |
| `volee agents setup` | Writes it |
| `volee agents setup --project .` | Writes it for this project only, in `.claude/settings.local.json` |
| `volee agents status` | Says if the lines are there |
| `volee agents remove` | Takes them out, and nothing else |

If volee is stopped, these lines do nothing: Claude Code goes on as without volee.

### The sessions volee shows

The interactive ones and those in the background, whoever started them. A `claude -p`
run is not shown.

### Permission modes

A permission reaches volee only if Claude Code asks for it. That depends on its mode:

| Mode | Permissions |
| --- | --- |
| `manual`, `acceptEdits`, `plan` | It may ask before a command: volee shows the request |
| `auto` | Claude Code decides by itself: no request reaches volee |

Even in `auto`, questions and finished work reach you.

`manual` is also called `default`. To start a session in it:
`claude --permission-mode default`. For an agent volee
started, `S` changes its mode: volee stops it and starts it again on the same
conversation.

### The background

Claude Code can keep a session running with no terminal. What you start from volee runs
that way, except in a [multiplexer](multiplexers.md), where it opens in a tab.

A session you opened yourself in a plain terminal shows its state in volee. You can write to
it with `w`, and answer it from Messages. To open its conversation there too, press `←` at its empty prompt: Claude Code moves
it to the background. Then `↵` opens it in volee. In Rex, tmux, tuios or herdr, you do not
need this: volee finds its pane.

After `←` in a session that has no role in volee, a command it left in the background goes on, and volee no longer
shows it: it is a known limit.

Claude Code can stop a background session after an hour or more of rest. Nothing is lost: write to it
with `w`, and it starts again on the same conversation.

### Your Claude account

volee runs `claude` for a few things of its own, and that uses your Claude quota. [What
goes to Anthropic, and how to stop it](../start/security.md#what-leaves-your-machine).

## An AI that is not in this list

If it accepts an MCP server, it can ask you a question, or what you think of something.
You answer in Messages, and it reads your answer when it looks for it: nothing wakes it.
volee does not show it among your agents, start it, or see its work.

Add this to its MCP settings, with a name you will recognize:

```json
{
  "mcpServers": {
    "volee": { "type": "stdio", "command": "volee", "args": ["mcp", "--join", "reviewer"] }
  }
}
```

## Next

[Is it safe?](../start/security.md) says what volee reads, writes and sends.
