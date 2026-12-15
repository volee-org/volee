# Decisions

volee records its significant design decisions as architecture decision
records (ADRs), in the [MADR](https://adr.github.io/madr/) style. An ADR is
never edited after it is accepted: a later ADR supersedes it.

| ADR | Decision | Status |
| --- | --- | --- |
| [0000](0000-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0001](0001-agent-identity.md) | An agent is a unit of work, not a pane or a process | Accepted |
| [0002](0002-harness-owns-processes.md) | The harness owns agent processes | Superseded by v2 (was: Superseded by 0019) |
| [0003](0003-daemon-and-event-log.md) | A daemon with an event log is the single source of truth | Accepted |
| [0004](0004-sources-and-reconciliation.md) | Hooks, harness listing, git and forge are reconciled into one model | Accepted |
| [0005](0005-harness-neutral-agent-protocol.md) | Agents talk to volee through MCP and the CLI | Accepted |
| [0006](0006-messaging.md) | Typed, threaded messages delivered through documented hooks (amended by 0031) | Accepted |
| [0007](0007-missions.md) | Missions are run by a supervisor program and a coordinator agent (amended by 0032 and 0033) | Accepted |
| [0008](0008-multiplexers-are-optional.md) | Multiplexers are optional location adapters | Accepted |
| [0009](0009-tui-architecture.md) | The TUI follows the Elm architecture with one keymap table | Superseded by v2 (was: Accepted) |
| [0010](0010-git-access.md) | Git is read through the git CLI behind a trait | Accepted |
| [0011](0011-safety-and-delivery-evidence.md) | Destructive actions require delivery evidence (amended by 0032) | Accepted |
| [0012](0012-language-license-and-scope.md) | Rust, dual MIT/Apache-2.0, Unix first | Accepted |
| [0013](0013-worktrees-live-in-their-repository.md) | Agent worktrees live in their repository | Accepted |
| [0014](0014-agents-of-other-harnesses-join-through-mcp.md) | Agents of other harnesses join through MCP | Accepted |
| [0015](0015-tuios-location-adapter.md) | tuios is the first location adapter (amended by 0030) | Accepted |
| [0016](0016-what-a-failed-launch-left-untouched.md) | Reuse or tidy what a failed launch left untouched (refines 0011) | Accepted |
| [0017](0017-setup-commands-for-new-worktrees.md) | Setup commands prepare a new worktree before its agent starts | Accepted |
| [0018](0018-panes-that-show-background-sessions.md) | A pane that shows a background session is its preview | Superseded by 0023 |
| [0019](0019-a-host-process-holds-each-agent-terminal.md) | A volee-host process holds each agent's terminal (supersedes 0002) | Superseded by v2 (was: Accepted) |
| [0020](0020-libghostty-vt-emulates-terminals.md) | libghostty-vt emulates every terminal volee reads | Superseded by v2 (was: Accepted) |
| [0021](0021-take-over-watch-and-the-wall-of-screens.md) | Take over with `a` or `volee attach`, leave with Ctrl+Q, watch on a wall | Superseded by v2 (was: Accepted) |
| [0022](0022-harness-profiles.md) | A profile per harness says how to launch, resume, find and read it (amended by 0029) | Superseded by v2 (was: Accepted) |
| [0023](0023-every-agent-on-the-machine.md) | volee shows every agent on the machine, and adopts the ones it did not start (supersedes 0018; amended by 0027, 0029 and 0030) | Superseded by v2 (was: Accepted) |
| [0024](0024-agents-come-back-after-a-reboot.md) | Agents interrupted by a reboot come back in new hosts | Superseded by v2 (was: Accepted) |
| [0025](0025-key-sequences-a-leader-and-which-key-popups.md) | Key sequences, a leader key and which-key popups; every key configurable | Superseded by v2 (was: Proposed) |
| [0026](0026-edit-mode-types-into-an-agent-inside-volee.md) | Edit mode types into an agent inside volee; the host encodes keys | Superseded by v2 (was: Proposed) |
| [0027](0027-open-without-owning.md) | volee opens every agent where it runs, and its list shows what runs (amends 0023, 0026, 0021 and 0004; amended by 0034) | Superseded by v2 (was: Accepted) |
| [0028](0028-one-emulator-and-the-wall-inside-the-interface.md) | One emulator for every screen, and the wall inside the interface (completes 0020; amends 0021, 0026 and 0027) | Superseded by v2 (was: Accepted) |
| [0029](0029-volee-run.md) | `volee run` makes any program an agent, in the terminal it is typed in (amends 0022 and 0023) | Accepted |
| [0030](0030-a-multiplexer-may-say-which-panes-run-an-agent.md) | A multiplexer may say which of its panes run an agent (amends 0023 and 0015) | Accepted |
| [0031](0031-a-question-may-offer-its-answers.md) | A question to the person may offer its answers (amends 0006) | Accepted |
| [0032](0032-a-mission-is-merged-only-after-the-person-approved.md) | A mission is merged only after the person approved its report (amends 0007 and 0011) | Accepted |
| [0033](0033-a-lead-makes-others-work.md) | A lead is the agent you talk to, and it makes others work (amends 0007) | Accepted |
| [0034](0034-a-session-in-its-own-terminal-opens-once-it-left-it.md) | A session in a terminal of its own opens once it left it, on the same row (amends 0027) | Superseded by v2 (was: Accepted) |
| [0035](0035-the-context-an-agent-uses-comes-from-its-status-line.md) | The context an agent uses comes from its status line | Superseded by v2 (was: Accepted) |
| [0036](0036-the-web-interface-is-a-svelte-app-the-daemon-embeds.md) | The web interface is a Svelte app the daemon embeds and feeds by server-sent events | Accepted |
| [0038](0038-a-permission-or-a-question-is-held-until-the-person-decides.md) | A permission or a question is held by its hook until the person decides | Accepted |
| [0039](0039-the-pre-review-is-claude-codes-code-review-and-an-opinion.md) | The pre-review is Claude Code's `/code-review`, run read-only, and an opinion | Accepted |
| [0040](0040-a-finished-change-is-read-in-layers.md) | A finished change is read in layers, from git first and the transcript second | Accepted |
| [0041](0041-actions-on-a-finished-change-and-how-a-fix-reaches-the-agent.md) | Actions on a finished change, and how a fix request reaches the agent | Accepted |
| [0042](0042-a-terminal-interface-that-is-a-client-of-the-daemon.md) | A terminal interface that is a client of the daemon | Accepted |
| [0043](0043-the-client-launches-agents-and-proposes-commands.md) | The client launches agents and proposes commands (amends 0042) | Accepted |
| [0044](0044-decisions-in-the-terminal-interface.md) | Decisions in the terminal interface | Accepted |
| [0045](0045-a-live-view-of-an-agents-pane-in-the-terminal-interface.md) | A live view of an agent's pane in the terminal interface (amends 0042, 0043) | Accepted |
| [0046](0046-the-base-of-a-branch-follows-one-rule.md) | The base of a branch follows one rule | Accepted |
| [0047](0047-a-mission-of-the-terminal-interface-is-closed-by-the-person.md) | A mission of the terminal interface is closed by the person (amends 0043, 0007 and 0032) | Accepted |
| [0048](0048-the-person-ends-an-agent-from-the-terminal-interface.md) | The person ends an agent from the terminal interface (amends 0043) | Accepted |

## Not built yet

Some decisions describe more than volee does today. These parts are still
to come:

- [0004](0004-sources-and-reconciliation.md): a setting for how often volee
  lists Claude Code sessions. 0.1.0 lists them every two to ten seconds while
  the interface is open (two after a listing that changed something, slowing
  down while nothing does), and every thirty seconds otherwise.
- [0005](0005-harness-neutral-agent-protocol.md): CLI commands that give
  harnesses without MCP the operations of the MCP tools.
- [0006](0006-messaging.md): configurable routing policies, and a wake
  action for sessions volee did not launch, which cannot receive messages
  yet.
- [0008](0008-multiplexers-are-optional.md): a location adapter for
  Zellij. tuios ([0015](0015-tuios-location-adapter.md)) and tmux have one;
  a session running in a Zellij pane is listed, and you switch to its pane
  yourself.
- [0011](0011-safety-and-delivery-evidence.md): `volee tidy --force`. 0.1.0
  cannot remove a worktree without delivery evidence.
- [0012](0012-language-license-and-scope.md): the Homebrew formula and the
  crates.io release.
- [0022](0022-harness-profiles.md): profiles for Codex CLI, Gemini CLI,
  Grok Build and the others the ADR lists. Only Claude Code and OpenCode
  (measured on OpenCode 2.2.5) have one; other programs run with the
  generic profile, as agents of the list (`volee run`,
  [0029](0029-volee-run.md)) or in a host on its own (`volee host spawn`):
  a state read on the screen, and no resume. ACP as a source of states for
  hosted agents is not built either.
- [0023](0023-every-agent-on-the-machine.md): finding agents in the process
  table for harnesses other than OpenCode (Claude Code sessions are still
  found through `claude agents --json`), and adopting them (`codex resume`,
  `gemini --resume`), which needs their profiles. In a tuios pane they are
  found through tuios ([0030](0030-a-multiplexer-may-say-which-panes-run-an-agent.md));
  in tmux or in a plain terminal they are not.
- [0030](0030-a-multiplexer-may-say-which-panes-run-an-agent.md): the states
  a multiplexer's hooks report for such an agent, and the panes whose
  harness a hook reported rather than the program in the foreground. Built
  on stand-in programs: Codex CLI and Gemini CLI themselves were not
  available where it was made.
- [0027](0027-open-without-owning.md): a door for a session in a tmux pane
  (the pane is brought forward instead) and for an agent of another harness
  started in a plain terminal (in a tuios pane, it opens like any agent in
  a pane; started with `volee run`, it runs in a host and has one,
  [0029](0029-volee-run.md)). A Claude Code session in a plain terminal
  opens once the person moved it to the background
  ([0034](0034-a-session-in-its-own-terminal-opens-once-it-left-it.md)).
- [0034](0034-a-session-in-its-own-terminal-opens-once-it-left-it.md):
  pressing the left arrow for the person where the terminal application
  has a door for it (Ghostty 1.4 on macOS was measured to have one), and
  waiting from `volee attach` as the interface does.
- [0029](0029-volee-run.md): exact states for `volee run -- claude`, by
  joining the session Claude Code lists to the agent; a way to remove the
  records of ended hosts.
- [0028](0028-one-emulator-and-the-wall-inside-the-interface.md): a live
  preview of a Claude Code background session that is not open, which
  would need a client on the session; volee shows its replay, and says
  what it folds. Also not built: a tile or a preview that leaves out a
  harness's prompt and status lines, to show more of the conversation in a
  small space.
- [0024](0024-agents-come-back-after-a-reboot.md): with
  `resume_after_reboot = false`, interrupted agents show as stopped and
  resume when you write to them, rather than offering a resume action.

To propose a new decision, copy [the template](template.md), number it, and
open a pull request.
