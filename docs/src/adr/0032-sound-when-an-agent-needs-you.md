# 0032. The daemon plays a sound when an agent needs you

- Status: Accepted
- Date: 2026-12-18

## Context

A person who works in another window does not see a question arrive. volee
already tells them with a system notification, but only for a request that
arrives while no interface is open (`notifications`), and a notification is
easy to miss and says nothing to someone who is not looking at the screen. They
asked for a sound when an agent has a question, with the sound and the volume
settable.

Three choices were open, each reversible.

**Who plays it.** The daemon hears every question: a held `AskUserQuestion`, and
a question asked with `ask_human` by an AI that is not Claude Code, whether or
not an interface is open. The interface knows whether the person is looking at
it, but only while it runs, and "looking at it" is not something a terminal can
tell it: an interface that stays open on another desktop is not watched.

**How, without an application.** The system already has a player on each
platform: `afplay` and the sounds of `/System/Library/Sounds` on macOS, and on
Linux `paplay`, `pw-play` or `canberra-gtk-play` with the freedesktop sound
theme. Nothing depends on a terminal application.

**Where it is set.** `config.lua` is written by a person and never rewritten
by volee. The theme has the same problem, and the answer there is a file volee
keeps (`tui.json`) with `config.lua` winning key by key.

## Decision

- **The daemon plays.** It reads the snapshot it already builds for the
  interface, finds the cards that are new, and starts the player. It plays
  whether or not an interface is open, even though an open interface is a sign
  that someone may be looking: a sound that depends on a guess is a sound that
  is sometimes missing, and one sound for a question you are about to answer is
  cheap. Measured on a real agent (journey `sound`): the sound is logged within
  about a second of the question's dialog appearing in the agent's terminal,
  with no interface open, and again with one open. The delay is the daemon's
  100 ms settle plus the player's start.
- **One sound per question, and no burst.** A request is new once, by its id. At
  most one sound per change of the snapshot, the most urgent kind first
  (question, then permission, then finished work), and at most one every three
  seconds, so questions that arrive together are one sound. A request that is
  gone by the time the snapshot is built (answered in the terminal at once)
  plays nothing: the first to answer wins. Finished work that was already
  finished when the daemon started is not news. Since 0.23.1 that is judged once
  git was read, agent by agent: the sessions are listed first, and reading git
  takes seconds. Work that ends in those seconds rings, since its end is later
  than the start of the daemon; work that ended while no daemon ran does not. A
  question of `ask_human` still open from before the start does not ring or
  notify again. Since 0.26.0, an agent that works again and rests with nothing more on its
  branch (as many commits, files and lines) finished nothing new, and makes no sound.
- **Which kinds.** A question rings by default. A permission request and finished
  work are settable the same way and off by default: a permission arrives often,
  and finished work is already visible on the card. Since 0.30.0 so is an opinion an agent
  would like ([0072](0072-an-agent-asks-what-you-think.md)): heard before finished work, once.
- **A player of the system's, or the person's own.** `sound.player` names a
  command line that gets the file and the volume (0 to 100) as its last two
  arguments, or `"none"`. Without it the first of `afplay`, `paplay`, `pw-play`,
  `canberra-gtk-play` found on the daemon's `PATH` is used. `volee doctor` and
  `volee sound` say which, and say so when there is none; the daemon then plays
  nothing and does not fail. The terminal bell is the last resort of a
  terminal program only (`volee sound test`, the sound window): the daemon has
  no terminal and does not ring one.
- **Set in three places that agree.** `config.lua` (`sound = { enabled, volume,
  name, player, question, permission, opinion, finished }`), `volee sound set`, and the
  sound window of the interface (`space u n`), which can play the sound of a
  line (`p`). The last two write `sound.json` beside `config.lua`; a key that
  `config.lua` sets is marked as such, and what is chosen over it wins since
  [0066](0066-settings-volee-writes.md). The daemon reads both at each
  sound, so a change needs no restart.
- **A new crate, `volee-sound`.** The daemon, the command line and the interface
  all need the same settings, the same list of sounds and the same player.

## Consequences

- A person with a machine that has no player, or `sound.enabled = false`, hears
  nothing and loses nothing else.
- When the person lets their lead answer for them, a question the lead has first
  waits before it rings ([0031](0031-the-lead-answers-for-the-person.md)).
- A sound plays even when a notification was suppressed because an interface was
  open. This is intended.
- The daemon spawns a short-lived process per sound, like the notification does.
  It never waits for it.
- `canberra-gtk-play` has no volume option: with it, the volume setting does not
  apply.
- Tests never play anything: the daemon has no chime unless its caller gives
  one, and the journeys shadow the system's players and use a fake that only
  writes what it was asked to play.

## Alternatives considered

- **The interface plays.** It knows whether the person looks at it, but a closed
  interface hears nothing, which is the case that matters most (the person is in
  an editor).
- **Both, the daemon only when no interface is open**, like the notification. A
  sound that depends on whether a window is open is hard to predict and to
  explain, and an open window is not a watched one.
- **A library that decodes and plays** (rodio and the like). It adds an audio
  stack and system dependencies to every build for what `afplay` does.
- **Setting only in `config.lua`.** Honest to the rule that volee never rewrites
  it, but then the volume can only be changed by editing a file, and the person asked
  for it in the interface.
