# Introduction

volee is a **control tower for your coding agents**, in your terminal. You run
several Claude Code agents at once, across repositories. The scarce resource is
no longer typing, it is attention: every agent produces work to read, questions
to answer and permissions to grant, at moments you do not choose.

volee watches them all, shows who works for whom, and puts what needs you one
key away.

<figure class="tour">
  <img src="images/tour/hero.gif" alt="volee demo: moving along the tree of agents, the All view, a filter, Messages">
  <figcaption><code>volee demo</code>: the real interface on invented agents. Try it now, it touches nothing.</figcaption>
</figure>

What you get:

- **Every agent on one screen.** Leads, missions, workers and subagents as a
  tree, or one line each with the most urgent first.
- **Decisions in place.** A permission (allow, deny, with a reason), a question
  (the proposed answers, or your own words), finished work (what was done, its
  risk, an AI review, then merge or ask for a fix).
- **The agent's own screen** when you need it, in a window of volee (`↵` to
  read, `i` to write) or in its pane.
- **Work handed out** from the same interface: a worker, a mission, a lead.
- **Agents that hear each other.** When a worker ends, fails or asks, the agent
  above it is told and woken. If you let it, your lead answers its agents'
  questions for you ([`lead`](guide/configuration.md#lead), off by default).
- **A sound** when an agent asks you a question, and a line on each agent that
  says what it is for.
- **Your rules**, in Lua: what is risky, how it is reviewed, what may merge by
  itself.

## How it works

A small daemon observes Claude Code through its hooks,
`claude agents --json`, git and `gh`. The terminal interface is a client of
that daemon. A decision goes back to Claude Code through the response of the
hook that asked for it.

The daemon never starts a new agent, never holds a terminal and never types into
one. It starts again an agent it stopped to [change its
settings](guide/interface.md#the-settings-of-an-agent), or a stopped one to hand it a
message or a report. An agent starts when you, or one of your agents, ask. The only
keys volee ever relays are the ones you type in a
[conversation](guide/interface.md#the-live-view), once you have chosen to write.

It does write to agents, and that may wake a resting one: what you write, a fix
request included; what an agent writes to one under it; a short report to the agent
above one that ends, fails or asks ([ADR 0030](adr/0030-reports-to-the-parent.md));
the next action of a mission, with one reminder; and short notices, such as the role
you gave it or a file that two workers change.

volee has no server and sends nothing itself. But it runs `claude`, git and `gh`,
which do, with your accounts, and sometimes without being asked each time: to
describe an agent in one line, to review finished work, to look up pull requests.
[Configuration](guide/configuration.md) says how to turn the first two off.

volee works in a plain terminal. Rex, tmux, tuios and herdr are optional adapters, at
the same rank, that add a way to reach an agent's pane. It is built around
Claude Code today, but not for it alone: an agent of any other harness can
already [ask you a question](reference/mcp.md), and `volee link` places any
AI's session in the rail.

## Where to go next

- [Take the tour](guide/tour.md): nine steps, one GIF each.
- [Installation](guide/installation.md), then
  [Getting started](guide/getting-started.md).
- [Concepts](guide/concepts.md): the words used on screen.
- [The interface](guide/interface.md) and
  [decisions and finished work](guide/decisions.md).
- [Configuration](guide/configuration.md) and [rules](reference/rules.md).
- [Architecture](architecture/overview.md) and the
  [design decisions](adr/index.html).

volee is open source, MIT OR Apache-2.0, at
[github.com/volee-org/volee](https://github.com/volee-org/volee).
