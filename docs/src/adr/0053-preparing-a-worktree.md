# 0053. A project is prepared before its agent, once the person agreed to exactly what runs

- Status: Accepted. Adds to
  [0015](0015-launching-and-proposing.md): the daemon runs commands of the
  person's choosing in a new worktree, and still starts no agent.
- Date: 2026-12-25

## Context

A new worktree has the files git tracks and nothing else: no packages, no local
settings. An agent then spends its first minutes, and its context, installing
them, or works without. The first volee ran `setup` commands from its
configuration. Written by hand, project by project, few had them.

Installing packages runs code: the commands, and the scripts of the project they
call. That code lives in the repository, where agents commit. Agreeing once to
`bun install` must not agree to whatever a later commit puts in `postinstall`.

The disk is the other half. Every worktree with its packages and its builds
takes room, and a disk that is full stops everybody. Measured on macOS (a
separate APFS volume, `df` before and after, a project of 224,466 installed
files, bun 1.3.14):

| Packages of one more worktree | Room it takes | Time |
| --- | --- | --- |
| bun, as it comes (`clonefile`) | 61 MB, for 3,085 MB as `du` counts | 33 s |
| bun, `--backend=hardlink` | 86 MB | 74 s |
| bun, `--backend=copyfile` | 3,239 MB | 107 s |
| a copy of another worktree's (`cp -Rc`) | 65 MB | 53 s |

| Small project | First worktree | Each one after |
| --- | --- | --- |
| bun | 302 MB | 2 MB |
| pnpm | 367 MB | 3 MB |
| npm | 537 MB | 299 MB |
| uv (numpy, pandas) | 76 MB | 1 MB |

Removing the cloned packages gave back 58 MB of the 3,085 and took 48 s;
removing the copied ones gave back 3,164 MB in 13 s. So the packages of bun, pnpm
and uv cost nearly nothing and removing them gives nearly nothing back. What
takes the disk is npm, and what is built: `target`, `.next`.

## Decision

**Preparing**

- **The daemon runs it, before the agent.** Each command goes through
  `/bin/sh -c` in a process group of its own, with its input closed and an
  environment without the variables of Claude Code and volee nor anything named
  like a token. It is stopped after `prepare.minutes` (15), or when the person
  asks, and its whole group with it, also when it ends well. Two run at once.
  The client waits, detached, then starts the agent as it always does: the
  daemon still starts none.
- **What volee guesses runs no script.** `--ignore-scripts` for bun, npm, pnpm and
  yarn 1, `--mode=skip-build` for the yarns after it, `--no-install-local` for uv,
  which then builds nothing of the project. Checked with the real tools (bun
  1.3, npm, pnpm, yarn 1.22, 3.8 and 4.9, uv 0.10) and a witness in every place a
  script can be: the project, a package in a folder, one in an archive, a
  workspace, and `binding.gyp` without a script. None ran; without the option they
  did. When the lock file is one of the first four tools, the window names the
  install scripts of the project and `i` adds them: it is then a command of the
  person's, and what the scripts reach counts.
- **volee guesses and shows.** The lock files of bun, pnpm, yarn, npm, uv, cargo
  and go say the commands. The person can write others. Nothing is written in the
  repository. volee does not guess `bundle`, `composer` nor `poetry`: a `Gemfile`
  is a program, and the plugins of the two others are too, so volee could not
  say what the yes covers.
- **Nothing runs before a yes, project by project.** The yes is kept in volee's
  database and binds what was on screen: the text of the commands, the names of the
  files to copy, the text of the install scripts, and the content of every file
  that changes what runs (the next section). All of it is read again in the
  worktree before the first command, and before each of the others. A settings
  file is told by its name and a digest: it may hold a token, so its text is never
  shown nor written down.
- **A yes to a branch does not take the yes of another.** The last eight yes of a
  project stand together, each for its own content. When the person changes the
  commands or the copies, or says never, the older ones are over.
- **The command line shows first.** `volee prepare agree` prints what would run and
  a code. Only the same command with that code agrees, and only to that.
- **Only the person gives it.** The daemon reads who calls as it does for
  answers ([0031](0031-the-lead-answers-for-the-person.md)). A lead or a
  coordinator is refused.
- **Never agreed: as before.** The agent starts without a preparation and volee
  says that it could have one. **Agreed, then changed: the agent waits.** It is
  a request like another: the badge, the key that opens it, the sound. The agent above it hears
  that its worker did not start, and why. One the person stopped waits for their
  answer too, and rings nobody.
- **A failure is seen and the agent does not start.** The card has the reason and
  the last lines printed. The person tries again, starts it without, or gives it
  up; its worktree then goes only when nothing was done in it. Given up, its
  launch is closed and its action says so in one step, before the worktree is
  looked at: who is above never reads that its agent is gone, and a daemon that
  stops in between finds the action given up and the worktree left. A folder is
  prepared once: a mission's worktree is not prepared for each of its workers,
  and resuming an agent prepares nothing.
- **Until it runs, its card is the agent.** The daemon makes it for one launch, so
  it is in that mission, under whoever leads it. A session that only has its name
  gets nothing ([0015](0015-launching-and-proposing.md)). A message to it, or a
  change of its settings, is refused with what starts it: it would be lost with the
  card. When volee cannot tell which session came, the person says it with `L`.
- **Local files are copied by exact name.** Files git ignores, chosen by the
  person among names. Those of production, keys, certificates, links and paths
  that leave the project are refused even when they are asked for, and also
  where volee follows a `.worktreeinclude`. A file that is there is never
  overwritten.

**What the yes covers**

volee keeps a list of the files known to change what runs. **That list is never
complete**: two reviews found commits that went around it. So the first answer is
to run less (above), and the list is the second one. Inside a file that counts,
what is not known to change nothing counts.

