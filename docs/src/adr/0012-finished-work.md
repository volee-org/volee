# 0012. Finished work is read from git first and the transcript second

- Status: Accepted
- Date: 2026-11-22

## Context

A finished card opens into a screen that lets the person decide how much to
read before merging. Git knows exactly what changed. The transcript of the
session knows why and how, in a format of Claude Code's own that changes
between versions.

## Decision

- **Git is the truth, the transcript is commentary.** The files, the counts
  and the commits come from git. The transcript adds the agent's closing
  message, the plan it followed, what it says it left and whether tests ran.
- **One tolerant reader** (`transcript.rs` of the daemon) is the only code
  that knows the format. A line it does not understand is skipped; a missing
  or unreadable file leaves the screen with what git and the hooks know. It also
  reads whether the last turn was cut, which no hook says
  ([0065](0065-an-agent-never-waits-in-silence.md), point 12).
- **The same reader gives the last messages of an agent** (since 0.31.0), as they
  were written, when the person asks for them in an open interface. The answer is
  bounded and says what it left out; volee keeps nothing of it and never logs it.
  An agent or a command is refused.
- **The plan says where it comes from**: the agent's task list, a plan-mode
  plan, or, as a last resort, numbered steps of the prompt, labelled as what
  was asked and not as what was done.
- **Open points say who noticed**: what the closing message admits, unfinished
  steps, a failed last test run, source changed with no test run recorded,
  uncommitted changes.
- **The diff is read in the person's own tool** (`delta` by default); volee
  draws none.
- **What an ended agent left stays to read until it is proven in its base**
  (since 0.23.1). Its commits often go in through another branch, a release
  squashed on the forge, which neither the history nor its own pull request
  says. The proofs of Worktrees serve here too: its tip or its changes are in
  the base, or a merged pull request holds its commits, taken in or replayed,
  and not taken back there. So does a pull request of exactly these commits
  merged into the default branch, whatever branch they started from: they were
  released, which is enough to leave the list and never to delete. That volee made the branch matters only to delete
  it ([0035](0035-closing-deletes-proven-branches.md)), so it is not asked. A
  closed mission proves nothing. A guessed base, a forge that does not answer
  or uncommitted changes leave the work to read. A proof holds while the tip
  is the same and the branch it landed in, its base or the default branch, only
  goes forward, here or on `origin`, where it was proven. It is kept in `landed.json` of the state directory: the forge
  lists its last hundred merged pull requests, so an old proof could not be
  found again. A file that is missing or broken proves nothing. Proofs are looked for one at a
  time, beside the reading of the agents, which never waits for them; the lack
  of one is kept five minutes, and an hour while neither the base nor the merged
  pull requests changed. One search looks at pull requests for five seconds at
  most, the next one goes on where it stopped, and for replayed commits in the thirty newest.
- **An ended agent whose worktree is gone has no work to read**: what git says
  of the directory it was launched from is not about it. Only when its hooks
  never came from anywhere else: a session of the main checkout that went into
  a worktree since tidied may have left commits where it started.

## Consequences

The screen is short, and keeps working when the transcript format changes. A
summary is only as good as the message the agent ended with.

## Alternatives considered

- **Ask a model to summarise the change.** More cost and one more thing that
  can be wrong between the person and the diff.
- **A diff viewer of volee's own.** A large part to build for something the
  person already has.
