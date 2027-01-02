---
title: MCP tools
description: How an agent of another kind asks you a question through volee.
---

volee shows Claude Code sessions without this. MCP, a common way for an AI to use a tool, is for the
others, such as Codex CLI or Gemini CLI: with it, they can ask you a question, and you answer in volee.
It is all volee does with them: it does not show their work.

## Connect an agent

Add this to the MCP settings of the agent. The place depends on the agent:

```json
{
  "mcpServers": {
    "volee": {
      "type": "stdio",
      "command": "volee",
      "args": ["mcp", "--join", "reviewer", "--harness", "codex"]
    }
  }
}
```

- `--join` is the name you will read beside its questions.
- `--harness` is what it runs in. It can be left out.

Keep the same name, and the agent finds its answers again after a restart, in the same folder.

## The tools

| Tool | What it does |
| --- | --- |
| `ask_human` | Asks you a question, and gives the choices |
| `ask_feedback` | Shows you something, asks what you think, and goes on |
| `withdraw_feedback` | Takes that back. `about` says which one |
| `read_answers` | Gives the answers it has not read yet |

### ask_human

| Name | What it is |
| --- | --- |
| `question` | The question, up to 4,000 characters. You may read it hours later: it must be enough alone |
| `options` | Two to six answers to choose from, of 200 characters at most |

### ask_feedback

| Name | What it is |
| --- | --- |
| `text` | What it shows, and what it would like to know: 400 characters at most |
| `look` | A web address, or a file, to look at. Can be left out |
| `answers` | Two to six answers to choose from. Can be left out |
| `about` | A short name for the subject. Asked again on the same one, it replaces the one before |

An agent has three subjects open at most.

## Answer it

Its question comes in Messages with the others, and [you answer it the same
way](../guides/answer-an-agent.md). It waits as long as you want: the limit
of a day is only for the questions of Claude Code.

**Nothing wakes the agent when you answer.** It reads your answer when it calls `read_answers`. volee
asks it to do so when it starts a task, after a question, and before it ends.

## What a question can do

A question is a text: it runs nothing, and gives no right. But any program of your own account can ask
one, under any name. Read the name as what the agent says of itself, not as a proof.
