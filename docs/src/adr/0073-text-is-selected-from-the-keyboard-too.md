# 0073. Text is selected from the keyboard too

- Status: Accepted. Amends [0048](0048-volee-selects-text-itself.md), which had turned down a copy
  mode, and adds a third mode to the two of a conversation (0064). Amends
  [0012](0012-finished-work.md) (what is read of a transcript). Uses the keys of
  [0071](0071-the-tree-is-the-only-screen.md).
- Date: 2026-12-28

## Context

The mouse copies everywhere (ADR 0048). The person, who works in Vim, asked to do the same from the
keyboard. ADR 0048 had refused it as one more mode to learn. Since then a conversation has modes,
those of Vim, and the third one is missing where they expect it.

Two facts limit it. Claude Code in full screen keeps its history to itself: volee sees the rows that
are shown, and can only turn the wheel, without knowing how far it went. And Claude Code cuts its own
lines at the width of its screen: nothing tells a cut line from a finished one.

## Decision

1. **`v` selects by characters and `V` by lines, in every long text**: a conversation, a message, a
   report, a diff, an entry of the journal. One piece of code, given rows. On the tree, which is no
   text, `v` keeps its meaning.
2. **The mode is VISUAL**, said three times as the two others: its name, the colour of the frame, and
   the cursor, drawn in the text. `h j k l`, `w b e`, `0 $`, `{ }`, `g G`, `ctrl+u` and `ctrl+d` move,
   `o` goes to the other end, `y` copies and goes back to NORMAL, `esc` gives up. The bottom line
   counts what is selected.
3. **`v` again starts the selection from the cursor.** In Vim it would leave the mode, but Vim has a
   cursor before `v`. Here there is none, so the start has to be chosen inside. The cursor
   begins on the last line of the text that is shown.
4. **`/` searches, `n` and `N` go through what is found**, in VISUAL only: elsewhere `n` goes to who
   waits. From NORMAL, `/` begins the mode on the first word found. There is no `yy`: `V` `y` is as
   short and shows the line first.
5. **The text is frozen when the mode begins**, with the history when volee or the multiplexer has it.
   What the agent writes meanwhile moves nothing; the bottom line says how much came. A new size of the
   screen ends the mode, and says so. If the agent goes away, the frozen text can still be copied.
6. **No key of VISUAL reaches the agent**, nor turns its wheel. An unknown key is said and does
   nothing. The guard that drops a word typed in NORMAL (ADR 0041, 0064) stops at the first `v`, `V` or
   `/`, since `vjjy` is typed fast; a `v` inside a word is still dropped with it.
7. **On the screen of an agent only what is there can be selected**, as with the mouse: the
   rows a terminal has cut are joined, those a program has cut are not. At the top of such a screen
   volee says so, and says where the rest is.
8. **`t` opens all that was written in the conversation**, as text: the messages of the person and of
   the agent, read by the daemon from the transcript, drawn by volee. The same keys work there, on the
   whole length, and what is copied is exact. `t` or `esc` goes back to the screen. It is read when
   asked for, bounded, kept nowhere and in no log. A session with no transcript says that it has none.
9. **What is copied is what was written.** Where volee has the source, a block selected whole gives its
   Markdown, a part of one gives its words with the lines joined again, and a block of code alone gives
   the code without its marks. No frame, no margin, no blank at the end of a line.
10. **The clipboard is that of the mouse** (ADR 0048), and one line says what happened: how many lines
    or characters, from the screen or from the text, or why nothing was copied.

## Consequences

- A long answer can be copied whole and exact without the mouse, which the mouse cannot do.
- Two sources for one conversation: the screen as it is, and its text. The name of the window says
  which one is shown.
- The transcript is read for more than the finished work, still in one file of the code only.
- For another AI there is no text to open yet. Its history is there when its terminal keeps it.
- A selection does not go from the screen to the text: nothing proves which row is which sentence.

## Alternatives considered

- **Roll the history of the program back while selecting**, and put the screens end to end. Nothing
  proves where one stops and the next begins: a copy could miss a line or repeat it.
- **Open the text at once on `v`.** The person would select something else than what they look at.
- **Guess which rows a program cut.** A list or a line of code would be glued to the next.
- **A key that copies the last answer whole.** `t`, `V`, `g`, `y` does it and shows it; a key may come
  later if it is missed.
