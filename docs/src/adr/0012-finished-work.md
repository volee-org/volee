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
  or unreadable file leaves the screen with what git and the hooks know.
- **The plan says where it comes from**: the agent's task list, a plan-mode
  plan, or, as a last resort, numbered steps of the prompt, labelled as what
  was asked and not as what was done.
- **Open points say who noticed**: what the closing message admits, unfinished
  steps, a failed last test run, source changed with no test run recorded,
  uncommitted changes.
- **The diff is read in the person's own tool** (`delta` by default); volee
  draws none.

## Consequences

The screen is short, and keeps working when the transcript format changes. A
summary is only as good as the message the agent ended with.

## Alternatives considered

- **Ask a model to summarise the change.** More cost and one more thing that
  can be wrong between the person and the diff.
- **A diff viewer of volee's own.** A large part to build for something the
  person already has.
