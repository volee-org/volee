# 0041. A key typed for what was there never acts on what replaced it

- Status: Accepted
- Date: 2026-12-24
- Amends: [0017](0017-live-view.md), [0040](0040-requests-over-the-live-view.md)
- Amended on 2026-12-27, with [0064](0064-a-conversation-has-two-modes.md): a sentence
  is held for as long as it is typed (it was three seconds at most)

## Context

Some windows change with no key of the person: a request is answered elsewhere,
the pane of a view closes, the merge confirmation comes with the daemon's
answer, the agent selected ends. Whoever is typing at that moment goes on for a
few letters, and every letter is a command somewhere. A `y` in the middle of a
sentence allowed a command nobody had read; a `q` left volee.

Half a dozen places had a delay of their own, and others had none.

## Decision

- **One rule for the whole interface.** When what the keys act on changes and no
  key did it, a key that would act on what came, or a paste, is dropped for half
  a second. An ordinary snapshot (another order, a counter, another agent that
  ends) changes nothing the keys act on and holds none.
- **What commits nothing passes.** In the views: the moves, `/` and the filter's
  text, the change of view, the menu and `?`; `q` too when only the selected row
  changed. The menu opens, but holds an action on the session selected. In a
  window: up, down and `?`. Where a text was being typed, or where the keys go
  to an agent, everything is held.
- **A burst is held whole or not at all.** The keys that follow a dropped one go
  with it until a quarter of a second without a key: dropping the `/` alone made
  commands of the letters of a filter. For the same reason `/` is never refused,
  even with no agent to filter yet. On a view that ended in NORMAL, `Enter`, `q` and `r` act
  only at the start of a word; `esc` and the back key always do.
- In the middle of a sentence, each letter dropped starts the half second again,
  for as long as the person types on: only a pause ends it. That is only where text is written: a tool
  that ended, or an agent that opens by itself, which must not get the end of a sentence
  without its beginning.
- **An agent that goes away while it is written to holds nothing, and makes no command
  of anything**, whatever the pause: what is typed stays a text, in sight, until `esc` or
  the back key ([0064](0064-a-conversation-has-two-modes.md)). Those two leave at once,
  and what is typed next is held on what is under until a pause, even by someone who had
  written nothing: their `esc` may have been for the agent.
- **A key or a click that asks for a line of text, and gets none, holds the text too**:
  `i`, `w`, `f`, `r` on a permission, the free answer of a question, a new name for a
  mission. volee says why
  nothing opened, and what is typed next does nothing until a pause, also when the key
  itself was dropped because something had just changed: on what is there,
  its `y` would allow and its `m` would merge.
- **The keys that leave always pass**: the back key, the key of the requests while their
  window is open, and `ctrl+c` and `esc` except where they would interrupt an agent. An
  `esc` in the middle of a sentence closes what had just ended, and the rest of the
  sentence is still held.
- **It is said.** The bottom line tells that keys wait, then that one, or a
  paste, was dropped.
- It is applied in one place, around everything the main loop receives that is
  not a key (`guard.rs`), so a new window has it without asking.
- **A text being written is never dropped.** When the request it answers leaves,
  or the mission it closes cannot be closed, the text stays in a window that
  says so. More can be typed there, nothing is sent, and only `esc` closes. A
  text sent and refused later (a decision, a fix request, a closing line, the
  task of an agent that did not start) is given back in the same window, each with its own refusal when several are.
- A request, and what closing a mission does, must have been on screen for half
  a second before a key answers.
- A tool that ends in its popup by a key that quits, and the window over the live
  view when it is answered, keep a shorter delay (0.3 s, then the rest of the
  burst): the person closed them. Closed by its own key (`f2`), that window has no delay:
  the person said that they are done with it. Nor has it one when a key of that window
  opened a conversation: what follows is for that agent, whole. Left by `esc` or the back
  key over a conversation in INSERT, only the same kind of key pressed again waits: a
  second `esc` would interrupt the agent, a second `ctrl+q` would leave INSERT. A text or
  a paste goes to the agent at once, from its first letter. After an answer that closed
  the window, and in NORMAL, the 0.3 s and the rest of the burst are held.
  A tool that dies while it is typed in follows the rule above.
- **A conversation asked for and not opened holds the text too**: `Enter`, a digit or a
  click, wherever it is asked from, and when volee learns only later that there is no
  way in. What is typed next was for that agent, and does nothing until a pause. Then
  the keys of what is there instead (a preparation, a request) work. One that opens,
  even late, holds nothing more than NORMAL does. A `j` or a `k` held down is no
  sentence: it moves from its third repeat, and the other letters still wait.
- The first screen of the setup takes `Enter` at once: it writes nothing.
- A chord with the command key is dropped. Terminals that tell the keys apart
  send it, and it would otherwise act as its plain letter.

## Consequences

- Right after something opened by itself, a quick key is lost and must be typed
  again, a `y` pressed the instant the merge confirmation comes included. This
  is the price of never acting on the wrong thing.
- Someone who types on without looking loses all of it until they pause, and the
  bottom line says so all along. Half a second without a key in the middle of a
  sentence is a pause: what they type next is read as keys, or sent to an agent that
  just opened by itself. Not after an agent that went away under a text: there the keys
  never come back by themselves.
- `ctrl+c` meant for an agent, pressed just after its view ended by itself and
  was left, or gave way to a message, quits volee. The agents go on.
- A script that drives volee must pause after what opens by itself.
