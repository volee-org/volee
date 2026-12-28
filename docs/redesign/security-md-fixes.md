# Texts to correct without waiting for the site

The facts and their proofs are in [facts.md](facts.md), section 1: "F1" is its
line 1. Nobody found a security defect: the code is not at fault, the sentences are.

| File | Where it stands |
| --- | --- |
| SECURITY.md, README.md | Done on the branch `docs/correct-safety-promises`, from 0.27.0. No pull request yet: it waits for a yes |
| docs/src/introduction.md | After 0.28.0, which rewrites the same paragraph. The text is below |

## What reading the code a second time changed

The first draft of these corrections was itself wrong or incomplete. To remember
when writing the new pages:

- A local branch is also deleted when what volee had just made it for did not
  start, not only a mission's.
- Files that git ignores keep a worktree, but not those in a folder whose name is one
  builds use: judged by the name alone.
- Work not proven merged can be set aside: the worktree goes, the branch stays.
- Keys reach an agent in INSERT only (ADR 0064).
- Ignored files are copied into a new worktree, and a secret whose name does not say
  so is copied too.
- "Never a high risk" depends on the person's own `risk` rule.
- Closing a mission also stops the programs its agents left, and volee stops on its own a
  copy Claude Code started instead of resuming a session.
- The rules of a repository nobody trusted can still skip the review, and say what is
  finished.
- "By you, never by an agent" holds against an agent that oversteps, not against a
  program built to pass for the person: say it before the list.

## The sentence that depends on the version

In 0.27.0, volee judges an ignored folder by its name when it removes a worktree. A
later version (0.28.0, else 0.29.0) is to ask for a file beside it that shows a build
makes it again, as it does to free the disk. **Rule: publish the sentence of the version
that is out on the day the pull request opens.** Read the code of that version first:
the names and the files below are those `git/builds.rs` uses today.

SECURITY.md, 0.27.0:

```text
  - A file git ignores keeps it too, unless you agree to lose it or its name is one
    that builds use (`target`, `node_modules`, `build`, `out`, `dist`, `coverage`...).
    volee goes by the name: do not keep files of your own under one of these.
```

SECURITY.md, after:

```text
  - A file git ignores keeps it too, unless you agree to lose it or it is in a folder
    that a build makes again: a known name, with the file that makes it again beside it
    (`target` with `Cargo.toml`, `node_modules` with `package.json`...).
```

The security page, after, in "It never forces the removal of a copy":

```text
  Files that git ignores do too, unless you accept to lose them, or a build makes them
  again: volee looks for the file that shows it, such as `Cargo.toml` beside `target`.
```

```text
  retient. Les fichiers que git ignore aussi, sauf si vous acceptez de les perdre, ou si
  une compilation les refait : volee cherche le fichier qui le montre, comme `Cargo.toml`
  à côté de `target`.
```

## docs/src/introduction.md (F3, F4, F5)

Read again when 0.28.0 is out. The paragraph to replace starts with "The daemon
never starts an agent, never holds a terminal" and ends with "send themselves."

```text
The daemon never starts a new agent, never holds a terminal and never types into
one. It starts again an agent it stopped to [change its
settings](guide/interface.md#the-settings-of-an-agent), or to hand it a message or
a report. An agent starts when you, or one of your agents, ask. The only keys volee
ever relays are the ones you type in a
[conversation](guide/interface.md#the-live-view), once you have chosen to write.

It does write to agents, and that may wake a resting one: what you write, a fix
request included; what an agent writes to one under it; a short report to the
agent above one that ends, fails or asks ([ADR
0030](adr/0030-reports-to-the-parent.md)); the next action of a mission, with one
reminder; and short notices, such as the role you gave it or a file that two
workers change.

volee has no server and sends nothing itself. But it runs `claude`, git and `gh`,
which do, with your accounts, and sometimes without being asked each time: to
describe an agent in one line, to review finished work, to look up pull requests.
[Configuration](guide/configuration.md) says how to turn the first two off.
```

## In other pages

F6, F7, F8, F10, F12, F13, F14 and F15 are in git, environment, overview,
claude-code, installation, configuration and getting started. Two could cost a reader
something: F14, the uninstall steps leave the installer's traces; and F15, automatic
reviews are **on** when `config.lua` does not say. The new pages say both. If the site
waits, a second small pull request can take them.
