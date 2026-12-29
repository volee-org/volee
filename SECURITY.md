# Security policy

## Supported versions

volee is in early development. While its version is below 1.0, only the latest
release receives security fixes.

| Version        | Supported |
| -------------- | --------- |
| Latest release | Yes       |
| Older releases | No        |

## Reporting a vulnerability

Please do not open a public issue, discussion or pull request for a security
problem.

Use GitHub private vulnerability reporting instead:

1. Go to https://github.com/volee-org/volee/security/advisories/new (or open the
   Security tab of the repository and choose "Report a vulnerability").
2. Fill in the form and submit it. Only the maintainers can see it.

### What to include

- The volee version (`volee --version`), your OS and how you installed volee.
- A description of the problem and its impact.
- Steps to reproduce, or a proof of concept if you have one.
- Any suggested fix or mitigation.

### Response targets

volee is maintained by volunteers, so these are best-effort targets:

- Acknowledgement within 3 days.
- First assessment (accepted, need more information, or declined) within 10 days.
- We will keep you updated while a fix is prepared.

## Disclosure policy

We follow coordinated disclosure. We will work with you on a fix, publish it in
a new release, and then publish a GitHub security advisory describing the issue.
We credit reporters in the advisory unless you prefer to stay anonymous. Please
give us a reasonable amount of time to ship a fix before you disclose publicly.

## Security model

- The daemon listens on a Unix socket that only the current user can open, and
  on the loopback interface for Claude Code's hooks, which carry a per-install
  token.
- volee writes Claude Code settings only with
  `volee agents setup`, or when you agree to it in the guided start, and only
  its own entries. `volee doctor` writes nothing.
- The session of the guided start has four tools and no MCP server, and a hook of
  volee judges each of its tool calls before your own settings are read: it lists
  folders, reads the files that describe a project under your home (`README*`,
  `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`, `.git/HEAD`, `package.json`, `Cargo.toml`,
  `pyproject.toml`, `go.mod`, symbolic links followed first) and runs two volee
  commands. Anything else is refused, and a hook that fails refuses. It does see the
  names of files and folders, it reads those files whole, and settings imposed by an
  organisation can turn hooks off.
- The daemon starts no agent and types into no terminal. The client starts an
  agent when you, or a lead you started, ask. A command volee proposes is typed
  at a prompt and not run. In the live view, your keys go to the agent's pane
  while the view is open.
- A permission or a question is decided by you. When volee cannot answer,
  Claude Code asks in its own terminal.
- volee merges when you confirm it, or by an automatic merge you turned on for
  that repository, which never applies to a high risk change. An automatic
  merge, and one a lead asks for, need the checks of the pull request: it is
  refused when they fail or could not be read, and does not happen while they run
  or are not known yet. Your own merge is not held by them.
- volee never deletes branches, and removes a worktree only when you ask and
  there is evidence that nothing in it would be lost.
- A repository's rules file is not trusted: it can raise the risk of a change,
  never lower it, and cannot turn automatic merging on or define a command.

If you find a way to break one of these properties, please report it as a
vulnerability.

### What volee trusts

These follow from the design and are not vulnerabilities:

- **Every process that runs as you.** The daemon accepts any process that can
  open its socket, then looks at which program calls. What an agent runs with its
  shell tool is refused what only you do, even when it hides where it comes from
  ([ADR 0059](docs/src/adr/0059-in-doubt-it-is-not-the-person.md)). This stops an
  agent that oversteps, not a program built to deceive: one that opens a detached
  terminal of its own (`tmux`, `script`), or that keeps the terminal its AI gave it
  once nothing is above it any more, looks just like you, and can then do what
  you can do in the interface: answer a held request, merge, remove a worktree,
  close a mission. Guard the socket as you guard your shell.
- **The files a resume reads**: volee's database, the instructions and settings it
  wrote for a launch, `roles.json`, `config.lua`. The daemon lets no agent change
  what was launched, but a process of yours can write these files.
- **The hook token** sits in the settings file that holds the hooks, readable
  by you. Whoever reads it can post events and show false requests.
- **The multiplexer.** Showing a pane and relaying keys goes through Rex or
  tmux, which any process of yours can drive too.
- **Your tools.** volee runs your `git`, `gh`, `claude` and the editor and diff
  commands of your configuration, with your sign-ins.
