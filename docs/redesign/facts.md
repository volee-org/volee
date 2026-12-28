# Facts register

The base for the new texts, and first of all for the security page. One line per
claim, with its proof.

- **Read on** `main` at `d27c5f8ed` (0.27.0). A path without a branch name is
  there. Paths starting with `daemon/`, `cli/`, `tui/`, `git/`, `config/`,
  `setup/`, `store/`, `mux/`, `live/`, `rules/`, `prepare/` mean
  `crates/volee-<name>/src/`.
- **Checked by reading the code**, not by running volee. What was not confirmed
  is marked **unverified**, and must be tried or left out.
- **Versions not merged yet** are read at these commits: 0.28.0 `6bc307493`,
  0.29.0 `796944bff`, 0.30.0 `fb954c433`. Read them again before publishing:
  section 9. **What 0.30.0 changes on the security page was read again**, at `993305d03`:
  [home-texts/proofs.md](home-texts/proofs.md), "Is it safe?".
- A line number moves with the code. The name in the "Proof" column is what to
  look for.

## 1. Where the documentation and the code disagree

The texts to correct first. "False" means a reader who relies on it is wrong;
"embellished" means true in a narrow sense, but the reader understands more.

| # | What is written | What the code does | Verdict |
| --- | --- | --- | --- |
| 1 | SECURITY.md:62 "volee never deletes branches" | It deletes a **local** branch in two cases: closing a mission, when volee recorded creating the branch and it is proven in its base (`daemon/acts.rs:1857` `delete_branch`, `git/cli.rs:950` `update-ref -d` with the expected tip); and taking back a branch it had just made for something that did not start, still at the commit it was made at (`daemon/trees.rs:530` `unmake`, `:549` `take_back`; `daemon/prepare.rs:1083` `remove_unused`). Never a branch on the remote. The Journal keeps the command that brings it back. | False |
| 2 | SECURITY.md:86 "The hook token sits in the settings file that holds the hooks" | The token is `<state>/hook-token`, mode 0600 (`cli/hook_token.rs:25`). The settings hold only a command, with no port and no token (`cli/cmd/hook.rs:101` `relay`). | Out of date, and the truth is better |
| 3 | README.md:105, introduction.md:41, overview.md:10, SECURITY.md: "The daemon never starts an agent" | It starts no **new** agent. But it does start Claude Code by itself: `claude --bg --resume <session> <text>` to wake a resting agent with a report, a message or its next action (`daemon/actions/fix.rs:235`; `reports.wake` is on by default, `config/lib.rs:352`); `claude -p` for one-line descriptions and reviews (`daemon/describe.rs`, `daemon/review.rs:106`); and `claude stop` on a copy made by mistake (`daemon/actions/fix.rs:254`). | Embellished |
| 4 | introduction.md:46 "Nothing leaves your machine but what Claude Code, git and `gh` send themselves" | volee has no HTTP client of its own, so the words hold. But **volee runs those programs without being asked each time**: descriptions (on by default) send the start of an agent's task to Claude; automatic reviews let Claude read the change; `gh` and `git ls-remote` ask the forge. See section 4. | Embellished: the security page must say what volee triggers |
| 5 | introduction.md:44 "The only messages it sends are those you write [...] and a short report" | It also sends: the next action of a mission and one reminder per action (`daemon/missions/keep.rs:163`, `:216`), the notice of a role you gave (`daemon/notices.rs`), a warning that two workers change the same file or that the mission's branch moved (`daemon/asides.rs`), and what an agent writes to one under it (`daemon/letters.rs`). | False |
| 6 | git.md:129 "A merge is the one place volee changes a repository" | It also adds and removes worktrees, creates `mission/<name>` (`git/mission.rs:86`), moves it forward when a worker delivers (`git/mission.rs:181` `advance`), and deletes branches (line 1). | False |
| 7 | git.md:32 "The daemon never fetches: what you fetched is what it sees" | No `git fetch` in the daemon, but it asks `origin` for its tags with `git ls-remote` for a mission that prepares a version (`git/refs.rs:56`). The **client** runs `git fetch --quiet origin` before it launches a worker (`tui/launch/run.rs:111`). | Embellished |
| 8 | environment.md:25 and :55, for `VOLEE_AGENT_REGISTRY`: "Unset or empty: none is read" | Unset, volee looks for the registry of another tool at its default place and reads it when it exists (`cli/cmd/daemon.rs:94` `external_registry`). interface.md:278 says it right. | False |
| 9 | roadmap.md:7 and troubleshooting.md:48: the live view works "with Rex and tmux only"; SECURITY.md: "through Rex or tmux" | tuios and herdr too, through their own viewers (ADR 0037, `live/`), and a plain terminal. | Out of date |
| 10 | overview.md:56 (diagram) and claude-code.md:9: "http hooks" | The hooks are **commands**, `volee hook <Event>`, that relay the event to the daemon over loopback HTTP (`cli/cmd/hook.rs`). | Out of date |
| 11 | SECURITY.md:63 "removes a worktree only when you ask" | Also when a lead asks, for a worktree where an agent under it worked (`daemon/acts.rs:1678`), when a coordinator releases a worker of its mission (`daemon/release.rs:54`), when a mission is closed, and when what volee had just made it for did not start. What git would lose keeps the worktree in every case. Work not proven merged can be **set aside** (ADR 0058, `daemon/set_aside.rs:1`): the worktree goes, the branch stays. | Incomplete |
| 12 | installation.md:28: the installer "checks its SHA-256 checksum" | Only when the machine has the `sha256sum` command. Without it, the script says that it skips the check and goes on (installer 0.26.0, `verify_checksum`, line 1664). The checksum comes from the same release as the archive, and no signature or attestation is published. | Embellished |
| 13 | configuration.md:3 "Everything volee reads is in `~/.config/volee/`" | True of its settings only: section 2 lists the rest. | Badly worded |
| 14 | installation.md "Uninstall" | Correct as far as it goes; it leaves the installer's receipt, its `env` files and the lines in shell profiles. It also ends with "worktrees and branches are not touched" without saying that some were made by volee. See section 7. | Incomplete |
| 15 | getting-started.md:42: automatic review is "off: it uses your Claude quota" | True only of the guided start, which writes `auto = false` unless you tick it (`cli/cmd/setup_host.rs:165`). **With no `config.lua`, or one that does not say, the review is on** (`config/lib.rs:269`; test at `:1355`). The box of the guided start is unticked (`tui/setup/mod.rs:491`). Descriptions are on in both cases, and the guided start does not mention them. | Embellished |
| 16 | SECURITY.md:60 "volee merges when you confirm it, or by an automatic merge" | A lead merges too, for work under it, with `volee merge` (`daemon/acts.rs:697`, `By::Lead`). It is told to do so only when you ask; volee cannot prove that you did (ADR 0036). | Incomplete |

