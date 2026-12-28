# 0070. The tree is the only screen, the rest opens over it

- Status: Proposed. Amends [0047](0047-the-tree-has-levels.md) and
  [0055](0055-the-tree-is-a-tree-at-every-level.md) for the shape of the cards,
  [0046](0046-all-is-a-tree-that-folds.md) for where All lives, and
  [0069](0069-messages-is-a-box-and-a-story.md) for where Messages lives and how it
  answers. Builds on [0060](0060-one-frame-for-every-window.md) and on the windows of a
  conversation (0064).
- Date: 2026-12-28

## Context

volee has five views, `1` to `5`, with their names on the top line. In Messages a digit
gives an answer, so `4` and `5` no longer change the view while the top line still says
that they do: the person felt locked in, on a screen that did not look like volee any
more. `q` left volee from four views and closed the fifth; `esc` went back to the tree
from one and to the rail from two others.

The tree itself wastes the screen. In a terminal of 280 by 84, 5 missions and 11 agents
make three rows of cards that leave by both sides, over an empty half. The branch, the
model and a flat curve are repeated on every card.

The person tried a mock-up in the browser, with invented agents, and chose from it: the
answers in a box with a list, cards from the start, the indentation of the list, and a
tree that stays a tree, from a trunk.

## Decision

### One screen

1. **The tree is always there.** `v` turns it into the list (All until now) and back; `/`
   filters both: everything, who waits, at work, to read, a repository, a mission, a word.
   The rail, the filter and the selected agent are the same in both.
2. **Messages, Journal and Worktrees are windows over it**, `M`, `J` and `W`, in the frame
   of ADR 0060. One at a time, never a stack: a key of another window replaces the one that
   is open, its own key closes it. `esc` and `q` close it and give back the tree exactly as it
   was. At 80x24 a window takes the whole screen but the top and bottom lines. The window of
   requests over a conversation ([0040](0040-requests-over-the-live-view.md)) is the only
   exception: it answers without losing the conversation.
3. **There is no menu at the top.** One line names who waits for the person and counts what
   is to read. It stays lit and clickable over a window. The bottom line always shows `M`, `J`
   and `W` with their names: that is where they are learned.
4. **The column « For you » goes away**: the top line and Messages said the same. The request
   of the selected agent is shown under the rail, in a place that is always there, so
   selecting an agent never changes the size of the tree. Without a rail, the card says it.

### One meaning per key

5. **A digit chooses in the numbered list it is in front of, and does nothing else.** On the
   tree it chooses nothing, and says which keys open the windows.
6. `n` and `N` go to the next and the previous agent that waits, wherever the person is;
   `tab` goes to the other part of a window; `/` filters everywhere; `esc` goes back to the
   tree, and on the tree removes the filter; `q` closes, and on the tree leaves volee. `y` on
   a card gives no answer any more. The keys of Vim and the menu `space` do not change; the
   menu gains the three windows.
7. **Choosing is not sending.** In Messages a digit or an arrow chooses, `Enter` sends, and
   `Enter` with nothing chosen sends nothing. The answer leaves five seconds later instead of
   three, and `u` takes it back until then, from any screen. The next request arrives with
   nothing chosen. Guards of ADRs 0041 and 0057 stand.

### Two trees, made of cards

8. **The trunk on the left**: the lead on top, the trunk down the left edge, one branch to the
   right for each mission, its agents after it. Those that do not fit in the width go on a
   new row under their own branch. Missions are in the order of the rail, a new one at the
   end.
9. **The trunk in the middle**: the lead at the bottom, the trunk goes up, and each mission is
   one branch on one side. The side is the one it has in the great oak of the birds: the
   largest team first, each on the side with fewer agents, and it is kept. The height is not
   shared: birds and cards do not have the same.
10. `t` goes from one to the other, and the choice is kept in `view.json`. volee opens on the
    trunk on the left.
11. **A card keeps its place.** Where a card goes and how tall it is depend on who is there
    and on the size of the screen, never on what an agent does.
12. **Nothing is off the screen while there is room, and nothing ever leaves by the sides.**
    All the cards get shorter together. When the shortest do not fit, missions at rest for ten
    minutes become one card, the longest at rest first; one that waits, works or has something
    to read never does. Then the tree scrolls, along the trunk only, and the frame says how many
    agents are hidden on each side and how many of them wait.
13. **A card only says what teaches something.** The repository and the model are on the
    mission, and on an agent only when they differ. In order, as far as the height goes: the
    request or what it does, what it is for, what runs, its last words (`last_said`), its last
    tool calls. The curve and the gauge go; the percentage of the context stays.
14. The arrows follow the drawing, the points still run along the branches to who works, and
    `-` still gives the overview of ADR 0055, `+` the zoom. volee no longer goes from cards to
    lines by itself: the cards always fit across.

### The list

15. The indentation is in the name only, down to the subagents; every other column is aligned
    at every depth. A name too long is cut in its middle. A filter keeps the parents of what
    it shows, dimmed. `s` sorts (urgency, latest, name) among brothers, so a family is never
    split, and an agent counts as urgent as the most urgent under it. `h` and `l` fold and
    unfold; a folded row says how many it hides and whether one waits.

### Only facts

16. volee writes nothing about what an answer will lead to, nor how long it takes: only what
    the agent wrote. The context beside a request is the agent's last messages, as they are.
    All of it is shown as rendered Markdown, without its signs.

## Consequences

- The Journal and the worktrees can no longer be read beside the tree.
- A permission took one key from a card (`y`). It takes three: `M`, `1`, `Enter`.
- `1` to `5` have to be unlearned. The tree says so when one is pressed.
- When missions at rest are reduced, one that wakes up pushes the others along the trunk.
  This is the only case where a card moves without someone coming or going.
- Twelve missions with 15 agents fit in 200x56 in both trees. In 120x40 neither shows
  everything: the trunk in the middle shows more, and the list shows the most.
- Two drawings are to be kept in order. They share one plan of rectangles and links,
  read by the drawing, the arrows, the points and the scrolling. If one is not used, it
  can go without touching the other.
- The last tool calls are new in what the daemon says of an agent: today it only gives the
  latest.

## Alternatives considered

- **Keep the five views and find other keys for the answers**: it repairs the digits, not the
  feeling of being elsewhere.
- **One request at a time**, the next one arriving by itself: calmer, but the person prefers to
  see the list and choose.
- **Blocks in balanced columns**, a mission and its agents in each: it filled the screen best,
  but it was no longer a tree.
- **The Tree of 0.26.0 with smaller cards**: a row per depth is as wide as all the agents of
  the tree, whatever the size of a card.
- **The lead at the top of the trunk in the middle**, as on the oak: possible, and one
  constant. The person asked for a tree that goes up.
