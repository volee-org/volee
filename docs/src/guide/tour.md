# Take the tour

Nine short steps, from the first run to a merged piece of work. Every GIF
below was recorded on `volee demo`: the real interface on invented agents, with
no daemon, no Claude Code and nothing of yours behind it. You can do every
step yourself, right now:

```sh
volee demo
```

`q` leaves. What a key would ask of the daemon or of Claude Code changes the
invented state in memory, and nothing else happens.

## <span class="step">1</span> Install and start

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
volee
```

The first time, volee looks at your machine (read only), shows what it found,
and asks for a few simple choices: a theme, whether to connect Claude Code,
and an AI session that lists your projects for you to validate with one
<kbd>↵</kbd>. Nothing is written before you agree, and every step is undone by
one command. The whole path is on [Getting started](getting-started.md).

> [!NOTE]
> The guided start needs your machine, so it is not part of `volee demo` and
> has no GIF here.

You need Claude Code 2.1.330 or later and git. You do not need a
terminal multiplexer: Rex, tmux, tuios and herdr are optional, and a plain terminal
does everything on this page.

## <span class="step">2</span> Read the main screen

<figure class="tour">
  <img src="../images/tour/screen.gif" alt="volee demo: the tree, the list, the three windows, then the levels of the tree">
  <figcaption>The tree and its list (<kbd>v</kbd>), the windows over it (<kbd>M</kbd>, <kbd>J</kbd>, <kbd>W</kbd>), then <kbd>-</kbd> for the whole tree and <kbd>+</kbd> to go closer.</figcaption>
</figure>

The **rail** on the left lists your sessions by role: **leads**, **missions**
and the sessions **on their own**. The **tree** in the middle shows who works
for whom, with one state per agent: `working`, `permission`, `question`,
`finished`... The selected card says its keys on its lower edge, and what its agent asks
is under the rail. The top line names who waits for you.

The tree is the only screen. <kbd>v</kbd> turns it into a list, one line per agent, and
<kbd>/</kbd> filters both. Three windows open over it, and their keys are always on the
bottom line: <kbd>M</kbd> Messages (what waits for you, and what the agents wrote to one
another), <kbd>J</kbd> Journal (what was decided, and by whom) and <kbd>W</kbd>
Worktrees. <kbd>esc</kbd> gives the tree back as it was, and <kbd>n</kbd> goes to the next
agent that waits, from anywhere. Details in [The interface](interface.md).

<figure class="tour">
  <img src="../images/tour/hero.gif" alt="volee demo: moving along the tree, the list, a filter, Messages">
  <figcaption>Move with the arrows, filter with <kbd>/</kbd>, read what waits for you in Messages.</figcaption>
</figure>

## <span class="step">3</span> Open an agent

<figure class="tour">
  <img src="../images/tour/open.gif" alt="volee demo: the card of an agent, then its conversation">
  <figcaption><kbd>o</kbd> opens everything volee knows of an agent, <kbd>↵</kbd> opens its conversation.</figcaption>
</figure>

<kbd>o</kbd> opens the card of the selected agent: its task, branch, base,
changes. <kbd>↵</kbd> opens its conversation **in a window of volee**, as it is now,
to read it: nothing you press reaches the agent. <kbd>i</kbd> starts to write, and
what you type goes to it; <kbd>ctrl</kbd>+<kbd>q</kbd> stops writing, and
<kbd>q</kbd> closes. The agent goes on.

This works with or without a multiplexer. In a Rex or tmux pane, volee reads
that pane. Otherwise it opens the session in a terminal of its own, and closing it
does not stop the session. See
[the live view](interface.md#the-live-view).

> [!NOTE]
> In the demo, <kbd>↵</kbd> shows a stand-in window: an invented machine has
> no screen to open. On a real session you see the agent's own terminal.

## <span class="step">4</span> Answer a permission or a question

<figure class="tour">
  <img src="../images/tour/question.gif" alt="volee demo: a permission allowed with y, then a question answered with 2">
  <figcaption>Choose an answer with its number, then send it with <kbd>↵</kbd>.</figcaption>
</figure>

An agent that needs you is marked `permission` or `question`, and
<kbd>M</kbd> opens **Messages** on what it asks. The answers are numbered: a
digit or an arrow chooses one and sends nothing, <kbd>↵</kbd> sends it.
<kbd>i</kbd> answers in your own words; on a **permission**, they deny it and
the model reads why. The answer leaves five seconds later: until then
<kbd>u</kbd> takes it back. <kbd>n</kbd> goes to the next one that waits.

You can also answer in the agent's own terminal: Claude Code shows its dialog
there at the same time, and **the first answer wins**. If volee is not running,
Claude Code asks in the terminal as usual, so nothing is lost. See
[Decisions and finished work](decisions.md).

## <span class="step">5</span> Start a lead, a worker or a mission

<figure class="tour">
  <img src="../images/tour/launch.gif" alt="volee demo: the new worker dialog filled in, then the mission and lead dialogs">
  <figcaption><kbd>space</kbd> <kbd>a</kbd> <kbd>w</kbd> starts a worker; <kbd>m</kbd> and <kbd>l</kbd> open the mission and the lead.</figcaption>
</figure>

The menu on <kbd>space</kbd> is where you create things. Each dialog shows the
exact command before <kbd>↵</kbd> runs it, and <kbd>esc</kbd> cancels.

- **A lead** (<kbd>space</kbd> <kbd>a</kbd> <kbd>l</kbd>) is a session you talk
  to. It edits nothing: it takes stock, asks you what it needs and starts the
  others.
- **A worker** (<kbd>space</kbd> <kbd>a</kbd> <kbd>w</kbd>) does one task, in
  one repository, on its own branch and worktree.
- **A mission** (<kbd>space</kbd> <kbd>a</kbd> <kbd>m</kbd>) is one goal over
  several repositories: its coordinator splits it and launches the workers.

A name is never used twice, so two agents never edit the same worktree. See
[New mission or lead](interface.md#new-mission-or-lead) and,
from a shell, [`volee launch`](cli.md#launching).

## <span class="step">6</span> Read finished work, then merge it

<figure class="tour">
  <img src="../images/tour/merge.gif" alt="volee demo: the finished work of docs-fix, its AI review, then the merge">
  <figcaption><kbd>o</kbd> reads the work, <kbd>r</kbd> asks for the review, <kbd>m</kbd> then <kbd>y</kbd> merges.</figcaption>
</figure>

An agent that stopped with commits its base does not have is **finished**. It
waits in Messages, under the requests. <kbd>o</kbd> opens a page with the
summary, the **risk** and its reasons (from your [rules](../reference/rules.md)),
the files, the commits and what the agent left open. <kbd>d</kbd> reads the
diff in a popup, <kbd>r</kbd> asks Claude Code for a read-only review
(an opinion, never a gate) and <kbd>f</kbd> asks the agent for a fix.

<kbd>m</kbd> then <kbd>y</kbd> merges the commit you read, through your pull
request on GitHub or a merge commit locally. Nothing is forced, no branch is
deleted, and the Journal records it. A coordinator never merges, and a lead
only the work you tell it to: finished work reaches you, whoever it is for.

## <span class="step">7</span> Nothing to learn by heart

<figure class="tour">
  <img src="../images/tour/menu.gif" alt="volee demo: the space menu, its agents group and its git group">
  <figcaption><kbd>space</kbd> opens a menu with a line of help for each entry.</figcaption>
</figure>

A letter alone moves, opens, answers or reads, and is undone at once. What
creates, ranks, closes or ends is a word in the menu. <kbd>?</kbd> lists the
keys of the screen you are on, and the bar at the bottom shows those that work
right now.

## <span class="step">8</span> Give agents their roles

Every session has a place: lead, coordinator of a mission, worker, or on its
own. volee knows the links of what it launched. For a session you started by
hand, <kbd>L</kbd> links it to a lead or a mission, and records a fact in
`roles.json`: nothing is typed into the session, which is told its role once,
with its next turn. See [Roles and linking](interface.md#roles-and-linking).

## <span class="step">9</span> With or without a multiplexer

volee needs none. The multiplexers are adapters, all optional, all at the same
rank:

| | Plain terminal | Rex | tmux | tuios | herdr |
| --- | --- | --- | --- | --- | --- |
| See every agent, decide, merge | yes | yes | yes | yes | yes |
| Open an agent's conversation (<kbd>↵</kbd> to read, <kbd>i</kbd> to write) | yes, for a Claude Code background session, in a terminal of volee's own | yes | yes | yes | yes |
| Show it in the multiplexer, its pane or a new tab (<kbd>p</kbd>) | no | yes | yes | yes | yes |
| Launch what you start | opens at once inside volee | the same | the same | the same | the same |

Details and limits: [Multiplexers](multiplexers.md).

## Where to go next

- [Concepts](concepts.md): the words used on screen.
- [Configuration](configuration.md) and [rules](../reference/rules.md): what is
  risky in your repositories, and what may merge by itself.
- [Troubleshooting and questions](troubleshooting.md).
