# 0040. What waits for you shows over the live view

- Status: Accepted. Amended by [0064](0064-a-conversation-has-two-modes.md): the key is
  `n` in NORMAL, and no function key; `view.requests` may add one that works in INSERT.
- Date: 2026-12-24
- Amends: [0017](0017-live-view.md)

## Context

Someone who talks to an agent in the live view sees nothing of the others. An
agent that asks for a permission waits until the person leaves the view, and
nothing told them to. The sound says that something waits, not who nor what.

Every key of the view goes to the agent, except the one that leaves it. A window
that takes the keys there is a risk: a `y` meant for the agent could allow a
command, and an answer could be typed to the agent.

## Decision

- **A red badge in the bottom line** counts the permissions and the questions
  that wait for the person, those volee holds and those asked in an agent's own
  terminal. Not finished work, not what the agent in view asks, and not a
  question its lead has first ([0031](0031-the-lead-answers-for-the-person.md)): the
  daemon says until when it has it (`lead_first`), by the rule its sound
  follows. Nothing is shown when nothing waits.
- **One key opens them** in a window over the conversation, and only the
  person's key does. It never opens nor closes by itself. A request that leaves
  while it is open is said there, because closing would send the answer being
  typed to the agent.
- **No key reaches the agent while the window is open**, pastes and the wheel
  included. What was typed before the key is the agent's. A key typed within
  0.3 s of the closing is dropped, unless `f2` closed it. The guards of a request stand: half a second
  before a key answers, and a permission must have been seen whole.
- **The key is `f2`** by default (`view.requests`). Claude Code's documentation
  gives it no use, tmux, tuios and herdr bind it to nothing by default, and
  every terminal sends it the same way. A `ctrl` key free in Claude Code is
  either awkward on a layout that is not American or sent differently by older
  terminals, and `alt` types a character on a Mac. On a Mac whose function keys
  are media keys it is `fn+f2`; a click on the badge does the same.
- **The key is volee's only while the badge shows**, and for two seconds after:
  a request may leave as the person presses it. The window then says that
  nothing waits any more.

## Consequences

- An agent that uses `f2` does not get it while something waits.
- The snapshot of the daemon has one more field. An older interface ignores it;
  a newer one with an older daemon counts the questions a lead has first.
