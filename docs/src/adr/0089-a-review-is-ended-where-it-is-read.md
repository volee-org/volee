# 0089. A review is ended where it is read

- Status: Proposed. Builds on [0086](0086-the-work-is-read-as-a-pull-request.md) (the
  reading, its file per branch, the two-step sending of remarks) and on
  [0013](0013-merge-and-fix-requests.md) (the merge and its confirmation). Changes one
  line of 0086, "What volee leaves to others": an approval is no longer left to the
  forge, since volee now keeps the person's own.
- Date: 2027-01-01

## Context

In 0.33.0 a reading has no end. The person reads a change, marks files read, and then
leaves the window: nothing says "I read this and have nothing to report". The work
leaves To review only by "seen", a mark the interface keeps for itself in `view.json`,
which says nothing of what was read and is lost on another interface. A merge is asked
from another place, and the remarks leave from a third.

The person asked for one key in the review window that ends the review, with three
choices: nothing to report; nothing to report and merge; send my remarks. Files that were
not read are said, and never refuse a choice. When the branch moves after an approval,
the work comes back.

## Decision

**The person ends a reading where they read it, and volee keeps what they approved: one
commit.**

1. **An approval is of one commit**: the tip the person read. volee keeps it in the file
   of the branch (`reviews/<sixteen hexadecimal digits>.json`, ADR 0086) under
   `approval`: the commit, when, and how many files were marked read of how many there
   were to read at that moment (the folded groups left out, as in "3 of 12 files read").
2. **Files not read are said, never refused.** The answer to the approval says "2 of 5
   files were not read", and a file edited in the worktree and not committed is said the
   same way, before the choice and after it (point 5).
3. **Only the person approves, and only they take it back.** The daemon asks who calls,
   by the same proof as for a read mark: an agent is refused, and so is a caller it
   cannot tell from one. No setting lets a lead approve.
4. **The tip is given with the approval**, as with a merge: the daemon refuses when the
   branch is no longer at the commit the person read, and changes nothing. **Only
   finished work is approved**: what is approved is a commit, and the commit of an agent
   still at work is moving. It is refused with that reason in one line, and so is the work
   of an agent the list does not show. Taking an approval back is allowed at any time.
5. **A branch that moves does not erase the approval; it outdates it.** volee answers
   "approved at 4f1c2ab" while the branch is at that commit, "approved at 4f1c2ab, 1
   commit since" after, and "approved at 4f1c2ab, which the branch no longer holds" when
   the history was written again. The person approves again, or takes it back.
   **What is edited beside the commits is approved as it is, and said beforehand.** A
   file the agent forgot to commit is common. At first such a file brought the work back
   whenever it was edited, so a person who chose "nothing to report" knowing it saw the
   work come back at once, each time: the fact was right and the use was wrong. Now the
   tree names these files before any choice (the first five, "and N more"), and says
   whether a work approved now would leave To review. The person who approves knowing it
   is obeyed: the approval keeps, beside the commit, each of these paths with the name
   git gives its content (`git hash-object`), never the content. Tracked files that
   changed and untracked files count, as `git status` shows them; ignored files do not.
   The work comes back when the commit moves, or when what is not committed is no longer
   that: "app.py changed since you approved", "1 more file edited and not committed",
   "app.py is no longer edited". **What volee cannot keep is not promised**: more than 50
   such files, more than 8 MiB of them, or a git that does not answer. The tree then
   says, before the choice, that the work will stay in To review and why, the approval is
   still written, and the work waits. An approval written before this kept nothing: it
   still loads, and anything not committed makes its work wait, as it did (ADR 0086,
   point 13). The merge keeps its own guards, unchanged. **A branch that
   is gone**: when its base holds the approved commit the work landed as approved and does
   not wait; when it does not, or when git does not answer, volee says that it cannot say
   where the branch is, and the work waits. **A doubt never makes a work leave To
   review**, and an approval never vanishes from what is shown because git failed once: a
   file of the review that cannot be read is said too.
