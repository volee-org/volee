<div align="center">

<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="volee" src="assets/brand/wordmark-light.svg" width="360">
  </picture>
</h1>

**The control tower for your Claude Code agents: a coding agent orchestrator for your terminal that shows who needs you.**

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

<sub><code>volee demo</code>, in a terminal. Its agents are invented. Two pictures of this page move: each one has a text that says what it shows.</sub>

One coding agent is easy to follow. With four, in three projects, you go from terminal to
terminal. One stopped ten minutes ago to ask you something. Another has finished, and you do
not know what it changed.

volee puts your agents on one screen, and can hand out the work to them. It gathers what waits for
your answer, finished work included, and checks before it merges their work. Each agent volee starts
works in its own copy of your project: open it and talk to it when you like.

Lead, coordinator, worker: each one is an agent, the same Claude Code session. Only its role changes: what
it is asked to do.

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

## A day with volee

One work, from the sentence that asks for it to its merge. The screens are those of volee 0.34.0, in an
invented project; the agent is played from a script, so no AI model ran. The band above the screen is not
part of volee: it says the step and the keys.

<img alt="One work in volee, in seven steps. A sentence is typed in the window new mission, which shows the command it will run, and the agent starts. Its card says what it is doing. It asks to run npm test: Messages shows the command, and Allow, this time only is sent. Its work is finished: To review says what was asked, what the agent says it did and what volee checked. The change is read file by file, tests first. A remark is written on a line of page.js and sent as one fix request, read word for word before it leaves. The agent corrects, the work comes back with two commits, and it is merged into main: volee says the merge commit and its evidence." src="assets/readme/story/story.en.gif" width="854">

1. **Launch a work**: `space`, `a`, `w`, your sentence, `tab`, `→` to choose the project, `↵`. volee shows the
   command it will run, then runs it. Once you have a lead, you say the same sentence to it and it opens the
   mission: both give the same mission.
2. **The agent works**: `esc` leaves its conversation, which volee opens after a launch. Its card says what it
   is doing.
3. **It asks, you answer**: `M`, then `1` and `↵`.
4. **Its work is finished**: `esc`, then `R` opens To review.
5. **Read the change**: `d`, then `tab` from file to file.
   [Read a change and comment the code](https://volee-org.github.io/volee/guides/read-and-merge/)
6. **Write a remark on a line**: `j` to the line, `c`, your remark, `↵`, then `d`, `↵` and `↵` to send it.
7. **It corrects, you merge**: `esc`, `R`, then `m`, `m` and `y`.

`volee demo` lets you press the same keys on invented agents, and
[First steps](https://volee-org.github.io/volee/start/first-steps/) goes through them one by one.

### A second opinion, when you want one

Before you read a finished change, volee can ask a second AI for help: `r` for a review that looks for
defects, `a` for an explanation with a drawing of the parts the change touches. Each starts **when you
ask**, or **by itself** each time an agent finishes a work, if you turn that on in the settings (`,`). On a
new installation, neither starts by itself.

Both run in a session volee starts apart from your agent, which can only read: no shell, no tool that
writes. They use your Claude quota and send the change to Anthropic. Both are opinions: they merge nothing
and decide nothing, and you still read the change. [The AI review and the
explanation](https://volee-org.github.io/volee/guides/ai-review/)

### For something larger

Most days start with a sentence to your lead, an agent that talks with you and follows everything: it opens
a mission, starts the agents, follows them from short reports and brings you only what is yours. You read
one change per project, and you merge.

- **One mission, without a lead** (`space`, `a`, `m`): a goal too large for one agent, or over several
  projects. You open the mission yourself, and its **coordinator**, an agent that leads one mission, shares
  it out between **workers**, each an agent that does one task in one project.
- **A lead** (`space`, `a`, `l`) follows all your missions at once.

A lead is a choice: one mission, or one agent, without a lead is a full way to use volee. Sharing the work
keeps each agent's head clear and uses more of your quota; a small task is better with one agent. volee
says how many agents already work before you launch.

It works in any terminal. If you use tmux, tuios, herdr or Rex, it also finds your agents in their panes,
and those you started yourself are shown too.

### And the birds

Press `b`: your agents become [birds in a great oak at night](https://volee-org.github.io/volee/guides/birds/).
A bird that weaves is an agent at work, and one that raises its wings under a red mark waits for you. All
that moves is a fact.

<img alt="The same agents as birds in an oak, at night, under the moon. Two of them, in pink, raise their wings: they wait for you. One sleeps, the others sit on their branch." src="assets/readme/birds.gif" width="620">

<sub><code>b</code> shows the oak.</sub>

## What it does to your machine

- **What it sends.** volee has no server, no account and no usage statistics. But it runs `claude` with
  your own account, on your quota, and **the beginning of each agent's task goes to Anthropic without being
  asked**, to write one line about it. A finished change goes too when you ask for an AI review or an
  explanation of it, or each time a work finishes if you turned that on. An installation from before 0.31.0
  keeps the automatic review on. A report, a message, your opinion or the next task goes there as well,
  when volee gives it to an agent at rest.
- **What it keeps.** Your history, which holds your prompts and your agents' commands, stays on your machine
  in `~/.local/state/volee/daemon`, **not encrypted**.
- **What it writes.** With your yes, its own lines in `~/.claude/settings.json`, and the copies of your
  projects that agents work in.
- **What it never does.** It never pushes, and it never allows a command for you. It merges by itself only
  if you turn that on, or when you ask a lead to.
- **volee is not a sandbox.** An agent can do all that its own permissions allow, and in a mode that grants
  them without asking, volee sees no request.
- **To remove it**, start with `volee agents remove`, which takes its lines out of your agent's settings.

[Is it safe?](https://volee-org.github.io/volee/start/security/) has every detail: each file, each
exception, and the other commands to remove it.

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
