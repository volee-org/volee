# Proofs of the texts of this folder

Read on `mission/volee-0-30-0` at commit `c3d7ce4c1` (28 December 2026), which
contains 0.27.0, 0.28.0 and 0.29.0. Several of its commits say "wip, not compiled":
**read again on the day 0.30.0 is tagged.** Nothing was run: this is the code, the
recorded screens (`*.snap`) and the documentation of that branch. Paths are short:
`daemon/acts.rs` is `crates/volee-daemon/src/acts.rs`, `tui/` is
`crates/volee-tui/src/`, `guide/` is `docs/src/guide/`.

## Not in 0.30.0, so not in the texts

The layout of 0.30.0 does not change any more. **The demo and its pictures draw the tree of
the recorded screens of `c3d7ce4c1`** (`tui/snapshots/volee_tui__shell_tests__tree_*.snap`),
in a part of their own, to be replaced for 0.31.0. The texts say "one screen" and "the top
line", never the shape of the tree: they hold in both versions.

### 0.31.0

| What | State at `c3d7ce4c1` | What the texts do |
| --- | --- | --- |
| The tree of cards on a trunk in the middle, one branch per mission, colours of agents on the cards (ADR 0071, points 8 to 14) | Its base is there and unused (`tui/lib.rs:74`, "the cards of the new Tree [...] will read it"). Drawn on `mission/volee-0-31-0` | Not mentioned |
| `s` sorts the list, a click folds a row (ADR 0071, point 16) | Not there. Written in the branch of a worker of the same work | Not mentioned |

### Version not known

| What | State at `c3d7ce4c1` | What the texts do |
| --- | --- | --- |
| What a command writes, live, with `R`, and `+` as a tree of what runs (ADR 0074) | No code found: only the decision | Not mentioned. To add to the home page once it is there |
| Selecting text from the keyboard (ADR 0073) | Written and not used yet (`tui/lib.rs:77`, "VISUAL will use it") | Not mentioned |

## The home page

