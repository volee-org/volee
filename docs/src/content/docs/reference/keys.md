---
title: Keys
description: Every key of volee, by the place where it works.
---

You need four keys to start. The others are here when you look for them. In volee itself, `?` shows the keys of
the screen you are on, and the last line of a window names those that do something now. A key that cannot act
says why in one line, and does nothing.

**To merge:** select an agent that has finished, and press `m`: its work opens, for you to read. `m` again shows
what would be merged, and `y` merges it.

| Key | What it does |
| --- | --- |
| `↵` | Opens an agent, to read it. There, `i` writes to it |
| `M` | Opens Messages, where you answer the agents that wait for you |
| `L` | Puts a session you started yourself under a [lead](../guides/roles.md) or in a mission |
| `space` | Opens the menu: everything that creates, closes or ends |

A capital letter is typed with `shift`: `M` is `shift` and `m`. `s` and `S` do different things.
`space a w` means one key after the other, and `ctrl+d` means `ctrl` and `d` together.

Something that has just appeared takes no key for a moment, so that a key meant for something else
does not answer it.

volee is [in beta](../start/what-volee-is.md#volee-is-in-beta): keys may move from one version to the next, and
[What's new](../project/whats-new.md) says which.

## If you come from 0.32.0

| Key | In 0.32.0 | Now |
| --- | --- | --- |
| `S` | The settings of an agent were behind `,` | The settings of the selected agent, in a window of their own. `,` keeps the settings of volee |
| `]` `[` | | The tab of the next lead, of the one before |
| `1` to `9` | | In the tree, the tab of that number |
| `R` | On an open work, the risk | To review, the finished work, from every screen |
| `K` | | On an open work, the risk by hand |
| `n` `N` | Who waits, then the finished work | Who waits, then who would like an opinion. Finished work is in To review |
| `o` | On a finished agent, its work over Messages | Its work, over To review |
| `d` | On finished work, your diff tool | On finished work, the review window |
| `D` | | In the review window, your own diff tool |
| `space` | | In the review window, marks a file read |
| `c` `C` | | In the review window, a remark on the line or the file, on the whole change |
| `s` | | In the review window, sends the remarks as one fix request, and asks first |

## Everywhere

On the tree, on the list and in the five windows that open over them. One window is open at a time.

| Key | What it does |
| --- | --- |
| `M` | Messages: who waits for you, and answering. The same key closes it |
| `R` | To review: the finished work, one line each |
| `J` | Journal: what happened, the newest first |
| `W` | Worktrees: what each one weighs, and tidying |
| `H` | History: the closed missions, and their result |
| `n` `N` | Who waits for you: the next, the one before |
| `u` | Takes your last answer back, for 5 seconds |
| `esc` | Closes the window |
| `q` | Closes the window. On the tree, quits: the daemon keeps running |
| `ctrl+c` | Quits |

Quitting volee ends none of your agents.

## The tree and the list

These also work in a window over the tree, where that window does not use the key itself.

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→`, or `k` `j` `h` `l` | Move, along the links |
| `g` `G` | The first, the last |
| `v` | The tree as a list, and back |
| `tab` `shift+tab` | The list on the left (the rail), and back. Under 100 columns, opens the rail as a panel; `tab` or `↵` closes it |
| `←` `→` | In the list and in the rail: fold, unfold |
| `↵` | On a heading of the list or a part of the rail: fold, unfold |
| `s` | In the list: another order. Most urgent first, latest first, by name |
| `+` `-` | In the tree: closer, or farther. From the overview to the cards, then into a lead, a mission or a [worker](../guides/roles.md). A mission seen closer says in sentences where it is, above its agents; an agent seen closer has what it runs and its last actions. On a mission that one agent does, `+` shows its actions |
| `.` | Shows or hides the sessions that ended |
| `/` | Shows only some agents. See [the filter](#the-filter) |
| `esc` | Removes the filter; else leaves the zoom; else comes back from the rail |
| `space` | [The menu](#the-menu-on-space) |
| `?` | Every key of this screen. `↑` `↓` scroll, any other key closes |
| `,` | [The settings of volee](#the-settings-of-volee-on-the-comma) |
| `b` | [The birds](#birds) |
| `!` | The advice of the row under the top line, with its answers |
| `U` | Lets go the next action of a mission that waits for the machine |
| `P` | [Projects](#projects-on-p): those volee lists, and those you ignore |
| `A` | Shows the agents that were cut, to [resume](#resume) them |

A digit does nothing on the tree without tabs, and says which keys open the windows. `0` no longer changes how
close the tree is: the overview stays until `+`, from one start to the next.

## The tabs of leads

In the tree, once two leads or more have a tab.

| Key | What it does |
| --- | --- |
| `]` `[` | The tab of the next lead, of the one before |
| `1` to `9` | The tab of that number |

A click on a tab shows it too. A tab hides agents and nothing else: the list has everybody.

## The selected agent

On the tree, on the list and on an open work. Over the Journal and History these letters do nothing and say so:
`esc` goes back to the agents. `O` alone opens there what the agent selected behind the list launched.

| Key | What it does |
| --- | --- |
| `↵` | Opens the conversation of the agent, to read it: [the live view](#the-live-view) |
| `i` | Opens it, to write |
| `p`, or `shift+enter` | Goes to the agent [in your multiplexer](multiplexers.md) |
| `o` | Opens what matters now: its request, its finished work, or its card |
| `w` | Writes to the agent, without opening it |
| `x` | Says that it does not wait for you, when volee only guessed it |
| `L` | [Links](../guides/work-with-a-lead.md#put-your-own-sessions-under-it) the session to a lead or a mission |
| `S` | [Its settings](#the-settings-of-an-agent-on-s): model, effort, permissions |
| `O` | [What it launched](#what-an-agent-launched-on-o), and what the one chosen writes |
| `d` | Its changes. Finished work: [the review window](#the-review-window-on-d). Work going on: your diff tool, with what is not committed |
| `r` | Finished work: asks for the AI review |
| `f` | Finished work: asks the agent for a fix |
| `m` | Finished work: the merge. The first `m` opens the work, the next one asks, `y` merges |
| `K` | Finished work: sets the risk by hand |
| `e` `E` | Your editor: the file, the folder of the agent |
| `Z` | [Ignores its whole project](#ignoring-a-project). Asks: `y` ignores, `esc` cancels |

`y`, `a` and `t` answer nothing from here: `M` opens the request, to read it first.

### Ignoring a project

volee then hides its sessions, and **holds none of their requests**: their permissions and questions
are asked in their own terminals only. It counts for the copies of the project too, until you bring it
back.

## An open work

What `o` opens on finished work.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Goes from file to file, then scrolls |
| `d` | [The review window](#the-review-window-on-d) |
| `r` | Asks for the AI review |
| `f` | Asks the agent for a fix |
| `m` | The merge: asks, `y` merges, `esc` cancels |
| `K` | Sets the risk by hand: one level up, then back to the rules |
| `e` `E` | Your editor: the file under the cursor, the whole folder |
| `↵` | Opens the conversation |
| `i` | Opens it, to write |
| `w` | Writes to the agent, without opening it |
| `esc`, or `q` | Closes |

With several editors, a window lists them: `1` to `9` chooses.

## Messages, on M

A permission, a question or an opinion, read whole and answered. Finished work is not here: it is in
[To review](#to-review-on-r), and the first line of Messages says how much is there.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j`, or `1` to `9` | Chooses an answer |
| `space` | Ticks it, when you can choose several |
| `↵` | Sends what is chosen. With nothing chosen, sends nothing |
| `i` | Answers in your own words. On a permission: denies it, and says why |
| `y` `a` `t` | On a permission, choose: allow this time, allow and do not ask again, answer it in its own terminal. They send nothing: `↵` does |
| `←` `→`, or `h` `l` | The other questions of the same request |
| `u` | Takes the answer back, for 5 seconds |
| `ctrl+d` `ctrl+u`, or `page down` `page up` | Scrolls what is long |
| `c` | Shows or hides what the agent said just before |
| `e` | On an opinion: opens what it shows you |
| `x` | Sets an opinion or a guess aside |
| `o` | Opens its conversation |
| `n` `N` | The next request, the one before. This one comes back |
| `tab` | Goes to [Between agents](#between-agents) |
| `esc`, or `q` | Back to the tree |

When what you were on leaves the list, volee says why in one line, as it sees it: `merged into main`, `working`,
`its mission is closed`.

### In your own words

After `i`.

| Key | What it does |
| --- | --- |
| `↵` | Sends your answer |
| `esc` | Back to the answers. Your words stay |
| `ctrl+u` | Clears |

### Between agents

After `tab`: what agents said to each other.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `ctrl+d` `ctrl+u` | Moves faster |
| `↵` | Unfolds an action. On a message, opens the whole conversation |
| `i` | Writes to the one who wrote the message |
| `/` | Shows one mission, one agent, or what did not arrive |
| `o` | The card of who wrote it |
| `tab` | Goes back to what waits for you |
| `esc`, or `q` | Closes the conversation, then the filter, then the window |

In a conversation that `↵` opened there, `←` `→` or `h` `l` show the other agent of the exchange, and `i` writes
to the agent shown.

## To review, on R

The finished work, one line each: what it is about, how long it has been there, and under it the name of its
agent, the size of its change and the [proof of its check](signs.md#the-proof-of-a-work). Beside it, the work in
three parts: what was **asked**, what the agent says it **did**, and what volee checked itself, **to know** before
you read. One line of keys says what you can do; those that do not fit leave from the right.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | The next work, the one before |
| `↵`, or `d` | Reads the change: [the review window](#the-review-window-on-d). The review is ended there, with `d` |
| `a` | The explanation of the change: the review window, opened on it. Nothing is asked of an AI before `↵` there |
| `v` | The whole request, as it was written. `v` or `esc` again for the three parts, `y` copies it |
| `m` | The merge: the first `m` opens the work, the next one asks |
| `f` `r` | Asks for a fix, asks for the AI review |
| `i` | Writes to the agent |
| `o` | Its conversation |
| `x` | Seen: puts it away |
| `z` | Keeps it for later, and goes to the next |
| `u` | Takes that back |
| `ctrl+d` `ctrl+u`, or `page down` `page up` | Scrolls what is long |
| `esc`, or `q` | Back to the tree |

The digits choose nothing on a finished work, and say so. The result of an action of a mission, which has no
change to read, keeps its numbered choices.

`u` takes the last answer back here, and chooses one or two columns in the review window: it is a known limit of
0.34.0 that one letter has two meanings there.

## The review window, on d

The change of a finished work, file by file. `?` there shows these keys.

| Key | What it does |
| --- | --- |
| `tab` `shift+tab` | The next file in reading order, the one before |
| `]` `[` | The next change, the one before. Goes on in the next file |
| `↑` `↓`, or `k` `j` | One line. In the tree of the change, one file |
| `page up` `page down` | One screen |
| `g` `G`, `home`, `end` | The first line, the last |
| `t` | The tree of the change: `↑` `↓` choose a file, `↵` opens it, `t` comes back |
| `←` `→`, or `h` `l` | In the tree of the change: fold a folder, unfold it |
| `T` | Every file by its path, or the reading order |
| `u` | Old and new side by side, or one column |
| `space` | Marks the file read, until it changes. Again takes the mark away |
| `c` | A remark on this line. From the tree of the change, on the file |
| `C` | A remark on the whole change |
| `s` | Sends every remark as one fix request: it shows it and asks first |
| `↵` | Shows a folded file, or loads the rest of a long diff |
| `D` | Your own diff tool, when one is installed. The review is there again when you quit it |
| `v` | The whole request as it was written, then the whole report of the agent, what volee checked, what is left open, the commits and your remarks |
| `d` | Ends the review: nothing to report, nothing to report and merge, or send your remarks. Once approved: merge it, or take the approval back |
| `w` | On a work that came back after your approval: only what changed since, or the whole change again |
| `a` | [The explanation](#the-explanation-on-a) of an AI, in place of the diff. It asks nothing by itself |
| `r` | The AI review, in the same pane as `a`. Nothing leaves before `↵` |
| `?` | The keys of the review. Any key closes them, and does nothing else |
| `esc`, or `q` | Closes |

- **A line longer than its column ends with `…`.** `u` shows one column, twice as wide, and `D` opens your own
  diff tool. The window's help (`?`) does not say it yet: a known limit of 0.34.0.
- **A remark being written:** every key is a letter, `backspace` erases, `↵` keeps the draft, `esc` goes back and
  the draft stays. `↵` on an empty text removes a remark that was there.
- **Before the remarks are sent:** `↑` `↓` or `1` to `3` choose (send them, add a word for the whole change
  first, not yet), `↵` does what is chosen, `page down` shows the rest of the request, `esc` not yet. Only `↵` on
  the first choice sends.
- **The end of a review, on `d`:** `↑` `↓` or `1` to `3` choose, `↵` does what is chosen, `esc` not yet. Files
  that are not read are named there, and hold nothing. Merging from there asks as `m` does on an open work: `y`
  merges, `esc` cancels.
- **The whole request, on `v`:** `j` `k`, `page up` and `page down` scroll, `g` goes back to the top, `y` copies
  the request, any other key closes.

### The explanation, on a

[What the explanation is, and what it sends](../guides/ai-review.md#the-explanation-of-a-change).

Before it is asked: `↑` `↓` or `1` to `3` choose (the explanation and the review in one pass, the explanation
alone, the review alone), each with its cost, `↵` asks, `esc` goes back to the diff. Nothing leaves before `↵`.
While it is written: `esc` goes back to the diff and the writing goes on, `ctrl+x` stops it. Once written:

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | A place to look at first. On the flow, one of its steps |
| `↵` | Opens that line in the diff |
| `←` `→`, `h` `l`, or `tab` `shift+tab` | The text, the parts touched, the flow |
| `page up` `page down` | One screen |
| `y` | Copies the drawings as Mermaid text |
| `a` | Asks again: the three choices and their cost, first |
| `esc`, or `q` | Back to the diff |

In the drawing of the parts, the word of an arrow may be cut, and a part that is not touched but depends on a
touched one is not drawn: known limits of 0.34.0.

## The actions of a mission

In the tree, `+` on a mission shows its actions: what it has to do.

| Key | What it does |
| --- | --- |
| `↑` `↓` | Chooses an action |
| `↵` | Opens the conversation of its agent |
| `o` | Opens the whole result of the action |
| `a` | Asks for one more, or for the first |
| `s` | Starts the action under the cursor |
| `V` | The version it prepares, and its number |
| `y` | Closes the mission, once its version is out |
| `w` | Writes to the agent |
| `esc` | Back |

### The result of an action

After `o`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Scrolls to what comes next |
| `1` to `9` | Chooses an action that is proposed |
| `↵` | Starts the one chosen |
| `e` | Changes its model and its effort: `←` `→` or `h` `l` another value, `tab` the other line, `↵` done |
| `a` | Asks for something else |
| `o` | Opens the conversation of the agent |
| `i` | Opens it, to write |
| `d` `m` `r` `f` `w` | Its changes, the merge, a review, a fix, a message to the agent |
| `c` | Closes the mission |
| `n` `N` | Closes this and goes to who waits |
| `esc`, or `q` | Later |

Adding an action, a number or a name: type, `tab` or `↓` the next line, `↵` sends, `ctrl+u` clears, `esc`
cancels. A version that is ready asks before it is released: `y` releases, `esc` waits.

## What an agent launched, on O

The commands the selected agent started, and what the one chosen writes, live. The window is named
`launched by` and the name of the agent. Its list is at the top, each line with how it stands, such as `✗ 2 min`.
Under it come the command as it was typed, how it ended and when it last wrote, then what it writes.

| Key | What it does |
| --- | --- |
| `tab`, `→` or `l` | The next command |
| `shift+tab`, `←` or `h` | The one before |
| `↑` `↓`, or `k` `j` | Reads back, line by line |
| `page up` `page down`, `u` `d`, or `space` | One page |
| `g`, or `home` | The start |
| `G`, or `end` | The end again |
| `v` `V` | Selects: by characters, by lines |
| `o`, or `↵` | The conversation of the agent |
| `esc`, or `q` | Back |

### While selecting

| Key | What it does |
| --- | --- |
| `h` `j` `k` `l`, `w` `b`, or `←` `↓` `↑` `→` | Move |
| `e`, `0` `$`, `{` `}`, `g` `G`, `ctrl+u` `ctrl+d`, `page up` `page down`, `home`, `end` | Move further |
| `o` | The other end of the selection |
| `v` `V` | Another kind of selection |
| `y` | Copies |
| `esc` | Leaves the selection |

## The Journal and History, on J and H

The Journal is what happened. History is the closed missions, one line each, with their result.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `ctrl+d` `ctrl+u` | Half a page |
| `/` | Finds a line: type, `↑` `↓` choose, `↵` keeps, `ctrl+u` shows all of them, `esc` as it was |
| `↵` | Journal: the whole line. History: the whole result |
| `y` | History: copies the link |
| `c` | History: takes up what the mission left |
| `esc`, or `q` | Back to the tree |

A digit chooses nothing in these lists. On a line that is open: `↑` `↓` scroll, `g` `G` the ends, `ctrl+d`
`ctrl+u` half a page, `y` copies the link (History), and `esc`, `↵` or `q` go back to the list.

The line of History still says `not proven to be in its base` for a worktree that was kept for another reason:
Worktrees says the true reason. It is a known limit.

## Worktrees

A worktree is the copy of a project that an agent works in.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `ctrl+d` `ctrl+u` | Moves faster |
| `←` `→`, or `h` `l` | Folds or unfolds a group |
| `↵` | Opens the line, with everything volee knows. On a group: unfolds |
| `/` | Finds a line, as in the Journal |
| `d` | The changes in it |
| `e`, or `E` | Opens it in your editor |
| `c`, then `y` | Removes it |
| `C`, then `y` | Removes all those that can go |
| `s`, then `y` | Puts away work that nobody took. Its branch stays |
| `z`, then `y` | Removes what its builds made |
| `Z`, then `y` | Removes the builds of all those where no agent is |
| `p` | What [prepares](#prepare) its project |
| `esc`, or `q` | Back to the tree |

On an open line its letters act too. The reason on a row is cut once the weight of the folder is shown: `c` says
it whole. Under 90 columns, `not committed` shifts the reason a worktree stays. Both are known limits of 0.34.0.

## Projects, on P

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Chooses |
| `Z` | [Ignores the project](#ignoring-a-project). Asks: `y` ignores, `esc` cancels |
| `z` | Brings it back |
| `esc`, `q` or `P` | Closes |

## The menu, on space

Words, each with its help: what creates, ranks, closes, ends or changes the interface. A letter goes into a
group or does what the word says, `backspace` goes back one step, `esc` closes. A word is in the menu only when
it can be done now.

| Keys | Word | What it does |
| --- | --- | --- |
| `space a l` | *new lead* | A session you talk to |
| `space a w` | *new mission* | Say what: one agent does it all |
| `space a m` | *coordinated* | Its [coordinator](../guides/roles.md) starts several agents |
| `space a s` | *write to it* | Without opening it, as `w` does |
| `space a r` | *resume…* | Those a restart or a cut ended, as `A` does |
| `space a a` | *link…* | Puts the selected one under a lead, as `L` does |
| `space a u` | *unlink* | Back to: on its own |
| `space a f` | *fresh conversation* | For a heavy lead, or back to its earlier one. Asks |
| `space a t` | *tell its role* | Now, when that waits |
| `space a h` | *send held reports* | Those volee holds for it, now. It wakes the agent |
| `space a p` | *prepare* | What runs in a new worktree first |
| `space a n` | *another name* | For its mission, or for a lead |
| `space a c` | *close mission* | Its coordinator is told. Asks |
| `space a z` | *set aside* | Work nobody took; its branch stays. On a mission that is over: every mission that is over. Asks |
| `space a k` | *end agent* | Asks first, never by typing |
| `space g d` | *changes* | The diff against its base |
| `space g r` | *review* | The AI review |
| `space g f` | *fix* | Asks for a fix |
| `space g m` | *merge* | Asks, then merges what you read |
| `space o` | *open* | Everything volee knows of the agent |
| `space u s` | *setup* | What volee found, and your projects |
| `space u t` | *theme* | Pick a theme, see it as you move |
| `space u n` | *sound* | Which sound, how loud, hear it |
| `space u b` | *birds* | After how long they come |
| `space u d` | *demo* | The interface on invented agents |
| `space ,` | *settings* | Of volee, as `,` does |
| `space S` | *its settings* | Of the selected agent, as `S` does |
| `space k` | *keys* | Every key of this screen, as `?` does |
| `space M` | *Messages* | Who waits for you, and answering |
| `space R` | *To review* | The finished work, one line each |
| `space J` | *Journal* | What happened, the newest first |
| `space W` | *Worktrees* | What each one weighs, and tidying |
| `space H` | *History* | The closed missions, and their result |
| `space v` | *tree or list* | The same agents, as a list |
| `space /` | *filter* | Who the tree shows, as `/` does |
| `space q` | *quit* | The daemon keeps running |

## The settings of volee, on the comma

`,` opens them from every screen, a conversation included.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, `h` `l`, or `space` | Changes it, immediately |
| `y` | Confirms *the lead answers for me*, the only one that asks. Any other key: no |
| `r` | Takes your choice away: back to what `config.lua` says, or to the default. On the language of the AI: back to the guess |
| `↵` | On the language of the AI: type it. Then `↵` keeps it, `backspace` erases, `esc` leaves it as it was, and every letter is text |
| `p` | Plays the sound of the line |
| `e` | Opens `config.lua` at the line that sets it. On your instructions: the file |
| `tab` | Goes to good practice, then to the settings again |
| `esc`, `,` or `q` | Closes |

A line that `config.lua` sets changes here too: [your choice wins](settings.md#what-you-choose-in-volee-wins),
both values are shown, and `r` goes back to the file.

### Good practice

After `tab`. [What each practice does](../guides/good-practice.md).

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, `h` `l`, or `space` | Changes who does it |
| `r` | Takes your choice away |
| `s` | Another scope: everything, a project, a mission |
| `g` | Gives back a practice you silenced |
| `tab` | Goes back to the settings of volee |
| `esc`, `,` or `q` | Closes |

The first line, `what volee does`, is your position: `looks after`, `proposes`, `never`, or `not chosen`. Under
it, one line per practice says what volee does of it (`does it`, `at a launch`, `proposes`, `nothing`, and `always`
for the one that protects the work) and where that comes from, such as `everything` or `chosen here`. `s` changes
the heading too: `FOR EVERYTHING`, then the project or the mission of the selected agent.

- **The question about good practice** opens once by itself, at a calm moment: `↑` `↓` choose, `↵` keeps, `esc`
  not now. After `esc` it does not come back: these settings answer it.
- **An advice**, on `!`: `y` yes, `a` always, `n` not now, `esc` later.
- **The language of the AI** is asked once too, after an update, at a calm moment and never on top of a question
  that waits: type it, `↵` keeps what is written as your choice, `backspace` erases, `esc` keeps the guess. Every
  letter is text there. It does not come back: the line *language of the AI* of the settings changes it.

On a small screen (80 columns, 24 lines), the last sentence of two rows of this page is cut, with a `…` that says
so: widen the window, or run `volee practice`. An advice can come one to two minutes late when nothing moves on
the screen. Both are known limits.

## The settings of an agent, on S

Its model, its effort, its permissions, whether the lead answers for it and, for a lead or a coordinator, its
name. Two columns: `today`, and `to apply`. Nothing changes before `↵`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, `h` `l`, or `space` | Another value |
| `↵` | Keeps the change. On the line of its name: another name. When volee asks again: yes, even so |
| `r` | Puts back what it had. When reading failed: reads again |
| `x` | Cancels the change that is on its way, or lets go one that is gone |
| `esc`, `S` or `q` | Closes |

## The live view

The conversation of an agent, on `↵`. It has two modes, shown at the bottom left. The back key is `ctrl+q`,
unless [`view.back`](settings.md#view) names another.

In NORMAL, the keys are volee's:

| Key | What it does |
| --- | --- |
| `i`, or `a` | Writes to the agent, which is INSERT |
| `↑` `↓`, or `k` `j` | Goes through what it wrote before |
| `ctrl+d` `ctrl+u`, or `page down` `page up` | The same, by half a screen |
| `n`, `N` or `M` | What waits for you elsewhere, in a window over this one |
| `d` | The changes of its work |
| `O` | [What it launched](#what-an-agent-launched-on-o), and what it writes |
| `x` | Says that it does not wait for you, when volee only guessed it |
| `S` | [Its settings](#the-settings-of-an-agent-on-s) |
| `,` | [The settings of volee](#the-settings-of-volee-on-the-comma) |
| `]` `[` | The next agent, the one before |
| `f` | The whole screen, or a window: it is remembered |
| `u` | Takes your last answer back, for 5 seconds |
| `?` | These keys |
| `q`, `esc` or `ctrl+q` | Closes. The agent goes on |

Any other letter goes to nobody, and volee says so. A key that only works in the tree says it too: `esc` goes
back there.

In INSERT, every key goes to the agent, but the back key: `ctrl+q` stops writing, and again closes. While the red
badge shows, `F2` opens what waits for you elsewhere ([`view.requests`](settings.md#view) names another key).

:::caution
In INSERT, `esc` and `ctrl+c` are the agent's: they interrupt it. Use `ctrl+q` to stop writing.
:::

What waits for you, over a conversation, has the keys of [Messages](#messages-on-m).

When the agent has left, or cannot be reached: `↵` or `esc` go back, and `r` tries again. When it left while
you wrote, your text stays to be copied: `esc` closes, and the text goes with it.

## Smaller windows

A window that asks before it acts:

| Window | Yes | No |
| --- | --- | --- |
| Merge, remove, set aside, free room, ignore, end an agent | `y` | `esc` |
| Close a mission | `↵` | `esc` |
| Close every mission that is over | `y` | `esc` |
| Release a version | `y` | `esc` waits |
| A fresh conversation | `y` | Any other key |

`n` answers nothing in them: `y` confirms, `esc` cancels.

### Write to an agent

`w`, or `i` in Messages. A fix request (`f`) has the same keys.

| Key | What it does |
| --- | --- |
| `↵` | Sends |
| `shift+enter`, `alt+enter` or `ctrl+j` | A new line, in a message to an agent |
| `ctrl+u` | Clears the text |
| `ctrl+r` | Takes back your last message to this agent, while volee still holds it or when it did not arrive |
| `esc` | Closes. A message you did not send is kept |

### A new lead or mission

The window of `space a l`, `space a w` and `space a m`.

| Key | What it does |
| --- | --- |
| `tab`, or `↓` | The next field. On a path: completes it first. On a name already taken: uses the one that is offered |
| `shift+tab`, or `↑` | The field before. On a path with suggestions: chooses one |
| `←` `→` | Changes the choice: the project, the model, the effort |
| `space` | Ticks a project, or a box |
| `d` | On the model or the effort: keeps your own, or follows the task |
| `ctrl+o` | Shows the whole command. `esc` goes back to the fields |
| `ctrl+n` | Under `SAME SUBJECT`: opens another mission, or joins after all |
| `↑` `↓`, or `1` to `9` | Under `NOT SURE`: says whether it is the same subject. `↵` goes there first |
| `↵` | Starts the agent. On a typed path of a mission: adds it |
| `esc` | Closes, starts nothing |

### Link

The window of `L`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `k` `j`, or `1` to `9` | Chooses a role |
| `↵` | Links it. A new mission first asks its name: letters, digits, `.` `_` `-` |
| `t` | Tells the session its role now, when that waits |
| `esc` | Changes nothing |

### Resume

The window of `A`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `↵` | Resumes this one |
| `a`, then `y` | Resumes them all, except those you may have ended yourself |
| `x` | Takes it off the list |
| `esc`, or `q` | Closes |

### The filter

The window of `/`: type what to look for, `↑` `↓` choose, `↵` keeps, `esc` leaves it as it was.

### Prepare

`space a p`, or `p` in Worktrees: what runs in a new worktree of a project.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Reads what would run |
| `g` `G` | Its beginning, its end |
| `y` | Agrees, once all of it was on the screen |
| `i` | Adds the scripts that packages run when they are installed, or takes them away |
| `e` | Lets you write the commands yourself: `↵` done, `ctrl+j` a new line, `ctrl+u` clears |
| `1` to `9` | Copies this file, or not |
| `tab` `shift+tab`, then `space` | The same, for the files after the ninth |
| `N` | Never prepares this project |
| `esc`, or `q` | Closes, agrees to nothing |

On an agent whose preparation waits or failed, `↵` opens a window:

| Key | What it does |
| --- | --- |
| `r` | Tries again |
| `s` | Starts the agent without |
| `x` | Gives the agent up |
| `c` | Stops a preparation that runs |
| `y` | Shows what changed, to agree to it |

### Closing a mission

| Key | What it does |
| --- | --- |
| `↑` `↓` | One of the copies it would remove |
| `tab` `shift+tab` | Removes that copy with its files, or keeps it |
| `↵` | Closes the mission |
| `esc` | Changes nothing |

The text is the line kept with the mission.

### Your diff tool

On work going on, `d` lets you choose what shows the changes, where no diff tool is named in `config.lua` and
`lazygit` is installed.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `k` `j`, or `tab` | volee's own view, or `lazygit` |
| `↵` | Opens it |
| `esc`, `q` or `d` | Closes |

The keys are then those of the tool: `q` leaves it, `esc` does not. If it does not answer, `ctrl+q` twice ends it
without saving.

### Themes

`space u t`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another theme, shown at once |
| `g` `G` | The first, the last |
| `b` | Its background, or your terminal's |
| `↵` | Keeps it |
| `esc`, or `q` | Goes back to the one before |

### Sound

`space u n`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, or `h` `l` | The volume, or another sound |
| `space` | On or off |
| `p`, or `t` | Plays it |
| `↵` | Keeps it |
| `esc`, or `q` | Changes nothing |

### When the birds come

`space u b`: `↑` `↓` choose, `b` shows them now, `↵` keeps, `esc` goes back.

## Birds

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→`, or `k` `j` `h` `l` | Another bird |
| `↵` | Opens its agent |
| `i` | Opens it, to write |
| `p`, or `shift+enter` | Goes to it in your multiplexer |
| `m` | The whole message of its bubble |
| `n`, or `N` | What waits for you, an opinion too |
| `u` | Takes your last answer back, for 5 seconds |
| `r` | [The replay](../guides/birds.md#see-what-you-missed) of what happened, *FILM* on the screen |
| `+` `-` | A longer time in the replay, or a shorter one |
| `f` | Other feathers |
| `x` | Another way to draw them |
| `,` | The settings of volee |
| `S` | The settings of the selected agent |
| `?` | These keys |
| `b`, `esc` or `q` | Goes back |

In the replay, `space` pauses, `←` `→` or `h` `l` go to the moment before or after, `0` starts again, `↵` opens
the agent or the message of the moment, and `esc` or `q` leave it.

When the birds came by themselves, any key brings volee back.

## The guided start

It opens at the first run, and `space u s` opens it again.

| Key | What it does |
| --- | --- |
| `↵` | Goes on, or agrees to what the screen shows: the last line says what |
| `y` | Agrees, where the screen asks |
| `space` | Ticks a line, or leaves it |
| `↑` `↓`, or `k` `j` | Moves |
| `←` | The screen before |
| `c` | Looks at your machine again |
| `D` | Tries volee on invented agents |
| `esc` | Skips, or closes. You come back with `space u s` |
| `q` | Quits |

Only on one step:

| Step | Key | What it does |
| --- | --- | --- |
| The language of the AI | any letter | Types it: no letter is a shortcut there |
| The language of the AI | `↵` | Keeps what is written as your choice |
| The language of the AI | `backspace` | Erases |
| The language of the AI | `esc` | Passes this step: the guess stays a guess |
| The language of the AI | `ctrl+c` | Quits volee: `q` is a letter there |
| What it found | `←` | Back to the language of the AI, when it was asked |
| The colors of volee | `↑` `↓` | Looks at a theme |
| The colors of volee | `b` | The background of the theme, or your terminal's |
| The colors of volee, good practice | `↵` | Keeps |
| Your choices | `o` | Shows the files volee would write |
| Your choices | `↵` | Writes what is ticked. Asks: `y` yes, any other key no |
| Choose your AI | `↵` | Opens its session, or starts it again |
| Choose your AI | `t` | Opens Claude Code there, when it asks whether you trust the folder |
| Choose your AI | `m` | Lets you choose your projects yourself, without an AI |
| Your AI is working | `↵` | Back into the session, or shows the result now |
| Your AI is working | `n` | Shows the result now |
| Your projects | `Z` | Ignores a project |
| Your projects | `↵` | Validates |
| Your sessions | `←` `→` | Its role |
| Your sessions | `tab` | What it works for |
| Your sessions | `e` `m` | For a lead: its name, its model |
| Your sessions | `↵` | Applies all |
| You're set | `↵` | Goes to volee |

Later, on the same screen:

| Key | What it does |
| --- | --- |
| `space` | Adds the folder you are in |
| `x` | Forgets a project |
| `s` | Looks for more, with an AI |
| `g` | Connects your agent, when it is not |

## Mouse

| Key | What it does |
| --- | --- |
| Click | Selects. Again on the same line, opens |
| Wheel | Moves, or goes through what an agent wrote |
| Drag | Selects a text, and copies it |
| Double click | Copies the word. A path or a web address is one word |
| Triple click | Copies the whole line |
| `ctrl`+click, or `alt`+click | Opens the web address under the pointer |

To select as your terminal does, hold `shift` in most of them, or `option` in iTerm2. The setting
[`mouse`](settings.md#at-the-top) gives the mouse back to your terminal, or changes how volee copies.