Two places where the intent documents (AGENTS.md, comments) are behind the code,
without effect on readers: AGENTS.md still says the daemon observes "hooks over
`http`", and "never `SIGKILL`" is true of agents but not of volee's own children
(section 5, line 8).

## 2. What volee reads, and when

| Claim | When | Proof |
| --- | --- | --- |
| The events Claude Code sends to its hooks: 16 kinds, with the text of prompts, tool calls and their input. | Each time one happens, in every session of the account once connected | `setup/agents/claude.rs`; `daemon/hook_server.rs:138` |
| The list of sessions, with `claude agents --json`. | Every 5 s, configurable | `config/lib.rs:635` `poll_interval` |
| Claude Code transcripts (`~/.claude/projects/.../<session>.jsonl`): prompts, plan, files touched, commands, final summary, results of tests. One module only, files up to 512 MB. | When a finished work is read or prepared | `daemon/transcript.rs:1`, `:43` |
| The **names** of the folders in `~/.claude/projects`, never what is in them. | Guided start | `setup/ais.rs`; ADR 0023 |
| Your home folder, to find repositories: 4 levels, 30,000 entries at most, heavy and system folders skipped. | Guided start | `setup/ais.rs:21` |
| Repositories: status, log, diff, worktrees, branches, through your own `git`. | While agents work in them, and when you open a work | `git/cli.rs` |
| Pull requests and their checks, through your own `gh`. | At start (`gh auth status`); then for branches with work, not more than every 5 min for a branch already looked up; before a merge | `daemon/server.rs:620`; `daemon/agents_view.rs:56`; `git/forge.rs:336` |
| The list of processes (`ps`), and the environment of the candidates, of which it keeps only the variables that identify a session or a launch. | To find in which pane an agent runs, and who calls volee | `mux/process.rs:211` |
| Working folders and program files of processes (`lsof`). | Before removing a worktree or closing a mission | `mux/programs.rs:81` |
| The screen of an agent, with the lines its terminal kept above. | **Only while you have its view open** | `live/lib.rs`; ADR 0017, 0064 |
| Its own settings: `config.lua`, `rules.lua`, `repos.json`, `tui.json`, `sound.json`; and `.volee/rules.lua` of a repository. | At start and when they change (depends on the file) | `config/lib.rs`; `rules/engine.rs:88` |
| The registry of another agent tool, when it exists at its default place, or where `VOLEE_AGENT_REGISTRY` says. Read, never written. | At start and while running | `cli/cmd/daemon.rs:94` |
| The size of worktrees and of their build folders. | When you open Worktrees | `daemon/disk.rs:1` |

