---
title: Keys
description: Every key of volee, screen by screen.
---

You need four keys to start. The others are here when you look for them, and `?` shows those of the
screen you are on.

**To merge:** select an agent that has finished, and press `m`: its work opens, for you to read. `m` again shows
what would be merged, and `y` merges it.

| Key | What it does |
| --- | --- |
| `↵` | Opens an agent, to read it. There, `i` writes to it |
| `M` | Opens Messages, where you answer the agents that wait for you |
| `L` | Puts a session you started yourself under a lead or in a mission |
| `space` | Opens the menu: everything that creates, closes or ends |

A capital letter is typed with `shift`: `M` is `shift` and `m`. `l` and `L` do different things.
`space a w` means one key after the other.

Something that has just appeared takes no key for a moment, so that a key meant for something else
does not answer it.

## The tree and the list

<!-- re-read with the next release: `0` does nothing on the tree any more: the overview stays until `+`, from one
start to the next. `s` changes the order of the list: most urgent first, latest first, by name. `+` goes closer and
`-` back: from the overview to the cards, then into a lead, a mission or a worker. In the list, `←` and `→` fold and
unfold a row. `x` also works from the open conversation. -->

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→`, or `k` `j` `h` `l` | Move |
| `g` `G` | The first, the last |
| `n` `N` | The next, or the one before, of what waits for you |
| `↵` | Opens the conversation of the agent, to read it |
| `i` | Opens it, to write |
| `p`, or `shift+enter` | Goes to the agent [in your multiplexer](multiplexers.md) |
| `o` | Opens what matters now: its request, its finished work, or its card |
| `w` | Writes to the agent, without opening it |
| `M` `J` `W` | Opens or closes Messages, the Journal, Worktrees |
| `b` | Opens [the birds](#birds) |
| `v` | The tree as a list, and back |
| `+` `-` | Closer, or farther |
| `0` | Lets volee choose how close |
| `/` | Shows only some agents |
| `.` | Shows or hides those that ended |
| `tab` `shift+tab` | The list on the left, and back |
| `L` | [Links](../guides/work-with-a-lead.md#put-your-own-sessions-under-it) the session to a lead or a mission |
| `A` | Shows the agents that were cut, to resume them |
| `x` | Says that it does not wait for you, when volee only guessed it |
| `Z` | [Ignores a whole project](#ignoring-a-project). `P` shows those you ignore |
| `P` | Lists your projects: there, `Z` ignores one and `z` brings it back |
| `u` | Takes back your last answer, for 5 seconds |
| `d` `r` `f` `m` | [Finished work](#finished-work): the changes, a review, a fix, the merge (`m` opens the work, `m` again asks, `y` merges) |
| `e` `E` | Opens the folder of the agent in your editor |
| `space` | [The menu](#menu) |
| `,` | [The settings](#settings) |
| `?` | These keys |
| `esc` | Closes the window, clears the filter, or goes farther |
| `q` | Closes the window. On the tree, quits |
| `ctrl+c` | Quits |

Quitting volee ends none of your agents.

### Ignoring a project

volee then hides its sessions, and **holds none of their requests**: their permissions and questions
are asked in their own terminals only. It counts for the copies of the project too, until you bring it
back.

## Menu

`space` opens it. Each letter shows what it does before you press it, and `backspace` goes back.

| Key | What it does |
| --- | --- |
| `space a l` | New lead |
| `space a w` | New mission, with one agent |
| `space a m` | New mission, with a coordinator |
| `space a s` | Writes to the agent, as `w` does |
| `space a r` | Resumes those that were cut, as `A` does |
| `space a a` | Links the session, as `L` does |
| `space a u` | Takes its role away |
| `space a t` | Tells it its role now |
| `space a p` | What [prepares the copies](#preparing-a-project) of its project |
| `space a n` | Gives the mission another name |
| `space a c` | Closes the mission |
| `space a z` | Puts away the work that nobody took, or every mission that is over |
| `space a k` | Ends the agent, after a question |
| `space g d` `space g r` `space g f` `space g m` | The changes, a review, a fix, the merge |
| `space o` | Everything volee knows of the agent |
| `space u s` | The setup: what volee found, and your projects |
| `space u t` | The theme |
| `space u n` | The sound |
| `space u b` | When the birds come |
| `space u d` | The demo |
| `space ,` | The settings, as `,` does |
| `space k` | The keys, as `?` does |
| `space M` `space J` `space W` | Messages, the Journal, Worktrees |
| `space v` | The tree as a list, and back |
| `space /` | Shows only some agents |
| `space q` | Quits |

<!-- re-read with the next release: in `?`, the key will read "x   it does not wait for you: sets a guess aside", and
volee then says "Set aside: <name> does not wait for you." x will also work from the open conversation of the agent, in NORMAL, and a key that only works in the tree will say so. -->

## Conversation

In NORMAL, the keys are volee's. In INSERT, every key goes to the agent.

| Key | What it does |
| --- | --- |
| `i`, or `a` | NORMAL: writes, which is INSERT |
| `ctrl+q` | INSERT: stops writing. NORMAL: closes. [You can change it](settings.md#view) |
| `j` `k`, or `↓` `↑` | NORMAL: goes through what it wrote before |
| `ctrl+d` `ctrl+u`, or `page down` `page up` | NORMAL: the same, by half a screen |
| `n`, `N` or `M` | NORMAL: what waits for you elsewhere |
| `d` | NORMAL: the changes of its work |
| `,` | NORMAL: [its settings](#settings-of-an-agent) |
| `]` `[` | NORMAL: the next agent, the one before |
| `f` | NORMAL: the whole screen, or a window |
| `u` | NORMAL: takes back your last answer |
| `?` | NORMAL: these keys |
| `q`, or `esc` | NORMAL: closes. The agent goes on |

:::caution
In INSERT, `esc` and `ctrl+c` are the agent's: they interrupt it. Use `ctrl+q` to stop writing.
:::

When the agent has left, `esc` closes, and `r` tries again to reach it.

<!-- re-read with the next release: Messages and the conversation will say "docs-fix left this list: merged into
main." (also ": working.", ": its mission is closed.", ": volee lists it no more."), and "m works in the tree, not
here: esc goes back to it." -->

## Messages: For you

| Key | What it does |
| --- | --- |
| `1` to `9` | Chooses an answer |
| `↑` `↓`, or `k` `j` | Goes to the answer above or below |
| `space` | Ticks it, when you can choose several |
| `↵` | Sends what is chosen. With nothing chosen, sends nothing |
| `i` | Answers in your own words. On a permission: denies it, and says why |
| `u` | Takes the answer back, for 5 seconds |
| `←` `→`, or `h` `l` | The other questions of the same request |
| `ctrl+d` `ctrl+u`, or `page down` `page up` | Scrolls what is long |
| `c` | Shows or hides what the agent said just before |
| `o` | Opens its conversation |
| `e` | On an opinion: opens what it shows you |
| `x` | Sets an opinion or a guess aside |
| `n` `N` | The next request, the one before |
| `tab` | Goes to [Between agents](#messages-between-agents) |
| `esc`, or `q` | Closes |

`y`, `a` and `t` choose *allow*, *always allow* and *answer in the terminal*, where they are offered.
They send nothing: `↵` does.

## Messages: Between agents

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `ctrl+d` `ctrl+u` | Moves faster |
| `↵` | Unfolds an action. On a message, opens the whole conversation |
| `i` | Writes to the one who wrote the message |
| `←` `→`, or `h` `l` | In a conversation: writes to the other one |
| `/` | Shows one mission, one agent, or what did not arrive |
| `o` | The card of who wrote it |
| `tab` | Goes back to [For you](#messages-for-you) |
| `esc`, or `q` | Closes the conversation, then the filter, then the window |

## Finished work

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Goes from file to file, then scrolls |
| `d` | Opens the changes |
| `r` | Asks for a review |
| `f` | Asks the agent for a fix |
| `m`, then `y` | Merges |
| `R` | Changes the level of risk |
| `e` | Opens the file in your editor |
| `E` | Opens the whole folder in your editor |
| `↵` | Opens the conversation |
| `i` | Opens it, to write |
| `esc`, or `q` | Closes |

With several editors, a window lists them: `1` to `9` chooses.

## Changes

`d` lets you choose what shows them.

| Key | What it does |
| --- | --- |
| `↑` `↓`, `k` `j`, or `tab` | volee's own view, or `lazygit` |
| `↵` | Opens it |
| `esc`, `q` or `d` | Closes |

The keys are then those of the tool: `q` leaves it, `esc` does not. If it does not answer, `ctrl+q` twice ends it.

## Actions of a mission

On a mission, `+` shows its actions: what it has to do.

| Key | What it does |
| --- | --- |
| `↑` `↓` | Chooses an action |
| `s` | Starts it |
| `o` | Opens its whole result |
| `a` | Asks for one more |
| `V` | The version it prepares, and its release |
| `y` | Closes the mission, once its version is out |

In the window of a result:

| Key | What it does |
| --- | --- |
| `1` to `9` | Chooses an action that is proposed |
| `↵` | Starts it |
| `e` | Changes its model and its effort |
| `←` `→`, or `h` `l` | After `e`: another value. `tab` goes to the other line |
| `a` | Asks for something else |
| `o` | Opens the conversation |
| `i` | Opens it, to write |
| `d` `r` `f` `m` | The changes, a review, a fix, the merge |
| `w` | Writes to the agent, without opening it |
| `c` | Closes the mission |
| `n` | The next one that waits for you |
| `j` `k` | Scrolls |
| `esc`, or `q` | Closes |

## Worktrees

A worktree is the copy of a project that an agent works in.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `ctrl+d` `ctrl+u` | Moves faster |
| `←` `→`, or `h` `l` | Folds or unfolds a group |
| `↵` | Opens the line, with everything volee knows |
| `/` | Finds a line |
| `d` | The changes in it |
| `e`, or `E` | Opens it in your editor |
| `c`, then `y` | Removes it |
| `C`, then `y` | Removes all those that can go |
| `s`, then `y` | Puts away work that nobody took. Its branch stays |
| `z`, then `y` | Removes what its builds made |
| `Z`, then `y` | Removes the builds of all those where no agent is |
| `p` | What [prepares](#preparing-a-project) its project |
| `esc`, or `q` | Closes |

The Journal has the same keys to move, to find and to open a line.

## New agent

The window of `space a w`, `space a m` and `space a l`.

| Key | What it does |
| --- | --- |
| `tab` `shift+tab`, or `↓` `↑` | The next field, the one before |
| `←` `→` | Changes the choice: the project, the model, the effort |
| `space` | Ticks a project |
| `tab` | On a path: completes it. On a name already taken: uses the one that is offered |
| `ctrl+o` | Shows the whole text, when it is long |
| `↵` | Starts the agent |
| `esc` | Closes, starts nothing |

## Text

Where you write a message, a fix or a reason.

| Key | What it does |
| --- | --- |
| `↵` | Sends |
| `shift+enter`, `alt+enter` or `ctrl+j` | A new line, in a message to an agent |
| `ctrl+u` | Clears the text |
| `ctrl+r` | Takes back your last message to this agent, if it has not left |
| `esc` | Closes. A message you did not send is kept |

## Closing a mission

| Key | What it does |
| --- | --- |
| `↑` `↓` | One of the copies it would remove |
| `tab` `shift+tab` | Removes that copy with its files, or keeps it |
| `↵` | Closes the mission |
| `esc` | Changes nothing |

The text is the line kept with the mission.

## Linking a session

| Key | What it does |
| --- | --- |
| `↑` `↓`, `k` `j`, or `1` to `9` | Chooses a role |
| `↵` | Links it. For a new mission, first asks its name |
| `t` | Tells the session its role now, when that waits |
| `esc` | Changes nothing |

## Resuming agents

The window of `A`.

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Moves |
| `g` `G` | The first, the last |
| `↵` | Resumes this one |
| `a`, then `y` | Resumes them all, except those you may have ended yourself |
| `x` | Takes it off the list |
| `esc`, or `q` | Closes |

## Preparing a project

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Reads what would run |
| `g` `G` | Its beginning, its end |
| `y` | Agrees, once all of it was on the screen |
| `i` | Adds the scripts that packages run when they are installed, or takes them away |
| `e` | Lets you write the commands yourself |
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

## Settings

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, `h` `l`, or `space` | Changes it, immediately |
| `y` | Confirms *the lead answers for me*, the only one that asks |
| `r` | Goes back to its default |
| `p` | Plays the sound of the line |
| `e` | Opens `config.lua` at the line that sets it |
| `tab` | The settings of the agent you are on |
| `esc`, `,` or `q` | Closes |

<!-- re-read with the next release: the keys of the settings: "←→ change   e open it" on a line held by config.lua,
"←→ change   r config.lua   e open it" on a line chosen over it, "r default" elsewhere. Going back with r to an "on"
of config.lua for the lead will ask "Let the lead answer in your place, even to publish or to install?  y yes, I let
it   esc no". -->

## Settings of an agent

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, `h` `l`, or `space` | Another value |
| `↵` | Keeps the change |
| `r` | Forgets what you chose here |
| `x` | Lets go of a change that waits |
| `tab` | The settings of volee |
| `esc`, `,` or `q` | Closes |

## Themes

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another theme, shown at once |
| `g` `G` | The first, the last |
| `b` | Its background, or your terminal's |
| `↵` | Keeps it |
| `esc`, or `q` | Goes back to the one before |

## Sound

| Key | What it does |
| --- | --- |
| `↑` `↓`, or `k` `j` | Another line |
| `←` `→`, or `h` `l` | The volume, or another sound |
| `space` | On or off |
| `p`, or `t` | Plays it |
| `↵` | Keeps it |
| `esc`, or `q` | Changes nothing |

## Birds

| Key | What it does |
| --- | --- |
| `↑` `↓` `←` `→`, or `k` `j` `h` `l` | Another bird |
| `↵` | Opens its agent |
| `i` | Opens it, to write |
| `p`, or `shift+enter` | Goes to it in your multiplexer |
| `m` | The whole message of its bubble |
| `n`, or `N` | What waits for you |
| `u` | Takes back your last answer |
| `r` | [The replay](../guides/birds.md#see-what-you-missed) of what happened, *FILM* on the screen |
| `+` `-` | A longer time in the replay, or a shorter one |
| `f` | Other feathers |
| `x` | Another way to draw them |
| `,` | The settings |
| `?` | These keys |
| `b`, `esc` or `q` | Goes back |

In the replay, `space` pauses, `←` `→` go to the moment before or after, `0` starts again, and `↵` opens
the agent or the message of the moment.

## First start

| Key | What it does |
| --- | --- |
| `↵` | Goes on, or agrees to what the screen shows |
| `y` | Agrees, where the screen asks |
| `space` | Ticks |
| `↑` `↓`, or `k` `j` | Moves |
| `←` | The screen before |
| `b` | On the colors: the background of the theme, or your terminal's |
| `D` | Tries volee on invented agents |
| `c` | Looks at your machine again |
| `o` | On the choices: shows the whole file |
| `m` | Lets you choose your projects yourself, without an AI |
| `Z` | On a project: ignores it |
| `←` `→` | On a session: its role |
| `tab` | On a session: what it works for |
| `m` `e` | On the lead: its model, its name |
| `esc` | Closes. You come back with `space u s` |
| `q` | Quits |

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
