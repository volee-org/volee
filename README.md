<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="volee" src="assets/brand/wordmark-light.svg" width="360">
  </picture>
</h1>

**The control tower for your coding agents: a coding agent orchestrator for your terminal that shows who needs you.**

[Documentation](https://volee-org.github.io/volee/start/what-volee-is/) ·
[Try the demo in your browser](https://volee-org.github.io/volee/#demo) ·
[Documentation en français](https://volee-org.github.io/volee/fr/start/what-volee-is/)

[![CI](https://github.com/volee-org/volee/actions/workflows/ci.yml/badge.svg)](https://github.com/volee-org/volee/actions/workflows/ci.yml)
[![Status: beta](https://img.shields.io/badge/status-beta-yellow)](#beta)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/tree-dark.png">
  <img alt="volee: a tree of agents, each on a card. One asks for a permission, in red. One has finished, in green. The others work. The top line says that two wait for you, and since when." src="assets/readme/tree-light.png" width="990">
</picture>

<sub><code>volee demo</code>, in a terminal. Its agents are invented.</sub>

One coding agent is easy to follow. With four, in three projects, you go from terminal to
terminal. One stopped ten minutes ago to ask you something. Another has finished, and you do
not know what it changed.

volee puts your agents on one screen, and can hand out the work to them. It gathers what waits for
your answer, finished work included, and checks before it merges their work or removes a copy. Open
any agent and talk to it when you like.

<a id="beta"></a>
**volee is in beta.** It is used for real every day, but nothing is final.

- Screens, keys, settings and commands may change from one version to the next. There are defects, and each version says its known limits in the [CHANGELOG](CHANGELOG.md).
- Keep your work in git, read before you merge, read the CHANGELOG before an update, and [say what breaks](https://github.com/volee-org/volee/issues).
- The safety promises do not change: they are what [SECURITY.md](SECURITY.md) and the [docs](https://volee-org.github.io/volee/) say, no more.

## Try it

[See it work in your browser](https://volee-org.github.io/volee/#demo), with nothing to install. Or
install it, on macOS or Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

Supported agent today: [Claude Code](https://code.claude.com).

Then look around:

```sh
volee demo
```

This is the real interface, on invented agents. It starts none and costs nothing. `M` gathers
what waits for you, `R` the finished work to review, `?` lists the keys, `q` closes.

When you are ready, type `volee`. It looks at your machine, and asks before it writes anything.
[First steps](https://volee-org.github.io/volee/start/first-steps/) goes from there to your first
merge.

## What it does

- **Shows every agent**, who works for whom, and who waits for you, by name. Those you start
  yourself are there too.
- **Opens any of them**, for you to talk to it, whether it asked you something or not. One you
  started in a plain terminal has to be moved to the background first.
- **Gathers what waits for you.** You can answer from there, or in the conversation of the agent.
  You read a command whole before you allow it. Your silence is never a yes.
- **Lets you read before you merge.** What changed, what was left open, how risky it looks. If
  the branch has moved since you read it, volee refuses.
- **Hands out work.** Say what you want: one agent does it, on a separate copy of your project.
  For something larger, a coordinator splits it between several.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/public/films/answer-a-permission.webp">
  <img alt="Messages opens on an agent that asks to run make migrate. Allow, this time only is chosen, then sent. A bar counts five seconds, and volee says that the answer arrived." src="docs/public/films/answer-a-permission.gif" width="465">
</picture>

<sub>An agent asks, you answer: <code>1</code> chooses, <code>↵</code> sends, and for five seconds <code>u</code> takes it back. That wait is cut here.</sub>

It works in any terminal. If you use Rex, tmux, tuios or herdr, it also finds your agents in
their panes.

And press `b`: your agents become [birds in a great oak at
night](https://volee-org.github.io/volee/guides/birds/). A bird that weaves is an agent at work, an
envelope is a message that was sent. All that moves is a fact.

<img alt="The same agents as birds in an oak, at night. Two raise their wings under a red question mark: they wait for you." src="assets/readme/oak.png" width="664">

## What it does to your machine

**What it writes.** With your yes, its own lines in your agent's settings,
`~/.claude/settings.json`. Its files, in `~/.config/volee` and `~/.local/state/volee/daemon`: the
second holds your prompts and your agents' commands, not encrypted. And in your projects, the
copies agents work in, each with its branch. A copy receives the files that git ignores only if
your project lists them in `.worktreeinclude`, or if you tick them: an agent can then read your
local secrets.

**What it sends.** volee has no server, no account and no usage statistics. But it runs `claude`
with your own account, on your quota. **The beginning of each agent's task goes to Anthropic
without being asked**, to write one line about it. So does a finished change when you ask for an
AI review or an explanation of it, or each time if you turned the automatic review on: on a new
installation it is off until you choose it. So do the names of your projects and files such as
their README, if you accept the help of an AI at the first start. Reports, messages and next steps wake agents that
rest. The line, the review, the explanation and the reports can be turned off. volee also uses `git` and `gh`,
with your sign-ins.

**What it does not do**, and the exceptions:

- **Allow a command for you.** Never. Questions wait for you too, unless you let a lead, an agent
  you put in charge of others, answer them.
- **Merge by itself.** Not unless you turn it on, and never a change rated high risk. A lead can
  merge the work under it: it is told to do so only when you ask, and volee cannot check that.
- **Push.** Never. Your agents can, as they could without volee.
- **Delete work.** A copy with uncommitted changes stays. Files that git ignores keep it too,
  unless you accept to lose them, or a build makes them again. volee deletes only branches it
  made, on your machine, once their work is merged or when nobody used them.
- **Start or stop an agent on its own.** It starts no new one. It asks one to stop when you say so,
  and without you in three cases: the agent above it ends it once its work is delivered, or closes
  its mission; its lead changes its model or effort; Claude Code copied it by mistake.

**volee is not a sandbox.** An agent can do all that its own permissions allow. In a mode that
grants them without asking, volee sees no request. And any agent can start another one through
volee, on your quota.

**To remove it**, start with `volee agents remove`, which takes its lines out of your agent's
settings. [Is it safe?](https://volee-org.github.io/volee/start/security/) has the other commands,
and the details.

## What you need

- macOS, or Linux with glibc 2.35 or later. No Windows version.
- git 2.40 or later, and Claude Code 2.1.330 or later
  ([what volee does with it](https://volee-org.github.io/volee/reference/agents/)).
- To merge from volee: `gh`, signed in, for a project that is on GitHub; nothing more for one that
  is only on your machine. On another code host, such as GitLab, the rest works, but you merge
  there ([what changes](https://volee-org.github.io/volee/reference/code-hosts/)).

From source, with Rust 1.90 or later:

```sh
cargo install --locked --git https://github.com/volee-org/volee volee-cli
```

volee is in [beta](#beta): only its latest version gets security fixes. If you use the AI review,
update to 0.34.0 or later: [SECURITY.md](SECURITY.md) says why.

## Contributing

Contributions are welcome, including those written with coding agents. Start with
[CONTRIBUTING.md](CONTRIBUTING.md); agents read [AGENTS.md](AGENTS.md). The [Code of
Conduct](CODE_OF_CONDUCT.md) holds for everyone. A security problem?
[Report it privately](SECURITY.md).

## License

[Apache License 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without
any additional terms or conditions.