Not read: Claude Code's internal files other than the above, and its
credentials. volee sees no token of `gh` or `git`: it runs them.

`volee demo` starts no daemon and reads no agent: invented data, your theme and
your keys.

## 3. What volee writes, and where exactly

| What | Where | When, and on whose word | Proof |
| --- | --- | --- | --- |
| 16 hook entries | `~/.claude/settings.json`, or `$CLAUDE_CONFIG_DIR/settings.json` | `volee agents setup`, your yes in the guided start, or your yes to the update the interface offers (`cli/cmd/setup_host.rs` `connection_outdated`). `volee doctor --remove` takes them out | `setup/agents/claude.rs:16` |
| The same, for one project | `<project>/.claude/settings.local.json` | `volee agents setup --project` | `setup/agents/claude.rs:49` |
| Its own configuration | `~/.config/volee/`: `config.lua` (created once, never overwritten), `repos.json`, `tui.json`, `sound.json` | Your yes in the guided start, or a change you make in volee | `cli/cmd/setup_host.rs:165`; `config/repos.rs:80` |
| Its state | `~/.local/state/volee/daemon/`, mode 0700 | As it runs | `daemon/server.rs:665` |
| Worktrees | `<repository>/.claude/worktrees/` (Claude Code makes most of them; volee makes those it prepares and those of missions) | A launch asked for by you or by one of your agents | `git/mission.rs:86`; ADR 0053 |
| Branches | `mission/<name>`, and the branch of each worktree | Same | `git/mission.rs:86`; ADR 0050 |
| Ignored files copied into a new worktree | Those `.worktreeinclude` names, **without a question**; and those the person ticked, such as `.env.local`. The agent can read them. Refused **by their name** only: production, other stages, keys, certificates, credentials. A secret under another name is copied. Never over an existing file, never through a link | When a worktree is made | `git/mission.rs:363` `copy_included`; `git/carry.rs` `refused`; `daemon/prepare.rs:61`, `:867` |
| A login service | `~/Library/LaunchAgents/org.volee.daemon.plist`, or `~/.config/systemd/user/volee.service` | Only `volee daemon install`: never by the installer or the guided start | `cli/cmd/login.rs:14`, `:100`, `:131` |

**How the settings of Claude Code are written.** Only volee's own entries are
added; the others stay. The file is written beside, then renamed over. Its
permissions and a symbolic link are kept. A file that is not valid JSON is
refused, not replaced. **No backup is made.** If volee had to create the account's
file, `{}` stays in it after the removal. Each
entry is a command, `VOLEE_HOOK=1 <path of volee> hook <Event>`. `--dry-run`
shows what would be done. (`setup/agents/claude.rs:457`,
`cli/cmd/agent_hooks.rs:378`)

