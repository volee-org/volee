# What in the demo is not the real program

The demo draws the screen of volee 0.30.0 as the snapshots of its branch show it
(commit `c3d7ce4c1`), with the team of `volee demo`. Everything below differs from
the program. Read this page again when 0.30.0 is out, and when 0.31.0 redraws the
tree.

## Not settled yet

- 0.30.0 is not published. Some words of the screen may still change: they are all in
  `demo/words.js`.
- 0.31.0 redraws the tree (a trunk, one branch for each mission). The tree is alone in
  `demo/tree.js`: it takes the list of agents and draws the cards and the links.
  Nothing else has to change with it.
- The screen was compared with text snapshots, not with colour captures of the
  program.

## Changed on purpose

| In the program | In the demo | Why |
| --- | --- | --- |
| `tab` switches the two parts of Messages | the left and right arrows do it, `tab` leaves the screen | a web page must always let the keyboard out |
| `ctrl+q` stops writing in a conversation, and `esc` goes to the agent: the bottom edge says so | `esc` stops writing (`ctrl+q` too, where the browser allows it), and the edge says that | browsers keep that key for themselves |
| the terminal asks for at least 80 columns to show windows beside each other | on a phone, a layout of ours: rows of two lines, windows as large as the screen, buttons for the keys | a finger, and 320 pixels |
| the colours of Catppuccin Latte | some are darker in the light theme | contrast of 4.5 on this ground |
| real model names on the cards and in the rail | `large`, `medium` and `small` | volee is for coding agents, not for the models of one company |
| birds drawn with half blocks | the same birds, finer | they are pictures here |
| the second line of `volee demo` | says that tab leaves the screen | same reason as the first row |

## Added to the team of `volee demo`

- The opinion refunds-web asks for (the words of a button). Its commands and its
  diff are ours too.
- The permission search-spike asks for once its question is answered: `rm -rf data`.
- What a permission says of its terminal ("its terminal asks too", "Answer it in its own
  terminal"). A request that volee holds shows it, `volee demo` does not. A real
  question that volee holds has that last choice too, and the demo leaves it out.
- The description of docs-fix ("It has finished: Fix the dead links of the guide").
  `volee demo` gives it none and writes "It has finished. Its work is to read."
- The content of the diffs. The one of docs-fix has exactly the lines its card
  counts. The others show the beginning, and say so.

## Simpler than the program

- The conversation of an agent is a few written lines. In volee it is the agent's own
  screen, live, and `j` `k` scroll back in it.
- When the scroll plays, the five seconds of an answer pass with the page, not with a
  clock. What search-spike asks next waits for the person to take the keyboard.
- An agent that receives an answer goes back to work and stays there. Nothing runs.
- `r` always gives the same review, after two seconds.
- The journal says "Answered: " and the answer. `volee demo` writes the question there,
  and the real daemon both.
- A result (slow-cart, web 1.4.1) is only read. In volee, that window also chooses what
  comes next (`1` to `3`, `a`, `c`).
- `o` on an agent at work opens its conversation. In volee it opens its card.
- The journal, the worktrees and the list have fewer columns and no filter. Nothing is
  tidied from the worktrees.
- Messages between agents are one list. volee groups them by mission and by step, and
  opens each one.
- The messages that travel from card to card are not drawn.
- The rail does not fold, and the size of the cards does not change.

## Missing, and the demo says so

These keys answer with one sentence that says what they do in volee:
`+` `-` `0` (zoom), `.` (subagents that ended), `/` (filter by a word), `p`
(multiplexer), `w` (write), `L` (link), `A` (resume), `b` (birds), `,` (settings),
`Z` `P` `z` (projects), `E` `e` (editor), `R` (risk), `c` (last messages), `a` and the
groups of the menu, `q` (quit). Any other key says that it does nothing here.

The menu has no line for `q`. The tree has no filter by word, by repository or by
mission. From a conversation, `n` and `M` close it to open Messages, where volee shows
the requests over it. The merge reads no git: its window opens and closes at once.

Also missing: starting a lead or a mission, closing a mission, ending an agent, the
sound, the settings, the first start, the mouse on the borders.