Always:

- The files git tracks in the project, whatever is copied over them. In a
  worktree, also those git does not track, unless they are the same as in the main
  checkout: then they are the person's own, copied. Names are compared as a disk
  that ignores the case does (`BINDING.GYP`), and a folder that is a link gives its
  files both names.
- The lock files of the four JavaScript tools and uv, whole: a package that is added
  or updated asks again.
- Every `package.json`, without the fields that no install reads. One that has the
  same key twice, or that is not plain JSON, counts whole. `package.yaml` and
  `package.json5` too.
- Every `pyproject.toml`, read as TOML, without its descriptive fields and
  the settings of the tools that only check code; `setup.py`, `setup.cfg`,
  `hatch_build.py`, `pdm_build.py`, and the backend a project keeps in its own
  folder.
- What ends in `.gyp` or `.gypi`; the packages and patches kept in the project
  (`.tgz`, `.tar` and its variants, `.zip`, `.whl`, `.patch`, `.diff`); what git tracks
  in `node_modules` or `.venv`.
- The settings of the package managers: `.npmrc`, `.yarnrc`, `.yarnrc.yml`, `yarn.config.cjs` and
  yarn's own releases, plugins and patches, `.pnp.*`, `.pnpmfile.cjs`,
  `pnpm-workspace.yaml`, `bunfig.toml`, `uv.toml`, `.cargo/config.toml`, the `go`
  and `toolchain` lines of `go.mod`, `go.work`, `.env` and its variants.
- What chooses the program: `rust-toolchain`, `rust-toolchain.toml`,
  `.node-version`, `.nvmrc`, `.python-version`, `.python-versions`, `.tool-versions`,
  mise and proto. A folder of the `PATH` that is not absolute is left out.
- A file of the project that one of these names by its path.

When a command is not one volee guessed, or the install scripts were added, also:

- The scripts that an install, the command or another of these scripts calls, in
  any `package.json` of the project.
- The files of the project they name, by name, by pattern (`scripts/*.sh`) or by
  folder. When they go to another folder (`cd`, `--prefix`, `-C`, `--cwd`...), a file of that
  name in any folder of the project, and the settings above in any folder.
- What a tool they name reads by itself: the `Makefile` of `make`, the `justfile`
  of `just`, `Cargo.toml`, `Cargo.lock` and `build.rs` for cargo, `go.sum` for go, and
  the same for a dozen others.

**What it does not cover**

- What a named file calls in turn: `node setup.js` binds `setup.js`, not what it
  imports, and `cargo test` runs code that no list holds. So to add the install
  scripts, or to write a command that runs the project's code, is to trust what
  the agents commit in it. The interface and the command line say so there.
- A name a script computes (`sh "$DIR/x"`), and a tool volee does not know.
- What the packages hold: the lock file says which, and the package manager checks
  them. uv builds a package of the registry that has no wheel, which runs its
  code.
- What is outside the project: the person's own settings, the programs installed on
  the machine, a cargo configuration in a folder above, what a link to a folder
  outside holds (where it goes counts).

**The disk**

- **The package manager's own way is kept.** The measures leave nothing to gain.
- **Worktrees** says what is free and what each worktree weighs. Weighing
  is a request of its own: it starts once the list is read, takes one worktree at
  a time and stops after 20 seconds of each. The sizes say `at most`: a clone is
  counted whole.
- **volee warns** in the top line under `disk.warn_below` (20 GB).
- **It offers to remove builds, and asks.** Only folders git ignores, with a
  known name, that hold no git repository at any depth, beside the file that makes them again, in a worktree no agent is
  in. Packages are offered only when they do not share their files with a store.
  Right before each folder the daemon reads again who asks (the person only),
  the agents, the programs that work in the worktree or run from it, git, and
  whether anyone uses that folder from elsewhere: a link in any worktree or in a
  folder of programs (`PATH`, `~/.local/bin`, `~/.cargo/bin`), a cargo
  configuration, `CARGO_TARGET_DIR`. What
  it cannot read keeps the folder. Never a main checkout. Then it says what the
  disk really got back.

## Consequences

- A preparation is code of the project run as the person, without a sandbox:
  what they would have typed. The yes covers what is listed above and nothing
  else.
- A commit that touches a lock file asks again, also when it only updates a
  package.
- A package that needs its install script (a native module that is compiled or
  downloaded) does not work until the person adds the scripts.
- A program with the rights of the account can write in volee's database, or
  detach itself from its agent before it calls. The check stops an agent that
  tries, not one built to deceive.
- When the daemon dies during a preparation, the next one stops the group it
  left only if the process and its start time are the ones noted.
- When the daemon stops during a preparation, the preparation failed: it asks, and
  the agent above it hears why. The same when nothing shows an agent two minutes
  after its worktree is ready, since what starts it may have been killed.
- A link anywhere else to a build (a desktop shortcut, a script) is not looked for,
  nor a file that a program outside keeps open in it.
- A link inside a package folder or a build is not looked at: what it points at
  elsewhere is not known to be used.
- A folder of builds goes whole, with a file someone put in it. The window says
  so.
- What goes with a worktree follows the same rule since 0.28.0, with a few more signs
  ([0028](0028-closing-a-mission-tidies.md#what-a-build-makes-again)).
- What is said to be free afterwards is the disk's own figure: another program
  writing at that moment changes it.

## Alternatives considered

- **A file in the repository that says how to prepare it:** the agents could
  write it, and a yes to a file is a yes to what it becomes.
- **Run the commands in the client:** closing the interface would stop them.
- **Let the agent do it:** it spends its context on it, and each one again.
- **One folder of packages for all worktrees:** two branches with different
  locks would break each other, for 61 MB saved.
- **Clean by itself under the limit:** a deletion nobody asked for.