**What the state folder holds.** `volee.db` (SQLite, mode 0600,
`store/store.rs:213`): the raw events, so **your prompts and the input of tools,
in clear**, messages, the journal, reviews, launches, missions. Also
`hook-token`, the port, `logs/daemon.log`, the instructions given to each
launched agent (`briefs/`), `roles.json`, ignored projects.

**How long.** Raw events, old reports and messages are erased after 14 days
(`history.days`, 0 keeps them; `config/lib.rs:367`), one minute after the daemon
starts, then every 6 hours (`daemon/history.rs:22`). The journal and the launches stay. So
does a summary of each session, **which holds its first request, 8,000 characters at
most** (`daemon/digest.rs:38`). The summary goes too once Claude Code no longer lists
the session, no launch names it and its events are all gone (`daemon/history.rs`
`erase`).

**The installer** (script of 0.26.0, read line by line, not run):

1. downloads one archive from the GitHub release;
2. checks its SHA-256 if `sha256sum` exists (section 1, line 12);
3. copies `volee` into `$XDG_BIN_HOME`, `$XDG_DATA_HOME/../bin` or
   `~/.local/bin`;
4. writes a receipt, `~/.config/volee-cli/volee-cli-receipt.json`;
5. unless that folder is already on the `PATH`, or
   `VOLEE_CLI_NO_MODIFY_PATH=1`: writes `env.sh` and `env.fish` beside the
   receipt, adds one line to `.profile`, to each of `.bashrc`, `.bash_profile`
   and `.bash_login` that exists, and to `.zshrc` or `.zshenv`, then creates
   `~/.config/fish/conf.d/volee-cli.env.fish`.

It uses no `sudo`, starts nothing, touches no Claude Code file and installs no
updater.

## 4. What leaves the machine

volee has **no server, no account, no telemetry and no update check**: no crate
of the workspace depends on an HTTP client (`Cargo.toml` of each crate; `hyper`
is there for the local hook server, through `axum`). What leaves goes through
programs you already use, with your sign-in.

| What goes out | To | When | How to turn it off | Proof |
| --- | --- | --- | --- | --- |
| The start of an agent's task, or your first requests to it: 1,500 characters at most. Model `haiku`, no tools, no hooks, no project read. | Anthropic, through `claude -p` | **On by default.** Once per agent, again if its task really changes | `descriptions = { model = false }` | `daemon/describe.rs:62`, `:480` |
| A finished change, read by `/code-review` in plan mode, editing tools refused. Model `haiku`, one reviewer, two for a high risk. | Anthropic, through `claude -p` | When you press `r`; automatically if `review.auto` is on (section 1, line 15) | `review = { auto = false }`, or `enabled = false` | `daemon/review.rs:106`; `rules/settings.rs:90`; `config/lib.rs:269` |
| Names and paths of the projects found, and what the setup session reads: README, AGENTS.md, CLAUDE.md, manifests | Anthropic, through `claude` (Sonnet) | Guided start, **after your yes**. Answering no gives the same setup by hand | Answer no | `tui/launch/setup.rs:166` |
| A report, a message, the next action of a mission | Anthropic, through the agent's own session | When an agent ends, fails or asks; when you or a lead write | `reports = { wake = false }`: told at its next turn, not woken | `daemon/reports.rs`; `config/lib.rs:345` |
| Whatever an agent you launched sends | Its provider | It is an ordinary Claude Code session | | `tui/launch/run.rs:409` |
| Questions about pull requests and repositories; a merge | Your forge, through `gh` | Section 2; a merge as in section 6 | Without `gh`, volee does without | `git/forge.rs:336`, `:377`, `:384` |
| `git fetch --quiet origin` | Your remote | Before launching a worker, 20 s at most, and the launch goes on if it fails | None found | `tui/launch/run.rs:111` |
| `git ls-remote --tags origin` | Your remote | Only for a mission that prepares a version: every 10 min, every minute once the tag exists locally | None found | `git/refs.rs:56`; `daemon/missions/facts.rs:26` |

