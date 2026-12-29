# 0064. A conversation opens in a window, with two modes

- Status: Accepted. Amends [0017](0017-live-view.md) (every key went to the pane as
  soon as the view opened), [0024](0024-terminal-inside-volee.md) (the way back
  closed the view), [0026](0026-live-view-resizes-the-pane.md) (the size of the
  view) and [0040](0040-requests-over-the-live-view.md) (`f2`). Keeps
  [0041](0041-keys-follow-what-is-seen.md), and applies it to the modes.
- Date: 2026-12-27

## Context

The live view took the whole screen, and every key went to the agent as soon as it
opened. The person who only wanted to read had to leave by the one key that was
volee's, could not read what had scrolled away, and reached nothing of volee without
that key: not the diff, not the next agent. A second key was taken for what waits,
`f2`, which many keyboards keep for the screen and the sound.

A letter typed in the wrong place costs more here than anywhere: it is said to an
agent, or it is lost.

## Decision

1. **A conversation is a window** with the frame of the others
   ([0060](0060-one-frame-for-every-window.md)), over the faded screen. Its title says
   the state, the name, the project, the mission and the action. `f` gives it the
   whole screen, and volee remembers it; under 100 columns or 30 rows it always has it.
   Its bottom border gives the keys that work now, each with a verb, and the last line of
   the screen says in one sentence whose the keys are. With the whole screen there is no
   border: the last line gives the keys and the title says whose they are, so the agent
   loses no row. The keys are never in two places. The size of its terminal is not shown:
   it helps nobody. That a part of it is out of sight is, with the key that shows more.
2. **It has two modes, as Vim.** In NORMAL the keys are volee's and none reaches the
   agent. In INSERT all of them are the agent's, `esc` and `ctrl+c` included, but
   one: `view.back` goes to NORMAL, and closes from there.
3. **`↵` opens in NORMAL, `i` in INSERT**, from everywhere and for every agent, one
   just started or one that asks a question in its terminal too. One rule is
   learned once; one that depends on the agent would be guessed each time.
4. **The mode is said three times**: a label, the colour of the frame, and the
   cursor, drawn only in INSERT. A click never changes it.
5. **What is typed goes to one place, whole.** After `i` everything waits for the
   agent, in order, while its screen is being reached, and volee says so when it could
   not be sent. In a terminal of volee's own it also waits until the program reads its
   terminal: until it leaves line mode, `enter` would be another character, `ctrl+c`
   would kill it, and a paste would lose its marks. volee looks at the mode of the
   terminal, waits half a second more for a program that marks pastes to say so, and
   three seconds at most in all, since some programs do read lines. A program that has
   left line mode and fails after that loses what it was sent: nothing tells. A tool of
   the popup (a diff, an editor) waits for none of this: it gets each key at once. A paste in NORMAL, or a text typed in one go, acts on nothing, reaches
   nobody, and is said. Only the first letter of a typed text is a key like any
   other, since nothing tells it from one: an `i` there begins to write. When the mode changes without the person, the guard of
   0041 holds what they were typing, for as long as they type on.
   **An agent that goes away in INSERT changes no mode.** Its program ends, its pane
   closes, its multiplexer stops answering, or there is no view of it in the end: the
   conversation stays, says why, and what is typed is still a text, after any pause.
   volee shows what was not sent, which is what waited and then all that comes, for the
   mouse to copy. Only a key nobody types in a text leaves: `esc` or `view.back`. The
   text is in no log and on no disk, has 20,000 characters at most and says when it is
   cut, and goes with the window. It does not claim to be all: what a program was given
   and never read is lost with it. The same is found under a window that was open over
   the conversation, once it closes. From that window a request is still answered, but
   no other conversation takes the place of a text not sent: volee says to close it
   first. An agent that goes on in another session moves the
   conversation there in NORMAL only: in INSERT it stays, and the new one is opened by
   the person.
   A `/clear` moves nothing: the session is another one
   ([0063](0063-an-agent-keeps-its-role-in-a-new-session.md)) in the same program, so the conversation
   stays with its mode and its keys. An `i` that opens nothing says why, and the sentence
   that follows is dropped until a pause.
6. **NORMAL moves in the history and types nothing for it.** A program that reads the
   mouse moves in its own history: it gets turns of the wheel, the one thing NORMAL
   may send, and only while it still reads the mouse. For any other, the view
   moves in the lines the terminal kept: Rex sends them with the screen, tmux gives
   them by `capture-pane`, and a terminal of volee's own keeps up to 10,000 of them
   and a million cells. What is printed meanwhile does not move what is being read.
   A program that draws the whole screen and reads no mouse has no history that
   volee can see: the reason is said.
   A letter that acts on an agent in the tree acts here on this one (`d`, `,`, and `x`,
   which sets a guess aside, [0065](0065-an-agent-never-waits-in-silence.md)) or says in
   one line that it works in the tree: a key that does nothing in silence is taken for a
   failure. In INSERT every letter stays the agent's.
7. **No function key**, anywhere in volee. What waits opens with `n` in NORMAL and
   among the birds, and by a click on the badge. `view.requests` may add one `ctrl` or
   `alt` key that works in INSERT too. A function key in an old configuration is
   still read; `f2` still works for one version. Neither is shown.

## Consequences

- One more key before typing: `↵` then `i`, or `i` alone from the tree.
- Reading, the diff and the next agent need no way out of the conversation.
- The pane of an agent is as big as the inside of the window: it changes size when
  the person goes from the window to the whole screen.
- A program moved in its own history stays there for whoever looks at its pane.
  volee turns the wheel back when INSERT begins and when the view of a pane closes,
  as far as it can tell: the program does not say where it is. The viewer of a tuios or
  herdr pane has up to 0.3 seconds to pass the turns on before it is closed.
- When a full history loses its oldest lines, what is being read is found again by what
  it says. Once it is gone, the view stays at the same distance from the end.
- `ctrl` and `alt` keys set for `view.requests` never reach the agent while something
  waits.

- An agent that goes away in INSERT costs one more key, `esc`, before anything else in
  volee. An `esc` meant for the agent, pressed just after it went, closes the window
  with what it held; the letters that follow are held until a pause.

## Alternatives considered

- **Hold the letters for a moment when the agent goes away, then take them as
  commands**, as 0041 does elsewhere. Nobody looks up at the end of each sentence: after
  a pause, the next word merged, quit or opened something, and what was written was lost.
- **Open in INSERT, as before.** One key less to answer, but reading stays the
  exception, and a letter meant for volee is said to an agent.
- **INSERT for an agent that asks something.** The mode would depend on what the
  person may not have seen.
- **tmux's copy mode for the history.** It exists, but it changes the pane for
  everybody who looks at it, and keys then go to tmux.
- **`page up` and `page down` typed to the program.** They mean something else in
  each program, and NORMAL would type.
- **Another function key, or `ctrl` and a letter, for what waits.** Every free one is
  awkward on some keyboard or used by some agent. `n` after `ctrl+q` is neither.
