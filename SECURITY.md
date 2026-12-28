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
  `volee agents setup`, or when you agree to it in the interface (the guided
  start, or the update it offers), and only its own entries. `volee doctor` writes
  nothing, unless you give it `--remove`, which takes those entries out.
- The daemon starts no new agent and types into no terminal. The client starts an
  agent when you, or one of your agents, ask. A command volee proposes is typed
  at a prompt and not run.
- The daemon does run Claude Code on its own, with your account, so what it hands
  over goes to Anthropic. It resumes a stopped session to give it a message, a
  report or the next action of its mission. It has an agent described in one line,
  from the beginning of its task, with no tool. It has finished work reviewed, with
  no editing tool. In `config.lua`, `reports = { wake = false }`,
  `descriptions = { model = false }` and `review = { auto = false }` turn off the
  reports that wake an agent, the descriptions, and the reviews you did not ask for.
  All three are on when `config.lua` does not say; the guided start writes the
  reviews off unless you tick them.
- In the conversation of an agent, your keys reach it in INSERT only, until you
  leave that mode. In NORMAL none does: moving in the history may only send it
  turns of the mouse wheel.
- A permission request that reaches volee is decided by you, never by an agent.
  Those that Claude Code decides itself (its `auto` mode, your own rules) do not
  reach volee. A question is answered by you, or by the lead above the agent that
  asks if you set `lead = { answers = true }`: its yes then counts as yours. With
  no answer, volee decides nothing. When volee cannot answer, Claude Code asks in
  its own terminal.
- volee merges when you confirm it, or by an automatic merge you turned on for
  that repository, which never applies to a change rated high risk. Your own rules
  can change how a change is rated. A lead can merge the
  work of the agents under it. It is told to do so only when you ask, and volee
  cannot prove that you did: the journal says who merged.
- volee never deletes a branch on a remote. It deletes a local one in two cases:
  when a mission is closed, if volee recorded creating the branch and its work is
  proven to be in its base (the journal keeps the command that brings it back);
  and when what it had just made a branch for did not start, if the branch is
  still at the commit it was made at.
- volee removes a worktree when you ask, when a mission is closed, when a worker
  whose work is delivered is released by its coordinator or its lead, and when what
  it had just made the worktree for did not start. A lead can also ask for it, but
  not for the work of another lead. It is never forced, and there must be evidence
  that nothing in it would be lost: a change that is not committed or a file git
  does not know keeps the worktree. So does a file git ignores, unless it is one
  that a build makes again or you agree to lose it. Work that is not proven to be
  merged can only be set aside: its worktree goes, its branch stays.
- volee copies files that git ignores into a new worktree, where the agent can read
  them: without asking, those that the project's `.worktreeinclude` names; and those
  you ticked. It refuses files for production, keys and certificates, but it goes by
  their name: a secret under another name is copied.
- volee runs the commands that prepare a new worktree only once you agreed to those
  exact commands. When a file it knows to change what they run is not the same any
  more, it asks again.
- volee never kills an agent. It asks it to end when you confirm it, when a mission
  is closed or when a worker is released. Closing a mission also asks the programs
  its agents left running to end.
- A repository's rules file is not trusted unless you say so in your own rules: it
  can raise the risk of a change, never lower it. Trusted or not, it cannot turn
  automatic merging on for a repository you did not list, or define a command.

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
- **The hook token** is in the file `hook-token` of volee's state directory,
  readable by you only. Claude Code's settings hold a command, neither the token
  nor the port. Whoever reads the token can post events and show false requests.
- **The multiplexer.** Showing a pane and relaying keys goes through the one you
  use (Rex, tmux, tuios or herdr), which any process of yours can drive too.
- **Your tools.** volee runs your `git`, `gh`, `claude` and the editor and diff
  commands of your configuration, with your sign-ins.