**volee never runs `git push`**: there is no such call outside tests. An agent
can push, like any Claude Code session, within its own permissions. A merge
through `gh` changes the remote.

**The setup session** is held tighter than an ordinary one: manual permission
mode, no editing tools, reads refused in `~/.claude`, `~/.ssh`, `~/.aws`,
`~/.gnupg`, `~/.config`, `~/.netrc`, `~/Library`, and for `.env*`, `*.pem`,
`*.key` and SSH keys (`tui/launch/setup.rs:184`, `CLOSED`).

**Ports and sockets.**

| Door | Who can open it | Proof |
| --- | --- | --- |
| Unix socket `<state>/volee.sock` | Your user only: mode 0600 in a folder of mode 0700. volee then looks at which program calls (section 6). | `daemon/server.rs:814`, `:671`, `:847` |
| `127.0.0.1:47835`, or a free port when it is taken: the hook server | Programs of this machine only. Every route needs the token, except `/healthz`; else 401. Bodies over 8 MiB refused. | `daemon/hook_server.rs:57`, `:137`, `:152`, `:40`; `config/lib.rs:617` |

Nothing listens on the network.

## 5. What volee never does, and the exceptions

Say the exception in the same sentence as the rule.

| # | Never | Except | Proof |
| --- | --- | --- | --- |
| 1 | Starts a new agent on its own | It starts one when you ask, or when one of your agents does with `volee launch`: any agent may launch a worker or a mission (section 6). It **resumes** a resting one to hand it a report, a message or an action. And it runs `claude -p` for a moment: a description, with no tool; a review, in plan mode with the editing tools refused. Not proven stronger for the review: do not write that it cannot change anything. | `daemon/actions/fix.rs:235`; `daemon/describe.rs:480`; `daemon/review.rs:106`; ADR 0015, 0030, 0061 |
| 2 | Types into an agent | Your own keys, in the view you opened and only in INSERT, which you choose. In NORMAL no key goes; moving in the history may send turns of the mouse wheel. A message goes through Claude Code's own channel, never by typing. | `daemon/letters.rs:7`; ADR 0017, 0064 |
| 3 | Runs a command it proposes | It types it at a prompt of its own and leaves Enter to you. | `mux/rex.rs:342`, `mux/tmux.rs:437`; ADR 0015 |
| 4 | Decides a permission for you | None in volee: a lead cannot either. Claude Code itself decides in its `auto` mode, and then **nothing reaches volee**. | `daemon/delegation.rs:540` `may_decide` |
| 5 | Merges without a decision | An automatic merge **you turned on in your own rules**: off by default, repository by repository, never for a high risk, never when the base is a guess. **Low risk is the default, not a limit**: your own `auto_merge` function may accept a medium one, and your own `risk` function decides what is high. And a **lead** merges work under it: it is told to do so only when you ask, but volee cannot prove that you did (ADR 0036). | `rules/settings.rs:155`; `rules/defaults.rs:95`; `rules/engine.rs` `auto_merge_of_these_files`; `daemon/actions/mod.rs:600` |
| 6 | Pushes, or deletes a remote branch | A merge through `gh` changes the remote. Whether the forge then deletes the branch is a setting of the forge. | `git/forge.rs:384` |
| 7 | Forces the removal of a worktree | None. Uncommitted or untracked files, a lock, a living agent or program: it is kept. A file git ignores keeps it too, unless its name is one builds use (`target`, `node_modules`, `build`, `out`, `dist`, `coverage`, `venv`...: `git/sensitive.rs:21`, `:192`). **It is judged by the name only**: a hand-filled `out/` goes with the worktree, unsaid. Freeing the disk is stricter, it wants the file that makes the folder again beside it (`git/builds.rs`), and only the person may (`daemon/disk.rs:255`). You, not a lead, may agree to lose the others, one worktree at a time. | `git/cli.rs:612` `removal_refusal`; `daemon/acts.rs:1660` |
| 8 | Kills an agent (`SIGKILL`) | It asks it to end, with `SIGTERM` or `claude stop`: when you confirm it, when a mission is closed, or when a worker is released by its coordinator or its lead (`daemon/release.rs:54`). Closing a mission also stops **the programs its agents left**, one by one, only those proven theirs, with `SIGTERM`. A copy that Claude Code started instead of resuming a session is stopped at once, without asking (`daemon/actions/fix.rs:560`, `:650`; `tui/again.rs:158`). `SIGKILL` is only for what volee started itself and that does not end: git after 2 s, a preparation command. | `tui/close/programs.rs:1`, `:252`; `git/command.rs:7`; `prepare/run.rs:181` |
| 9 | Lets a repository loosen your rules | None: `.volee/rules.lua` can raise a risk, not lower it, and its `auto_merge` and `editors` are ignored, unless you trusted that repository. **The rest applies, trusted or not**: it can choose or skip the AI review, change the held question delay, and its `finished` function decides what counts as finished work (reference/rules.md does not name that one). | `rules/engine.rs:88` |
| 10 | Changes another setting of Claude Code | None found. | `setup/agents/claude.rs` |
| 11 | Runs a repository's setup commands without a yes | None. Never agreed: the agent starts without them. A yes, the person's only, is for these exact commands and for the content of the files known to change what runs: all is read again before each command, and any content not agreed to asks again, while the agent waits (`prepare/recipe.rs:170` `changed`; `daemon/prepare.rs:618`, `:649`). ADR 0053 says that this list of files is never complete. Variables whose names look like secrets are not passed on. | ADR 0053; `prepare/run.rs:277` |

