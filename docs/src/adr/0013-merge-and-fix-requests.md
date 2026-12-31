# 0013. The daemon merges, and a fix request reaches the agent through Claude Code

- Status: Accepted. What volee may send, and who may ask for it, is superseded by
  [0051](0051-writing-to-an-agent.md). What a merge reads before it goes is completed by
  [0083](0083-an-act-reads-again-before-it-acts.md).
- Date: 2026-11-22

## Context

From a finished change the person wants to merge, to ask for a fix, or to open
a file. A merge changes a repository, so it needs evidence
([0006](0006-delivery-evidence.md)). A fix request has to reach an agent that
runs in a terminal volee does not own, and volee types into no terminal
([0015](0015-launching-and-proposing.md)).

## Decision

### Merge

- The person confirms, the daemon merges (or a lead asks for it, when the
  person told it to: [0036](0036-the-lead-merges-and-tidies-on-request.md)). A repository whose `origin` is on a
  forge gets its pull request merged through `gh` (a draft is marked ready,
  with the repository's `merge` method or the first one it allows). Any other
  gets a merge commit into its base in the main checkout, which must have the
  base checked out and be clean. Nothing is forced, no branch is deleted.
- The merge names the commit the person read: it is refused if the branch
  moved since, on the forge too (`--match-head-commit`), and if the pull
  request goes into another base than the one shown.
- The merge is checked afterwards. "Not merged, nothing changed" is said only
  when nothing did; otherwise volee says that the merge is not confirmed, and
  what to look at.
- **Automatic merge is opt-in per repository.** It happens when the rules say
  `auto_merge` (never at high risk) and the repository is listed in
  `auto_merge_repos` of the personal rules file, once per tip, and the journal
  says it was a rule.
- **An automatic merge waits for the checks** (since 0.31.0; before, it ignored
  them). It is held to what a lead is
  ([0036](0036-the-lead-merges-and-tidies-on-request.md)):

  | The checks of the pull request | A rule | A lead | The person |
  | --- | --- | --- | --- |
  | pass, read twice, or there are none | merges | merges | merges |
  | pass, read once | waits | merges | merges |
  | fail | refused | refused | merges |
  | still run | waits | refused for now | merges |
  | not known yet | waits | refused for now | merges |
  | not read | refused | refused | merges |

  A rule that waits looks again once a minute, and at nothing else: this is not
  its one try, and the Journal has no line until there is a result, except one per
  commit, of the kind `wait`, when the checks pass a first time. Each look
  judges everything again (the rules, the agent, the tip). A refusal is the one try,
  and the Journal says why. The person merges what they read, and the forge's own
  rules still apply.
- **What was not read is not "no checks".** An answer without the list of checks,
  or with one volee does not understand, is "not read".
- **An empty list is not "no checks" at once.** The host takes a moment to write
  down the first check of a commit. Until volee has seen the pull request at that
  commit for **two minutes**, an empty list is "not known yet"; if it is still empty
  after that, there are none, so a project without checks is only delayed. Checks are
  normally listed within seconds: two minutes leave room for a slow host.
  The time is counted from the first answer of the host that showed that commit in that
  pull request, on this machine's steady clock. The commit was there by then, so
  volee may wait too long, never too little. The date in a commit is that of whoever
  made it, before any push, and a date from the host would be compared with a clock
  that may be wrong. It is kept in memory: a daemon that restarts counts again.
- **For a rule, checks that pass count once they were read twice**, at least a minute
  apart, with the same list (their kinds and names). Checks are not all listed at the same
  moment, and the first one may pass before the next is there. A list that changed, a
  check that runs, or a new commit starts again. Nobody looks at that merge, so in doubt it waits.
- **Checks the host requires need nothing more.** `gh pr merge` refuses a pull request
  the policy of the branch blocks, unless it is given
  [`--admin`](https://cli.github.com/manual/gh_pr_merge), and with a merge queue it
  leaves the merge to the host. volee never gives `--admin`, so it does not read which
  checks are required.

### A fix request

The text starts by saying it comes from the person, through volee, then the
request, then a short nonce. The session is read again when it is sent.

1. **A live session** gets one JSON line on its own Unix socket
   (`/tmp/cc-socks/<pid>.sock`). The socket is Claude Code's documented
   cross-session messaging; the line's schema is not documented, and it is kept
   in one function. The socket must belong to the person and be closed to
   others.
2. **A stopped session** is resumed in the background with `claude --bg
   --resume <session id> "<text>"` and no other option, from its own
   directory. If Claude Code starts a copy instead, volee stops the copy and
   tries again.
3. **Never** a resume of a live session, and never keys typed into a terminal.

A write is not a delivery: volee confirms by the transcript or by the agent
turning to work, and otherwise says "not delivered" and offers the text to
copy.

### Editors

Editors come from `config.lua`, else from the personal rules file, else
`nvim`; never from a repository. The command is split into words before the
placeholders are filled, so a path never reaches a shell, and the file must
stay inside the agent's worktree.

### The journal

Every action writes one line: what, on which branch and tip, whether it
worked, by hand or by a rule. It is the only place an automatic action is
visible.

## Consequences

- A change of Claude Code's socket line shows as "not delivered", never as a
  silent loss.
- Over the socket the model is told the message comes from another session; a
  small model may hold back a request that contradicts its task.
- A forge merge needs `gh` signed in.
- A check that never ends keeps a rule waiting, one question a minute, until the
  person merges or the branch moves.
- Checks that failed and pass when run again are not merged by the rule: the person
  does it.
- For a lead, a first check that passes before another one is listed still reads as
  passing. The person asked for that merge, and can look at the pull request.
- A check that is listed for the first time more than a minute after all the others
  passed is not waited for, by a rule either, unless the host requires it.