6. **The daemon says whether a finished work waits in To review**, and why
   (`UiAgent.to_review`): approved at its tip, it does not; moved since, it does again,
   "back in To review: 1 commit since you approved 4f1c2ab". An interface no longer
   works this out.
7. **The three choices are three calls that exist**:
   - *nothing to report*: `change.approve`;
   - *nothing to report and merge*: `change.approve`, then the confirmation and the call
     of today (`work.merge`, with the same tip). The approval is kept first, so that a
     merge that is refused leaves it;
   - *send my remarks*: `change.send`, asked twice (ADR 0086). It approves nothing.
8. **From a shell**: `volee review <agent> --approve` and `--approve-back`. The tree
   (`volee review <agent>`) says what is approved and where the branch is against it.

### Beside "seen"

"Seen" (`x` in To review, `view.json`) stays as it is in this step. The two say different
things and live in different places:

| | Approved | Seen |
| --- | --- | --- |
| Says | "I read this commit and have nothing to report" | "take this line away" |
| Kept by | the daemon, with the branch | one interface, by session |
| Holds until | the branch moves | the numbers of the work change |
| Who | the person only, proven | whoever holds the keyboard |

An interface shows a finished work in To review when the daemon says it waits and it was
not marked seen. "Seen" can go once the window has the key that ends a review: a work
that is read and has nothing to report is approved, and one the person does not want to
read is "kept for later". That is a later decision, with the screens.

## Limits

- An approval is the person's word, not a proof. The proof of the check (ADR 0079) is a
  fact beside it and says nothing of what was read.
- It is of one commit, and of what was edited beside it at that moment, by the name of
  its content only: volee cannot show later what that content was, only that it changed.
  A file edited and put back exactly as it was holds the approval again.
- It is kept on one machine, for one person, as marks are. It is not posted to a forge.
- A commit that only changes its message is another commit: the work comes back. volee
  compares commits, never contents, so that "approved at" always names what was read.
- The count of the commits since is read from git when the list of the agents is built,
  for the branches that have an approval and whose work is finished: one small file per
  finished work, and two or three git commands per approved branch. When git does not
  answer, nothing is said of the approval, and the work waits.
- A volee of 0.33.0 that opens the file keeps `approval` and writes it back: it is one of
  the fields it does not know (ADR 0086). What a newer volee adds inside `approval` is
  kept the same way. The database and its schema do not change.
- The file of a branch that is gone or merged is removed after thirty days, as before,
  and its approval with it.

## Consequences

- One field more in the file of a branch, two calls on the socket (`change.approve`,
  `change.approve_back`), two fields on the line of an agent (`approved`, `to_review`),
  one on the tree of a change (`approved`).
- To review will be decided in one place, and is not yet: the daemon says it
  (`to_review`), and **the interface of today does not read it**. It still lists by
  `finished` and "seen", as an older one does. It reads `to_review` with the screen of To
  review, a later task: until then an approval changes what `volee review` and the socket
  say, not the list on screen.
- A merge does not need an approval, and an approval merges nothing: what volee merges by
  itself still rests on the proof of the check and on the settings (ADR 0079), never on
  this.

## Alternatives considered

- **Take the approval away when the branch moves.** Simpler, and the person loses "what
  did I approve, and how much came after". The commit last approved is also the natural
  start of "what changed since my last reading" (ADR 0086, point 6).
- **Compare contents, not commits** (an approval holds while the tree of the commit is
  the same). A rebase with no change would keep it. It names a tree nobody ever sees, and
  the merge is asked with a commit.
- **Refuse while files are unread.** The person asked for the opposite: a change of a
  thousand generated lines is approved by reading what matters.
- **Keep it in the database.** ADR 0086 keeps the reading of a branch in one file beside
  it, so that going back to an older volee needs nothing. The approval is part of that
  reading.
- **Let a lead approve for the person.** It would be the lead's opinion under the
  person's name. A lead may merge what is under it when the person lets it (ADR 0036),
  and that stays a different act.