**The limit to state plainly.** volee protects against an agent that oversteps,
not against a program built to deceive. Anything that runs as you can open a
terminal that looks like yours, or write volee's files (SECURITY.md, ADR 0059).
volee is not a sandbox: what an agent may do is set by Claude Code. volee passes
no permission mode when it launches one, so the agent takes yours. A lead and a
coordinator get no editing tools (`tui/launch/mod.rs:48`), but they still have a
shell.

## 6. What needs a yes, and from whom

How volee knows who asks: it follows the parents of the program that calls. An
agent found among them is that agent. No terminal, or any doubt, is **not the
person** (`daemon/delegation.rs:134` `caller`, ADR 0059).

| Act | You | A lead, at your request | Any other agent | Proof |
| --- | --- | --- | --- | --- |
| Allow or deny a permission | Yes | **Never** | Never | `daemon/delegation.rs:540` |
| Answer an agent's question | Yes | Only with `lead = { answers = true }` (off by default), and only for agents under it | Never | `daemon/delegation.rs:275`; `config/lib.rs:408` |
| Merge | Yes, after a confirmation | Work under it only; refused if the base is a guess, the last tests failed, or the checks fail or still run | Never | `daemon/acts.rs:697`; `daemon/actions/merge.rs:175` |
| Deliver a worker's work into its mission's branch (forward only, no question asked) | | | The worker itself | `daemon/trees.rs:1076` |
| Remove a worktree | Yes | Where an agent under it worked | Never, but for a release | `daemon/acts.rs:1678` |
| Close a mission, set work aside | Yes | What is under it, or under no lead that runs | Never: a coordinator does not close its own mission | `daemon/delegation.rs:615`; `daemon/set_aside.rs:1` |
| Release a worker that is done (end it, remove its worktree) | Yes | A worker under it | The coordinator of its mission: once its work is delivered, or when it says that another worker went on with it | `daemon/release.rs:54` |
| Change a risk, clean builds, agree to setup commands, ignore a project | Yes | Never | Never | `daemon/acts.rs:667`; `daemon/disk.rs:255`; `daemon/prepare.rs:838`; `daemon/project_acts.rs:74` |
| Launch a worker or a mission | Yes | Yes | **Yes**: any agent may. No setting prevents it | `daemon/delegation.rs:396` `may_put` |
| Launch a lead | Yes | Yes | Never | same, `:408` |

