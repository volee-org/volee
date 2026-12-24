# Summary

[Introduction](introduction.md)

# User guide

- [Take the tour](guide/tour.md)
- [Installation](guide/installation.md)
- [Getting started](guide/getting-started.md)
- [Concepts](guide/concepts.md)
- [The interface](guide/interface.md)
- [Decisions and finished work](guide/decisions.md)
- [Multiplexers](guide/multiplexers.md)
- [Configuration](guide/configuration.md)
- [Command line](guide/cli.md)
- [Troubleshooting and questions](guide/troubleshooting.md)

# Reference

- [Rules files (Lua)](reference/rules.md)
- [Themes](reference/themes.md)
- [MCP tools](reference/mcp.md)
- [Environment variables](reference/environment.md)

# Architecture

- [Overview](architecture/overview.md)
- [The daemon](architecture/daemon.md)
- [Claude Code adapter](architecture/claude-code.md)
- [git and the forge](architecture/git.md)
- [Decisions](adr/README.md)
  - [0001. Record architecture decisions](adr/0001-record-architecture-decisions.md)
  - [0002. One daemon holds the state, its clients only show it](adr/0002-one-daemon-holds-the-state.md)
  - [0003. Each kind of fact has one source](adr/0003-sources-of-truth.md)
  - [0004. Multiplexers are optional adapters](adr/0004-multiplexers-are-optional.md)
  - [0005. Git is read through the git CLI behind a trait](adr/0005-git-through-the-cli.md)
  - [0006. Destructive actions require delivery evidence](adr/0006-delivery-evidence.md)
  - [0007. Rust, dual MIT/Apache-2.0, Unix first](adr/0007-rust-license-platforms.md)
  - [0008. An agent of any harness can ask the person a question through MCP](adr/0008-questions-through-mcp.md)
  - [0009. Lua for configuration and rules](adr/0009-lua-config-and-rules.md)
  - [0010. A permission or a question is held by its hook until the person decides](adr/0010-held-permissions-and-questions.md)
  - [0011. The pre-review is Claude Code's `/code-review`, run read-only, and an opinion](adr/0011-pre-review.md)
  - [0012. Finished work is read from git first and the transcript second](adr/0012-finished-work.md)
  - [0013. The daemon merges, and a fix request reaches the agent through Claude Code](adr/0013-merge-and-fix-requests.md)
  - [0014. The interface is a terminal interface, a client of the daemon](adr/0014-terminal-interface.md)
  - [0015. The client launches agents and proposes commands](adr/0015-launching-and-proposing.md)
  - [0016. Deciding in the terminal is guarded against accidents](adr/0016-deciding-in-the-terminal.md)
  - [0017. A live view shows one agent's pane inside volee](adr/0017-live-view.md)
  - [0018. The base of a branch follows one rule](adr/0018-base-of-a-branch.md)
  - [0019. A mission is closed by the person](adr/0019-closing-a-mission.md)
  - [0020. The person ends an agent from the interface](adr/0020-ending-an-agent.md)
  - [0021. The guided start writes nothing the person did not agree to](adr/0021-guided-start.md)
  - [0022. Agents' hooks at account level](adr/0022-agents-hooks-at-account-level.md)
  - [0023. The detection of AIs is neutral and may read the names of an AI's history folders](adr/0023-neutral-detection-of-ais.md)
  - [0024. A terminal inside volee, where there is no pane to show](adr/0024-terminal-inside-volee.md)
  - [0025. Roles you can link, and the menu space opens](adr/0025-roles-and-the-space-menu.md)
  - [0026. The live view makes a Rex pane as big as the view](adr/0026-live-view-resizes-the-pane.md)
  - [0027. A question is held like a permission, beside its terminal dialog](adr/0027-question-through-its-dialog.md)
  - [0028. Closing a mission tidies what is proven done, and a lead may close it when asked](adr/0028-closing-a-mission-tidies.md)
  - [0029. A window older than the installed volee says so](adr/0029-stale-window-warning.md)
  - [0030. The agent above another hears when it ends, fails or asks, and is woken](adr/0030-reports-to-the-parent.md)
  - [0031. The lead may answer for the person, when they let it](adr/0031-the-lead-answers-for-the-person.md)
  - [0032. The daemon plays a sound when an agent needs you](adr/0032-sound-when-an-agent-needs-you.md)
  - [0033. Each agent has a one-line description, written once by a small model](adr/0033-agent-description.md)
  - [0034. What an agent launched is shown under it, as drones](adr/0034-drones.md)
  - [0035. Closing a mission deletes the branches and stops the programs it left, by proof](adr/0035-closing-deletes-proven-branches.md)
  - [0036. A lead merges and tidies when the person asks it to](adr/0036-the-lead-merges-and-tidies-on-request.md)
  - [0037. An agent opens inside volee, whatever runs it](adr/0037-an-agent-opens-inside-volee.md)
  - [Template](adr/template.md)

# Project

- [Roadmap](project/roadmap.md)
- [Contributing](project/contributing.md)
