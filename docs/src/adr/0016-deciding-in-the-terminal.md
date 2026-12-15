# 0016. Deciding in the terminal is guarded against accidents

- Status: Accepted
- Date: 2026-12-14

## Context

A key press is quicker than anything else, and easier to send by mistake:
typed while looking elsewhere, pasted, or meant for the screen that was there
a moment before.

## Decision

- No key decides during the first half second a request is under the cursor.
- A permission whose command is not whole on screen is opened, not allowed.
- Text pasted into the interface is text, never a key.
- A merge is confirmed, and names the commit the person read.
- Actions that remove or end something (a worktree, an agent) are confirmed
  and say what will happen.
- A held question is extended while its answer is typed
  ([0010](0010-held-permissions-and-questions.md)).

## Consequences

An intentional decision costs at most half a second more. An accident needs
two mistakes.