A person who merges is **not** stopped by the checks of a pull request, and volee does
**not** show their state (read again at `c46bb4e39`; an earlier version of this file said
that it did). An automatic merge does not look at them either. Only a lead is refused while
they fail or still run (`daemon/actions/mod.rs:666`; `daemon/actions/merge.rs:171`).
Checks that GitHub does not show to volee count as none, and refuse nobody
(`git/forge.rs`, `checks_state`).

**With no answer:**

| Situation | What happens | Proof |
| --- | --- | --- |
| A permission waits | Held for 1 h. Claude Code shows its own dialog at the same time, and the first answer wins. | `config/lib.rs:612` |
| A question waits | Held for 24 h, same. One asked with `ask_human` waits without limit. | `config/lib.rs:614`; `daemon/questions.rs` |
| The time is over | volee answers nothing. Claude Code asks in its terminal. **Silence is never a yes.** | `daemon/decisions.rs:1` |
| The lead may answer, and does not | The question calls you after 2 min, or at half of its hold | `daemon/delegation.rs:31` |
| The daemon is stopped, or crashes while it holds | The connection drops; Claude Code asks in its terminal. Nothing lost, nothing decided. | `daemon/decisions.rs:24` |
| No daemon | The hook gives up at once when nobody listens (300 ms at most), exits 0 and starts nothing. Claude Code behaves as without volee. | `cli/cmd/hook.rs:10` |
| The interface is closed | The daemon goes on. Agents are not its children. | `cli/connect.rs:83` |
| The configuration is broken | It is ignored, with a warning. The lead's right to answer is then off. | `cli/cmd/daemon.rs:417`; `daemon/delegation.rs:40` |

## 7. Removing everything

The order matters: hooks first, while the program is still there to remove them.

| Step | Command | Removes |
| --- | --- | --- |
| 1 | `volee agents remove` | volee's entries in Claude Code's account settings |
| 2 | `volee agents remove --project <dir>`, for each project set up that way | The same, in `.claude/settings.local.json` |
| 3 | `volee daemon uninstall` | The login service, if you added it |
| 4 | `volee daemon stop` | The running daemon |
| 5 | `rm ~/.local/bin/volee`, or `cargo uninstall volee-cli` | The program |
| 6 | `rm -r ~/.local/state/volee/daemon ~/.config/volee` | History, token, logs, configuration |
| 7 | `rm -r ~/.config/volee-cli`, `rm ~/.config/fish/conf.d/volee-cli.env.fish`, and the line that loads `volee-cli/env.sh` in your shell files | What the installer left. **Missing from the documentation today.** Remove the line first: a shell that loads a missing file prints an error. |

**What stays, on purpose:**

- your repositories, with the worktrees in `.claude/worktrees/` and the branches
  `mission/*` and `worktree-*` that launches made;
- Claude Code's sessions and transcripts, and agents that are running: they go on;
- `.volee/rules.lua` in a repository, if you wrote one.

Agents launched by volee before step 1 also got the hooks through a settings file
in the state folder. They keep calling a missing program until they end. Deleting
the program before step 1 does the same to every session: Claude Code should
report a hook error and go on, **unverified**, to try before writing it.

## 8. Requirements, systems and limits

