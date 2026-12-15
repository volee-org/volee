# The interface

## In the terminal

`volee` with no subcommand opens the terminal interface, and starts the daemon
when none runs. It shows every Claude Code session of the machine: the **Tree**
(leads, missions, workers, subagents) and **All** (one line per agent, the most
urgent first), with each one's state, branch, changes, model and context.

`↵` opens the agent inside volee: its screen as it is now, and what you type
goes to it. The agent stays in its Rex or tmux pane, which volee neither moves
nor resizes. `ctrl+q` comes back to the tree ([`view.back`](configuration.md#view)
changes the key). volee reads a screen and relays keys only while that view is
open, and only in a pane it found for sure, by the variables of the session or
the agent's process: a pane guessed from its directory is never read nor typed
into. For an agent it cannot view, `↵` says where it is, or goes to its pane in
herdr.

`p` goes to the agent's pane in Rex or tmux, when volee runs in that
multiplexer too; otherwise it says in one line why not. `?` lists the keys, and
the bar at the bottom shows those that work right now.

This view is the one place where volee reads a screen and types into an agent
([ADR 0045](../adr/0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md)).
In tmux, `shift+enter` reaches the agent only with `set -g extended-keys on`.

`+` starts a **worker** (one task in one repository, in a worktree of its
own), a **mission** (an objective over several repositories, led by a
coordinator that launches workers) or a **lead**. The dialog shows the command
before `↵` runs it. For a mission it asks the model and effort of its workers;
for a lead too, where **its choice**, the default, lets the lead pick them for
each thing it launches. It opens in a new tab of the multiplexer volee runs in
(Rex, tmux, herdr), or without one as a Claude Code background session. The
repositories offered are those of `config.lua`. See
[`volee launch`](cli.md#launching) for the same from a shell.

### Ending an agent

Select an agent and press `X`. volee first looks for its terminal, then a
window says what happens; `y` ends it, `esc` leaves it running. Claude Code is
told to quit (`SIGTERM`; `claude stop` for a background session) and asks
nothing: nothing is typed into its pane. A turn in progress stops.

Its worktree and branch stay, with what is not committed, and
`claude --resume` takes the conversation up again. The lock Claude Code leaves
on the worktree is taken off, so **Worktrees** can remove it once its work is
proven to have landed.

It is refused, with the reason, when volee cannot tell for sure where the agent
runs: a pane guessed from its directory, or a terminal outside Rex, tmux and
herdr. End that one where it runs, with `/exit`
([ADR 0048](../adr/0048-the-person-ends-an-agent-from-the-terminal-interface.md)).

### Themes

`T` opens the list of themes. The whole screen takes the colors of the line the
cursor is on; `↵` keeps them, `esc` goes back to what you had. The choice is
written to `tui.json`, a file volee owns beside `config.lua`. From a shell,
`volee theme ls` and `volee theme set <name>` do the same. A `theme` in
[`config.lua`](configuration.md#theme) wins over both, and the list says so.

The guided start asks too, on its second screen: the list, a sample of what the
colors say, `↵` to keep and `esc` to skip. A theme chosen there is one line of
the proposal: `tui.json` is written by `y` with the rest, and leaving the setup
without writing it gives the colors back.

The default, **Follow the terminal**, asks the terminal for its background when
volee starts (the OSC 11 question, then `COLORFGBG`, then dark) and takes
**Classic**, the colors volee always had, on a dark one, or **Catppuccin
Latte** on a light one. A change of the terminal while volee runs is seen at
the next start.

A theme colors the text and keeps your terminal's background. `b` in the list
paints the theme's own background instead. It is also painted without asking
when the theme could not be read otherwise: a light theme on a dark terminal,
or the reverse. The live view of an agent keeps the agent's own colors.

The themes and their licences are listed in
[Themes](../reference/themes.md). On macOS with Rex installed, its two chosen
themes (dark and light) are offered too.

### Closing a mission

A mission volee launched stays on screen until you close it: its coordinator,
its workers and the lead that asked for it are still listed after their
sessions ended, as **ended**. Select the coordinator or one of the workers and
press `x`. A window names the agents and offers a line that says how the
mission ended, filled with the first line of its objective: change it, then
`↵`. `esc` cancels.

It is refused, with the reason, while one of its agents (or a subagent of one)
is working, or waits for you: a permission, a question, an error, or finished
work you have not opened.

Closing marks the mission with the day and that line, and nothing else: no
session is stopped, no branch is deleted or merged, no worktree is removed
(tidy them from Worktrees). A session still running goes on, on its own.

Closed missions fold into a `closed (N)` line under **MISSIONS** in the rail:
`↵` on it, or `.`, lists them with their day and line. From a shell,
[`volee mission ls`](cli.md#what-volee-sees) says the same.

For what volee did not launch, the lead and mission links can be read from an
external agent registry: a JSON file another tool writes about the leads and
missions it launched. It is read only, and only when `VOLEE_LAB_REGISTRY` names
it when the daemon starts; there is none by default. The model and the
context are estimates read from the session's transcript. Sessions started
before volee's hooks were written again (`volee doctor`) do not say which pane
they are in: volee then finds them by process, or guesses from their directory,
and a guessed pane is not viewed.

### Deciding from the terminal

A held permission or question of the selected agent is shown in the panel.
`o` opens the whole of it. **No key decides during the first half second** a
request is under the cursor, so a key already on its way answers nothing.

| Key | On a permission |
| --- | --- |
| `y` | Allow once. When the command is not whole on screen, the first `y` only opens it |
| `a` | Allow, with the first rule Claude Code suggests |
| `n` | Deny |
| `r` | Deny, with a reason the model reads |
| `t` | Leave it to the agent's terminal |

On a question, the arrows or `1` to `9` choose, `space` ticks when several
answers are allowed, `↵` sends, and the last line, **Other answer**, takes free
text. While you type, the hold is extended; when it runs out, the question goes
back to the agent's terminal. `t` sends it there at once. Questions an agent
asks with volee's `ask_human` tool appear among them and wait without limit.

### Finished work

`o` on a finished agent opens the work screen: what was done, the risk with its
reasons, the AI review, the files and commits.

| Key | Effect |
| --- | --- |
| `d` | The diff, in `delta` (default), `lazygit`, Diffview or your own command |
| `r` | Ask for the AI review |
| `f` | Write a fix request. It is relayed to the agent over its session's channel, never typed into its terminal |
| `m` then `y` | Merge, by the same rules as the web page, and only the commit you read |
| `R` | Set the risk by hand |
| `e` / `E` | Open the selected file / the whole worktree in your editor |

Once merged, the agent's card says `merged → main e632641`: the branch the
work went into, and the commit of the agent's branch that is now part of it.

A terminal editor and the diff tool open in a floating pane beside volee when
it runs in a multiplexer that can, else in volee's own terminal, which comes
back when you quit them. The editors and the diff tool are set in
[`config.lua`](configuration.md#editors-and-diff).

### Messages, Journal, Worktrees

**Messages** (`3`) lists what waits for you, then the finished work to read.
**Journal** (`4`) lists what was decided and done. **Worktrees** (`5`) lists
the worktrees of your repositories: `c` removes one, only when its work is
proven to have landed, its tree is clean and no agent is in it. The branch is
always kept.

These lists follow on their own. When the selected line of Messages leaves
(merged, answered), the line that takes its place is selected. Worktrees is
read again when an agent ends, moves or changes its branch, never on a timer;
what you do with git alone, outside any agent, shows when you open the view
again. A removal says "working…" until it is done, then its row leaves.

## In the browser

`volee ui` opens the inbox in your browser. It is a page served by the daemon
on the loopback interface only, so it needs the daemon to run, and it updates
live through a server-sent event stream: a card appears within about a second
of a hook, and goes when the decision is made, wherever it is made.

The link `volee ui` prints carries an access token in its fragment
(`#token=...`). The page keeps it for the tab and clears the address bar. A page
opened without it says "This page needs its link": run `volee ui` again. The
theme (automatic, light or dark) is a button on the page and is remembered by
the browser.

## The inbox

Cards are sorted by urgency. Held decisions come first, then agents waiting for
something else, then finished work. Within each group the one that has waited
longest is first. When nothing needs you the page says so, and counts the
agents that are running.

A **banner** appears when a rules file is broken (file, line and message). Every
answer is then the safest one until it is fixed.

### A permission

![The card of a high risk change](../images/rules-2-high-work.png)

A permission card shows the tool and its input (**Full request** shows all of
it), the agent, its repository and branch, and the time left before the hold
runs out.

| Button | Key | Effect |
| --- | --- | --- |
| Allow | `a` | Claude Code runs the tool |
| Allow and remember | `r` | Allow, with the first rule Claude Code suggested (a `permission_suggestions` entry), so it does not ask again |
| Deny | `d` | Asks for a reason, which the model reads |
| Open terminal | `t` | Focuses the agent's terminal (only with an adapter, see below) |
| Ask in terminal | | Hands the request back to Claude Code's own dialog |

If you answer in the terminal first, the card disappears. If you answer on the
page after that, the page says the request is gone.

### A question

A question card lists each question with its proposed answers. `1` to `9`
choose an option, `o` goes to the free-text field, `Enter` sends, `d` denies
with a reason. A multi-select question accepts several options; they reach the
model joined by a comma and a space, exactly as the terminal records them. While
volee holds a question the terminal shows only a spinner line
(`running PreToolUse hooks...`): the hold is short on purpose, and when it runs
out the normal dialog appears.

`AskUserQuestion` and `ExitPlanMode` never become permission cards. The first
becomes a question card; the second stays in the terminal.

### Finished work

A finished-work card shows the agent, the branch and its base, the diff summary
(files, lines added and removed), the risk with its first reason, whether an
AI review ran, and what you may do: **Read the work** (`r` reads the first
card), and the merge button when merging is allowed.

## Reading a change

**Read the work** opens the work screen. It is always available for a known
agent; what could not be read is said inside it.

![The guided diff with a review finding under its line](../images/pre-review-4-guided-diff-inline-finding.png)

The header gives the risk and its reasons, with a control to raise or lower it
by hand (`overridden` is shown, and the choice goes away with the next commit),
and the action bar. Below it, the layers. The ones your rules name for the risk
in force start open; the others are one click or one key away.

| Layer | What it holds |
| --- | --- |
| Summary | One line of what changed and why |
| AI review (an opinion) | The findings of `/code-review` by severity, who reviewed, and a Run or Retry button |
| Plan followed | The agent's task list, a plan-mode plan, or, as a last resort, the numbered steps of the prompt (labelled as what was asked, not as a record of what was done) |
| Open points | What the closing message says was not done, plus what volee noticed (unfinished plan steps, a failing last test run, source changed with no test run, uncommitted changes), each saying who noticed |
| Files and why | The files with the reason each was touched, the commands run and their outcome |
| Diagram of the change | Files grouped by folder, with an arrow where a changed file gained an import of another changed file |
| Guided diff | The diff ordered for reading: source, tests, docs, config, then lock and generated files, folded. Findings and your comments sit under their line |

Keys on the work screen: `j` / `k` move between layers, `Enter` folds one, `n`
goes to the next, `o` opens all, `c` closes all, `m` `m` merges, `f` asks for a
fix, `t` opens the terminal, `Esc` goes back.

Git is the truth: the files, the counts, the diff and the diagram come from
`git diff base...branch` (plus uncommitted changes to tracked files when the
branch is checked out). The transcript is commentary: the prompts, the plan, the
reasons. When the transcript cannot be read, the screen says "transcript
unavailable" and shows what git and the hooks know.

## Actions

![The journal after a merge](../images/actions-3-journal-after.png)

- **Merge.** One click, and the daemon merges: a pull request is merged through
  `gh` (a draft is marked ready; the method is the repository's `merge`
  setting, else the first one the forge allows); any other repository gets a
  merge commit of the branch into its base in the main checkout, which must have
  the base checked out and be clean. A base that is only
  [a guess](configuration.md#the-base-branch) is marked `(guess)`: the
  confirmation says it, and a refusal asks you to set `repos.<name>.base`.
  Nothing is forced, no branch is deleted. A
  local merge is checked with the delivery evidence (the tip is part of the
  base), a forge merge by asking the forge again; a merge that cannot be shown
  is reported as failed. A failed merge changes nothing and says why.
- **Automatic merge.** When your rules say yes for a low risk change, in a
  repository your personal file lists in `auto_merge_repos`, the daemon merges
  by itself, once per branch tip, and the journal says it was a rule and why.
  The button says "auto merge not enabled for this repo" otherwise. There is no
  switch on the page, on purpose.
- **Ask for a fix.** The box is prefilled from the selected review findings (the
  important ones start selected) and your line comments, and you edit it
  freely. `Ctrl+Enter` sends it. The first line tells the agent it is a request
  from you, typed in volee and relayed by it. volee checks again, when you send,
  whether the session is alive: a live one gets the message on its messaging
  socket; a stopped one, or one whose socket cannot be used, is resumed in the
  background with the message, and the journal says which way it went. Claude
  Code itself shows a live session the message as sent by "another Claude
  session", which volee cannot change: a model may hesitate over a request that
  contradicts its task. The page says "delivered" only when the
  transcript shows it, or "NOT delivered" and offers the text with a Copy
  button. See [ADR 0041](../adr/0041-actions-on-a-finished-change-and-how-a-fix-reaches-the-agent.md).
- **Comment a line.** Click a line number of the new side of the diff. A comment
  is kept per repository and branch tip: a new commit starts clean. Comments feed
  the fix request.
- **Open in my editor.** The file header offers the editors from your rules (see
  [Rules files](../reference/rules.md#editors)): a GUI editor runs as an external
  command, a terminal editor opens through a terminal adapter. After you save,
  the diff reads again by itself (within a few seconds).
- **Journal.** Every action writes one line, shown on the inbox and under the
  change ("Done on this change").

## Open terminal

volee never reads or types into a terminal. An adapter only locates and focuses
one. The only adapter today is Rex (a terminal multiplexer): it finds
the pane that holds the agent's process (or the only pane in its directory) and
focuses it; Rex refuses unless Remote Control is on, in which case the page
tells you which session to open. When Rex is not installed or its server does
not run, the button is hidden, and so are terminal editors.
