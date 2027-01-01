# 0071. The tree is the only screen, the rest opens over it

- Status: Accepted, after the person tried the whole mock-up. Amends [0047](0047-the-tree-has-levels.md) and
  [0055](0055-the-tree-is-a-tree-at-every-level.md) for the shape of the cards,
  [0046](0046-all-is-a-tree-that-folds.md) for where All lives, and
  [0069](0069-messages-is-a-box-and-a-story.md) for where Messages lives and how it
  answers, and [0062](0062-one-colour-per-agent.md), point 4, for the colours on the cards and in the list. Builds on [0060](0060-one-frame-for-every-window.md) and on the windows of a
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
answers in a box with a list, cards from the start, the indentation of the list. Shown a
trunk on the left and one in the middle, they chose the middle, with the lead on top, as the
birds have it. They also asked to keep the cards as they are, to hide the least useful first
when there is no room, and to see what is running in the tree, but not what has ended.

## Decision

### One screen

1. **The tree is always there.** `v` turns it into the list (All until now) and back; `/`
   filters both: everything, who waits, at work, finished, a repository, a mission, a word.
   The rail, the filter and the selected agent are the same in both.
2. **Messages, Journal and Worktrees are windows over it**, `M`, `J` and `W`, in the frame
   of ADR 0060. One at a time, never a stack: a key of another window replaces the one that
   is open, its own key closes it. `esc` and `q` close it and give back the tree exactly as it
   was. At 80x24 a window takes the whole screen but the top and bottom lines. The window of
   requests over a conversation ([0040](0040-requests-over-the-live-view.md)) is the only
   exception: it answers without losing the conversation.
   History is a fourth one, `H`
   ([0082](0082-closed-missions-have-a-page-of-their-own.md)).
3. **There is no menu at the top.** One line names who waits for the person, then says who would
   like their opinion ([0072](0072-an-agent-asks-what-you-think.md)) and counts what is finished and not seen ([0069](0069-messages-is-a-box-and-a-story.md)). It stays lit and clickable over a window. The bottom line always shows `M`, `J`
   and `W` with their names: that is where they are learned. In a conversation it says whose
   the keys are, and the keys are on the border of its window ([0064](0064-a-conversation-has-two-modes.md)).
4. **The column « For you » goes away**: the top line and Messages said the same. The request
   of the selected agent is shown under the rail, in a place that is always there, so
   selecting an agent never changes the size of the tree. Without a rail, the card says it.

### One meaning per key

5. **A digit chooses in the numbered list it is in front of, and does nothing else.** On the
   tree it chooses nothing, and says which keys open the windows.
6. `n` and `N` go to the next and the previous agent that waits, wherever the person is;
   `tab` goes to the other part of a window; `/` filters everywhere; `esc` goes back to the
   tree, and on the tree removes the filter; `M` opens the request of the selected agent, or
   the first one, and volee starts on the agent that needs the person most; `q` closes, and on the tree leaves volee. `y` on
   a card gives no answer any more. The keys of Vim and the menu `space` do not change; the
   menu gains the three windows.
7. **Choosing is not sending.** In Messages a digit or an arrow chooses, `Enter` sends, and
   `Enter` with nothing chosen sends nothing. The answer leaves five seconds later instead of
   three, and `u` takes it back until then, from any screen: the last one first, when several
   wait. Another answer or another screen no longer makes one leave; leaving volee and
   giving the terminal to another program still do. A request that would end within that
   time gets its answer at once, and the line of `Enter` says so before. The same box
   answers everywhere, over a conversation too. The next request arrives with nothing
   chosen, and so does one that the person comes back to after they closed the window: a
   choice made minutes ago must not leave with an `Enter` typed for something else. The
   request they were on, the text they typed and the answers they already kept, in a form of
   several questions, are still there. Guards of ADRs 0041 and 0057 stand.

### One tree, made of cards

8. **A trunk in the middle, the lead on top**, as on the oak of the birds
   ([0054](0054-the-birds.md)); several leads stand side by side there. The trunk goes down. Each
   mission is one branch, on one side only: its coordinator beside the trunk, its agents
   further out, on more rows under their own branch when the width is short.
   Several leads share that one trunk, so nothing on it says whose mission is whose. The selection
   does: selecting a lead lights its missions and their agents, frames and links, and the trunk down
   to them; selecting a mission or an agent lights its way up to its lead. The other links fade.
   Only colours change, nobody moves, and what an agent wants from the person still comes first on
   its frame. Under one lead nothing is lit: there is nothing to tell apart.