| Claim | Proof |
| --- | --- |
| macOS (Apple Silicon, Intel) and Linux (x86_64, ARM64). | `dist-workspace.toml` |
| Linux binaries need glibc 2.35: the installer checks it and stops when the system is older. Alpine and other musl systems: build from source. | Installer 0.26.0, `check_glibc`, line 517 |
| No Windows. No Homebrew formula, no crates.io package. | `dist-workspace.toml`; roadmap.md |
| Claude Code 2.1.330 or later. | `crates/volee-harness/src/claude.rs:38` |
| git 2.40 or later. | Documentation only (`git/lib.rs:37`): no check in the code. Say "tested with", or have it checked. |
| `gh` is optional, but for one thing: a repository with a remote (`owner/name` at the end of its address, whatever the host) is merged by its pull request only, through `gh`. Without `gh`, volee refuses to merge it. A merge on the machine is for a repository with no such remote. | `daemon/server.rs:620`; `daemon/actions/merge.rs:1`, `:89`; `git/remote.rs:13` |
| A multiplexer is optional: Rex, tmux, tuios, herdr. Zellij is recognised but has no adapter. | `mux/`; `setup/machine.rs:53` |
| From source: Rust 1.90. | `Cargo.toml` `rust-version` |
| Before 1.0: only the latest release gets security fixes. | SECURITY.md |
| A newer version can upgrade the database, and an older one then refuses it. | installation.md; `store/migrations.rs` |
| MIT or Apache 2.0, at your choice. | `LICENSE-MIT`, `LICENSE-APACHE` |

**Which agents.** Claude Code is the one supported today. How the site says it, and
where: [plan.md](plan.md), section 1. The table below is for the page "Agents".

| | Claude Code | Codex CLI, OpenCode, Gemini CLI and others |
| --- | --- | --- |
| Seen by the guided start | Yes | Yes, "not supported yet" (`setup/ais.rs:297`) |
| Listed, with state, risk, finished work | Yes | No |
| Permissions and questions held in volee | Yes | No |
| Ask you a question through MCP | Yes | Yes: `volee mcp --join <name>`, tools `ask_human` and `read_answers`; nothing wakes the agent when you answer |
| Launched, resumed, messaged | Yes | No |

**Claude Code's `auto` mode** decides permissions itself: none reaches volee.
Questions and finished work still do. getting-started.md says that this mode is
the default for many people (**unverified**), so many first trials will show no
permission at all.

## 9. What the coming versions change here

Not true today: write these only once the version is out. The sentence to publish is
always that of the version out on that day.

| Version | Changes this register | Source |
| --- | --- | --- |
| 0.28.0, else 0.29.0 | A folder named `out`, `build` or `dist` no longer goes with a worktree on its name alone: a file beside it must show that a build makes it again. Section 5, line 7. The page has the new sentence; the one of SECURITY.md is in [security-md-fixes.md](security-md-fixes.md). | Read: `git/sensitive.rs:267` on `mission/volee-0-30-0` |
| 0.28.0 | A new file, `~/.config/volee/settings.json`, for what is chosen inside volee; `config.lua` still wins. | ADR 0066 on `mission/volee-0-28-0` |
| 0.28.0 | `volee tune` changes the model or effort of one agent: the daemon stops and resumes it, at rest. A new exception to section 5, line 1. No agent can change a permission mode. | ADR 0067, same branch |
| 0.28.0 | More than three agents at once needs a yes. It is an instruction to agents, **not a lock**: do not sell it as protection. | ADR 0070, same branch |
| 0.30.0 | One screen. A permission is answered in two steps (a digit, then Enter), with 5 s to undo an answer. | ADR 0071 on `mission/volee-0-30-0` |
| Not known | volee reads the output files of commands that run, to show them live; it keeps nothing. A new line for section 2. **Decided, no code in 0.30.0** | ADR 0074, same branch |
| 0.30.0 | An agent can ask for an opinion without waiting for it. | ADR 0072, same branch |

0.27.0 is out: its two modes of a conversation are in section 5, line 2.

No branch of a version corrects the lines of section 1 or touches SECURITY.md. The
branch `docs/correct-safety-promises` does, for SECURITY.md and the README; it waits for
a yes.

## 10. Left to verify by a trial

Not run: this register comes from reading, on a machine where volee was in use.

1. What Claude Code shows when the hooks point at a deleted program.
2. The whole of section 7 on a clean account, on macOS and on Linux, with a list
   of the files before and after.
3. The installer without `sha256sum`: the message, word for word.
4. The oldest git that works.
5. How many calls to Claude an ordinary day makes for descriptions and reviews.
   No figure exists: give none.
