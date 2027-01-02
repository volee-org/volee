# Security policy

## Supported versions

volee is in beta. While its version is below 1.0, only the latest release receives
security fixes.

**If you use the AI review, update to 0.34.0 or later.** From 0.19.0 to 0.33.0, the session of
the AI review had a shell limited to git commands and read the settings of the worktree it
reviewed. A repository whose own configuration names a program could make that session run it,
and the session could read or write a file outside the worktree. It needs a repository, or an
agent working in it, that sets such a configuration, and a review of that work (asked with `r`,
or by `review.auto`). No use of it is known. The [CHANGELOG](CHANGELOG.md) of 0.34.0 says how
to update.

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

[Is it safe?](https://volee-org.github.io/volee/start/security/) says the same in plainer
words, and how to remove everything.

If you find a way to break one of these promises, please report it as a
vulnerability. They hold against an agent that oversteps, not against a program
built to pass for you: see [What volee trusts](#what-volee-trusts).

### What it deletes and stops

- **A worktree goes only with evidence that nothing in it would be lost, and never
  by force.** A change that is not committed, a file git does not know, or a folder volee
  cannot read keeps it.
  - It goes when you or a lead (an agent that talks with you and follows everything) ask,
    when its mission is closed, when its worker (an agent that does one task in one
    project) is released, or when what it was made for did not start.
  - A lead can ask it for the agents under it only. It can also close a mission that
    has no running lead above it, and the worktrees of that mission go by the same rule.
  - A file git ignores keeps it too, unless you agree to lose it or it is in a folder
    that a tool makes again. The name of the folder is not enough: volee looks for the
    file beside it that makes it (`target` with `Cargo.toml`, `node_modules` with
    `package.json`...) or for one that its tool leaves inside. A few names that only one
    tool uses, such as `.next` and `__pycache__`, are trusted as they are.
  - **A file of your own in such a folder goes with it, and nothing says so.** A git
    repository in one keeps the worktree.
  - Work not proven to be merged can only be set aside, by you, or by a lead for work
    under it or under no lead: the worktree goes, the branch stays.
- **A worker of a mission is released only once its work is proven to be in the branch
  of the mission.** Releasing it ends its session, then removes the worktree it had for itself.
  You can ask it, and so can the coordinator of its mission (an agent that leads one mission) or the lead
  above it.
  - volee refuses while the worker works, waits for an answer, or has something not committed
    or not delivered. It refuses an agent while you have the conversation of that worker open.
  - `--taken-by` is for work that somebody else went on with. Only you or the coordinator can
    say so. The session ends, the worktree and the branch stay.
  - When you end such a worker yourself and its work is delivered, its worktree goes too.
- **volee never deletes a branch on a remote.** It deletes a local one in three cases:
  - its mission is closed, volee recorded creating the branch, and its work is proven
    to be in its base;
  - its worker is released, or you end it, volee recorded creating the branch, and its work is
    proven to be in the branch of the mission;
  - what it had just made the branch for did not start, and the branch is still at
    the commit it was made at.

  In the first two, the journal keeps the command that brings it back.
- **volee removes the build folders of a worktree that stays only when you ask.** No
  agent can.
- **volee never kills an agent: it asks it to end**, when you confirm it, when its
  mission is closed or when it is released.
  - It also ends one to change its settings, when you ask, or when the lead above it asks
    for another model or effort. It waits until the agent rests, then starts it again on the
    same conversation. What the agent left running ends with it: volee names it first to
    whoever asks, you or the lead, and needs your yes if something new runs since. Words
    typed at its prompt and not sent are lost.
  - Closing a mission, or releasing a worker, also asks the programs its agents left running
    to end: one by one, and only those proven to come from these agents.
  - When Claude Code starts a copy of a session that volee resumes to hand it something,
    volee stops that copy at once, without asking.

### Who decides

- **A permission request that reaches volee is decided by you, never by an agent.**
  Those that Claude Code decides itself (its `auto` mode, your own rules) do not reach
  volee.
- **A question is answered by you**, or by the lead above the agent that asks if you
  turned that on (`lead.answers`), for all agents or for that one: its answer then counts
  as yours. While it is on for all, the top line of the interface says so.
- **Only you change the permission mode of an agent through volee, and whether its lead
  answers for it.** A lead can change the model and the effort of the agents under it, which
  may use more of your quota. No agent changes its own.
- **No agent changes the settings of volee through volee**, which looks at who asks.
  - Turning on `lead.answers` for all takes the interface or `config.lua`: written in
    `settings.json` by anything else, it does not count.
  - An agent that can run any command can still edit `config.lua`, whose word is yours
    wherever you chose nothing in volee: what you choose there wins over its line.
    What prevents that is its permission mode or its sandbox, not volee.
  - A program volee cannot identify, such as a script with no terminal, may change how
    volee looks and sounds, and no other setting.
- **With no answer, volee decides nothing.** Claude Code asks in its own terminal.
- **volee merges into a base branch only when you confirm it, by an automatic merge
  you turned on for that repository, or when a lead asks.**
  - An automatic merge takes low risk changes, or more if your own rules say so, but never
    a change rated high risk. Your own rules can change how a change is rated. In a mission,
    it waits until every action asked for has a result.
  - An automatic merge, and one a lead asks for, need the checks of the pull request: it
    is refused when they fail or could not be read, and does not happen while they run or
    are not known yet. Your own merge is not held by them.
  - A lead can merge the work of the agents under it, unless their last test run failed or
    volee only guessed the base branch. It is told to do so only when you ask, and volee cannot
    prove that you did: the journal says who merged.
  - Inside a mission, the work a worker delivers joins the mission's own branch
    without asking.
- **An agent of a mission never closes it**: you do, or the lead above it. When no lead runs
  above it, any lead can.
- **A repository's rules file is not trusted unless you say so in your own rules.** It
  can raise the risk of a change, never lower it. It can also choose or skip the AI
  review, and decide what counts as finished work. Trusted or not, it cannot turn
  automatic merging on for a repository you did not list, or define a command.

### What it runs and sends

- **The daemon starts no new agent.** The client starts one when you, or one of your
  agents, ask. Any agent can ask, which spends your quota, and no setting prevents it.
  The daemon does start again an agent it stopped to change its settings.
- **The daemon does run Claude Code on its own, with your account, so what it hands
  over goes to Anthropic:**

  | What | Unless you say otherwise | To turn it off |
  | --- | --- | --- |
  | Resuming a stopped session, to give it a message, your opinion, a report or the next action of its mission | On | *reports* in the settings (`,`), or `reports = { wake = false }`: for the reports only |
  | Describing an agent in one line, from the beginning of its task, with no tool | On | `descriptions = { model = false }` in `config.lua` |
  | Reviewing or explaining finished work, in a session that only reads (see below) | Only when you ask. Each starts by itself when a work finishes only if you turned that on: `review.auto` for the review, `review.explain` for the explanation. On a new installation, neither does; one older than 0.31.0 keeps the automatic review on | *automatic review* and *explanation of a change* in the settings, or `review = { auto = false, explain = "on_a_key" }`: then only when you ask |

- **The session that reviews or explains a change only reads.** What it reads goes to Anthropic.
  - It has three tools (`Read`, `Grep`, `Glob`): no shell, no tool that writes, no network tool,
    no tool of an MCP server, hooks off, and a ceiling on its cost. volee reads the commits and
    the diff itself, with git's own driver only, and gives them in the request as data
    ([ADR 0092](docs/src/adr/0092-a-change-is-explained-where-it-is-read.md)).
  - Only your own Claude Code settings are loaded, never those of the worktree it reads. The
    instructions of the project are read from the base of the change.
  - That it cannot read outside its worktree is measured on Claude Code 2.1.358 and not promised
    by an option of Claude Code. The MCP servers of your account are listed to it; they were not
    called in two tries. An order planted in a diff was not followed in the trials: a measure,
    not a guarantee.
- **During the guided start, a Claude Code session looks for your projects, only if you
  accept it.** What it reads goes to Anthropic.
  - That session has four tools and no MCP server, and a hook of volee judges each of its
    tool calls before your own settings are read: it lists folders, reads the files that
    describe a project under your home (`README*`, `CLAUDE.md`, `AGENTS.md`, `GEMINI.md`,
    `.git/HEAD`, `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, symbolic links
    followed first) and runs two volee commands. Anything else is refused, and a hook that
    fails refuses.
  - It does see the names of files and folders, it reads those files whole, and settings
    imposed by an organisation can turn hooks off.
  - `m` on that screen does the step with no AI.
- **volee sends nothing to its authors, and never runs `git push`.** It runs `git fetch` and `gh`,
  with your sign-ins.
- **volee opens a page or a file an agent gives you only when you ask.** It refuses an address
  made to look like another.
- **volee types into no agent.** In the conversation of an agent, your keys reach it in
  INSERT only, until you leave that mode. In NORMAL none does: moving in the history
  may only send it turns of the mouse wheel.
- **A command volee proposes is typed at a prompt and not run.**
- **The commands that prepare a new worktree run only once you agreed to them.** Before
  each one, volee reads again the files it knows to change what they run, and asks
  again when one is not as you agreed. That list of files cannot be complete.

### What it opens, writes and copies

- **No other user and no other machine can use the daemon.** It listens on a Unix socket
  that only the current user can open, and on the loopback interface for Claude Code's
  hooks, which carry a per-install token.
- **volee writes Claude Code settings only when you agree to it**, with
  `volee agents setup` or in the interface (the guided start, or the update it
  offers), and only its own entries. `volee doctor` writes nothing, unless you give it
  `--remove`, which takes those entries out.
- **volee copies files that git ignores into a new worktree, where the agent can read
  them**: without asking, those that the project's `.worktreeinclude` names; and those
  you ticked. It refuses files for production, keys and certificates, but it goes by
  their name: a secret under another name is copied.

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
  what was launched, but a process of yours can write these files. The same is true of
  the settings files beside `config.lua`: `sound.json` can name the program that plays
  the sounds.
- **The hook token** is in the file `hook-token` of volee's state directory,
  readable by you only. Claude Code's settings hold a command, neither the token
  nor the port. Whoever reads the token can post events and show false requests.
- **The multiplexer.** Showing a pane and relaying keys goes through the one you
  use (Rex, tmux, tuios or herdr), which any process of yours can drive too.
- **Your tools.** volee runs your `git`, `gh`, `claude` and the editor and diff
  commands of your configuration, with your sign-ins. When the git configuration of a
  repository names a program (a filesystem monitor, a filter, an ssh command, a hook), git
  runs it when volee reads the state of that repository, as any git does there. volee does
  not switch them off yet, except for what the review reads: a known limit of 0.34.0.