9. **A mission has the same side as in the oak**: the largest team first, each on the side with
   fewer agents, the right one first. The sessions on their own do not count for a mission: they
   come and go, or get a role. When they counted, eight of them on the right sent three missions
   that came one by one to the left, and the right half stayed empty once they had joined these
   missions. With as much on both sides, a mission takes the half the sessions on their own are
   not on: the first mission of somebody who had only such sessions went under them, a half of
   both screens stayed empty, and the great oak was drawn smaller to hold them on one side. The
   side is kept, in one place that both screens read. A
   new mission goes to the bottom of its side, so nobody moves. Only the side is shared:
   birds and cards do not have the same height. The sides, and the order on each one, are kept
   from one start to the next. When the oak has no room for a mission on its side, it puts it on
   the other one in its own drawing, for that moment: nothing is written, and the cards do not
   move. When the oak shows a mission before the tree does, the side it chose is kept for both.
   At the first start after an older volee, its oak gives the sides. If it has several missions,
   all on one side, that half would stay empty for good: only then, once, every mission is given
   a side again by the rule above, and the oak follows. An oak with all of its missions on one
   side is set aside at the next starts too when the kept sides have them on both. So one that
   put them there for want of room is drawn afresh at the next start.
10. **An agent keeps its place.** It depends on who is there and on the size of the screen, never
    on what an agent does. All the places have the same height. What an agent runs is written
    in its own place, and its card gives up lines for it: a program that starts moves nobody.
    In a place taller than six rows, one is left free under what runs, so that it is not read
    as the next agent's. A program is shown rather than that row: an agent with several of them
    in a place of seven or eight rows still touches the next card.
11. **Nothing is off the screen while there is room, and nothing ever leaves by the sides.** All
    the places get shorter together, down to three rows. Then missions at rest for ten minutes
    become one card, the longest at rest first; one that waits, works, asks for an opinion or has
    something for the person to read never does. A letter on its way to an agent is not for the
    person: it keeps no mission open. Then the tree scrolls, up and down only, and the frame
    says how many agents are hidden on each side and how many of them wait. The wheel scrolls:
    it does nothing while all is on the screen, and never moves the selection. Selecting an
    agent of a mission shown as one card opens it again, and it stays open while the selection
    is in that mission. Passing on its card with the arrows does not.
12. The arrows follow the drawing, and the points still run along the branches to who works.
    volee no longer goes from cards to lines by itself: the cards always fit across. `-` still
    gives the overview of ADR 0055, with every lead, one under the other: less detail never
    shows fewer agents. An agent that is in no tree, such as what is left of a closed mission,
    is shown with its group alone when it is selected, and the frame says so.

### What a card says

13. A card has what today's has, gauge and curve included. The state is on the frame, right of the
    name, at every height. **When room is short, the least useful line goes first**, in this order:

    1. the curve of activity;
    2. the model;
    3. the gauge of the context: its percentage stays, right of the diff, else right of how
       many agents work, wait or rest; with neither, on a line of its own that goes before the
       repository does;
    4. the repository or the branch, already left out when it is the mission's;
    5. what the agent is for, its second line before all the rest;
    6. the second and the third thing it runs, which are then counted on the frame (`▷2`);
    7. a second line of what it does;
    8. on a mission, what its coordinator does and how many agents work, wait or rest;
    9. the diff; on a mission, that of the whole mission;
    10. the first thing it runs.

    The question that waits for the person, the opinion asked for, right under it, the state, and one line of what the agent does (on a
    mission, what the mission is for) never go. The lines are drawn from the most useful to the least,
    so a short card is a tall one cut at its bottom. Today what it does is the last line. A card with less to say than its place is
    shorter than it: no empty line in a frame. This order is one list in the code, tested at
    every height from 3 to 13.

    **An agent has its colour here too**, the coat the daemon chose for it
    ([0062](0062-one-colour-per-agent.md)): on its name, on the link that goes to it and,
    fainter, on the frame of its card when no state speaks there. The list has it on the name.
    This replaces point 4 of ADR 0062, as in the mock-up the person accepted: an agent is then
    the same on its card, in its messages and among the birds. The frame is red when it waits
    for the person, yellow when it asks for an opinion, green when its work is finished. A
    mission is not finished while one of its agents works: it has the sign of work then, never a
    green frame, and says what is to read with its count (`1 finished`, `finished · 1 at work`),
    since a mission once said `finished`, in green, while an agent of it still worked. Red
    stays for who waits and for what failed (one exception since, a quieter red for the
    count of lines a work removed:
    [ADR 0088](0088-code-is-coloured-after-the-first-paint.md), point 11): a colour that a theme draws too close to its red is
    not used on a card, name included. One that a theme draws close to its green or its yellow
    is not used on the frame, which is grey then; the name and the link keep it. The full tones
    are compared, not the faint ones, which are all far from them: a green or a yellow frame
    always tells a state. A test measures both in each theme. A state is always written with a
    word or a sign as well, never told by a colour alone, and where a card is narrow the word of
    an agent that waits is the last thing to go: the name is cut before it, then the marks. A
    preparation has a shorter word that says the same (`prep 6 s`, `your yes?`, `no start`): it
    comes before a name is cut, since two missions that begin alike looked the same beside
    `preparing 6 s`.
14. **What runs is shown under the card of who launched it**: commands, subagents, monitors,
    programs left on their own. Three lines at most, each with a name a person understands and since
    when. The name is the description the agent gave, else the program and its own argument
    (`python3 import.py`), never a path or a command cut in its middle. **What has ended is not
    shown**, except a failure, in red, until the agent launches something again or ends its turn.
