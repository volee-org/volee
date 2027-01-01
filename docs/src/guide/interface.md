# The interface

`volee` opens the interface, and starts the daemon when none runs. `q` or
`ctrl+c` quits; the daemon keeps running. `?` lists the keys of the screen you
are on, and the bar at the bottom shows those that work right now.

## The screen

The tree is the only screen. Everything else opens over it and gives it back exactly
as it was ([ADR 0071](../adr/0071-the-tree-is-the-only-screen.md)).

- **The top line** says who waits for you, by name and since when, then who would like
  your opinion, how many are finished that you did not see yet, and how many are at work. When there is
  no room, the names stay first and `+2` counts the others. With nobody waiting it says so,
  and `1 next` says that something you or an agent asked for did not start yet. It stays lit
  over a window, and a click on a name opens what that agent asks.
- **A second line** is there only when something is wrong or is asked of you: the daemon
  does not answer, the disk is almost full, agents are to resume, or this window is older
  than what is installed ([an old window](#an-old-window)).
- **The rail**, on the left: **Leads**, **Missions**, **No mission** (what volee
  launched before 0.25.0, as long as there is some), **On their own** (what you
  opened yourself) and **Background**, one line per agent with its state (a worker
  under a mission is reached through the mission in the tree). A yellow `◐` on the left
  of the state, here and in the list, says that the agent would like
  [your opinion](decisions.md#for-you), or, here, one under it. `←` and `→` fold a section: it then says `◉` when
  it hides one that waits for you, else `◐`. The heading of a section is a line like another:
  `←` on an agent goes to it, `→` or `↵` on it opens the section again, and a click on it turns it.
  Under 100 columns it is a panel over the tree, opened with `tab`.
- **Under the rail**, always in the same place: what the selected agent asks, or the few
  facts volee has on it. Without a rail, its card says it.
- **The tree**, or [the list](#all-as-a-list) of the same agents: `v` goes from one to the
  other. The rail, the filter and the selected agent stay the same. On the frame,
  [what the filter shows](#the-filter), with how many there are of each.
- **The bottom line** names the windows, `M`, `R`, `J`, `W` and `H`, with how many things
  wait for you in Messages and how much finished work is in To review, then the settings
  (`,`) when there is room, the menu, the help and `q`. Where the line is short, Worktrees
  then the Journal give their place: the menu and the frame of each window still name them.

A click selects, the wheel scrolls, and a drag [copies a text](#the-mouse). An agent at
rest whose work was merged says `merged` instead of `idle`.

### How full a conversation is

A card says how full the conversation of its agent is, as numbers volee read and never as
a guess.

- **The percentage is of the window that matters.** Claude Code compacts a conversation
  near its auto-compact window, well before the context window of the model is full: by
  default near 400k tokens on a model of one million. `ctx 38%` is the share of that
  window. When auto-compaction is off, it is the share of the whole window. The detail of
  the agent (`o`) names the window and where it was read: `stated by Claude Code` (a hook
  of the session), `from your settings` (the project's `.claude/settings.local.json` and
  `.claude/settings.json`, then your account's) or `Claude Code's default`.
- **Tokens alone when the window is not known**: `ctx 152k`, with no percentage. That is
  the case before the first tool call of a session, with a Claude Code older than
  2.1.345, and for a model whose default window the documentation does not give.
- **One quiet word for the cache**: `warm` while the last answer is younger than the
  lifetime of the prompt cache, `cold` after, when the next request writes the whole
  conversation again. The lifetime is read in the transcript (a one-hour or a
  five-minute write), never assumed from the kind of account. The detail says `unknown`
  when it could not be read.
- The detail also says what Claude Code stated when the session was last resumed (how
  much is read again, whether the cache had expired, what writing it again costs), how
  many times the conversation was compacted, and how many instruction files it loaded.

volee does not read managed settings, nor a variable set in the shell that started the
session: a window named only there is not seen.

An agent whose turn a usage limit stopped says `waits for quota` (`◔`), not `failed`:
nothing is asked of you. When the limit was reset while the machine slept, Claude Code
waits for a key in its terminal, and the card says that it waits for you.

### When nothing waits for you

With no agent, the Tree says so: what will show up there (a permission to
give, a question to answer, a piece of finished work to read) and how to start
one (`claude` in a repository, or `space a w` here). The keys it names are read from
the same list as the guided start's last screen, so they cannot disagree with
what the interface does.

### An old window

A window can stay open for days while volee is updated under it, and it keeps
the code of the day it started: a bug fixed since is still in it. About every
30 seconds the window compares its own version with the running daemon's and
with the installed program's (what `volee --version` prints, found as your
shell would find the command). When either differs, the second line becomes a
yellow `STALE` line naming both, such as

```text
 STALE  old window 0.20.1, installed 0.21.0, daemon 0.21.0. Quit (q) and run volee again.
```

Nothing else changes: the window keeps working, and it never closes or
restarts itself. Press `q`, then run `volee` again. A version that cannot be
read (no daemon, a program that does not answer) is never taken for a
difference. A lost daemon is said first (`daemon unreachable since ...`).
See [the decision](../adr/0029-stale-window-warning.md).

## The windows

| Key | Window | Holds |
| --- | --- | --- |
| `M` | **Messages** | Two parts, `tab` goes from one to the other: [For you](decisions.md#for-you), what waits for you; and [Between agents](#between-agents), what the agents wrote to one another. It opens on the request of the selected agent, or on the first |
| `R` | **To review** | [The finished work](decisions.md#finished-work), one line each: it holds nobody up, so it has a window and a count of its own. `↑` and `↓` go from one work to the next, each shown in three parts (asked, done, to know), `↵` opens [its change](decisions.md#reading-the-change), one line of keys says what else you can do (`m` merge, `f` a fix, `z` later, `x` seen), and `n` goes back to who waits. `o` on a finished agent opens its work over this window, and `esc` comes back to its line. Until 0.33.0 finished work was the last group of Messages, `n` walked through it, and `R` raised the risk of an open work, which is `K` now; what an agent launched is on `O` |
| `J` | **Journal** | What was decided and done, newest first: permissions, answers, merges, fix requests and worktree removals and the closing of a mission (not yet ending an agent). A column says who did it: `auto` for volee by itself, `you` for what you asked, `agent` for a mission an agent closed because you asked it, `lead` for a question the lead answered for you ([`lead.answers`](configuration.md#lead)), nothing for a [setting](configuration.md): its line says from where it was changed |
| `W` | **Worktrees** | The worktrees of your repositories |
| `H` | **History** | The missions that are closed, the newest first, one line each: the day, the name, the project, the version or the pull request, who did it, and the line left when it was closed. `/` filters, `↵` opens all that was kept of it (what it was for, each action and what came of it, what was said when it was closed), `y` copies its link. A mission closed by an earlier volee has only its day, its name and its line |

One is open at a time: the key of another replaces it, its own key closes it, and so do
`esc` and `q`. The tree is then as you left it: the same agent, level, filter and folds.
A second `q` pressed right after the first does not leave volee.

With no agent yet, the tree shows how volee fits together, and `space u d` opens the
[demo](getting-started.md).

## Keys

Every key of every window, by the place where it works: [every shortcut](shortcuts.md).

Everywhere:

| Key | Effect |
| --- | --- |
| `↑↓←→` or `hjkl` | Move, along the links of the tree; in the list, `←` and `→` [fold and unfold](#all-as-a-list) |
| `g`, `G` | First, last |
| `v` | The tree as a list, and back |
| `s` | In the list, [another order](#all-as-a-list): most urgent first, latest first, by name |
| `]`, `[` | In the tree, [the tab of the next lead](#one-tab-per-lead), of the one before |
| `1` to `9` | In the tree, the tab of that number. In Messages, the answer or the choice of that number; in To review, only on the result of an action of a mission. In Journal, Worktrees and History, nothing |
| `n`, `N` | The next, the previous agent that waits for you, then those that would like your opinion: from the tree, the list or a window. They do not walk the finished work, which holds nobody up: `R` has it. In a conversation read only, `n` opens what waits elsewhere |
| `M`, `R`, `J`, `W`, `H` | [The windows](#the-windows) |
| `tab`, `shift+tab` | The rail, then the tree; under 100 columns, open or close the rail panel |
| `esc` | Close the window; on the tree, remove the filter |
| `/` | [Filter](#the-filter) |
| `.` | Show or hide what ended (an ended agent with unmerged finished work is always shown) |
| `↵` | [Open the agent's conversation](#the-live-view), to read it |
| `i` | Open it to write |
| `p`, `shift+enter` | [In your multiplexer](multiplexers.md#in-the-multiplexer-p-or-shiftenter): go to its pane, else open a tab on it |
| `o` | Open: the request, in Messages, the finished work, in To review, or the agent's card, which starts with a line on what the agent is for |
| `b` | [The birds](birds.md): the same agents in a great oak |
| `!` | [The advice](#an-advice) the row under the top line says, with its answers |
| `U` | Lets go the next action of a mission that waits while whole test runs share the machine |
| `w` | [Write](#writing-to-an-agent) to the selected agent, without opening it |
| `x` | It does not wait for me: sets aside a wait volee [only guessed](#an-agent-that-waits-in-its-words), or what an agent asked before its session ended |
| `L` | [Link](#roles-and-linking) the selected session to a lead or a mission |
| `space` | [The menu](#the-menu): everything that creates, ranks, closes or ends |
| `,` | [The settings](#settings) of volee, and good practice |
| `S` | [The settings of the selected agent](#the-settings-of-an-agent), in a window of its own |
| `Z` | [Ignore the project](getting-started.md#ignoring-a-project) of the selected agent |
| `P` | The projects screen: `Z` ignore, `z` take back |
| `?` | Help |
| `q` | Close the window; on the tree, quit |
| `ctrl+c` | Quit |

The keys that answer a permission or a question, and those that act on finished
work, are on [decisions and finished work](decisions.md). None of them answers from the
tree: a request is read whole in Messages first.

A digit chooses in the numbered list it is in front of, and does nothing else. On the
tree it chooses nothing, and says which keys open the windows.

### The filter

`/` lists what can be shown: everything, who waits for you, who is at work, what is to
read, the opinions asked for, one repository, one mission, each with how many agents it
holds. `↑` and `↓` choose, or type a word: it is searched in the names, the repositories,
the branches and the missions. When none has it, the first choice called so that shows
somebody is taken: `waits` is *waits for you*. `↵` keeps it, `esc` gives back the one
before. The same choices are on the frame of the tree, to click.

The filter is the same for the tree and the list, and keeps what is above each match, so
you still see who works for whom. When it shows nobody, the tree and the list say so.
`esc` on the tree removes it. Opening a window or
answering never changes it, except to show an agent it hides.

A key is on screen only when it can act now: no `d` on an agent that changed
nothing, no `m` on work that is not finished, no *view in* without a pane to go
to. The menu follows the same rule. Type the key anyway and the bottom line says
why it did nothing. `?` always lists every key.

When something changes by itself under your fingers (a request answered
elsewhere, a view whose agent left, a confirmation that opens, the selected agent
that leaves the list), a key that would act on it is dropped for half a second,
with the letters that follow it; in the middle of a sentence, until you pause. So is
what you type after `i`, `w`, `f` or `r` when volee could not open a line for it. The bottom
line says so: none acts on what you have not seen. On the tree, moving, `/`,
`?`, the menu, `v` and the keys of the windows always work. The back key, `ctrl+c`
and `esc` still work, but where the keys go to an agent `ctrl+c` and `esc` wait like the
others: they would interrupt it. A text you were writing stays in a window that says why; `esc` closes it.
What you type after `↵` when the conversation could not open does nothing either, until
you pause: it was for the agent.
The decision is [ADR 0041](../adr/0041-keys-follow-what-is-seen.md).

A question that a key opened (remove this worktree, all of them, merge, resume
these agents) takes its `y` after half a second, and after half a second more
when a letter that means nothing there was typed: a word typed in the wrong place
opens a window with one letter and does not say yes with the next. A list longer
than its window is read to its end first: `j` goes down, `G` to the end. See
[ADR 0057](../adr/0057-a-yes-answers-what-was-read.md).

Quitting while `C` or `Z` still has worktrees to go through says how many are
left; the same key again quits. The one being removed goes on, the others stay.

### What you did right before quitting

You answer, send a message, change a setting, merge or launch, then quit with `q`
or `ctrl+c`: volee stays until what you did is answered, which is nearly always at
once, and closes by itself.

- After a moment the bottom line says what is still on its way. `q` or `ctrl+c`
  leaves without waiting.
- volee waits five seconds at most, and not at all for a daemon that is not there.
  A launch, the close of a mission, a merge or the removal of a worktree has a minute:
  better a slow way out than one of these stopped halfway.
- What nobody confirmed is written in your terminal once volee is closed, with why
  and the words you had typed. It may have been done all the same: volee says so
  when it does not know. Claude Code goes on showing its own question until an
  answer reaches it.
- **The wait covers those keys only.** A terminal window you close, or a volee
  that is killed, ends at once: an answer given in the last moments may not
  arrive, and nothing says so. What volee keeps on disk, such as a text you were
  writing, is there again.

### A question volee no longer holds

volee holds a question for a day. The hold may end before: a connection to Claude Code
written before 0.26 says an hour, and it ends when the daemon stops. The
question stays in For you, and what you can do depends on its session:

- it still shows its dialog: only its terminal takes the answer, and volee says so. `o`
  opens the agent there (`claude attach` for a session of the background, the live
  view for a pane). The same holds when the session's hooks never reached volee;
- it has ended (Claude Code can stop a session that rests): you answer as usual, and
  volee sends your answer as your message, with the question, which starts the
  session again.

### An agent that waits in its words

An agent sometimes ends its turn with "I wait for your go" and asks nothing. volee counts
it among those that wait for you, in red, in every list, with its sentence, and calls
you as for a question:

| volee says | From where |
| --- | --- |
| `waits for you` | The agent said so itself, with [`volee waits`](cli.md) |
| `seems to wait for you` | volee reads it in the last words of its turn, in English or French. It is a guess, made to be wrong rarely rather than to find everything |

`w` answers it without opening it, `o` opens its conversation. `x` says that it does not
wait for you: the line goes at once, until the agent says it again in a later turn, and
volee says `Set aside`. In the conversation of the agent, in NORMAL, `x` does the same.
It works on a guess, and on what an agent asked or said before its session ended: it may never be there
again to take an answer. A wait ends when you speak to the agent, from volee or in its terminal. A guess
comes from its last message only: it ends also when another agent speaks to it, or when a
later turn ends with other words. What the agent said itself ends also with a later turn of
the agent above it, or when it says that it is over.

A question an agent asked the agent above it, and that nobody answered, is yours and is
not a guess: its row says so, volee never sets it aside by itself, and after 24 hours the
row says that it has waited too long.

A guess that nobody answered grows old. Where you chose that volee
[looks after good practice](#good-practice), one older than 24 hours is set aside by
itself, exactly as `x` does: nothing is sent to the agent, and it is not stopped. The
Journal says whose it was, its words and since when, under `waits`. Where volee proposes,
an [advice](#an-advice) offers it, one agent at a time. `volee waits --back <agent>`
shows it again, and volee then leaves that one alone; it also comes back by itself when
the agent says it again. A question, a permission and what an agent said with
`volee waits` never leave this way.

The question that ends a turn is for whoever reads it. Another agent never does: it gets
only the messages sent to it. So volee takes that question for yours, even when another agent
started the turn, unless the agent sent the same question to one, or names one in it.

An agent under a lead or a coordinator asks that one first, which reads the question in the
report. You see it at once, without a sound: its card says `asked <who>`, and Messages has it
under `ANOTHER AGENT ANSWERS`. It becomes yours, with the sound, when nobody answers in five
minutes, or when the one above has stopped. What an agent offers once its action is done only
stays in the list, and `x` takes it away. It is yours from the start when it names you, when
it asks for your approval, or when you spoke to that agent last and cut its answer with `esc`.

When you press `esc` while an agent does what you just told it, and it does not go on within a
minute, its card and Messages say `interrupted`, without a sound: you may be writing what comes
next. In Messages, `1` tells it to go on with what you last told it, and `2` or `x` sets the
line aside. It goes by itself as soon as the agent works again.

`NOBODY DOES IT`, in For you, holds the actions of your missions that a new agent was asked for,
and that nobody has: that agent never came, or it is gone. The top line counts them. Each says
what was asked and why, and offers to launch a new agent, to drop the action, or to give it to an
agent that is free, when there is one. The release of a version opens its own window. volee gives
none of them to an agent by itself, and they make no sound. Whoever is above the mission was just
told: you see the action five minutes later, or at once when nobody is above.

Until you answer, or set it aside, the next action it would get stays in the list, and the
agent is neither reminded nor released. Another agent of the mission that is free goes on with
its own.

An answer you give to a question whose hold ended goes as a message. When that message does not
arrive, the question comes back, with the reason; `i` opens your answer again, to
send it once more.

volee reads these words from Claude Code's hooks, and lists its sessions only. From another AI,
only [`ask_human`](../reference/mcp.md) says that it waits.

## Windows

Everything that opens over a screen (the keys, a permission, a launch, a merge,
the sound) looks the same: a double frame that no panel has, its title on it,
and its keys on its last line. The keys you press go there, and the screen behind
fades, an agent's own screen and the birds too. Its last line stays as it was.

The frame is red only when the window asks you to confirm a loss: ending an agent
whose work is nowhere else, closing a mission that leaves work behind.

The empty lines of a window go when the screen is small, so that its text keeps
the room. The theme window does not fade what is behind: that is what you choose
on. With [`NO_COLOR`](https://no-color.org) set, the title is reversed, the keys
are bold and the screen behind is faint.

The decision is [ADR 0060](../adr/0060-one-frame-for-every-window.md).

## One tab per lead

With two leads or more, the tree shows one lead at a time. The first line inside its frame is a row
of tabs: one per lead, in the order you launched them, then `on their own` for the missions and the
sessions that have no lead. With one lead, or none, there is no row and the tree shows everybody.

```text
 1  lead · ⠧ 3 at work   2  billing · ◉ 1 waits · invoice-pdf   3  on their own · ○ at rest
```

A tab says its number, the name of the lead, and the one thing that matters most under it: who
waits for you (in red, with the first that asks), else finished work to read, else how many are at
work, else that they rest. The tab shown is a block of the colour of the frame.

| Key | Effect |
| --- | --- |
| `]`, `[` | The next tab, the one before. It turns around at the ends |
| `1` to `9` | Straight to the tab of that number |
| A click on a tab | Shows it |

The tab shown is always the one of the selected agent. So a click in the rail, an arrow of the
rail, or closing the request `n` took you to, shows the tab of that agent. Coming back to a tab
finds who was selected there.

What a tab changes, and what it does not:

- It hides agents, nothing else. The view you chose stays: the cards or the overview. A zoom is on
  one agent and has no row: from a zoom, `]` goes back to the cards, on the next tab. The list (`v`)
  has no tabs and lists everybody.
- The top line, the rail, Messages and the bottom line still speak of everybody. The counts on the
  frame of the tree (`all 3  waits for you 0`) are those of the tab shown.
- A tab never moves: its number stays the same. The rail lists its leads in the same order.
- A filter never changes the tab. When it shows nobody under the tab shown, the tree says how many
  it shows under the others: "The filter shows nobody under lead: 2 under billing." When it shows
  some here and more elsewhere, the frame says so: `3 more outside this tab · v lists all`.
- When the lead of the tab shown ends, or its tab closes, the next one is shown and the selection
  goes there.

When the row has no room, it says less, the whole row at once: first not who asks, then a sign and a
number (`◉1`, `⠧3`), then the other names cut (`mobi…`), then `own`. After that the tabs farthest
from the one shown go behind a count at the end of the row (`+3 ›`, which a click or `]` reaches).
The tab shown and a tab where somebody waits are never cut and never left out.

## Closer, or the whole tree

The Tree has three levels, and is a tree at each of them. The keys that can act are on its lower edge.

| Level | What it shows |
| --- | --- |
| Overview | The whole tree on lines: the missions side by side under their lead, the workers of each under it. A mark says the state (the name is red too when the agent waits for you), `▷2` that two things it launched run. Missions that do not fit in the width go on another row, linked to the lead too. It never goes sideways |
| Cards | The lead on top, a trunk in the middle, and each mission on one side of it, with its agents further out. A card says what the agent is for, what it does and what it runs. Where volee opens |
| Zoom | A lead with all its missions, or the selected mission with its workers under it, on larger cards that say [in sentences](#what-a-zoom-says) where each one is, then **all** that still runs. On a worker, its card larger still, under its mission. A mission that has actions shows [them](#the-actions-of-a-mission) first. `o` has the rest: the whole goal, the conversation |

- `+` goes closer: from the overview to the cards, then into the selected mission or
  worker. In the zoom of a mission, `+` on one of its workers enlarges that worker.
- `-` goes back out. `esc` leaves a zoom too. The overview stays until `+`, from one start
  to the next.
- The arrows follow the drawing: `←` and `→` to the card beside, `↑` and `↓` along a column.

**An agent keeps its place.** The place depends on who is there and on the size of the
screen, never on what an agent does. A mission keeps its side from one start to the next, and
has the same one on the [great oak](birds.md). A new mission goes under the others of its side. The sides are
shared out again only once, at the first start after a volee older than 0.31.0, when it had left
all the missions on one side.

**When room is short**, the cards get shorter together, and the least useful line goes first:
the curve, then the model. Then missions that rest become one card, those that rest for the
longest first; select an agent of such a mission, in the rail for example, and it opens
again. Only then does the tree scroll, up and down, with the wheel or the arrows. The frame counts
the agents out of sight, `▴ 2 more` above and `▾ 5 more` below, and turns red when some of
them wait for you: `▾ 31 more · 1 waits`.

**What runs is under the card of whoever launched it**, three lines at most, with its name and since when.
What has ended goes away. A failure stays, in red, until the agent launches something else or
ends its turn.

### What a command writes

`O` opens what the selected agent launched, from the tree, the list and a
conversation: what failed and it has not taken up, what runs, then what has
ended. For the one chosen the window gives the whole command, how it stands in
plain words (« runs, for 3 min », « failed, exit 2, 20 s ago », « ended, volee
does not know how »), when it last wrote (« last line 3 s ago », « nothing
written for 6 min »: a fact, volee does not say that a command hangs), and what
it writes, live.

| Key | What it does |
| --- | --- |
| `tab` `→`, `shift+tab` `←` | The next one, the one before |
| `↑` `↓` `k` `j`, `page up` `page down` | Read back. Once you went up nothing moves, and the bottom line counts the lines that arrived |
| `G`, `g` | The end again, where the text follows; the first line read |
| `o` `↵` | The conversation of the agent |
| `esc` `q` | Back where you were |

Only the end of a long output is read, and the bottom line says how much of its
start was left out. When there is nothing to read the window says which case it
is: thrown away, written to another program, a file that was removed, a monitor
(which writes to its agent only), a subagent (which has a task, not an output),
or a command the agent waited for and that has ended with nothing stored of it.
When such a command ends Claude Code removes its file: the window then shows what
Claude Code gave its agent, read from the event volee stored, and says so. The
line Claude Code adds after a command in the background, `[exited with code N]`,
is not shown among its lines: its code is said beside the state. A command the
agent waited for that failed is listed however short it was.

`v` or `V` selects in the text from the keyboard, as in Vim: `h j k l`, `w b e`,
`0 $` and `g G` move, `o` goes to the other end, `y` copies and
`esc` leaves the selection. What arrives meanwhile is counted and moves nothing.
Zoomed on an agent, a click on a line of its card that is about something it
launched opens the window on that one.

Nothing in this window stops a command or writes to it. With a daemon older than this volee the window says
to restart it. The output is read on your machine when you look at it and kept
nowhere ([ADR 0074](../adr/0074-what-a-command-writes-is-shown.md)).

Zoomed on an agent (`+`), its card says the last lines of each command and program that
runs, at most three each, and when it last wrote, under `LAST LINES`: read once a second,
only while the zoom is in sight, and the first thing a card leaves out when the room is
short. `O` shows the rest.

**A mission is said finished, in green, only once nobody works in it.** Until then it has the
sign of work: `1 finished · 1 working` when it has no coordinator, or `1 finished` where room is
short; `3 at work` when its coordinator has finished its own turn, or `finished · 3 at work` where
there is room.

**What a card is** is said three times, none of them by a colour, which stays for the state
and for the agent:

| | Sign and word | Frame | Selected |
| --- | --- | --- | --- |
| A lead | `◆ LEAD` | double, and the widest card | double still, in the colour of the selection |
| A mission | `▣ MISSION` | single, square corners | thick |
| A worker | none | light, round corners | thick |
| A session on its own | none | dashes, linked to nothing | thick dashes |

When the card is narrow the word leaves before the name is cut, and the sign stays. The same
signs are before the names in the rail, in the list and on the overview.

**What nobody leads is set apart.** When there is a lead, the missions it does not lead are
under a quiet heading, `Without a lead`, below its own, and the sessions nobody started from
volee are under `On their own`, with a blank row above when rows are free. Nothing links them
to the trunk, on purpose: the detail of one says who started it, and `lead  none · L gives it one`.

**The head of its bird** is at the start of the first line of a card, in the colours the agent
has on the oak and in Messages. It is three characters, never moves and says nothing of the
state. It is not drawn without true colours, nor on a card too narrow for it.

**With several leads**, the selection says whose mission is whose. Select a lead, and its missions
and their agents light up. Select an agent, and its way up to its lead does.

On a lead, the zoom shows all its missions, each on a card with what it is for, how far it
is and who works there, those that wait for you first; `+` on one of them goes into it. The
selected card says its own keys on its lower edge (`+ zoom · S settings · o detail`), and the frame
says them where there is no card; one that would do nothing is not there. For every agent on
one line, see [the list](#all-as-a-list).

### What a zoom says

A larger card is read like a few sentences, whole and always in this order:

1. **The state**, and since when.
2. **What it is for.** For a mission, the first sentence of its objective.
3. **What it does or said last.** `Now: changes query.rs.` when its tool call says so in
   words. A raw command says nothing: the card then has the first one or two sentences of
   its last message that teach something, `Last said: The cart reads its products in one
   query.` An answer such as "Done." or "Received." gives way to what was said before.
4. **What it waits for, and from whom:** `Waits for you: Which currency do the refunds use?`
5. **What became of its work.** `11 commits delivered to the mission, 2 not delivered yet.`
   An agent that works right on the branch of its mission has no number of its own, and none
   is shown. A mission says `Not published yet.`, `Ready to merge.`, `Merged, 0.27.0.` or
   `Published, 0.27.0.`; `Ready to merge.` only when every action is done, everybody rests,
   its coordinator too, everything is committed and delivered, and the tests of its version
   passed. In several repositories it is judged in each: `Merged in shop-api, not in
   shop-web.` Once nobody who worked on its branch is listed, nothing is said of it.

### The size of a work

`+212 −18 ↑3 not committed`: the lines its branch added and removed against its base, the
commits it is ahead by, and `not committed` when files of its worktree are in no commit
yet. What was added is green and what was removed is red on every screen that says it:
the cards, the list, the box under the rail, the window of an agent, the result of an
action, finished work and its files, Messages, and the review window. The rest of the
line keeps its tone, and a count of zero has no color: nothing was added, or removed.
The green is the one of your [theme](../reference/themes.md), made lighter or darker
where it would not read well on its ground, as the colors of code are. The red is
quieter than the red of an agent that waits for you, and never bold: the full red of a
card is still always somebody to answer
([ADR 0088](../adr/0088-code-is-coloured-after-the-first-paint.md), point 11).

The card of a mission has the last words of its coordinator, who says what comes next, and
names the agents that wait for you. When their cards do not all fit on the screen, it also
says what the others do. A line that would say nothing is not there. When something does not
fit, `↓` reads on and the frame counts what is out of sight. All of it is what volee already
knows: no model writes it.

## All, as a list

`v` turns the tree into a list, and back: the leads with their missions and workers under
them, then the sessions ON THEIR OWN. Only the name moves with the depth: every other column
is at the same place on every row.

There is no column for the role. It is read where the row is: under which lead, under which
mission, or under ON THEIR OWN. `◆` is before the name of a lead and `▣` before the name of a
mission, as on the cards, and the detail of the selected row says its role in words.

- `s` changes the order, and the lower edge of the frame says which one: most urgent first,
  latest first (whose state changed last), by name. It orders neighbours only, so a family
  is never split: an agent goes up with the most urgent, or the latest, of those under it.
  The sessions on their own come up too when one of them waits for you.
- `h` or `←` folds a row, then goes to the one it is under. `l` or `→` unfolds it, then goes
  to the first one under it. A click on `▾` or `▸` does the same as folding.
- A folded row says what it hides: `+3` agents, `◉1` that waits for you, `◐1` that would like
  an opinion, or `▷2` things it runs.
- What an agent runs is under it, with how it ended when it failed (`✗ failed, exit 101`).
  It is there to read only: a click selects the agent.
- A mission whose coordinator rests, or has finished, while others work says how many: `● 3 at work`.
- `◐` beside the state: the agent would like an opinion, and goes on without it.
- In a narrow terminal the columns go one by one, the model first and what it does last. The
  name, the state and since when stay. A long name loses its middle. What git says of an
  agent is then in its detail: `space o`.
- The wheel scrolls, and nothing else: the selection stays, and the next key shows it again.
- The selected agent is never hidden: a fold that holds it is shown open while it is selected.
- `/` shows each match with what is above it, greyed and not counted, even inside a fold.
  The arrows pass over what is greyed, a click selects it. Nothing folds meanwhile.

The order and what is folded are kept in `view.json`, in volee's
[state directory](installation.md), from one start to the next. `volee ls` prints the same
whatever the order of the screen.

## The menu

A letter alone moves, opens, answers or reads, and is undone at once. What
creates, ranks, closes, ends or changes the interface is a word in the menu
`space` opens. It shows in the bottom right, with a line of help for each
entry; a letter goes down a group or does the action, `backspace` goes up,
`esc` closes.

| Keys | Effect |
| --- | --- |
| `space a l`, `a w`, `a m` | New [lead, mission, mission with a coordinator](#new-mission-or-lead) |
| `space a s` | [Write](#writing-to-an-agent) to the selected agent (also `w`) |
| `space a a` | [Link](#roles-and-linking) the selected session (also `L`) |
| `space a u` | Unlink it: back to *on its own* |
| `space a h` | Send now the [reports volee holds](#reports-that-ask-nothing) for the selected agent |
| `space a t` | Tell it the role that waits, now |
| `space a n` | [Give the mission another name](#another-name-for-a-mission), or [the selected lead](#another-name-for-a-lead) |
| `space a c` | [Close the mission](#closing-a-mission) of the selected agent |
| `space a z` | Put away what is over: [every mission that is to close](#the-missions-that-are-over), or [work nobody took](#work-nobody-took) |
| `space a k` | [End the selected agent](#ending-an-agent) |
| `space g d`, `g r`, `g f`, `g m` | Changes, review, fix, merge of finished work |
| `space o` | Open: everything volee knows of the agent |
| `space u s`, `u t`, `u n`, `u b`, `u d` | [Setup](getting-started.md#the-first-run), [themes](#themes), [sound](#sound), [when the birds come](birds.md#by-themselves), demo |
| `space k` | All the keys of the screen (also `?`) |
| `space ,` | [The settings](#settings) of volee (also `,`) |
| `space S` | [The settings of the selected agent](#the-settings-of-an-agent) (also `S`) |
| `space M`, `space R`, `space J`, `space W`, `space H` | Messages, To review, Journal, Worktrees, History |
| `space v`, `space /` | Tree or list, filter |
| `space q` | Quit |

In one place a key means one thing: `a` after `space` is the group of the agents,
and elsewhere what the window it is pressed in says. The table is one list in the code (`crates/volee-tui/src/leader.rs`),
and the screens that name a sequence read it there.
See [ADR 0025](../adr/0025-roles-and-the-space-menu.md).

## Roles and linking

Every session has a place: **lead**, **coordinator** of a mission, **worker**
(of a lead or of a mission), or **on its own**. The rail is LEADS, MISSIONS,
ON THEIR OWN; where a session runs (a terminal tab, a pane, the background) is a
label in its panel, not a group.

Where a role comes from is said on the card that `o` opens: launched by volee, read from the
rex-cockpit registry (`VOLEE_AGENT_REGISTRY` points elsewhere; volee only reads
it), or linked by you. A band says how many sessions have none: *N without a
role, L links them*.

`L` (or `space a a`) opens a window with numbered choices: worker of a lead or
of a mission, new mission under a lead, make it a lead, or on its own (which
unlinks). It records a fact in `roles.json` of the state directory, and types
nothing into the session. It works for any AI volee sees, not only Claude Code.
From a script: `volee link <session> lead|alone|worker --lead L|mission NAME`.

A role volee gave at a launch follows the id of the session, never its name: a session of
yours with the same name, in the same folder, gets nothing from it. When volee does not
know which session a launch started (Claude Code did not list it in time, the daemon was
not there to write it, or the hooks of Claude Code are switched off and an agent launched
it), the card says `may be the worker of checkout, not proven`.
The same is said of a session where an agent may go on after a `/clear` that volee could
not prove. The agent volee was to start keeps its own card until you say which it is.
volee then hands it no message from an agent, does not change its settings and does not
close its mission over it. Link it with `L` as what it is: volee knows it from then on,
with the options it was launched with. If it is another one, link it to nothing.

An agent keeps the name it was launched with, even when you rename its session in Claude
Code, or Claude Code does. Its card and the window of its settings then say
`called X in Claude Code`, and `volee tell`, `volee tune` and `volee release` take either
name.

Linked as the coordinator of a mission that is open, a session leads it while it runs: it
launches agents there, starts what is asked, and gets their reports. The release and the
close stay yours, or those of the lead above. A mission has one coordinator: link the first
to nothing (`volee link <session> alone`) before you link another.

### Telling the session its role

Linking does not type into the session. It makes a short notice, signed
*from volee*, that goes **once, with the session's next turn**: the answer to
its next prompt or tool call carries it (never the end of a turn, and never a
wake-up). Until then the row shows `✉`, the card that `o` opens says *role not told yet*,
and the Journal has `role told: waiting`; then `role told: delivered (hook …)`.
A notice that waited 24 hours is *not delivered*. A new link replaces it, and
`on its own` cancels it. A project you ignore is told nothing.

To tell it now, press `t` in the L window or `space a t`: that is your turn,
and the notice is written on the socket of a session that runs. A session that
does not run is not woken. For an AI without hooks (Codex, OpenCode), the L
window and `volee link` show the words: copy them to it yourself.

### Reports to the agent above

When a worker ends its turn, fails, or waits on a question or a permission,
volee writes a short report for the agent above it, its coordinator or its
lead: who, what happened, the branch with `+N −M` and its commits, its last
words, and for a question the question and its choices. When a coordinator
rests after all its workers did, its lead gets one too
([ADR 0030](../adr/0030-reports-to-the-parent.md)).

The report goes with the parent's next tool call while it works. When the
parent rests, volee wakes it on its own socket, or resumes its session if
Claude Code stopped it (its documentation says that it can, after an hour or more of rest):
at most once a minute per parent, with every report that waits. One you ended in
volee, or quit with `/exit` in its terminal, is left ended: its reports go to the
lead above it, or wait until you open it again. A permission is
told but never wakes anyone: it is yours. The parent's panel has a `report`
line (*report waits*, *report delivered (socket)*, *report NOT delivered
(why)*), its row shows `✉` while one waits (red when one could not be
delivered), and the Journal has a `report` line for each step. A closed mission
reports nothing. `reports = { wake = false }` in `config.lua` keeps reports for
the parent's next turn.

An agent a usage limit stopped makes one report that says so and wakes nobody: no
agent has more quota than it, and a parent woken to hear it would spend what is left.

#### Reports that ask nothing

Waking an agent at rest sends its whole conversation again, and when its prompt cache
is cold that conversation is written again at full price. So volee tells apart the
reports that need the agent above (the end of a turn, a failure, a message, a question
it may answer) from those that ask it nothing: a question only you answer, a turn that
ended on a wait for you. When volee looks after good practice:

- a report that needs the agent wakes it as before, and takes along what waits;
- a report that asks nothing never wakes an agent whose cache is cold, nor one whose
  cache could not be read under a conversation of 120k tokens or more: it goes with its
  next turn. It is never given up while that agent exists;
- to an agent whose cache is warm, the reports that ask nothing wait five minutes and
  go together, and leave before the cache ends (after 55 minutes of rest for a cache
  that lives one hour, 4 for one that lives five minutes: the lifetime is read in the
  transcript, see [how full a conversation is](#how-full-a-conversation-is)).

A held report is shown as held: the `report` line of the agent it is for says *report
held*, and the Journal says each hold, why, and how to send it. `space a h` on that
agent, or `volee report now <agent>`, sends now what volee holds for it. The rule is
fixed: no model decides what waits.

Under *volee proposes* nothing is held: the report leaves as before, and the Journal
line of that wake says, once a day for one agent at most, what holding it would have
spared and where to turn the practice on (`quiet_reports`, in the settings). Under
*never*, reports leave as before and nothing is said. The setting is read where the
agent that gets the report works: for all, for its project, for its mission.

## Writing to an agent

`w` (or `space a s`) opens a window that writes to the selected agent without
opening its conversation. On a coordinator, you write to its mission. The
window says what will happen to the message:

| The agent | Your message |
| --- | --- |
| works | is read at its next step; what it runs is not interrupted |
| rests | starts a turn |
| asks a permission or a question | waits in volee until you answer |
| is stopped | starts it again, in the background, in the same conversation, after about five seconds |

`enter` sends, `ctrl+j` (or `shift+enter`) starts a new line, `ctrl+u` clears,
`esc` closes and **keeps the text**: each agent has its own draft, still there
after volee was closed. Nothing is typed in the agent's terminal, so what you
were writing at its own prompt stays.

The bottom line, or the panel of an agent that waits for you, says where your message is, and a `✉` marks its line in
the rail until it arrived:

- **waits**, with the reason: volee still holds it. `ctrl+r` in the window takes
  it back.
- **handed over, no proof yet that it arrived.** If the agent rests and shows no
  sign of it, look at its conversation: Claude Code may hold the message for
  you there.
- **arrived**, with the proof: the hook Claude Code sends when the agent takes
  it, or its transcript.
- **NOT arrived**, with the reason. The text comes back in the window.

A message is never sent twice, even when the daemon stops in the middle. An
agent of a closed mission gets nothing. A worker its coordinator released is
started again only when its directory is still there and no other worker has it:
it then has its place again. Otherwise the message is refused, and says why. The Journal says how each message
went, without its words. From a shell: [`volee tell`](cli.md).

## Resuming the agents that were cut

A restart of the machine, a closed terminal application or Claude Code itself
(its documentation says that it can stop a background session after an hour or
more of rest, or when memory is low) can end agents in the
middle of their work. The header then says `↺ N to resume`, and `A` (or
`space a r`) opens the list, with how each one ended and when. **Nothing starts
by itself.**

| Group | What it means |
| --- | --- |
| Cut | volee is sure that you did not end it: the machine stopped, it ended together with others, or it ended without a word (Claude Code stopped it, or its process was killed: `claude stop` and a closed tab leave a trace). A `kill -9` of your own counts as a cut |
| You choose | you may have ended it (`claude stop`, `ctrl+x` in `claude agents`, a closed tab), however long it had rested, or volee did not run then, or git does not say where its work is |
| Cannot go on | its directory is gone, its conversation is not found, or another session of its name runs there |

`enter` resumes the selected one. `a` resumes those that were cut, after it said
how many sessions will start. `x` leaves one ended: it is not proposed again.

An agent goes on in the same conversation and directory, with its name, role,
mission, model, permission mode and effort. It starts in Claude Code's
background, wherever it ran before, and rests at its prompt: `enter` opens it,
`w` writes to it. volee never puts two sessions on one conversation: only one
window of volee can start an agent, and one that runs already is left alone.

Not in the list: an agent you ended (`/exit`, or `space a k` in volee), one of a
closed mission, a worker whose work is merged with nothing left in its worktree,
a worker that ended its turn without a commit or a change and that nothing waits
for (`volee resume <name>` still starts it), one that ended more than 30 days ago, and a session with no role: `L` gives it
one. From a shell: [`volee resume`](cli.md).

## Between agents

The second part of Messages (`M`, then `tab`) tells what the agents wrote to one
another as a story: one line for each **step** of a mission, the last one at the
bottom. A step ends when its mission is silent for ten minutes.

Its title is what the agents wrote themselves, never the words of another AI: the
summary Claude Code asks for with each message, taken from the last message that
goes up to who leads; without one, the first sentence of that message.

| Key | Effect |
| --- | --- |
| `j` `k`, `g` `G` | Move, first, last |
| `↵` | Unfold the step into its messages; on a message, open the whole conversation of the two agents |
| `i` | Write to who wrote the message. In a conversation, `tab` chooses the other one |
| `/` | Show one mission, one agent, or only what did not arrive |
| `ctrl+d` `ctrl+u` | Scroll by a few lines |
| `o` | The card of who wrote the message |
| `esc` | Close the conversation, then the filter, then the window |

- Each agent has the face and the color of its bird in the [tree](birds.md), and its
  mission is the color behind it. A terminal that cannot draw them shows a face in
  characters.
- A grey line is volee itself, which reports that an agent ended its turn. Several
  in a row are one line; `↵` unfolds them.
- `not delivered` marks a message that is known not to have arrived. When nothing
  tells whether it did, the open message says so.

The texts are read from the daemon only when the tab opens, then again when
something moves while it is open: the last 200 messages, for as long as
[`history.days`](configuration.md) keeps them.

## The mouse

| Gesture | What it does |
| --- | --- |
| Click | Selects what is under it, as before. |
| Drag | Selects a text; releasing copies it, and the bottom line says `copied`. |
| Double click | Copies the word. A path, a branch and a web address are one word. A drag from there goes word by word. |
| Triple click | Copies the whole line, all its rows when volee folded it. |
| `ctrl`+click or `alt`+click | Opens the web address under the pointer in your browser. |
| Wheel | Scrolls. |

It is the same in every view, in the windows over them and in the
[live view](#the-live-view) of an agent. When the agent shown uses the mouse
itself, the bottom line adds `drag selects`: a drag is still yours, and never
reaches the agent.

- **A selection stays in its panel**, and takes no frame, no link between two
  cards and none of volee's marks over an agent's screen. A drag from a title
  selects the title.
- **What is copied is what you see.** A text shortened with `…` is copied
  shortened, and what is scrolled out of sight is not taken: a drag does not
  scroll. The panel is held still while the button is down, and the wheel waits.
- **Blanks at the end of a row are left out**, and a wide character is taken
  whole.
- **A line folded to fit comes back as one line** when volee or the agent's
  terminal folded it. A program that breaks its own lines, as Claude Code does
  with its answers, keeps its breaks: nothing on the screen tells them from real
  ones.
- **A key pressed while the button is down** only lets go of the selection.

An address opens only when it is `http` or `https`, whole on the screen, and with
a plain host name: no user name before an `@`, no letter that looks like
another. It is handed to the browser as it is written, with no shell, and volee
says which one it opened. When nothing opens, the bottom line says why:

- **The agent's program broke the address over several rows** and says nothing of
  it. volee then lights the rows that read together and says the address: the same
  click again, between half a second and five seconds later, opens exactly that. A key,
  a click elsewhere or a change of what is lit cancels it. When the rows could read
  together in more than one way, volee offers nothing.
- **The text is a link that leads elsewhere than what it reads**: volee says
  where it leads and opens nothing. What opens is always what you see.
- **It has no `http://` or `https://`**, as in `localhost:3000`.

Most programs do say it: Claude Code (2.1.326 and later) names the target of each
address it breaks (a terminal link, OSC 8), and volee opens it at the first click when
the rows read together as exactly that target. In tmux this needs tmux 3.4 or later.
`FORCE_HYPERLINK=0` in your environment turns these links off, and volee leaves it as
you set it.

A pointer that moves by one cell during the click still asks for the address, and
two presses of a button that bounces count for one.

The copy goes to the system's clipboard (`pbcopy`, `wl-copy`, `xclip`, `xsel`). When
volee runs on another machine over SSH, or finds none of them, it asks your
terminal to copy (OSC 52), through tmux when it is in tmux; an address is copied
instead of opened. [`mouse`](configuration.md#mouse) sets another program.

### With your terminal's own selection

A program that uses the mouse, as volee does, hides the selection of the
terminal. Most terminals give it back while a key is held. It then selects
across the whole window, frames included.

| Terminal | Hold | Copies when volee asks (OSC 52) |
| --- | --- | --- |
| [Ghostty](https://ghostty.org/docs/config/reference) | `shift` | yes |
| [iTerm2](https://iterm2.com/documentation-general-usage.html) | `option` | no, until you allow applications to access the clipboard in its [settings](https://iterm2.com/documentation-preferences-general.html) |
| [Terminal.app](https://support.apple.com/guide/terminal/trmlshtcts/mac) | none documented; `cmd+R` turns mouse reporting off and on | not documented |
| [kitty](https://sw.kovidgoyal.net/kitty/conf/) | `shift` | yes |
| [WezTerm](https://wezterm.org/config/mouse.html) | `shift` | yes |
| [Alacritty](https://alacritty.org/config-alacritty.html) | `shift` | yes |
| [VS Code](https://code.visualstudio.com/docs/terminal/basics) | `shift` on Linux; on macOS `option`, once `terminal.integrated.macOptionClickForcesSelection` is on | yes |
| [GNOME Terminal](https://github.com/GNOME/vte) and others on VTE | `shift` | no |
| [Konsole](https://invent.kde.org/utilities/konsole) | `shift` | yes |
| [Windows Terminal](https://learn.microsoft.com/en-us/windows/terminal/selection) | `shift` | yes |
| [foot](https://codeberg.org/dnkl/foot) | `shift` | yes |
| [xterm](https://invisible-island.net/xterm/manpage/xterm.html) | `shift` | no, until `allowWindowOps` is on |
| [Warp](https://docs.warp.dev/terminal/more-features/full-screen-apps/) | `shift` | no, until you allow it in its settings |

This comes from each terminal's documentation or source, in December 2026, for its
default settings; volee was not tried in each. Some keep `ctrl`+click for
themselves (iTerm2 and xterm open a menu): use `alt`+click there, except in iTerm2,
where `option` is the key above and a setting of its pointer gives `ctrl`+click
to the program. A terminal that calls `ctrl`+click a right click is understood
when it says that `ctrl` was held; when it does not, volee says to use
`alt`+click.

## The live view

An agent's conversation opens in a window over volee: its screen as it is now, and
two modes, as in Vim. `↵` opens it in **NORMAL**, where the keys are volee's and
none reaches the agent. `i` opens it in **INSERT**, where every key is the
agent's. Among the requests that wait, `a` chooses *allow always* on a permission,
which `↵` then sends, and only `i` opens in INSERT.

| In NORMAL | What it does |
| --- | --- |
| `i` | Write: go to INSERT (`a` does the same) |
| `j` `k`, or the arrows | One line down or up in the history |
| `ctrl+d` `ctrl+u`, or page down and up | Half a screen |
| `n` | [What waits for you](#what-waits-for-you-while-you-are-in-an-agent) |
| `d` | The [diff](#the-diff) |
| `x` | It does not wait for me: sets aside what volee [only guessed](#an-agent-that-waits-in-its-words), as in the tree |
| `S` | [Its settings](#the-settings-of-an-agent), over its conversation |
| `,` | [The settings](#settings) of volee, as everywhere |
| `]` `[` | The next and the previous agent that has a screen, those a filter hides too |
| `f` | The whole screen, or the window again; volee remembers which |
| `q`, `esc` | Close |
| `?` | These keys |

Another key of the tree, such as `m` or `w`, does nothing here, and volee says so.

In INSERT, `esc` and `ctrl+c` go to the agent like the rest. Only `ctrl+q` is
volee's ([`view.back`](configuration.md#view) changes the key): it goes back to
NORMAL, and pressed again it closes the conversation.

The bottom border gives the keys that do something now, and the last line of the screen
says in words whose they are:

```text
╚═ i write   j k scroll back   d diff   S settings   esc back to volee   ? all keys ══════════╝
  NORMAL   reading api-orders: your keys are volee's

╚═ ctrl+q stop writing   esc interrupts the agent   ctrl+q again closes ══════════════════════╝
  INSERT   writing to api-orders: every key goes to it
```

On a small screen `d` goes first, then `j k`, then `?`: the key to write and the key to
leave are always there. While you write, `esc` is no way out: it goes to the agent, and
interrupts it when it works. When the conversation has the whole screen, its last line gives
the keys and its title says whose they are.

The mode shows three times: its name, ` NORMAL ` or ` INSERT `, the colour of the
frame, and the cursor, drawn only in INSERT. A click never changes it.

**What you type goes to one place, whole.** After `i`, everything goes to the
agent in the order you typed it, even while its screen is still being reached. If
you leave before it is, volee says that what you typed was not sent, and it never is. A
paste in NORMAL acts on nothing and does not reach the agent, and volee says so. The
same goes for a text typed in one go, but for its first letter, which is a key like
any other: volee cannot know yet that more follows.

**When the agent goes away while you write**, or cannot be shown after all, the
window stays, says why, and no letter becomes a command of volee, however long you
stop. What was not sent is written there: what still waited for the agent, then all
that you type or paste from then on, `enter` included. Select it with the mouse to
copy it; the arrows and the wheel move in it when it is long. Only `esc` and `ctrl+q`
close, and the bottom border says how to open the agent again from there. A request that
waits can still be answered over it, but no other conversation opens in its place. The text goes
with the window: volee writes it nowhere, and keeps 20,000 characters at most (it says
when it cut). What you typed in the last moment may have gone to a program that never
read it: volee cannot tell, and says so. In NORMAL the keys work as they do in any
window that ended: `r` tries again when a multiplexer did not answer, `↵`, `q` and
`esc` close.

**The history** is the agent's own when its program reads the mouse, as Claude Code
does on the whole screen: volee turns the wheel for you, and types nothing.
How far one turn goes is then the program's choice: half a screen is about that.
Claude Code also ignores the first turn the other way when it comes within a second
and a half of the last one: press the key again.
Otherwise volee moves in the lines the terminal kept, at most 10,000, without
touching the pane, and what the agent prints meanwhile does not move what you
read. A program that draws the whole screen and reads no mouse keeps no history
volee could show: it says so. `i` goes back to the end.

The decision is [ADR 0064](../adr/0064-a-conversation-has-two-modes.md).

The window takes most of the screen, and all of it on a small one (under 100
columns or 30 rows). Where the screen comes from depends on where the agent runs:

| The agent runs in | The view |
| --- | --- |
| A Rex pane | Its pane, read and typed into. While the conversation is open volee makes the pane as big as the inside of the window (even if a Rex tab shows it, which is deformed meanwhile) and gives it back its size when it closes ([ADR 0026](../adr/0026-live-view-resizes-the-pane.md)). |
| A tmux pane | Its pane, read and typed into. The pane stays as it is: volee neither moves nor resizes it, and frames a smaller one. |
| A tuios or herdr pane | Its pane, through the multiplexer's own command to show one pane (`tuios pane-view`, `herdr terminal attach`), run on a terminal of volee's own. The pane takes the size of the window and gets its own back when it closes ([ADR 0037](../adr/0037-an-agent-opens-inside-volee.md)). |
| Claude Code's background (no pane), **with or without a multiplexer** | A terminal of volee's own running `claude attach <id>`, exactly the size of the window and following it. The session lives in Claude Code: closing ends the client and the session keeps running. |
| A bare terminal tab | Nothing to open: the view says to press `←` on its empty prompt, in its terminal. Claude Code then moves it to the background, and `↵` opens it here. |

What volee starts itself (the setup session, `space a w`, `a m` or `a l`: worker, mission or lead)
opens the same way, in a multiplexer or not: it starts in Claude Code's
background and opens at once in volee, in NORMAL. Leaving volee, or closing the
conversation, ends only the view: the session goes on.

volee reads a screen and relays keys only while the conversation is open, and, for a
pane, only in one it found for sure. See [Multiplexers](multiplexers.md). `p`
or `shift+enter` shows the agent in the multiplexer volee runs in instead: its
pane, else a new tab.

Its title says whose screen it is: the state, the name, the role, the mission
with the action in progress, `repo`, `branch` and, for a pane, `in tmux`. The
branch is there once the agent wrote code or left the base branch. On a narrow
screen the end goes first, a whole piece at a time. When the window shows only a part of
the agent's screen, the title says so, with the key that shows more
(`part of its screen · f shows more`), or `no room for more` when it has the whole screen
already.

The mouse stays volee's there, in both modes: a drag selects and copies the
agent's text, the wheel moves in the history, a click does nothing to the agent.

### What waits for you while you are in an agent

While another agent waits for you, a red badge shows in the bottom line:

```text
 INSERT   writing to boss: every key goes to it    ● 2 FOR YOU  ctrl+q n opens  drones: question
```

It counts the permissions and the questions that need you. It does not count
finished work, a question its lead has first, nor what the agent in front of you
asks. The name of who just asked stays for a few seconds. With nothing waiting,
there is no badge. On a narrow screen the badge stays and the other words go.

`n` in NORMAL, so `ctrl+q` then `n` from INSERT, or a click on the badge in either
mode, opens the first one in a window over the conversation. [`view.requests`](configuration.md#view)
sets one more key for it, which works in INSERT too. It is the same request as in
Messages, with [the same keys and the same five seconds](decisions.md#a-permission-or-a-question):
`n` goes to the next one, and `esc` gives the conversation back where you were, in the
same mode. After an answer the window stays on it, so that you can take it back: `↵`
goes on to the next one, and closes the window after the last.

- While the window is open, nothing you type reaches the agent. It never opens
  and never closes by itself: a request answered elsewhere leaves it open, and
  it says so.
- After an `↵` that closes it, a key typed within 0.3 s is dropped, so that a
  second one is not sent to the agent. When you leave it by `esc` or `ctrl+q` and were
  in INSERT, what you type goes to the agent at once: only a second `esc` or `ctrl+q`
  waits. After a key that opens a conversation, nothing is dropped.
- A request volee does not hold is asked in the agent's own terminal, and an agent may
  [wait in its words](#an-agent-that-waits-in-its-words): `o` opens that agent to read
  it, `i` to write to it, and `x` sets aside what volee only guessed.
- An agent keeps its conversation open through a `/clear`. When it goes on in another
  terminal instead, volee says so: close this one, and `o` opens the agent there.
- A key you set with `view.requests` is volee's while the badge shows. The rest
  of the time it goes to the agent.

The decision is [ADR 0040](../adr/0040-requests-over-the-live-view.md).

## The diff

On finished work, `d` opens the [review](decisions.md#reading-the-change): the
change read as a pull request, drawn by volee. Your own diff tool is on `D`
there. Everywhere else (an agent still at work, a worktree) `d` opens that tool
directly, as described here.

It opens in a popup over volee, with or without a multiplexer: about
nine tenths of the screen, all of it on a small one. When
[lazygit](https://github.com/jesseduffield/lazygit) is installed, volee asks
which one to open, and the one opened last comes first:

| Choice | What it shows |
| --- | --- |
| volee | The whole change against the base, with delta when it is installed |
| lazygit | Only what is not committed |

When everything is committed, lazygit has nothing to show: volee opens its own
diff instead, and says so.

Every key goes to the tool, and quitting it (`q` in both) gives volee back as it
was. If a tool hangs, `ctrl+q` pressed twice ends it. A tool you set in
[`diff`](configuration.md#diff-and-editors) opens the same way, with no
question. The decision is [ADR 0039](../adr/0039-a-popup-for-the-diff.md).

volee's own diff has the colors of your [theme](../reference/themes.md). If you
chose colors for `delta`, or for git's diff when delta is not installed, in your
git settings, yours are used instead.

An editor opened from volee takes the whole terminal
until it ends when there is no multiplexer to float it in, as git's editor
does, and volee comes back after. A command that `volee propose` types stays
text to copy. The decision is [ADR 0024](../adr/0024-terminal-inside-volee.md).

## New mission or lead

All work is a mission, and a mission is a list of actions
([ADR 0061](../adr/0061-all-work-is-a-mission.md)). `space a w` opens the dialog of a mission
that one agent does, `space a m` the same with a coordinator, which splits the goal and
starts one agent per action, over several repositories if need be. `space a l` opens
the one of a **lead**: a session you talk to, that starts the others.

Type what you want, in your own words: the dialog opens there. The name comes from
your words, and so do the model and the effort, with the reason beside:

```text
▸ what         Why is the checkout slow? Look at the cart queries
  repository   ‹ shop-api ›
  name         checkout-slow   from your words
  agents       ‹ one ›   or a coordinator that starts several
  under        ‹ lead ›
  model        ‹ opus ›   best: looks at something
  effort       ‹ medium ›
```

They follow the words until you change them; then they are yours. `max` is
proposed only when the words ask for depth, and the line says that it costs far more of your
quota. `default` passes nothing, so Claude Code uses its own setting.

`tab` moves to the next field, `←` `→` change a choice. **under** is the lead it reports to, or
`nobody`. The repository is a name, or a path you type, completed with `tab`. With a
coordinator, `space` ticks the repositories, and two more fields give the model and the effort
of the agents it starts. In its `path`, `↵` adds what is typed and waits for the next one; on
an empty path it launches. A typed path is never left out: `↵` adds it first, from any field.
The dialog shows the command before `↵` runs it, on one line on a small screen; `ctrl+o` shows
all of it, and `esc` goes back to the fields. In the fields, `esc` cancels.

The agent starts in Claude Code's own permission mode: volee passes none, so under
`auto` it decides permissions itself and none reaches volee (see
[See it work](getting-started.md#see-it-work)).

The session starts as a Claude Code background session and opens at once inside
volee, in a multiplexer or not; `p` then shows it in a tab. Claude Code asks to trust a directory it never
worked in: answer it there. [`volee launch`](cli.md#launching) starts one
from a shell.

A name is never used twice. Before anything starts, volee refuses a mission
whose name is already a live agent's in that repository (it would be the same
worktree and branch, two agents editing the same files) or whose worktree
already exists, a mission whose name is an open mission, and a lead whose name
is a live lead's. The dialog says why in one line, in red, and offers a free
name such as `cart-2`: `Tab` puts it in the name field, then `↵` launches. Any
other key drops the offer.

## The actions of a mission

A mission that one agent does is one card and one line: its name, its goal, the state
of its agent, `2 done · 1 doing · 1 next` when it has several actions, and `finished, with a result`
when one ended. `next` counts what was asked and what is proposed, never the release of a
version; where there is no room, only `1 next` is said. Its branch is shown once something is written, and only then is its agent
called a worker. A mission whose agent last said that it is stuck (`volee done --stuck`) says
`! stuck`, never finished, and is not counted as finished work, until a later action is done. Every open mission has one line. While no agent of it is there (the next one starts,
the last one left), that line stays and says so.

`+` on it shows its actions, each with its number:

| Mark | The action |
| --- | --- |
| `✓` | is done: who did it, how long it took, the beginning of its result |
| `●` | is in progress: what its agent does now, and what it launched. `no result yet` when the agent rests without a word |
| `○` | was asked. It starts by itself when the agent is free |
| `?` | was proposed by an agent. It waits for you, or for the lead above |

A result cut short ends with `…`, and `(o)` on the action under the cursor. The changes are those of
the branch of the mission, and stay until it is merged, whichever agent goes on.

`↑` `↓` choose one. `s` starts the one under the cursor, `o` opens its whole result, `a` asks for
one more, `↵` views the agent. One request goes at a time: a key pressed twice asks once.

A mission nothing was asked of yet says `No action yet · a asks for one` over its agents, and `a`
opens the same request. While its agent waits for an answer, that comes first.

### The end of an action

`o` on a result to read opens all of it, whether anything was changed, and what can come next:

```text
NEXT
1  Read the products in one query     same agent · opus medium
2  Rename the two config files        new agent · haiku low · prepares or tidies
a  Something else...
c  Close the mission                  nothing was written, nothing is lost
```

Up to three steps are always on screen: a long result is cut first, and `j` reads on.
A digit chooses the line it is on, `↵` starts it as it reads, and only when it is on screen:
starting an agent is not taken back, so one key never does it. `o` opens the conversation of the
agent, `a` asks for something else, and `n` goes to the next agent that waits for you. The same
agent goes on, unless your words call for another model; `e` changes the model and the effort of a
line, `↵` ends the change and keeps the line chosen, and `↵` again starts it. The
model and the effort of a new agent are always said, and are those it gets. `as it is` means that
volee does not know what the agent there runs with: name one, and a new agent does the action.
Nine steps have a digit; a line says how many more are proposed, and `+` shows them all.
When the list changes under your fingers, the keys wait half a second. `w` writes to the agent,
and `d`, `r`, `m` are there when it wrote something. `c` closes at once when the branch has no
commit and no change and nothing would be left behind; otherwise it goes through
[the window that says what closing does](#closing-a-mission).

### A version

A mission that prepares a version shows it: `volee 0.25.1`. Its zoom says who asked for each fix,
and what it still waits for: `not ready: 1 in progress, 1 asked and not started`. Once it is
ready, `V` opens its window on its number, which you can change there: `↓` goes to `release
0.25.1`, and `↵` asks you to confirm. That window says who does it with which model, and only `y`
starts it: the list is closed then, a later fix goes to
the next version, and the agent asks you before it pushes. A number you did not save, or a version
that is not ready, releases nothing, and the line says why. `ready` is only for tests volee saw
pass. When it saw no run since the last change, the zoom says `tests not known` and why, `V` still
offers the release, and the window says it again before `y`. Tests that failed hold the release,
as an action in progress or asked does. An action, or a release, that its agent did not get says
`not received` and why: `s` starts the action again, `V` then `↓` the release. `a` adds one more
fix. On a mission that prepares no version, `V` gives it one. When its tag is out, `y` opens the
window that closes the mission. Nothing
is released or closed by itself.

## Another name for a mission

A mission is named when it is opened, when the least is known of it. Select one of its
agents and press `space a n`, or press `↵` on the line `name` of [the settings of its
coordinator](#the-settings-of-an-agent) (`S`): type the new name (up to 40 letters, digits, `-`, `_`
or `.`), then `↵`. It is on every screen at once. A mission that prepares a version shows
your name first, then its number.

Nothing else moves. Its agents go on, its branch is still `mission/<first name>`, its
folder, its journal and its results are the same, and the session of its coordinator
keeps its name: the card of an agent (`o`) says `opened as`. The first name, and any it had
in between, still mean it, in a command and for its agents. They and the lead above
them read the new name with their next hook; nobody is woken for it. So a name another
mission has or had is refused. The first name, typed again, takes the other one away.

Your lead may do the same with `volee mission rename <name> <new name>`, for the
missions under it; its coordinator and its workers may not. A closed mission is named with that
command. The Journal says who did it
([ADR 0068](../adr/0068-a-mission-has-another-name.md)).

## Another name for a lead

A lead is named when it is launched, often `lead`, and a second one makes that name say
little. Select it and press `space a n`, or press `↵` on the line `name` of [its
settings](#the-settings-of-an-agent) (`S`): type the new name (the same letters as for a
mission, up to 40), then `↵`. Its tab, the rail, its card and Messages say it at once.

Nothing else moves: its session, its role, its missions and its messages stay, and its
tab keeps its place. The name it was launched with, and any it had in between, still
find it, in a command and in the filter (`/`). A name another lead has or had is refused,
with the reason: "a lead is called billing already: choose another name". What you typed
is kept in a window until you close it.

Only you give a lead another name: an agent that asks is refused. From a terminal, it is
`volee rename <lead> <new name>`.

## A mission that grows

A mission often starts as one agent, with no coordinator: one worker under a lead, or
under you, is cheaper that way. When a second agent joins it, volee looks at what each
was asked, and at nothing an agent said:

- both tasks name the same file or folder, or one names the action the other does: the
  works depend on each other;
- neither, and there are three agents or more.

Then the row says an [advice](#an-advice), with the fact it read: `2 agents and no
coordinator: the tasks of cart and totals both name src/cart.rs`. Two agents with
nothing in common get none: your lead goes without.

`!` then `y` starts a **fresh coordinator** above them, in Claude Code's background.
Nobody is stopped and nothing is converted: the agents go on in the same sessions, with
their branch and their actions, and each is told once, at its next step and without
being woken, that it reports to the coordinator from now on. The coordinator is called
`<mission>-coordinator`, since the first agent of a mission has its name. It starts from
what volee stores, put whole in its instructions: the objective, the actions and their
results, each agent with what it was asked and its last report, the branches, and the
questions that wait, which stay yours. Its own reports go to whoever asked for the
mission.

`a` (always) sets this practice to "volee looks after it" for the project of the
mission, or for that mission alone when it spans several projects or one of them is not
known. **In this version volee still asks**: the start of a coordinator by volee itself
was not seen whole twice in a row with real agents, so the advice stays, your yes starts
the coordinator, and the `volee launch` that made the mission grow says so in one line.
A project where you set this practice to "never" gets no advice.

The coordinator is started first, and your answer counts only once it started: when the
start fails, the row says why, the advice stays as it was and nothing is set, `a`
included. While it starts, two minutes at most, the mission is not closed, and an action
that was asked and that nobody started waits: it is the coordinator's to start, and its
instructions list it. If nobody comes, volee puts the mission back by itself and the
Journal says so.

From a terminal, you or the lead above the mission: `volee mission coordinate <name>`.
The way back is `volee mission coordinate <name> --back`: the agents report to whoever is
above again, and are told once. The coordinator is told that it coordinates nothing any
more, and volee does not stop it: end it as [any agent](#ending-an-agent). The Journal
has both lines, the first with the command of the way back.

## Closing a mission

A mission stays on screen until you close it: its coordinator, its workers and
who asked for it are still listed after their sessions ended, as `ended`.
Select one of them and press `space a c`. volee looks at the machine, then a
window says what closing will do, before you confirm: which agents it stops,
which worktrees it removes, which it keeps and why, and what it will not touch.
It also offers a line saying how the mission ended (the objective's first line
unless you change it); `↵` closes, `esc` cancels. `volee mission close <name>
--dry-run` prints the same account.

It is refused, with the reason, while an agent of the mission, or a subagent of
one, is working or waits for you. Finished work does not hold it open: closing
does not ask you to have read it, because nothing that landed nowhere is lost.

A mission that is finished can be closed without you, by the setting of [good
practice](configuration.md) named `close_finished`. Finished means: every action of it is
done, the version it prepares is published, none of its agents works, asks or seems to
wait, no message is on its way to one, and nothing changed in it for ten minutes. With
`propose`, an advice offers to close it, and its yes closes it as `space a c` does, the
agents of it that rest included. Set apart by its name to `look_after`, volee closes it
itself after those ten minutes, and only when it is entirely over: as soon as a worktree
would stay (a change that is not committed, a branch that is not in its base, files git
ignores, a build among them), an agent would be left, or an agent proposed a step that
nobody started, nothing at all is done, nobody is
stopped, and the Journal says why, once: the mission is then yours to close. The agents it
stops are only those of that mission and of no other, never a lead, at rest with nothing
running, no question, no wait and no message they did not read; they are stopped as your
own close stops them, and their conversations stay (`claude --resume` in their folder).
The Journal says what was closed, stopped and removed, and History (`H`) keeps the
mission. A general
position never closes a mission: under it, the close is proposed.

It is refused too, and no agent is stopped, when nobody can say what would be lost:

- **A repository does not answer** (git or GitHub). The refusal names it: a disk or
  a network to bring back, most often. Then close again.
- **The daemon does not say yes**: it is off, too old or silent. The refusal gives
  the command: `volee daemon start`, or `volee daemon stop && volee daemon start`
  for one that runs. Your agents keep running. `space a k` needs the daemon too, and
  says the same.

Closing tidies, and only by proof (ADR 0028):

- **Agents that finished** are stopped, coordinator included, the way
  `space a k` stops one. An agent volee cannot find for sure is not touched,
  and the window says so.
- **A worker's worktree** is removed only by the rule of **Worktrees**: its work
  proven in the base, a clean tree, nobody inside. Otherwise it stays and the
  reason is said. A worker that stays is listed under the
  closed mission. When only the proof is missing, the window lists the worker with
  what becomes of it, and you choose with `↑` `↓` and `tab`: it stays (the choice
  when you touch nothing), somebody **took it over**, or it is **set aside**. The
  last two remove its worktree once the mission is closed, after volee checked it
  again, and never its branch ([ADR 0058](../adr/0058-work-nobody-proved.md)).
- **A coordinator that seems frozen**: listed as working, yet its latest
  hook is a stop and everything else of the mission rests. The window says so
  in yellow ("Needs your confirmation") and Enter is that confirmation. An
  agent really at work, or waiting for you, still refuses the close.
- **Programs its agents started** and that outlive them (a server, a watcher)
  are stopped, asked to quit and never forced. The window names each before you
  confirm, with its pid, since when and where. Only what is proven to be the
  mission's is stopped, and never what another agent, a multiplexer or Claude
  Code itself may need ([ADR 0035](../adr/0035-closing-deletes-proven-branches.md)).
- **Programs that only seem left**, because they work in a worktree about to be
  removed, are shown and left alone: one can be your own shell. The window gives
  the command that ends one yourself (`kill <pid>`). A worktree where a program
  still runs is kept, and the reason names it.
- **What git does not show** also keeps a worktree: files it ignores that
  nothing else holds (a lab, a database, notes: not [what a build makes
  again](#what-a-build-makes-again)). The window says what, how many and where
  (`lab/ (1204 files, 19.0 GB)`). Only you can give them up, one worktree at a
  time, with `volee mission close <name> --remove <worktree>`: your yes to
  closing the mission is not that. Uncommitted changes and commits the base
  does not have keep it too, and the window counts them.
- **The local branch volee created** for a worker goes with its worktree, when
  its work is proven in the base (a squash counts) and nothing uses it. Every
  other branch stays: one an agent or you made, one that did not land, one
  volee has no record of. The window names each, with the reason, and the
  Journal keeps the command that brings a deleted one back
  (`git branch <name> <commit>`). No remote branch is ever deleted, and nothing
  is merged or pushed.

What stayed can be taken up later, once its reason is gone (the work landed,
the program ended, the files were moved): run `volee mission close <name>`
again. Only what
that mission left is looked at, by the same rules.

A closed mission leaves the screen of the work in progress: nothing of it is on
the rail, in the tree, in the list, in the counts or in what is to read. It has one
line in [**History**](#the-windows) (`H`), with its result.

Nothing is lost. A stopped worker whose work is not proven to have landed, and the
stopped coordinator with it, are in **Worktrees** (`W`) under **left by** and the
name of the mission, until you decide: remove it once its work landed, set it
aside, or take the close up again. History says it on the line of that mission
(nothing else says it when the mission is closed). It is never there while it runs or
waits for you: then it is in the tree like any session. The birds keep what the
mission left on the oak.

A stopped worker launched with no mission, whose lead is no longer listed, is
folded in the rail under the name of that lead: `former leads (N)`, then
`lead-developer (gone)`. It goes back under its lead when that one is resumed. The
same close can be asked of a lead,
which runs `volee mission close` only when you ask it to.

### The missions that are over

A mission with no coordinator is over when nothing asked waits or is in progress, you read
what came last of it, its sessions ended, and they left nothing: no file that is not committed, no commit that is
not merged. When no session is left to say what became of its branch, it is not over. What was proposed
and never chosen does not hold it. It then leaves the Tree of its lead and
[the birds](birds.md), and stays under **Missions** and in **All**, where it says `to close`. A
mission nobody gave a result for stays where it is.

`space a z` on one of them looks at **all** of them at once. A window says what closing each
does, and `y` closes those that lose nothing. The others stay open, each with the reason: `space a c`
closes one of them, and asks you about what it holds. Each is looked at again right before
it closes: one whose agent runs again, or that changed since you read the window, stays open, and
volee says why. Selected, they are drawn together in the Tree.

### The work that is left

A mission may end while one of its agents still holds commits that were not delivered,
and another open mission of the same project is where they belong. The setting of [good
practice](configuration.md) named `hand_over` has the three choices.

**In this version volee makes no such advice and hands nobody over by itself, whatever
is chosen**: only your command does it (`volee mission handover <agent>`, `--dry-run`
to see what it would do, `--back` to take it back), and the settings window says so
beside the practice. A real run showed an advice for the wrong agent and the wrong
mission. What follows is what the three choices do when it comes back:

- **keep the mission open** (`never`): nothing is said, and the work stays yours to
  merge, to hand over or to set aside;
- **ask me** (`propose`): when the mission is finished and that agent rests, an advice
  says it, for example "refunds ends: wren holds 2 commits that refunds did not get.
  returns can take it (its branch already has 1 commit of what is left): hand wren over?".
  Yes does it;
- **hand over** (`look_after`, set apart by its name): in this version volee asks here
  too, with the same advice, and never hands over by itself. The trial where the agent
  delivers by itself in the mission it joined passed once in three: the other times
  Claude Code refused it the merge or the delivery, and it waited for you. It comes back
  when that trial passes each time, and then only when one mission is sure by a fact,
  everything is committed and pushed, and the merge conflicts nowhere. A mission is sure only when its branch already has
  commits of what is left itself, or when an action you asked there, still open, names
  an action of the mission that ends, as `refunds/3`. A word alone proves nothing: the
  advice then quotes the action and leaves the choice to you.

Handed over, the agent is a worker of the other mission, with one action there to
deliver what it holds. It reads that once, at its next turn: it is not woken, so write
to it when you want it now. **No commit is moved**, by any position: the agent merges
the branch of the other mission into its own and delivers with `volee deliver`. The
Journal says who went where, with what, why that mission, and the way back: `volee
mission handover <agent> --back`. From a terminal, `volee mission handover <agent>
[<mission>]` does the same when you ask, and `--dry-run` only says it.

The first agent of a mission works in the folder of the mission itself. Handed over, it
stays there, so that mission stays open and the advice says so: you close it once its
branch is delivered.

## The settings of an agent

Select it and press `S`, or press `S` in its conversation (in NORMAL): a window of its
own, with its name as its title, for a lead and a coordinator as for a worker. It shows its
model, its effort, its permission mode, and whether its lead answers its questions for you.
The selected card, its panel and the foot of its conversation say `S settings`; `S` or `esc`
closes the window. Before 0.33 these settings were behind `,` then `tab` twice: `,` is now
only [the settings of volee](#settings), and in 0.33 one line there says where they went. The first column says what it runs with today, as
Claude Code said it at its last turn. `(at launch)` and `(just set)` mean that it was asked
then, and that no turn ran with it yet; `(for all)` that it follows the settings of volee;
`unknown` that nothing says it. `←` and `→` choose, and nothing changes before `↵`. If they
could not be read, the window says why and `r` reads them again.

On a lead and on the coordinator of a mission, the window has one more line above the
settings: `name`, the name of the lead, or of the mission of the coordinator. `↑` from the
model reaches it, and `↵` there opens the field of [another name for a lead](#another-name-for-a-lead)
or [for a mission](#another-name-for-a-mission), the same as `space a n`. A name is no
setting: it stops nobody and starts nobody.

Claude Code takes these settings when a session starts, so volee stops the agent and
starts it again on its conversation, a few seconds later. The window says beforehand:

- when: at once if it rests, else at the end of its turn, once no question, no permission
  and no subagent waits. You can close volee meanwhile, and `x` lets the change go;
- what is kept: its conversation, name, mission, branch and waiting messages;
- what is lost: words typed in its prompt and not sent, in any terminal that shows it. Send
  them or copy them first;
- its temporary files (`$CLAUDE_JOB_DIR/tmp`): Claude Code removes them with a session
  that is taken out of its list, so volee does that only when it knows the folder is
  empty. Otherwise the agent goes on in a copy of its conversation, the files stay where
  they are with the old session, the window says so with their number and their folder,
  and the copy is told where they are;
- what it costs: another model reads the whole conversation once without its cache;
- what ends with it: a server or a command it left running. What only carries its mark,
  with no program above it that is the agent, is said apart: `Not sure that it is its
  own`. If it starts another one before the change, volee touches nothing and asks for a
  new yes.

When volee cannot prove that a session is the agent it launched, it says so and changes
nothing: see [Roles and linking](#roles-and-linking).

A worker goes on in a copy of its conversation, because Claude Code makes one; the old
session stays in `claude agents`, stopped, and volee no longer counts it. Leave it there:
both sessions share one folder. Once its work is committed and pushed and the agent stopped,
`ctrl+x` on the old one removes that folder: nothing that was pushed is lost, but the agent
cannot come back there. A lead or a coordinator keeps its session.

If its conversation is open in volee, its terminal closes with the agent and opens again by
itself, in NORMAL, once the agent is back. In INSERT what you were writing stays in sight:
`esc`, then `↵`, opens the agent again.

If the agent does not start with the new settings, volee puts the old ones back, once, and
says why. Claude Code finds out that a model does not exist only at the next turn: until
then the window says that the model is not certain yet. If that turn fails for this reason,
the old model comes back and is given the same message again.

If you changed the permission mode in the session (`shift+tab`), the window says so before
your yes: volee does not set the older one again. When a lead asks for the change, it waits
for your yes instead.

In `manual`, `acceptEdits` and `plan`, the agent may ask you before a command, `volee done`
included: it then waits for you where in `auto` it went on. The window says so before your
yes.

*The lead answers* holds at once and stops nothing. *As for all* follows
[`lead.answers`](configuration.md#lead); *yes* and *no* are for this agent alone.

What volee cannot change says why: another AI, an agent in a terminal or a pane, which
would close under you, or one volee did not launch. Only you change the permissions and
who answers. The lead above an agent may change its model and its effort, with
[`volee tune`](cli.md#writing-resuming-tidying); no agent changes its own. The Journal
says who asked for what. The decision is
[ADR 0067](../adr/0067-the-settings-of-one-agent.md). When Claude Code does not say for a
minute what became of the agent, the window and the Journal say so once, with where to look
and the command that brings it back. volee goes on looking, and keeps its messages until the
agent is seen again: in its new session, or in the old one that you brought back.

Meanwhile the worktree of the agent is not removed and its mission is not closed. If its folder
is gone or on another branch, volee starts nothing there and says so.

If it is gone for good, say so with `x` in the window, or `volee tune <agent> --cancel`.
volee lists the sessions once more and shows any that runs in the folder of the agent: look at
it, then say it again if it is not the agent. The change then ends as failed, what waited for
the agent is in Messages as not delivered, and its mission can be closed. Only you can say it.

## Ending an agent

Select it and press `space a k`. A window says what happens; `y` ends it, `esc` leaves
it. Claude Code is told to quit (`SIGTERM`; `claude stop` for a background
session): nothing is typed into its pane. A turn in progress stops. Its
worktree and branch stay, and `claude --resume` takes the conversation up
again. The worktree of a worker of a mission goes, with its branch, when all it did is in the
branch of the mission: ending it says that it is done.

It is refused when volee cannot tell for sure where the agent runs. End that
one where it is, with `/exit`.

## Worktrees

**Worktrees** (`W`) lists the worktrees of your repositories, and says for each
why it stays or why it can go. They are grouped by mission, then come those of
agents on their own, those no agent works in any more, and the main checkouts.
While agents work, the last two are folded: the line says how many there are and
how many can go.

| Key | Effect |
| --- | --- |
| `d` | Its [diff](#the-diff) |
| `e` | Open it in your editor |
| `c`, then `y` | Remove it |
| `C`, then `y` | Remove all that can go |
| `s`, then `y` | [Set aside](#work-nobody-took) work nobody took |
| `z`, then `y` | Remove its builds |
| `Z`, then `y` | Remove the builds of all that no agent is in |
| `p` | [What prepares](#preparing-a-project) its project |
| `←` `→` | Fold or unfold its group |

A worktree is removed only when its work is proven to have landed, its tree is
clean, no agent is in it, no program runs in it and git ignores nothing in it
that nothing else holds ([builds aside](#what-a-build-makes-again)), the same rule as closing a mission. A program is named
(`sh (pid 4242) runs in it`), looked for again right before the removal, and
never stopped here: end it yourself, then press `c` again. When volee cannot
read which programs run, nothing is removed. The row then says what and where
(`lab/ (3 files, 6.1 KB)`): move or delete those files yourself, then press `c`
again. Nothing is forced and the branch is kept.

The worktree of a worker is judged by the branch it delivers into, the
mission's. A worktree on no branch can go when its commit is in the base here, or in
the branch of a mission. When only a branch of `origin` had it at the last fetch,
the row says which and the worktree stays: that branch may be gone since. The
Journal keeps the commit of one that was removed. A lock Claude Code left when its session died no longer
keeps one; any other lock does.

`C` asks once for all of them. The window names those that go, with the proof,
and those that stay, with the reason; the daemon then reads each one again, and
what changed since is kept.

`can go if you say so` is a worktree volee did not note that it made: one from
before 0.22.0, or made by hand or by an agent. A merged pull request holds its work, so
nothing would be lost, but it may be yours: only you can remove it.

The list shows itself at once and completes row by row: first what git says,
then the pull requests. The title counts the rows still being read, and those
are dimmed: a row nothing was read of says `it is still being read`, one git
finds landed says `reading… can go`, and one whose proof may come from a pull
request says that there is no proof yet. When you come back to the view, the
last list is there while it is read again: an agent that ends, moves or changes
branch has it read again too. What is dimmed is never a proof: `c`, then `y`,
has the daemon read that worktree again, whole, before it removes it.

### What a build makes again

A worktree goes with its builds, its packages and its caches, without a word: a
build makes them again. volee does not trust their name alone, since anyone can fill
an `out/` by hand. It looks for what makes them, beside them (`target` and a
`Cargo.toml`, `node_modules` or `dist` and a `package.json`, `out` and a
`next.config.js`) or in them (`pyvenv.cfg` in a `venv`). `.next`, `__pycache__`,
`.DS_Store` and the like need nothing more: only their tool writes them.

- **What shows no such sign is said**, and keeps the worktree until you agree to
  lose it, that worktree by name.
- **A link** goes alone. What it points at stays where it is.
- **A git repository inside a build** is said, since its commits may be nowhere else.
- **A folder volee cannot read** keeps the worktree, whatever you agree to: nobody
  knows what it holds. Make it readable, or move it.
- **What volee does not see**: a file of yours inside a real build, such as notes in
  the `target/` of a Rust project. It goes with it, so keep nothing there.

### Work nobody took

Work nothing proves keeps its worktree, for ever if nobody merges it. When you do
not want it now, put it away: `s` here, or `space a z` on a stopped worker that a
closed mission, or a lead that is gone, left. A window says how many commits its base
does not have, and `y` removes the worktree. **The branch always stays**, at the same
commit, and its line leaves the lists. The Journal keeps the command that takes the
work up again: `git worktree add <folder> <branch>`, to run in its repository.

Nothing is forced. It is refused, and says why, with uncommitted changes, with files git
ignores that nothing else holds, while an agent or a program is in it, while its
mission is open, or when the branch moved since you read it. Only you decide it: you do
it here, or ask your lead, which has [`volee set-aside`](cli.md) for what
is under it or under nobody. Any other agent is refused, and the Journal says who did it.

Somebody may have gone on with that work. volee says it under the selection, with how
it knows: **deduced** when a branch or merged pull requests have each of its commits, even
changed on the way, or **noted** when you or its coordinator said so (`volee release
<worker> --taken-by <who>`). Once pull requests that took it over are merged, the worker
leaves the lists, and Worktrees offers to remove its worktree with your yes. When
nothing is known, volee may say how much of its lines the default branch has: a hint, not a
proof ([ADR 0058](../adr/0058-work-nobody-proved.md)).

### The disk

The title says what is free, and each row what its worktree weighs, once the
list is read. The sizes say `at most`: bun, pnpm and uv share the files of the
packages with a store on your disk, and sizes count them whole. Under
[`disk.warn_below`](configuration.md#disk) the second line says how
little is left, on every screen.

`z` and `Z` show the folders a tool makes again (`target`, `.next`, `dist`…) in
worktrees no agent is in, with their sizes, and remove them on `y`. Packages are
listed only when removing them gives room back, which is npm's case. Each folder
goes whole. It stays when a program works in the worktree or runs from it, when it
holds a git repository, when another worktree or a link in your `PATH` points at it
or a cargo configuration names it. Then
volee says how much more the disk has free. Nothing is ever removed without your
yes, and nothing from a main checkout.

## Preparing a project

A new worktree has no packages and none of your local files. volee can install
and copy them before the agent starts. It finds the commands from the lock files
and runs nothing until you agree, project by project.

`p` in **Worktrees**, or `space a p` on an agent, opens what would prepare the
project: the exact commands, the files that change what runs, and the names of the
files git ignores that you may copy.

The commands volee finds bring the packages and run no script, neither of the
project nor of its packages (`bun install --ignore-scripts`). When a package or the
project needs its install scripts, `i` adds them; the window names those of the project.

| Key | Effect |
| --- | --- |
| `y` | Agree. The whole text must have been on screen. |
| `i` | Add the install scripts, or take them away again |
| `e` | Write the commands yourself |
| `1` to `9` | Copy this local file, or not |
| `⇥` `⇧⇥`, then `space` | Go to the next or previous local file, and copy it or not: for those after the ninth |
| `N` | Never prepare this project |

From then on, the card of a new agent says `preparing · bun install · 12 s`, and
the agent starts once it is done. An agent of a project you never answered for
starts at once, as before.

When a commit changes the commands, a script, a lock file or a setting they depend
on, the next agent waits for a new yes, like any request: it is in the count, opens like
the others, and rings if questions do. `↵` says what changed, then shows it. The yes
you gave on another branch still stands there, until you change the commands
yourself or say never.

The yes covers the files listed under `FILES THAT CHANGE WHAT RUNS`. volee knows
them by name, and that list is never complete. It does not cover what those files
call in turn, nor what the packages hold. **To add the install scripts, or to write a
command that runs code of the project, is to trust what your agents commit in it.**
volee does not guess the commands of bundler, composer and poetry for that reason.

When a command fails, or when volee is stopped or updated while it runs, the agent
does not start. `↵` on its card shows the reason
and the last lines printed: `r` tries again, `s` starts the agent without, `x`
gives it up, and its worktree goes only when nothing was done in it. `c` stops a
preparation that runs; its agent then waits for the same answer, without a sound.

Files of production and staging (`.env.production`, `.env.prd`, `.env.uat`, anything
with `prod` in its name), keys and
certificates are never copied, even when you ask. volee never shows what a file
holds, and never overwrites one. The commands run as you, without a sandbox: agree
to what you would have typed. The whole list of what the yes covers is in
[ADR 0053](../adr/0053-preparing-a-worktree.md).

## Settings

`,` opens the settings of volee from any screen, a conversation in NORMAL too, when no
text is being typed, and so do `space ,` and a click on `, settings` in the bottom line.
They hold what is true of volee as a whole; what one agent runs with is
[a window of its own](#the-settings-of-an-agent), on `S`. One
line each: its value, and where it comes from (`default`, `chosen here` or
`config.lua`). What the line does is on its right, or under the list on a narrow
screen.

| Keys | Effect |
| --- | --- |
| `↑↓` | Another line |
| `←→`, `space` | Change it. It holds at once, in every open interface. |
| `r` | Take your choice away: back to what `config.lua` says, or to the default |
| `p` | Hear the sound of the line |
| `e` | Open `config.lua` at the line that sets it |
| `tab` | [Good practice](#good-practice); `tab` again, back here |
| `esc`, `,` | Close |

A line that `config.lua` sets changes here like any other: what you choose wins over it.
The window then says both, and `r` goes back to what the file says. Letting the lead answer for you asks `y` first, and says
what the lead can never do. While you have a lead and it may answer, the line, and `volee doctor`,
remind you that Claude Code may still ask you before a merge: its permissions are its own. Everything else is in
[Settings chosen in volee](configuration.md#settings-chosen-in-volee).

The last line, **your instructions**, lists the files you wrote for a role
(see `volee instructions` in [the commands](cli.md)): the general ones (`lead`, `coordinator`,
`worker`), then those of each project, each with its number of lines and never its
words. `←→` goes from one file to the next, and `e` opens the one shown in your editor.
volee creates none: with no file, the line says where one would go. A change reaches an
agent at its next launch only.

`volee demo` opens the window too, and keeps nothing.

### Good practice

`tab` in the settings goes to **good practice**: what volee does by itself
([how it is chosen](configuration.md#practice)). The first line is the position, for
everything; `s` goes to the project, then to the mission, of the agent you are on. Under
it, one line per practice: what volee does here (`does it`, `proposes`,
`nothing`, `always` for what protects the work), and where that comes from
(`everything`, `project`, `mission`, `apart` when the practice was named, `config.lua`,
`rules.lua`, `not chosen`). On the right, or under the list on a narrow screen: what
will happen, with an example, and why. The line of the automatic merge says its limit,
and the line of the old guessed waits what never leaves by itself.

From two whole test runs that volee sees at once, the top line says `at least 2 whole
test runs at once` and for how long: a fact, shown whatever you chose, and a floor,
since volee counts only what the hooks of your agents say. Where you set **share the
machine** to `look_after` by its name, the next action of a mission waits meanwhile: the
top line says `cart: next action held 3m (12m more at most) · U lets it go`, the panel
of an agent of that mission says it in full, and `U` lets go the one of the mission you
are on, else the oldest. It goes on by itself when a run ends and after 15 minutes at
most ([share](configuration.md#share)). No command of an agent is delayed or stopped.

| Keys | Effect |
| --- | --- |
| `↑↓` | Another line |
| `←→`, `space` | On the first line, the position of the scope. On a practice, sets it apart in this scope. |
| `r` | Take your choice away |
| `s` | Another scope: everything, the project, the mission |
| `g` | On an advice that is no longer said: give it back |
| `tab` | The settings of the agent, then those of volee |

Somebody who had volee before this setting is asked once, at a calm moment, with the
cursor on "volee proposes". `↵` keeps the line, `esc` leaves it for the window. Until an
answer, volee does and says nothing new.

### An advice

Where volee proposes a practice, what it saw is said in the row under the top line:
`advice:`, what was seen with its number, then why when the row has room, then `!`. It is
there only while the agent it is about rests and no permission or question waits for you,
and only one at a time: what protects the work first, then what costs most. An advice
whose fact is no longer true leaves the row without a word.

`!` opens it, whatever agent you are on: the window says whom it is about, what was seen
and why.

| Keys | Effect |
| --- | --- |
| `y` | Yes: volee does it at once. Absent when nothing is left to do for this one. |
| `n` | Not now. A second "not now" for the same agent, project or mission ends it. |
| `a` | Always: that practice is set to "volee looks after it" for the scope the window names. |
| `esc` | Later: the advice stays in the row |

Each answer is a line of the Journal, with how to undo it. What was ended by two "not
now" is listed in the settings, and `g` gives it back.

## Themes

`space u t` lists the themes and shows the one under the cursor on the whole screen.
`↵` keeps it, `esc` goes back. `b` paints the theme's background instead of
keeping your terminal's. The default follows the terminal. See
[Themes](../reference/themes.md).

The [guided start](getting-started.md#the-first-run) offers the same list,
with a sample of what the colors say.

## Sound

`space u n` opens the sound window: whether a sound plays, the volume, and for a
question (and an agent that waits for you in its words), a permission request and
finished work, whether it plays and which
sound. `↑↓` moves between lines, `←→` changes the line (the volume by 5, or the
next system sound), `space` switches a line on or off, `p` plays the sound of the
line at the volume shown, `↵` keeps what you chose and `esc` goes back.

The daemon plays the sounds, so the window only chooses: you hear a question
whether or not an interface is open. A line `config.lua` sets is marked
`(config.lua)` and does not change here. Only a question rings by default; see
[`sound`](configuration.md#sound) for the keys and for what counts as one sound.

What still waits after half an hour plays its sound once more, then never again:
`remind_after`, in the [settings](#settings) or in [`config.lua`](configuration.md#sound).

During the `quiet_hours` you choose there, neither sound nor notification: what waits
stays on the screen. When they end, one sound and one notification say that something
still waits, however many things do. There are none by default.

`volee sound` does the same from the command line.

## Notifications

When an agent starts waiting for you and no volee interface is open, or none of those
open has the focus, the daemon shows a system notification: one for each, never
repeated but once at the end of the [quiet hours](#sound). volee knows the focus only from a terminal that reports it (in tmux, with
`set -g focus-events on`); one that does not counts as looked at. See
[`notifications`](configuration.md#notifications) and `sound.notify_unfocused`, which
are one line of the [settings](#settings).
