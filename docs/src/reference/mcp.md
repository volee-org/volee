# MCP tools

volee runs an [MCP](https://modelcontextprotocol.io) server over stdio so that
a coding agent of any harness (Codex CLI, Gemini CLI and others) can ask you a
question. It is optional: Claude Code sessions are observed through hooks and
need no MCP server, though they may use it too.
([ADR 0008](../adr/0008-questions-through-mcp.md) says why.)

## Connecting an agent

Add the server to the harness's MCP configuration, with a name you will
recognise:

```json
{
  "mcpServers": {
    "volee": { "type": "stdio", "command": "volee", "args": ["mcp", "--join", "reviewer"] }
  }
}
```

| Option | Default | Meaning |
| --- | --- | --- |
| `--join` | required | The name shown next to its questions. |
| `--harness` | `other` | The harness it runs in, such as `codex` or `gemini-cli`. |

The same name, harness and directory find their answers again after a restart.
The server starts the daemon when it is not running.

## Tools

| Tool | Does |
| --- | --- |
| `ask_human` | Asks you a question, with the answers to choose from. Returns at once with the question's number. |
| `read_answers` | Returns the answers not read yet, oldest first, and marks them read. |

`ask_human` takes:

| Argument | Type | Meaning |
| --- | --- | --- |
| `question` | string | One to 4000 characters. You may read it hours later, so it should be complete. |
| `options` | list of strings | The answers to choose from: two to six, a few words each, at most 200 characters each. Any other count, or a longer answer, is refused. |

## Answering

The question appears among your decisions in the
[interface](../guide/decisions.md#a-permission-or-a-question) and waits there
without a time limit. You answer with one of the offered options or with your
own words; words of your own are never a yes.

Nothing wakes the agent when you answer: it reads the answer with
`read_answers`, and the server's instructions ask it to do so when it starts a
task, after asking and before finishing.

## Trust

Every process of your user that can reach the daemon's socket can ask a
question under any name. A question is text shown to you: it runs nothing and
grants nothing.
