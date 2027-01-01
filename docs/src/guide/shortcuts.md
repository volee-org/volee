# Every shortcut

Every key of the terminal interface, by the place where it works. In volee itself, `?`
shows the keys of the screen you are on, and the last line of a window names those that
do something now. A key that cannot act says why in one line, and does nothing.

How keys are written here: `↵` is enter, `⇧` is shift, `space` the space bar. Letters
are what you type: `s` and `S` are two keys. `ctrl+d` is control and `d` together.

- [If you come from 0.32.0](#if-you-come-from-0320)
- [Everywhere](#everywhere)
- [The tree and the list](#the-tree-and-the-list)
- [The tabs of leads](#the-tabs-of-leads)
- [The selected agent](#the-selected-agent)
- [An open work](#an-open-work)
- [Messages, on M](#messages-on-m)
- [To review, on R](#to-review-on-r)
- [The review window, on d](#the-review-window-on-d)
- [The actions of a mission](#the-actions-of-a-mission)
- [What an agent launched, on O](#what-an-agent-launched-on-o)
- [The Journal and History, on J and H](#the-journal-and-history-on-j-and-h)
- [Worktrees, on W](#worktrees-on-w)
- [Projects, on P](#projects-on-p)
- [The menu, on space](#the-menu-on-space)
- [The settings of volee, on the comma](#the-settings-of-volee-on-the-comma)
- [The settings of an agent, on S](#the-settings-of-an-agent-on-s)
- [The live view](#the-live-view)
- [Smaller windows](#smaller-windows)
- [The birds, on b](#the-birds-on-b)
- [The guided start](#the-guided-start)

## If you come from 0.32.0

| Key | In 0.32.0 | Now |
| --- | --- | --- |
| `S` | The settings of an agent were behind `,` | The settings of the selected agent, in a window of their own. `,` keeps the settings of volee |
| `]` `[` | | The tab of the next lead, of the one before |
| `1` to `9` | | In the tree, the tab of that number |
| `R` | What an agent launched; on an open work, the risk | To review, the finished work, from every screen |
| `K` | | On an open work, the risk by hand |
| `O` | | What an agent launched |
| `n` `N` | Who waits, then the finished work | Who waits, then who would like an opinion. Finished work is in To review |
| `o` | On a finished agent, its work over Messages | Its work, over To review |
| `d` | On finished work, your diff tool | On finished work, the review window |
| `D` | | In the review window, your own diff tool |
| `space` | | In the review window, marks a file read |
| `c` `C` | | In the review window, a remark on the line or the file, on the whole change |
| `s` | | In the review window, sends the remarks as one fix request, and asks first |

## Everywhere

On the tree, on the list and in the five windows that open over them.

| Key | What it does |
| --- | --- |
| `M` | Messages: who waits for you, and answering. The same key closes it |
| `R` | To review: the finished work, one line each |
| `J` | Journal: what happened, the newest first |
| `W` | Worktrees: what each one weighs, and tidying |
| `H` | History: the closed missions, and their result |
| `n` `N` | Who waits for you: the next, the one before |
| `u` | Take the last answer back, for 5 seconds |
| `esc` | Close the window |
| `q` | Close the window; on the tree, quit (the daemon keeps running) |
| `ctrl+c` | Quit |

## The tree and the list

These also work in a window over the tree, where that window does not use the key
itself.

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→`, `h` `j` `k` `l` | Move, along the links |
| `g` `G` | First, last |
| `v` | Tree or list |
| `tab` `⇧tab` | The rail, then the tree. Under 100 columns, opens the rail as a panel; `tab` or `↵` closes it |
| `←` `→` | In the list and in the rail: fold, unfold |
| `↵` | On a heading of the list or a part of the rail: fold, unfold |
| `s` | In the list: sort another way |
| `+` `-` | In the tree: closer, whole. `=` and `_` do the same |
| `.` | Show ended sessions, or hide them |
| `/` | Filter who the tree shows. See [the filter](#smaller-windows) |
| `esc` | Remove the filter; else leave the zoom; else come back from the rail |
| `space` | [The menu](#the-menu-on-space) |
| `?` | Every key. `↑` `↓` scroll, any other key closes |
| `,` | [The settings of volee](#the-settings-of-volee-on-the-comma) |
| `b` | [The birds](#the-birds-on-b) |
| `!` | The advice of the row under the top line, with its answers |
| `U` | Lets go the next action of a mission that waits for the machine |
| `P` | [Projects](#projects-on-p): those volee lists and ignores |
| `A` | Resume the agents that were cut. See [resume](#smaller-windows) |

A digit does nothing on the tree without tabs, and says which keys open the windows.

## The tabs of leads

In the tree, when several leads have a tab.

| Key | What it does |
| --- | --- |
| `]` `[` | The tab of the next lead, of the one before |
| `1` to `9` | The tab of that number |

## The selected agent

On the tree, on the list and on an open work. Over the Journal and History these letters
do nothing and say so: `esc` goes back to the agents. `O` alone opens there what the
agent selected behind the list launched.

| Key | What it does |
| --- | --- |
| `↵` | Read the agent here: [the live view](#the-live-view) |
| `i` | Write to it here |
| `p`, `⇧↵` | Go to it in your multiplexer |
| `o` | Open: its request, its work or its card |
| `w` | Write to it, without opening it |
| `x` | It does not wait for me: sets a guess aside |
| `L` | Link it to a lead or a mission |
| `S` | [Its settings](#the-settings-of-an-agent-on-s): model, effort, permissions |
| `O` | [What it launched](#what-an-agent-launched-on-o), and what the one chosen writes |
| `d` | Its changes. Finished work: [the review window](#the-review-window-on-d). Work going on: your diff tool, with what is not committed |
| `r` | Finished work: ask for the AI review |
| `f` | Finished work: ask for a fix |
| `m` | Finished work: merge. The first `m` opens the work, the next one asks, `y` merges |
| `K` | Finished work: set the risk by hand |
| `e` `E` | Editor: the file, the worktree |
| `Z` | Ignore its project. Asks: `y` ignores, `esc` cancels |

`y`, `a` and `t` answer nothing from here: `M` opens the request, to read it first.

## An open work

What `o` opens on finished work.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Choose a file, then scroll |
| `d` | [The review window](#the-review-window-on-d) |
| `r` | Ask for the AI review |
| `f` | Write a fix request |
| `m` | Merge: asks, `y` merges, `esc` cancels |
| `K` | Set the risk by hand: one level up, then back to the rules |
| `e` `E` | Editor: the file under the cursor, the worktree |
| `↵` | View the agent |
| `i` | Write to it here |
| `w` | Write to it, without opening it |
| `esc`, `q` | Close |

## Messages, on M

A permission, a question or an opinion, read whole and answered.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `1` to `9` | Choose an answer |
| `space` | Tick one, where several can be given |
| `↵` | Send what is chosen. The last line says what it does now |
| `i` | Answer in your own words. On a permission they deny it, and say why |
| `y` `a` `t` | On a permission, choose: allow this time, allow and do not ask again, answer it in its own terminal. `↵` sends |
| `h` `l`, `←` `→` | The question before, the next one, when several are asked together |
| `u` | Undo: take the last answer back, for 5 seconds |
| `ctrl+d` `ctrl+u`, page down and up | Scroll what is long |
| `c` | The context: what the agent said last |
| `e` | See what it shows, when an opinion comes with something to look at |
| `x` | An opinion: set it aside. An agent that waits only in its words: it does not wait for me |
| `o` | Its conversation |
| `n` `N` | The next request, the one before. This one comes back |
| `tab` | The other part: what agents said to each other |
| `esc`, `q` | Back to the tree |

In your own words (after `i`):

| Key | What it does |
| --- | --- |
| `↵` | Send your answer |
| `esc` | Back to the answers; your words stay |
| `ctrl+u` | Clear |

Between agents (after `tab`):

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Choose |
| `g` `G` | First, last |
| `↵` | The conversation; on a step, unfold or fold |
| `i` | Write to the one who wrote |
| `/` | Filter: `↑` `↓` choose, `↵` shows only this one, `esc` back |
| `esc`, `q` | Show all again; with no filter, back to the tree |
| `o` | Select the card of the one who wrote |
| `tab` | For you |

A conversation (after `↵` there):

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Scroll |
| `ctrl+d` `ctrl+u` | Faster |
| `g` `G` | The start, the end |
| `i` | Write to the agent |
| `h` `l`, `←` `→` | The other agent of the exchange instead |
| `tab` | Close it and go to the other part |
| `esc`, `↵`, `q` | Back to the story |

## To review, on R

The finished work, one line each: what it is about, how long it has been there, and under
it the name of its agent, the size of its change and the proof of its check. Beside it, the
work in three parts: what was **asked**, what the agent says it **did**, and what volee
checked itself, **to know** before you read. One line of keys says what you can do; the
ones that do not fit leave from the right.

A letter means one thing here and in [the review window](#the-review-window-on-d), which
each opens from the other. One exception: `u` undoes here, and there it turns the diff
between one column and two.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | The next work, the one before |
| `↵`, `d` | Read the change: [the review window](#the-review-window-on-d). The review is ended there, with `d` |
| `a` | The explanation of the change: the review window, opened on it. Nothing is asked of an AI before `↵` there |
| `v` | The whole request, as it was written; `v` or `esc` again for the three parts. `y` copies it |
| `m` | Merge: the first `m` opens the work, the next one asks |
| `f` `r` | Ask for a fix, ask for the AI review |
| `i` | Write to the agent |
| `o` | Its conversation |
| `x` | Seen: put it away |
| `z` | Keep it for later, and go to the next |
| `u` | Undo |
| `ctrl+d` `ctrl+u`, page down and up | Scroll what is long |
| `esc`, `q` | Back to the tree |

Until 0.33.0 five numbered choices did this, a digit then `↵`. The digits choose nothing
on a finished work now, and say so. `c` showed the last messages of the agent: the three
parts, `v` and `o` say more, and `c` is a remark wherever a change is read. The result of
an action of a mission, which has no change to read, keeps its numbered choices.

## The review window, on d

The change of a finished work, file by file. `?` there shows these keys.

| Key | What it does |
| --- | --- |
| `tab` `⇧tab` | The next file that is read, the one before |
| `]` `[` | The next change, the one before; goes on in the next file |
| `↑` `↓`, `j` `k` | One line; in the tree, one file |
| page up, page down | One screen |
| `g` `G`, home, end | The first line, the last |
| `t` | The tree: `↑` `↓` choose a file, `↵` opens it, `t` comes back |
| `←` `→`, `h` `l` | In the tree: fold a folder, unfold it |
| `T` | Every file by its path, or the reading order |
| `u` | Old and new side by side, or one column. A line longer than its column ends with `…`; one column shows twice as much of it, and a line longer than the screen cannot be read whole in volee: `D` opens your own diff tool |
| `space` | Mark the file read, until it changes; again takes the mark away |
| `c` | A remark on this line; from the tree, on the file |
| `C` | A remark on the whole change |
| `s` | Send every remark as one fix request: it shows it and asks first |
| `↵` | Show a folded file; load the rest of a long diff |
| `D` | Your own diff tool, when one is installed. The review is there again when you quit it |
| `v` | The whole request, as it was written, then the whole report of the agent, what volee checked, what is left open, the commits and your remarks: `j` `k`, page up and down scroll, `g` goes back to the top, `y` copies the request, any other key closes |
| `d` | End the review: nothing to report, nothing to report and merge, or send your remarks. Once approved: merge it, or take the approval back |
| `w` | On a work that came back after your approval: only what changed since, or the whole change again |
| `a` | The explanation of the AI, in place of the diff. It asks nothing by itself: the three things to ask come first, each with its cost |
| `r` | The AI review: the same pane as `a`, opened on the three things to ask with the review alone chosen. Nothing leaves before `↵` |
| `?` | The keys of the review; any key closes them, and does nothing else |
| `esc`, `q` | Close |

A remark being written: every key is a letter, `⌫` erases, `↵` keeps the draft, `esc`
goes back and the draft stays. `↵` on an empty text removes a remark that was there.

Before the remarks are sent: `↑` `↓` or `1` to `3` choose (send them, add a word for the
whole change first, not yet), `↵` does what is chosen, page down shows the rest of the
request, `esc` not yet. Only `↵` on the first choice sends.

The end of a review, on `d`: `↑` `↓` or `1` to `3` choose, `↵` does what is chosen, `esc`
not yet, and any other key does nothing. Files that are not read are named there, and
hold nothing. Merging from there asks the same confirmation as `m` on an open work:
`y` merges, `esc` cancels.

The explanation, on `a`. Before it is asked: `↑` `↓` or `1` to `3` choose (the
explanation and the review in one pass, the explanation alone, the review alone), `↵`
asks, `esc` goes back to the diff; nothing leaves before `↵`. While it is written: `esc`
goes back to the diff and the writing goes on, `ctrl+x` stops it. Once written:

| Key | What it does |
| --- | --- |
| `j` `k`, `↑` `↓` | A place to look at first; on the flow, one of its steps |
| `↵` | Open that line in the diff |
| `h` `l`, `←` `→`, `tab` `⇧tab` | The text, the parts touched, the flow |
| page up, page down | One screen |
| `y` | Copy the drawings as Mermaid text |
| `a` | Ask again: the three choices and their cost, first |
| `esc`, `q` | Back to the diff |

Where no diff tool is named in `config.lua` and lazygit is installed, a small window
asks which one: `↑` `↓` choose between volee and lazygit, `↵` opens, `esc` closes.

## The actions of a mission

In the tree, `+` on a mission shows its actions.

| Key | What it does |
| --- | --- |
| `↑` `↓` | One action |
| `↵` | View the agent |
| `o` | The whole result of the action |
| `a` | Add an action, or ask for the first |
| `s` | Start the action under the cursor |
| `V` | Prepare a version, or change its number |
| `y` | Once the version is out: close the mission |
| `w` | Write to the agent |
| `esc` | Back |

The result of an action (after `o`):

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Scroll to what comes next |
| `1` to `9` | Choose a proposed action |
| `↵` | Start the one chosen |
| `e` | Its model and effort: `←` `→` change, `tab` the other one, `↵` done |
| `a` | Add an action |
| `o` | The conversation of the agent |
| `i` | Write to it here |
| `d` `m` `r` `f` `w` | Its changes, merge, review, fix, write to it |
| `c` | Close the mission |
| `n` `N` | Close this and go to who waits |
| `esc`, `q` | Later |

Adding an action, a number or a name: type, `tab` or `↓` the next line, `↵` send,
`ctrl+u` clear, `esc` cancel. A version that is ready asks before it is released: `y`
releases, `esc` waits.

## What an agent launched, on O

The commands the selected agent started, and what the one chosen writes.

| Key | What it does |
| --- | --- |
| `tab`, `→`, `l` | The next one |
| `⇧tab`, `←`, `h` | The one before |
| `↑` `↓`, `j` `k` | Read back, line by line |
| page up and down, `u` `d`, `space` | One page |
| `g`, home | The start |
| `G`, end | The end again |
| `v` `V` | Select: by characters, by lines |
| `o`, `↵` | The conversation of the agent |
| `esc`, `q` | Back |

While selecting:

| Key | What it does |
| --- | --- |
| `h` `j` `k` `l`, `w` `b`, the arrows | Move |
| `e`, `0` `$`, `{` `}`, `g` `G`, page up and down, home, end | Move further |
| `o` | The other end of the selection |
| `v` `V` | Another kind of selection |
| `y` | Copy |
| `esc` | Leave the selection |

## The Journal and History, on J and H

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Choose |
| `g` `G` | The ends |
| `ctrl+d` `ctrl+u` | Half a page |
| `/` | Filter: type, `↑` `↓` choose, `↵` keeps, `ctrl+u` all of them, `esc` as it was |
| `↵` | Journal: all of the line. History: the whole result |
| `y` | History: copy the link |
| `c` | History: take up what the mission left |
| `esc`, `q` | Back to the tree |

A digit chooses nothing in these lists. A line that is open: `↑` `↓` scroll, `g` `G` the ends, `ctrl+d` `ctrl+u` half a page,
`y` copies the link (History), `esc`, `↵` or `q` back to the list. In Worktrees its
letters act from there too.

## Worktrees, on W

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Choose |
| `g` `G` | The ends |
| `←` `→`, `h` `l` | Fold, unfold |
| `/` | Filter, as in the Journal |
| `↵` | All of the line; on a group, unfold |
| `d` | The diff of this worktree |
| `e` `E` | The worktree in your editor |
| `c` | Remove it. Asks: `y` removes, `esc` cancels |
| `C` | Remove all that can go. Asks |
| `s` | Set aside work nobody took. Asks |
| `z` | Free room: remove its builds. Asks |
| `Z` | Free room in all of them. Asks |
| `p` | Prepare: what runs in a new worktree of its project |
| `esc`, `q` | Back to the tree |

## Projects, on P

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | Choose |
| `Z` | Ignore the project. Asks: `y` ignores, `esc` cancels |
| `z` | Take it back |
| `esc`, `q`, `P` | Close |

## The menu, on space

Words, each with its help: what creates, ranks, closes, ends or changes the interface.
A letter goes into a group or does what the word says; `⌫` goes back one step, `esc`
closes. A word is in the menu only when it can be done now.

| Keys | Word | What it does |
| --- | --- | --- |
| `space a l` | new lead | A session you talk to |
| `space a w` | new mission | Say what: one agent does it all |
| `space a m` | coordinated | Its coordinator starts several agents |
| `space a s` | write to it | Without opening it, and followed (also `w`) |
| `space a r` | resume… | Those a restart or a cut ended (also `A`) |
| `space a a` | link… | Put the selected one under a lead (also `L`) |
| `space a u` | unlink | Back to: on its own |
| `space a f` | fresh conversation | For a heavy lead, or back to its earlier one (asks) |
| `space a t` | tell its role | Now, on its socket (your turn) |
| `space a h` | send held reports | Those volee holds for it, now (wakes it) |
| `space a p` | prepare | What runs in a new worktree first |
| `space a n` | another name | For its mission, or for a lead |
| `space a c` | close mission | Its coordinator is told (asks) |
| `space a z` | set aside | Work nobody took; its branch stays (asks). On a mission that is over: close finished, every mission that is over (asks) |
| `space a k` | end agent | Asks first, never by typing |
| `space g d` | changes | The diff against its base |
| `space g r` | review | The AI pre-review |
| `space g f` | fix | Ask for a fix |
| `space g m` | merge | Asks, then merges the tip read |
| `space o` | open | Everything volee knows of it |
| `space u s` | setup | What volee found, repositories |
| `space u t` | theme | Pick a theme, see it as you move |
| `space u n` | sound | Which sound, how loud, hear it |
| `space u b` | birds | After how long they come (`b`: now) |
| `space u d` | demo | The interface on invented agents |
| `space ,` | settings | Of volee: who decides, sound (also `,`) |
| `space S` | its settings | Of the selected agent (also `S`) |
| `space k` | keys | Every key of this screen (also `?`) |
| `space M` | Messages | Who waits for you, and answering |
| `space R` | To review | The finished work, one line each |
| `space J` | Journal | What happened, the newest first |
| `space W` | Worktrees | What each one weighs, and tidying |
| `space H` | History | The closed missions, and their result |
| `space v` | tree or list | The same agents, as a list |
| `space /` | filter | Who the tree shows (also `/`) |
| `space q` | quit | The daemon keeps running |

## The settings of volee, on the comma

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | One line |
| `←` `→`, `h` `l`, `space` | Change the value |
| `r` | Back to what `config.lua` says, or to the default; on the language of the AI, back to the guess |
| `↵` | On the language of the AI: type it. Then `↵` keeps it, `⌫` erases, `esc` leaves it as it was, and every letter is text |
| `p` | On a sound: hear it |
| `e` | Open it: `config.lua` at that line; on your instructions, the file |
| `tab` | Next: good practice, then the settings again |
| `esc`, `,`, `q` | Close |

Letting the lead answer for you asks first: `y` yes, I let it; any other key, no.

Good practice (after `tab`):

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | One line |
| `←` `→`, `h` `l`, `space` | Change who does it |
| `r` | Take your choice away |
| `s` | Another scope: everything, a project, a mission |
| `g` | Give back a practice you silenced |
| `tab` | Next: the settings of volee |
| `esc`, `,`, `q` | Close |

The question about good practice opens once by itself, at a calm moment: `↑` `↓` choose,
`↵` keep, `esc` not now. After `esc` it does not come back: these settings answer it.
The advice, on `!`: `y` yes, `a` always, `n` not now, `esc` later.

The language of the AI is asked once too, after an update, at a calm moment and never on
top of a question that waits: type it, `↵` keeps what is written as your choice, `⌫`
erases, `esc` keeps the guess. Every letter is text there. It does not come back: the line
"language of the AI" above changes it.

## The settings of an agent, on S

Its model, its effort, its permissions and its name.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k` | One line |
| `←` `→`, `h` `l`, `space` | Choose a value |
| `↵` | Apply. On the line of its name: another name |
| `r` | Put back what it had. When reading failed: read again |
| `x` | Cancel the change that is on its way, or let go one that is gone |
| `↵` | When volee asks again: yes, even so |
| `esc`, `S`, `q` | Close |

## The live view

The agent read here, on `↵`. It has two modes, shown at the bottom left. The back key
is `ctrl+q` unless `view.back` in `config.lua` names another.

NORMAL, the keys are volee's:

| Key | What it does |
| --- | --- |
| `i`, `a` | Write to the agent: INSERT |
| `↑` `↓`, `j` `k` | Scroll back in what it wrote, line by line |
| `ctrl+u` `ctrl+d`, page up and down | The same, half a screen |
| `n` `N`, `M`, `F2` | What waits for you elsewhere, in a window over this one |
| `d` | The diff of its work |
| `O` | [What it launched](#what-an-agent-launched-on-o), and what it writes |
| `x` | It does not wait for you: sets a guess aside |
| `S` | [Its settings](#the-settings-of-an-agent-on-s) |
| `,` | [The settings of volee](#the-settings-of-volee-on-the-comma) |
| `]` `[` | The next agent, the one before |
| `f` | The whole screen, or a window: it is remembered |
| `u` | Take the last answer back, for 5 seconds |
| `?` | These keys |
| `esc`, `q`, the back key | Close: the agent goes on |

Any other letter goes to nobody, and volee says so: a text typed in one go acts on
nothing.

INSERT, every key goes to the agent, but these:

| Key | What it does |
| --- | --- |
| The back key (`ctrl+q`) | Stop writing: NORMAL. Again: close |
| `F2`, or the key of `view.requests` | What waits for you elsewhere, only while the red badge shows. `F3` when the back key is `F2` |
| `esc` | The agent's: it interrupts its turn |
| `ctrl+c` | The agent's too, as in its own terminal |

In both: the wheel moves in what it wrote before; dragging copies a text; `ctrl` and a
click open an address.

What waits for you, over a conversation: the keys of [Messages](#messages-on-m), with
`n` `N` the next request and the one before, `esc`, `q`, `M` or `F2` back to the agent.

An agent that is gone, or that cannot be reached: `↵` or `esc` back, `r` try again. When
it left while you wrote, your text stays to be copied: `esc` closes, and the text goes
with it.

## Smaller windows

Write to an agent (`w`, or `i` in Messages):

| Key | What it does |
| --- | --- |
| `↵` | Send |
| `ctrl+j`, `⇧↵`, `alt+↵` | New line |
| `ctrl+u` | Clear |
| `ctrl+r` | The last one back, while volee still holds it or when it did not arrive |
| `esc` | Keep it for later, and close |

A fix request (`f`): `↵` send, `ctrl+u` clear, `esc` back.

A new lead or mission (`space a l`, `space a w`, `space a m`):

| Key | What it does |
| --- | --- |
| `tab`, `↓` | The next field. On a path: complete it first |
| `⇧tab`, `↑` | The field before. On a path with suggestions: choose one |
| `←` `→` | Change the value |
| `space` | Tick: a repository, a box |
| `d` | On the model or the effort: keep your own, or follow the task |
| `ctrl+o` | The whole command; `esc` back to the fields |
| `↵` | Launch. On a typed path of a mission: add it |
| `esc` | Cancel |

Link (`L`):

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k`, `1` to `9` | Choose |
| `↵` | Link. A mission that has no name yet asks for one: letters, digits, `.` `_` `-` |
| `t` | Tell it now, when the agent waits |
| `esc` | Cancel |

Resume (`A`):

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k`, `g` `G` | Choose |
| `↵` | Resume it |
| `a` | Resume all that were cut. Asks: `y` resumes them |
| `x` | Leave it ended |
| `esc`, `q` | Close |

The filter (`/`):

| Key | What it does |
| --- | --- |
| Letters | What to look for |
| `↑` `↓` | Choose |
| `↵` | Keep |
| `esc` | As it was |

Prepare (`space a p`, or `p` in Worktrees), what runs in a new worktree:

| Key | What it does |
| --- | --- |
| `↑` `↓`, `j` `k`, `g` `G` | Read |
| `y` | Agree, once all is read |
| `N` | Never |
| `e` | Edit the commands: `↵` done, `ctrl+j` new line, `ctrl+u` clear |
| `i` | Without the scripts, or with them |
| `1` to `9` | Copy that file or not |
| `tab` `⇧tab`, `space` | The next file, the one before; copy it or not |
| `esc`, `q` | Later |

While it runs or after it failed: `↵` read what changed, `c` stop it, `r` try again,
`s` start it without, `x` give it up, `esc` close.

Theme (`space u t`): `↑` `↓` look, `g` `G` the ends, `b` background, `↵` keep, `esc` back.

Sound (`space u n`): `↑` `↓` line, `←` `→` change, `space` on or off, `p` hear it, `↵`
keep, `esc` back.

When the birds come (`space u b`): `↑` `↓` choose, `b` show them now, `↵` keep, `esc`
back.

A window that asks before it acts:

| Window | Yes | No |
| --- | --- | --- |
| Merge, remove, set aside, free room, ignore, end an agent | `y` | `esc` |
| Close a mission | `↵` | `esc` |
| Close every mission that is over | `y` | `esc` |
| Release a version | `y` | `esc` waits |
| A fresh conversation | `y` | Any other key |

`n` answers nothing in them: `y` confirms, `esc` cancels.

A tool of yours over volee (lazygit, your diff tool): every key goes to the tool. The
back key (`ctrl+q`) twice ends it without saving.

## The birds, on b

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→`, `h` `j` `k` `l` | Choose a bird |
| `↵` | Open the agent here |
| `p`, `⇧↵` | Go to it in your multiplexer |
| `i` | Write to it here |
| `m` | The whole message of the bubble |
| `n` `N`, `F2` | What waits for you, an opinion too |
| `u` | Take the last answer back, for 5 seconds |
| `f` | Feathers: swallow, pompon, nightingale |
| `x` | Pixels: auto, octants, half blocks, words |
| `r` | The film: what happened since you were last here |
| `,` | The settings of volee |
| `S` | The settings of the agent selected |
| `?` | These keys |
| `b`, `q`, `esc` | Back to what was there |

The film:

| Key | What it does |
| --- | --- |
| `space` | Pause, go on; at the end, again |
| `0` | From the start |
| `←` `→`, `h` `l` | The moment before, the next one |
| `↵` | Open the message or the agent of the moment |
| `+` `-` | A longer time, a shorter one |
| `esc`, `q` | Leave the film |

When the birds came by themselves, any key brings volee back.

## The guided start

It opens at the first run; `space u s` opens it again.

| Key | What it does |
| --- | --- |
| `↵` | Next: what the last line says |
| `←` | Back one step |
| `↑` `↓`, `j` `k` | Choose a line |
| `space` | Take a line, or leave it |
| `c` | Check again |
| `D` | The demo: the interface on invented agents |
| `esc` | Skip, or close |
| `q` | Quit volee |

Only on one step, named by its title:

| Step | Key | What it does |
| --- | --- | --- |
| The language of the AI | any letter | Type it: no letter is a shortcut there |
| The language of the AI | `↵` | Keep what is written as your choice |
| The language of the AI | `⌫` | Erase |
| The language of the AI | `esc` | Pass this step: the guess stays a guess |
| The language of the AI | `ctrl+c` | Quit volee: `q` is a letter there |
| What it found | `←` | Back to the language of the AI, when it was asked |
| The colors of volee | `↑` `↓` | Look at a theme |
| The colors of volee | `b` | Background |
| The colors of volee, good practice | `↵` | Keep |
| Your choices | `o` | The files volee would write |
| Your choices | `↵` | Write what is ticked. Asks: `y` yes, any other key no |
| Choose your AI | `↵` | Open its session, or start it again |
| Choose your AI | `t` | Open Claude Code there, when it refused |
| Choose your AI | `m` | By hand |
| Your AI is working | `↵` | Back into the session, or show the result now |
| Your AI is working | `n` | Show the result now |
| Your projects | `Z` | Ignore a project |
| Your projects | `↵` | Validate |
| Your sessions | `←` `→` | The role |
| Your sessions | `tab` | The mission |
| Your sessions | `e` `m` | For a lead: its name, its model |
| Your sessions | `↵` | Apply all |
| You're set | `↵` | Go to volee |
| Opened again, once set up | `s` | Choose an AI |
| Opened again, once set up | `g` | Connect the AIs. Asks: `y` yes |
| Opened again, once set up | `space` | List a seen project |
| Opened again, once set up | `x` | Forget a project |
