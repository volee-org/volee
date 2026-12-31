# 0074. What a command writes is shown, live

- Status: Accepted, after the person tried it in the whole mock-up. Amends
  [0071](0071-the-tree-is-the-only-screen.md) for what `+` shows. Builds on
  [0060](0060-one-frame-for-every-window.md) for the window and on
  [0073](0073-text-is-selected-from-the-keyboard-too.md) for reading and copying.
- Date: 2026-12-28

## Context

volee names what an agent runs: commands, subagents, monitors, programs left on their own. It
does not say what they write, so the person sees « the tests, 12 min » and cannot tell a long
test from one that hangs. To know, they open the conversation, which often shows nothing either:
a command in the background writes where only the agent looks.

Measured with Claude Code 2.1.358 on macOS:

- **In the background**, the answer to the call gives the path of a file. It is written live and
  stays after the end.
- **In the foreground**, the shell writes to a file of the same folder, live, removed at the end.
  The system says which one, since the process has it open.
- **Left on its own** by a shell, a program writes where it was told to: a file that can be read, a
  file already removed, a pipe, or nowhere.
- **A monitor** writes to a socket: only the lines it brings to the agent can be read.
- **A subagent** has no output. It has a task, and what it does now.

## Decision

### Where it is seen

1. **`O` opens what the agent launched**, from the tree, the list and a conversation, in the frame
   of ADR 0060: what failed, what runs, what has ended; then, for the one chosen, the whole
   command, its state, since when, when it last wrote, and what it writes, live. It opens on a
   failure the agent has not taken up, else on the first that runs. `tab` goes to the next one, `o`
   to the conversation, and `esc` gives back the exact place the person came from. A click on a line
   under a card opens that one. `O` as in output: `R` is the risk in the work screen, and is kept
   free elsewhere for a review.
2. The text follows its end. Once the person went up nothing moves, the bottom line counts what
   arrived, and `G` goes back. It is read and copied with the keys of ADR 0073: `v` or `V` selects,
   the keys of Vim move, `y` copies and `esc` leaves the selection, the window staying open. Its
   search is not wired here yet.
3. **`+` on a mission stays a tree.** Same trunk, same links and points: the mission on top, its
   agents, and **one card per thing that runs, linked to the agent that launched it**. The sign and
   the colour of the frame say its kind. The card of a command says what it does, the command, since
   when, when it last wrote, and its last three lines, live. That of a subagent says its task and
   what it does now.
4. **What has ended has no card**: it is a line in the card of its agent. **A failure keeps its
   card, in red, with its error,** until the agent launches something again or ends its turn, as in
   point 14 of ADR 0071.
5. The arrows and the mouse go to these cards. `Enter` or `O` opens the window on that command, and
   `esc` comes back to the same card. The rail keeps the agent selected.
6. When room is short in `+`, in this order: fewer lines of output, then of last actions, then none;
   a card becomes one line; then three lines and `+ N`, when that avoids scrolling; then the tree
   scrolls. The links always stay. Room left over opens cards again, agent by agent, in their order.
   A side is chosen when `+` opens, and kept until it closes.
7. On a lead, `+` has the same trunk and links, with one card per mission. What its agents run is
   written in it, not drawn as cards. Out of `+`, nothing changes: what runs is a line under its card.

### What volee may read

8. **The client gives an id that volee already lists, never a path.** The daemon finds the file: the
   path the hook gave for this id, or the one the system says this process has open, checked against
   the start of the process.
9. The file is opened for reading only, without following a link and without waiting on a pipe. What
   was opened is then checked: a regular file, owned by the user volee runs as. Otherwise volee says
   it cannot be read.
10. **Nothing is kept.** The text is in no database, no log and no error. The daemon reads when it is
    asked, and nobody asks when neither the window nor a card is on the screen.

    One source is not a file. When a command the agent waited for ends, Claude Code removes its
    file, and what it gave the agent is in the hook event of that end, which volee stores as it
    stores every hook event. The window reads it from there when it is asked: the same caller only,
    the same bound, the same cleaning, and nothing more is stored for it. The window says that the
    text is what Claude Code gave its agent, since Claude Code may have shortened it.
11. It reads the end only, with a bound: 256 KB when the window opens, then what is new; for the
    cards of `+`, three lines from the last 4 KB, 24 commands at most, all in one request, once a
    second.
12. Colours and terminal codes are removed, a line rewritten in place shows its last state, and no
    control character reaches the terminal of the person. The line Claude Code adds after what a
    command in the background wrote, `[exited with code N]`, is not a line of the command: it is
    taken out of the text and its code is said beside the state, as said by Claude Code.
13. **volee stops nothing and writes nothing to a command**: there is no key for it.

### What it says when it does not know

14. A command the agent waited for that failed is listed however short it was: a failure is what
    the person looks for. When the output cannot be read, volee says why: thrown away, removed, a pipe. When a process is
    gone and nothing said how, it says « ended, volee does not know how », never « done ».
15. « Nothing written for 6 min » is a fact and is written as one. volee does not say that a command
    hangs.

## Consequences

- The output of a command may hold a secret. It is shown to the person on their own machine, as the
  conversation does, and goes nowhere else.
- What the system knows of a process differs between macOS and Linux: both are to be measured.
- The files belong to Claude Code, which may move them. volee uses the path it was given or the one
  the system reports, never one it built. The day neither works, it says so and shows the rest.
- One command at a time costs one small reading twice a second, `+` one request a second. Both are
  measured before each version.
- A mission of five agents with ten things running fits in 200x56 without the lines of output, and
  with them in 280x84. In 120x40 it scrolls.

## Alternatives considered

- **Keep the output in the database**, to read it after: much more to store, and secrets with it.
- **Watch the files all the time**: a cost for every command that nobody looks at.
- **A list « what runs » in the card of the agent**, the first version of `+`: the person wanted the
  links to stay and each command to be a card.
- **A card for what has ended too**: the person asked to see what runs. The result of a finished
  command is in the window of `O`.
- **A key to stop a command**: the agent that launched it would not know why it ended. The person
  can say it to the agent.