| Section | Claim | Proof |
| --- | --- | --- |
| Title | Your agents on one screen, answers from there, finished work stays until read and merged or tidied. **True of the agents volee supports, so of Claude Code only**: the line "Supported agent today" must stay in sight beside the install command | `harness/claude.rs`; `claude agents --json`: guide/concepts.md "Agent"; guide/decisions.md "Finished work" |
| | Not in the list: a `claude -p` run | guide/concepts.md "Agent" |
| | Free and open | `LICENSE-MIT`, `LICENSE-APACHE` |
| The problem | By name and since when; what was left open; for whom | `tui/draw/bars.rs:111`; `tui/snapshots/volee_tui__shell_tests__tree_120x40.snap`; guide/decisions.md "Finished work" |
| How it works, 1 | Asks before it writes | `tui/setup/snapshots/volee_tui__setup__tests__start_choices_100x30.snap` ("nothing has been written") |
| | Its own lines, the others untouched | `setup/agents/claude.rs:17` (16 events), `:399` (removal) |
| How it works, 2 | `M`, then a digit, then `↵` | ADR 0071, points 5 to 7; `tui/messages/request.rs:711` "nothing leaves without ↵"; `tui/gestures.rs:39` |
| | Five seconds, `u` | `tui/messages/outbox.rs:23`. **Exception**: a request that would end within that time is answered at once, and the screen says so (`:26`; guide/decisions.md) |
| How it works, 3 | Finished is "committed and stopped"; summary, files, risk, left open | `daemon/agents_view.rs:1157`; `tui/act/snapshots/volee_tui__act__tests__work_100x30.snap` |
| | The risk is judged by rules: paths, migrations, size, tests | `rules/defaults.rs:31` |
| | `d`, `f`, `m` then `y` | guide/decisions.md, table of keys; `tui/act/snapshots/volee_tui__act__tests__merge_100x30.snap` |
| One mission | `space a w`, one agent; `space a m`, a coordinator | `tui/leader.rs`, `AGENTS`; `tui/snapshots/volee_tui__screen_tests__launch_100x30.snap` ("WILL RUN") |
| | A separate copy (a git worktree) | `tui/launch/mod.rs:936` (`claude -w`) |
| | `mission/<name>`, one per repository, the first agent right on it | `daemon/trees.rs:463`; ADR 0050; guide/concepts.md "One branch for a mission" |
| | Forward only, the second to deliver settles the conflict | `git/mission.rs:181`, `:221` (`--ff-only`); `daemon/trees.rs:1056` |
| | Read once everybody rests and all is delivered | ADR 0050; guide/concepts.md |
| A question, an opinion | Red `◉`, yellow `◐`, opinions after what is stopped | `tui/draw.rs:558`; `tui/messages/request.rs:63`; ADR 0072, points 3 and 4 |
| | Sound for a question on, for an opinion off, **for a permission off** | `config/settings.rs`, `ROWS`: `sound.question` ON, `sound.permission` OFF, `sound.opinion` OFF |
| | Silence is never a yes | `daemon/decisions.rs:13`, `:24`. Held one hour (permission) and one day (question): `config/lib.rs:622`, `:624` |
| | One text, and something to look at if there is any | ADR 0072, point 2; `cli/main.rs`, `Feedback` |
| | The answer goes as a message, and says it is not a permission | `daemon/questions/feedback.rs:480`; `proto/questions.rs:106` |
| Before anything is merged | Refused if the branch moved | `daemon/acts.rs:791` |
| | Automatic merge off, by repository, never high | `rules/settings.rs:155`, `:160`; `rules/engine.rs:320` |
| | Removal never forced; uncommitted work; an agent in it | `git/cli.rs:868`, `:654`; `daemon/acts.rs:1865` |
| | Ignored files: kept, unless agreed to, or a build makes them again. **The folder is now judged by the file beside it, no longer by its name alone** | `git/builds.rs:28`, `:61`; `git/sensitive.rs:31`; `daemon/acts.rs:1839`. A file kept by hand in such a folder still goes: `git/sensitive.rs`, first lines |
| | No `git push` | No call in `crates/` but in tests. A merge through `gh` does change GitHub |
| | A lead merges only what is under it, told to do so when asked | `daemon/acts.rs:762`, `:772`; `tui/launch/lead.rs:163`. Refused when the base is a guess, the last tests failed, or checks fail or run: `daemon/actions/mod.rs:643`, `daemon/actions/merge.rs:175` |
| Set it your way | The lines of the window | `config/settings.rs`, `ROWS`; `tui/settings/snapshots/volee_tui__settings__tests__settings_held_120x40.snap` |
| | `tab`: model, effort, permission mode of the selected agent | `tui/settings/agent/snapshots/volee_tui__settings__agent__tests__agent_120x40.snap`. It stops the agent and starts it again |
| | `config.lua` wins, volee writes it only when there is none | ADR 0066; `cli/cmd/setup_host.rs:70` |
| | The four keys of the extract | guide/configuration.md; `config/lib.rs:1198` (`quiet_hours`); `config/example.lua`. The extract was not run. A change of `repos` needs `volee daemon stop`; the three others hold within two seconds |
| What it works with | Claude Code 2.1.330 | `harness/claude.rs:38` |
| | What volee starts opens in volee | `tui/live/io.rs:104`; guide/multiplexers.md "Without a multiplexer" |
| | A session opened by hand has no screen in volee; `←` at its empty prompt | `tui/see.rs:237` |
| | Rex, tmux, tuios, herdr; Zellij | `mux/lib.rs:217`; `tui/see.rs:264`. Tried by the project with the versions named in guide/multiplexers.md |
| When you step away | Five minutes, any key, `b`, never | `tui/idle.rs:33`, `:41`; `tui/app.rs:2086`; guide/birds.md. A mouse only pushed aside brings nothing back, and `n` opens a request over the birds |
| Install | Systems, glibc | `dist-workspace.toml`, `targets`; guide/installation.md |
| | git 2.40: documentation only, no check in the code | guide/installation.md |
| | The demo starts nothing | `cli/cmd/tui.rs:25`; `tui/demo/mod.rs:1` |
| Questions | The start of a task, 1,500 characters, small model, on by default | `daemon/describe.rs:62`, `:478`; `config/lib.rs:310` |
| | Reviews: off at the guided start unless ticked, **on by default** | `tui/setup/mod.rs:502`; `config/settings.rs`, `ROWS`, `review.auto` ON; `config/lib.rs:277` |
| | Reports, messages, actions start a resting agent again | `daemon/reports.rs:9`; `daemon/actions/fix.rs:235`; `config/lib.rs:359` |
| | Closing volee | `cli/connect.rs:91`, `:109`; `daemon/decisions.rs:24`; `cli/cmd/hook.rs:10` |
| | Removing | guide/installation.md "Uninstall"; [facts.md](../facts.md), section 7, for what the installer leaves |
| | Nobody answers a permission for the person | `daemon/delegation.rs:539` |
| | A lead may answer questions, off | `config/lib.rs:415`; `config/settings.rs`, `ROWS`, `lead.answers` OFF |
| | "Not a program made to pass for you" | ADR 0066, consequences; ADR 0059 |
| From the documentation | The two answers and their words | `tui/messages/items.rs:734`; `tui/messages/snapshots/volee_tui__messages__tests__night_permission_120x40.snap` |

