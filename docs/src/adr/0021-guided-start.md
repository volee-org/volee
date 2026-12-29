# 0021. The guided start writes nothing the person did not agree to

- Status: Accepted, partly replaced by [0023](0023-neutral-detection-of-ais.md) and the guided start of 0.19 (below)
- Date: 2026-12-15

## Context

To be useful volee needs to know which repositories matter and to have its
hooks in them, and both mean writing files. Someone who has just installed it
does not yet know what a lead or a mission is. A setup that asks twenty
questions, or writes by itself, loses them or their trust.

## Update (0.19)

Replaced: the proposal with a line per repository and the hooks written in
each repository's `.claude/settings.local.json`; `+ add a path`; a
`config.lua` that lists repositories. Kept: nothing is written without the
person's `↵` then `y`, and volee never rewrites an existing `config.lua`.

The guided start is now, like the first screens of a terminal that migrates
your setup: the colors, two or three simple choices (connect the AIs found
at the level of the account with `volee agents setup`, the automatic AI
review), then an AI of the person's choice that finds the projects. volee
opens a session of that AI (only Claude Code in 0.19, the others are named),
gives it what the detection found, and follows it; the session proposes each
project with `volee propose` and the person runs it. `config.lua` holds only
the person's choices (never a list of projects); projects are in `repos.json`.
A person with no AI ticks the projects volee saw (`m`). No key leaves a
project out of the hooks: there is none per project any more, and unticking a
project in the list is enough.

The session starts in an empty folder of volee's own, `first-start` in the state
directory, and no longer where the person typed `volee`: Claude Code reads the
folder it starts in without asking, and asks once per folder whether it is trusted.
In its background it has no terminal to ask in and does not start. volee then shows
what it said, whole, matching none of its words, and opens nothing by itself: `t`
opens `claude /exit` there, in a terminal of volee's own, the person answers, and the
session starts once they close it. volee never answers for them and never writes
`~/.claude.json`.

## Decision (0.18, where not replaced above)

- The first run without a `config.lua` opens the setup once: it looks, shows
  what it found, proposes, and writes only what the person agreed to.
  Looking is read only.
- The proposal is short: a `config.lua` when there is none, the colors chosen
  on the step before, the automatic AI review, and the hooks of each
  repository. Every repository is a line of its own, ticked only where a
  session runs or where the person typed its path. volee never rewrites an existing
  `config.lua`: repositories added later go to `repos.json`, a file volee
  owns, and `config.lua` wins over it.
- No base branch is written: the one rule of
  [0018](0018-base-of-a-branch.md) finds it, and a written guess would become
  a fact.
- The same setup can be done by a Claude Code session (`volee setup`), in
  manual permission mode, without editing tools, which proposes each change
  with `volee propose` ([0015](0015-launching-and-proposing.md)). That session
  alone runs `volee propose` and `volee setup --detect --json` without being
  asked, by two rules given with `--allowedTools`: one reads and the other only
  types, so the person's Enter is the agreement. Nothing is written in a
  settings file, and any other command, also one chained to these, still asks.
- What that session reads is asked of it, not enforced. volee allows it the marks of a
  project without a question and refuses it keys, credentials, `.env` files and
  `~/.config`, with rules of Claude Code. Those rules do not cover every command (a search
  of a whole folder), Claude Code reads the folder a session starts in without asking, and
  the rules of the person's own settings are added. So the screens say: volee asks it to
  read only the marks of projects, nothing prevents it from reading more, and `m` does the
  step with no AI. A real wall is still to do.
- `volee demo` shows the interface on invented data, with no daemon, no Claude
  Code and no cost, and says it is a demo on every screen.

## Consequences

The first minutes cost a few keys and can be undone. The files volee writes
are few and known: `config.lua` once, `repos.json`, and the hooks in the
settings file of each repository chosen.

## Alternatives considered

- **Configure by documentation only.** Most people would never add the hooks,
  and see a tool that shows nothing.
- **Write the hooks in the person's global settings.** One step, for every
  session of the machine, in a file the person owns.
