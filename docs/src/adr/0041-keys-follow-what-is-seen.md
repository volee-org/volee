# 0041. A key typed for what was there never acts on what replaced it

- Status: Accepted
- Date: 2026-12-24
- Amends: [0017](0017-live-view.md), [0040](0040-requests-over-the-live-view.md)

## Context

Some windows change with no key of the person: a request is answered elsewhere,
the pane of a view closes, the merge confirmation comes with the daemon's
answer, the agent selected ends. Whoever is typing at that moment goes on for a
few letters, and every letter is a command somewhere. A `y` in the middle of a
sentence allowed a command nobody had read; a `q` left volee.

Half a dozen places had a delay of their own, and others had none.

## Decision

- **One rule for the whole interface.** When what the keys act on changes and no
  key did it, the keys and pastes that follow are dropped for half a second.
  Someone who was typing (a key in the last second) is waited for: each key
  dropped starts the half second again, until they pause.
- It is applied in one place, around everything the main loop receives that is
  not a key (`guard.rs`), so a new window has it without asking.
- **A text being written is never dropped.** When the request it answers leaves,
  or the mission it closes cannot be closed, the text stays in a window that
  says so. More can be typed there, nothing is sent, and only `esc` closes. A
  text sent and refused later is given back with the refusal.
- A request, and what closing a mission does, must have been on screen for half
  a second before a key answers.
- A tool that ends in its popup, and the window over the live view when it is
  answered, keep a shorter delay (0.3 s, not renewed): the person closed them.
- A chord with the command key is dropped. Terminals that tell the keys apart
  send it, and it would otherwise act as its plain letter.

## Consequences

- Right after something opened by itself, a quick key is lost and must be typed
  again. This is the price of never acting on the wrong thing.
- A script that drives volee must pause after what opens by itself.
