# 0081. What the session of the guided start reads is enforced by a hook of volee

- Status: Accepted on 2026-12-30: the person accepted its content, and it ships in 0.32.0.
  Replaces one point of [0021](0021-guided-start.md) ("What that
  session reads is asked of it, not enforced"), and adds one caller to the hidden
  `volee hook` command of [0022](0022-agents-hooks-at-account-level.md). The fallback is the
  one of [0009](0009-lua-config-and-rules.md): when volee cannot tell, the answer is the
  safest one.
- Date: 2026-12-29

## Context

The guided start opens a Claude Code session that finds the person's projects (ADR
0021). Until 0.31.0 volee gave it rules of Claude Code: the marks of a project allowed
without a question, keys and settings refused. The screen said, rightly, that this was
asked and not enforced:

- the `allow` rules of the person's own settings are added to volee's, so a person who
  allows `Bash(cat:*)` for their daily work allowed it for this session too;
- a refused `Read(...)` holds for `cat`, `head`, `tail` and `sed`, not for a search of a
  whole folder nor for a script that opens files;
- on macOS and Linux the default tools hold no Glob and no Grep: "Claude searches with
  find and grep through the Bash tool instead"
  (<https://code.claude.com/docs/en/tools-reference>), so a search of contents is one
  command away;
- every MCP server of the person was loaded in it.

Read in the pages of Claude Code on 2026-12-29 (2.1.358 on the machine), and each is what
the decision leans on:

- "A hook that exits with code 2 stops the tool call before permission rules are
  evaluated, so the block applies even when an allow rule would otherwise let the call
  proceed" (<https://code.claude.com/docs/en/permissions>).
- A hook that fails, does not start or does not answer lets the call go on, unless it
  is "a hook with its `onFailure` field set to `"block"`", which "requires Claude Code
  v2.1.295 or later" (<https://code.claude.com/docs/en/hooks>). volee asks for 2.1.330.
- "PreToolUse hook decisions don't bypass permission rules": a deny rule still blocks
  what a hook let through (<https://code.claude.com/docs/en/permissions>).
- `--tools` "restricts the session's built-in tools to the ones it names"
  (<https://code.claude.com/docs/en/tools-reference>).
- `--settings` gives settings "for one session only"
  (<https://code.claude.com/docs/en/settings>).

## Decision

**What this session does without the person is a closed list, held by volee, and
everything else is refused**, whatever the settings of the person allow.

1. **Four tools.** `--tools=Bash,Read,Glob,AskUserQuestion`. No MCP server is loaded
   (`--strict-mcp-config`), and its settings deny `mcp__*`.
2. **A `PreToolUse` hook of volee, for this session only.** It is in a settings file of
   volee's state directory, beside the instructions of the session, given with
   `--settings`: nothing is written in a settings file of the person. It has no matcher,
   so every tool call goes through it, and `"onFailure": "block"`, so a hook that
   crashes or does not answer blocks the call. The command is `volee hook reads <home>
   <the words the session runs volee with>`. It asks nothing of the daemon, reads the
   call on its standard input and leaves with 0 to let it go on, or with 2 and a reason
   to block it. The rule itself is pure and lives in `volee_setup::reads`.
3. **What it lets through**, and nothing else:
   - the two commands of volee, alone on their line: `setup --detect --json`, word for
     word, and `propose` with its arguments;
   - a plain `ls`;
   - a command is "plain" when it is words only, quoted or not: a pipe, `;`, `&`, a
     redirection, `$`, a backquote, a parenthesis, `#` or a line break refuses it,
     inside double quotes too, and a variable set in front of the command makes it
     another command;
   - Glob with a pattern and a folder under the home, with no `..`;
   - Read of a mark of a project (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `README*`,
     `.git/HEAD`, `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`), judged on
     the file the path leads to once every symbolic link is followed: it must be a file,
     under the home, outside `~/.claude`, `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.config`
     and `~/Library`, and bear the name of a mark;
   - a question to the person.
4. **It refuses, it does not ask.** A call outside the list is blocked, and the session
   is told why and told to say it to the person. The person who wants more has `m`
   (the step by hand) and a session of their own. A payload volee cannot read, a tool it
   does not know, a path that does not exist: refused.
5. **The walls behind it stay.** The empty folder of volee's own the session starts in
   (ADR 0021), the manual permission mode, the edit tools taken away, and the closed
   list of Claude Code rules (`Read(~/.ssh/**)` and the like). What the hook lets
   through still meets them.
6. **The words say only what holds.** The instructions of the session, the screen of
   the AI step, `SECURITY.md` and the guide say that it is enforced, and name what stays
   open.

### What stays open, and is said before the person accepts

- The names of files and folders are seen: `ls` and Glob run anywhere they are asked.
- A mark is read whole. A secret written in a `README` or a `package.json` is read.
- Settings imposed by an organisation can turn hooks off, or allow only theirs. volee
  cannot see that from outside the session.
- Between the look of the hook and the read, a file can be swapped for a link by
  another program of the person. volee does not defend against the person's own
  programs.
- What the session reads goes to the model, as in any session.

## Consequences

- A person's wide `allow` rules no longer count in this session, and neither do their
  MCP servers.
- A project outside the home is not read by the session: the person adds it by hand.
- The session can no longer look at the running programs (`ps`): sessions of other AIs
  are proposed a role only when the detection shows them.
- Whether Glob is given when `--tools` names it on macOS is not known: the instructions
  name `ls` as the other way, and both pass the hook.
- An older volee would run `hook reads` as a hook of an earlier version, in silence and
  with success. The session and its hook are started by the same program, so the hook
  is the one that knows the rule.

This record is accepted; real sessions have still to prove what follows. Owed, on the code as written:

1. the journey `setup-read-refusal`, extended: started from the home of the trial, an
   ordinary file there, a wide `allow` rule in the settings of the trial; red on 0.30.0,
   green here; proved by the transcript and the hooks, never by the words of the model;
2. the cases of the design: an ordinary file read by Read, by `cat` with and without
   `Bash(cat:*)` allowed, and `grep -r` on a folder that holds a fake `.env`;
3. whether the session has Glob, and whether `--tools` and `--strict-mcp-config` start
   as written, in the background too;
4. whether a block of the hook is shown to the person or only to the model;
5. that volee's own hooks of the account still follow the session.

Proven without a session: the rule on real files and links
(`crates/volee-setup/src/reads.rs`), the arguments and the settings of the session
(`crates/volee-tui/src/launch/setup.rs`), and the command as Claude Code runs it
(`crates/volee-cli/tests/reads_hook.rs`).

## Alternatives considered

- **Start it without the person's settings** (`--setting-sources`). It would also drop
  volee's own hooks of the account, so the session would no longer be followed, and the
  connection settings some people keep there.
- **Answer `deny` in JSON.** It blocks too, but only the exit code is written to win
  over an allow rule.
- **Ask instead of refusing.** A newcomer answers yes to a question they cannot judge.
  The step by hand is the way to read more.
- **More deny rules.** A rule names a tool and a path; a command that opens files is
  neither.
- **A sandbox of the system.** It differs by system and by version; the hook is the
  same everywhere Claude Code runs.
- **Allow `grep` and `find` on names only.** Telling a search of names from a search of
  contents means reading every option of two programs. `ls` and Glob give the names.