## First steps

What is not listed here is in the table above, or in [facts.md](../facts.md) (sections 3, 7
and 8) for the installer.

| Heading | Claim | Proof |
| --- | --- | --- |
| Look around first | `M`, `?`, `q` | `tui/gestures.rs`; guide/interface.md "Keys" |
| Open volee for the first time | Four screens, nothing written before a yes | `tui/setup/snapshots/volee_tui__setup__tests__start_found_100x30.snap`, `start_theme_80x24`, `start_choices_100x30`, `start_ai_100x30`; guide/getting-started.md "The first run" |
| | It opens by itself once only, when there is no `config.lua` | `cli/cmd/setup_host.rs:69` |
| | The AI reads and cannot edit files | `tui/launch/setup.rs:234` |
| | *Create your lead*, ticked | `tui/setup/snapshots/volee_tui__setup__tests__sessions_100x30.snap`; guide/getting-started.md. The text says that it uses the quota: a lead starts with a first turn of its own |
| | `space u s` | `tui/leader.rs`, `INTERFACE` |
| | `--dry-run`, `--project .` | guide/installation.md "Hooks" |
| Read the screen | The four parts and their keys | guide/interface.md "The screen"; `tui/snapshots/volee_tui__shell_tests__tree_120x40.snap`. Under 100 columns the left part is a panel, opened with `tab`: the page does not say it |
| | `↵` to read, `i` to write, `ctrl+q` twice | guide/interface.md "The live view" |
| Answer your first request | No request in a mode that grants permissions by itself (`auto`) | guide/getting-started.md "See it work" |
| | The first answer wins | `tui/messages/snapshots/volee_tui__messages__tests__night_permission_120x40.snap` |
| Give an agent something to do | The name from the words, **WILL RUN**, `↵` | `tui/snapshots/volee_tui__screen_tests__launch_100x30.snap` |
| | It opens in volee; Claude Code may ask to trust the folder | guide/interface.md "New mission or lead" |
| Read its work, then merge | `1` *Merge it* opens the work first. **In Messages, `o` opens the conversation, not the work** | `tui/messages/snapshots/volee_tui__messages__tests__night_to_read_120x40.snap` |
| | What was left open | guide/decisions.md "Finished work" |
| | No branch deleted by a merge | `tui/act/snapshots/volee_tui__act__tests__merge_100x30.snap` |

## To try on the day, beside [to-try.md](../texts/to-try.md)

1. All of "First steps", in order, on a machine that never had volee: the sentence
   suggested for the first request must really make Claude Code ask, and the one for the first
   mission must really end with a commit.
2. The extract of `config.lua`, with `volee config check`.
3. A session opened by hand, in a plain terminal: `←` at its empty prompt, then `↵` in volee.
4. For the page "Agents": a question and an opinion from an AI volee does not list, through
   `volee mcp`.

## The page "Agents"

[Its text](../texts/en/agents.md) is for 0.30.0 too, read at the same commit.

| Heading | Claim | Proof |
| --- | --- | --- |
| Version | 2.1.330, `claude update` | `harness/claude.rs:38`; guide/installation.md |
| What volee writes | Its own lines, at the next turn, nothing when volee is stopped | guide/installation.md "Hooks"; `setup/agents/claude.rs:17`; `cli/cmd/hook.rs:10` |
| The sessions volee shows | Interactive and in the background, not `claude -p` | guide/concepts.md "Agent" |
| Permission modes | The three that may ask | `proto/tune.rs:63`, `:73` |
| | No request in `auto` | guide/getting-started.md "See it work" |
| | `manual` is `default` | `daemon/digest.rs:178` |
| | `,` then `tab` stops the agent and starts it again | guide/interface.md "The settings of an agent". Only for an agent volee launched |
| | Not said: `bypassPermissions` and `dontAsk`, which volee does not offer | `proto/tune.rs:61` |
| The background | What volee starts; `←`, then `↵`; a pane is found | guide/interface.md "The live view"; `tui/see.rs:237` |
| An AI that is not in this list | A question, an opinion, reading answers, nothing wakes it; not listed, started or followed | `mcp/server.rs:105`, `:133`, `:170`; `setup/ais.rs:297`; reference/mcp.md. **No other AI was tried** |