15. **`+` shows all that the room allows**, in the sentences of ADR 0055 and in their order, on the
    team of the selected agent, then: what has ended, with how long it took, the last tool calls,
    the curve. On a lead, one card per mission, with each of its agents, what they do and what
    they run. `esc` and `-` go back to the cards. Amended by
    [0074](0074-what-a-command-writes-is-shown.md): it stays a tree, and what runs is a card.

### The list

16. The indentation is in the name only, down to the subagents; every other column is aligned
    at every depth. A name too long is cut in its middle. A filter keeps the parents of what
    it shows, dimmed. `s` sorts (urgency, latest, name) among brothers, so a family is never
    split, and an agent counts as urgent as the most urgent under it. `h` and `l` fold and
    unfold; a folded row says how many it hides and whether one waits. The list moves only as
    far as the selected row needs, as the tree does: a click never moves the rows under it.
    On a narrow screen whole columns leave, in this order: model, activity, context, branch,
    diff, repository, what it does; the name, the state and since when stay.
    The role has no column: the place of a row says it, `◆` marks a lead and `▣` a mission
    (0.32.0), and the detail of the selected row says it in words.

### Only facts

17. volee writes nothing about what an answer will lead to, nor how long it takes: only what
    the agent wrote. The context beside a request is the agent's last messages, as they are.
    All of it is shown as rendered Markdown, without its signs.

## Amended in 0.32.0: what a card is, said by a word and a frame

The cards of a lead, a mission and a worker differed by their width and by `◆`, the same
sign for a lead and a mission. On a real machine the person could not tell them at a glance,
and a mission nobody leads, drawn beside the trunk without a link, looked like a link that
was missing. They chose, on images of the demo: the word and the frame.

18. **A word, a sign and a frame, never a colour.** A lead is `◆ LEAD` in a double frame, on
    the widest card. A mission is `▣ MISSION` in a single frame with square corners. A worker
    has no word and a light frame with round corners. A session on its own has a frame of
    dashes: it must not look like a worker. Colours keep what they said: the state, who waits,
    and the agent ([0062](0062-one-colour-per-agent.md)).
19. **The name before the word.** On a narrow card the word leaves first and the sign stays;
    the state gives way as in point 13. At 80x24 a mission is `▣` and its whole name.
20. **Selected.** A mission, a worker and a session on its own take the thick frame, as
    before. A lead keeps its double frame, in the colour of the selection: its shape is what
    says it is the lead. A selected lead and a selected mission are therefore never alike.
21. **The same signs everywhere**: the rail, the list, the overview, the zoom, the drawing of
    the help. Windows keep their own double frame ([0060](0060-one-frame-for-every-window.md)):
    theirs has a title written on a ground, and the screen behind is faded.
22. **What nobody leads is set apart, and says so.** When there is a lead, the missions it
    does not lead come after its own on their side, under the heading `Without a lead`; the
    sessions on their own are under `On their own`. A heading is one faint row above the
    first card, with a blank row before it when rows are free, at every size, on the cards and
    on the overview. With no lead at all, no mission is said to be without one. The detail of
    such a mission or session says who started it and that `L` puts it under a lead.
    This orders the branches of a side: a mission keeps its side
    ([0055](0055-the-tree-is-a-tree-at-every-level.md)), but on that side those of a lead are
    first, so one that loses its lead moves down once.
23. **The head of its bird, on one line.** Three characters at the start of the first line of
    a card: nape, eye and beak, in the coat, the scarf and the cap of `UiAgent.plumage`, and
    in nothing else. It never moves and says nothing of the state. It is absent without true
    colours and on a card too narrow, where the line keeps its text. The person chose it over
    a picture on two or three lines, which took a line from every card. It is not in the rail
    nor in the list: four columns there are four characters of a name.
24. **The headings of the rail are lines.** `LEADS`, `MISSIONS` and `ON THEIR OWN` can be
    selected: `←` on an agent goes to its heading and folds it, `→` or `↵` opens it, a click
    on it turns it. Before, a section folded while the selection was elsewhere could not be
    opened again.

## Consequences

- The Journal and the worktrees can no longer be read beside the tree.
- A permission took one key from a card (`y`). It takes three: `M`, `1`, `Enter`.
- `1` to `5` have to be unlearned. The tree says so when one is pressed.
- When missions at rest are reduced, one that wakes up pushes the ones under it down. This is
  the only case where a card moves without someone coming or going.
- Twelve missions with 15 agents fit in 200x56. In 120x40 the tree scrolls, and the list shows
  more of them.
- A single mission leaves one side of the trunk empty, as on the oak.
- The side of a mission is no longer private to the birds: it needs a small record of its own, by
  the key of the mission, read and written by both screens.
- One plan of rectangles and links is read by the drawing, the arrows, the points and the
  scrolling.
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
- **The trunk on the left**, missions one under the other in the order of the rail: easier to read
  from top to bottom, but further from the birds. The person chose the middle.
- **Both trees and a key to go from one to the other**: two drawings to keep, one key more.
- **The lead at the foot of the trunk**, the tree going up: whoever leads is higher, on the oak
  and here.
- **Cards that grow when something runs**: each start and end of a command would move the tree.
