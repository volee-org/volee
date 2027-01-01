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

<sub><code>volee demo</code>, in a terminal. Its agents are invented. Most pictures of this page move: each one has a text that says what it shows.</sub>

One coding agent is easy to follow. With four, in three projects, you go from terminal to
terminal. One stopped ten minutes ago to ask you something. Another has finished, and you do
not know what it changed.

volee puts your agents on one screen, and can hand out the work to them. It gathers what waits for
your answer, finished work included, and checks before it merges their work. Each agent volee starts
works in its own copy of your project: open it and talk to it when you like.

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

Five steps, from a task you give to a change you merge. Each picture is taken from `volee demo`: the
real interface, on invented agents. The keys pressed are shown under the screen.

### 1. Give a task

Press `space`, `a`, `w`, say what you want in a sentence, then `↵`. volee calls this a **mission**: one
goal, given to an agent. The agent works on a separate copy of your project, on a branch of its own, so
your files do not move while it works. The window shows the exact command before anything starts.

<img alt="The space key opens a menu, a opens agents, w opens a window named new mission. A sentence is typed: Show the empty cart. The window shows the command that will run. Enter launches, and a new card appears in the tree of agents." src="assets/readme/launch.gif" width="620">

<sub><code>space</code> <code>a</code> <code>w</code>, a sentence, <code>↵</code>: a new card appears in the tree.</sub>

### 2. See who works, and who waits

Each agent is a card, and the cards make a tree: who works for whom. A card in red waits for you, a green
tick means finished work, and the top line counts both. The arrows move from card to card. `M` opens
**Messages**, the one place where all that waits for your answer is gathered.

<img alt="In the tree, the selection goes up to the card above, then down again to an agent in red that waits for a permission. M opens Messages on its request, and Escape goes back to the tree." src="assets/readme/look-around.gif" width="620">

<sub>The arrows move in the tree. <code>M</code> opens what waits for you, <code>esc</code> comes back.</sub>

### 3. Answer an agent

An agent that needs a permission, or has a question, stops and waits. In Messages you read the whole
command before you allow it. A digit chooses, `↵` sends, and for five seconds `u` takes it back. volee
never answers in your place: your silence is never a yes.

<img alt="Messages opens on an agent that asks to run make migrate. Allow, this time only is chosen, then sent. A bar counts five seconds, and volee says that the answer arrived." src="assets/readme/answer-a-permission.gif" width="620">

<sub><code>M</code>, <code>1</code>, <code>↵</code>. The five seconds are cut here.</sub>

### 4. Read what was done

When an agent has finished, its work goes to **To review**, which `R` opens. For each work, three parts:
`ASKED` is what you asked, `DONE` is what the agent says it did, and `TO KNOW` is what volee checked
itself.

<img alt="R opens To review. It lists three finished works and shows the first one, docs-fix, in three parts: what was asked, what the agent says it did, and what volee checked itself. Escape goes back to the tree." src="assets/readme/to-review.gif" width="620">

<sub><code>R</code> opens the finished work. The demo shows the same invented change for every work: with your agents, each one shows its own.</sub>

Then read the change itself, file by file, as you read a pull request: `d` or `↵` opens it, `tab` goes to
the next file, `space` marks a file as read, and `d` ends the review.

<img alt="d opens the changes of docs-fix, file by file. Tab goes to the next file, space marks it as read: 1 of 14 read. d opens the end of the review, with three choices, and Enter takes the first one, Nothing to report." src="assets/readme/review.gif" width="620">

<sub><code>d</code>, <code>tab</code>, <code>space</code>, then <code>d</code> to end the review. Its second choice goes on to the merge.</sub>

### 5. Merge

To merge is to bring the agent's branch into your main branch. From To review, `m` opens the whole work
first (its summary, how risky it looks, what was left open), `m` again asks for the merge, and `y`
confirms. If the branch moved since you read it, volee refuses. To ask for a fix instead, press `f` and
say it in your own words.

<img alt="From To review, m opens the work of docs-fix: its summary, a low risk, what was left open and its files. m again asks whether to merge docs-fix into main, y confirms, and volee says: Merged docs-fix into main." src="assets/readme/merge.gif" width="620">

<sub><code>m</code>, <code>m</code>, <code>y</code>: merged into main.</sub>

### For something larger

One agent for one task is enough on most days. When a goal is too large for one, you can split it, and
this is a choice, never a need:

- **A mission with several agents** (`space`, `a`, `m`): a **coordinator** is an agent that splits the goal, and
  **workers** are the agents that each do one part, in one project or in several.
- **A lead** (`space`, `a`, `l`): an agent you talk to, which hands out work to missions and follows them for you.

Each agent draws on your own quota, and volee says how many already work before you launch.

<img alt="space, a, m open the window new mission, with a coordinator. A sentence is typed: Let people ask for a refund. Tab goes to the list of projects, a second one is ticked with space, Enter launches, and the mission appears in the tree." src="assets/readme/mission-start.gif" width="620">

<sub>A mission over two projects, with a coordinator.</sub>

It works in any terminal. If you use tmux, tuios, herdr or Rex, it also finds your agents in their panes,
and those you started yourself are shown too.

### And the birds

Press `b`: your agents become [birds in a great oak at night](https://volee-org.github.io/volee/guides/birds/).
A bird that weaves is an agent at work, and one that raises its wings under a red mark waits for you. All
that moves is a fact.

<img alt="The same agents as birds in an oak, at night, under the moon. Two of them, in pink, raise their wings: they wait for you. One sleeps, the others sit on their branch." src="assets/readme/birds.gif" width="620">

<sub><code>b</code> shows the oak.</sub>

## What it does to your machine

- **What it sends.** volee has no server, no account and no usage statistics. But it runs `claude` with your
  own account, on your quota, and **the beginning of each agent's task goes to Anthropic without being
  asked**, to write one line about it. A finished change goes too when you ask for an AI review or an
  explanation of it.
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
