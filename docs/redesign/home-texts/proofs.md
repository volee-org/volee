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
| Install, "You connect your agent once" | Asks before it writes | `tui/setup/snapshots/volee_tui__setup__tests__start_choices_100x30.snap` ("nothing has been written") |
| | Its own lines, the others untouched | `setup/agents/claude.rs:17` (16 events), `:399` (removal) |
| See it work | The agents, their questions, the work of `docs-fix` | `tui/demo/scene.rs:255`, `:340` (search-spike, 4 minutes), `:379` (docs-fix). The opinion of `refunds-web` is added by the demo of the site: `volee demo` has none ([fidelity.md](../home/fidelity.md)) |
| | A conversation: `↵` reads, `i` writes, `ctrl+q` then `esc` come back; what is typed while reading reaches nobody | guide/interface.md "The live view"; `tui/live/snapshots/volee_tui__live__tests__foot.snap`, read at `dfa269a5a`. While the agent works, `esc` in INSERT would interrupt it: the text gives `ctrl+q` first |
| | The conversation itself, [demo-words.md](demo-words.md) | Invented for the site: `volee demo` has none. Its files and numbers come from the card of `refunds-web` |
| | `o` opens the result, without the risk; `m` opens the work, then `m` again asks; `f` works from both, though the result does not list it | Read at `b06c3ac6f`: `tui/act/mod.rs`, `open_selected`, and `work_key` on `m`; `tui/missions/window.rs`, `next_key` |
| | Nothing is approved while nothing is said | `daemon/decisions.rs:13`, `:24` |
| | `M`, then a digit, then `↵` | ADR 0071, points 5 to 7; `tui/messages/request.rs:711` "nothing leaves without ↵"; `tui/gestures.rs:39` |
| | **An agent that waits can be opened and answered in its conversation**, read at `a2996ef9e` | A question: done with a real agent by `journeys/live_modes.py:171`; Claude Code shows its dialog while volee holds the request, the first answer wins, the other side closes (ADR 0027; `journeys/question.py:101`). A permission: read in the code only (`daemon/decisions.rs:436`, `settles`), in [to-try.md](../texts/to-try.md) |
| | Any agent, at any time | `↵` and `i` ask only that the agent has a screen (`tui/can.rs:517`, `has_a_screen`). **Exceptions**: a session in a plain terminal or in Zellij, a pane that is not found for sure, an ended session that is not in the background, another AI that asks through MCP. The table "What it works with" says the first, and What is wrong too. While a question is open, it is where the person would write: they answer it first |
| | `refunds-web` works and does not wait | It has a yellow `◐`: it would like an opinion. So the text does not say that it asked nothing |
| | Five seconds, `u` | `tui/messages/outbox.rs:23`. **Exception**: a request that would end within that time is answered at once, and the screen says so (`:26`; guide/decisions.md) |
| | Your own words for an opinion | `cli/main.rs:151`, `Feedback` ("The person can always write their own") |
| | Finished is "committed and stopped"; summary, files, risk, left open | `daemon/agents_view.rs:1157`; `tui/act/snapshots/volee_tui__act__tests__work_100x30.snap` |
| | The risk is judged by rules: paths, migrations, size, tests | `rules/defaults.rs:31` |
| | `d`, `f`, `m` then `y` | guide/decisions.md, table of keys; `tui/act/snapshots/volee_tui__act__tests__merge_100x30.snap` |
| | The exact commit; refused if the branch moved; no branch deleted; the journal | `tui/act/draw.rs:333`, `:361`; `daemon/acts.rs:791` |
| One mission | `space a w`, one agent; `space a m`, a coordinator | `tui/leader.rs`, `AGENTS`; `tui/snapshots/volee_tui__screen_tests__launch_100x30.snap` ("WILL RUN") |
| | A separate copy (a git worktree) | `tui/launch/mod.rs:936` (`claude -w`) |
| | `mission/<name>`, one per repository, the first agent right on it | `daemon/trees.rs:463`; ADR 0050; guide/concepts.md "One branch for a mission" |
| | Forward only, the second to deliver settles the conflict | `git/mission.rs:181`, `:221` (`--ff-only`); `daemon/trees.rs:1056` |
| | Read once everybody rests and all is delivered | ADR 0050; guide/concepts.md |
| A question, an opinion | Red `◉`, yellow `◐`, opinions after what is stopped | `tui/draw.rs:558`; `tui/messages/request.rs:63`; ADR 0072, points 3 and 4 |
| | Sound for a question on, for an opinion off, **for a permission off** | `config/settings.rs`, `ROWS`: `sound.question` ON, `sound.permission` OFF, `sound.opinion` OFF |
| | Silence is never a yes | `daemon/decisions.rs:13`, `:24`. Held one hour (permission) and one day (question): `config/lib.rs:622`, `:624` |
| | One text, and something to look at if there is any | ADR 0072, point 2; `cli/main.rs`, `Feedback` |
| | "You can simply tell it": what the person writes to that agent counts as the answer to its last opinion | guide/decisions.md "An opinion" |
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
| | A session opened by hand has no screen in volee; `←` at its empty prompt, so not while it asks; `w` writes to it all the same | `tui/see.rs:237`; ADR 0051 |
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
| | Messages is a shortcut; the first answer wins | `tui/messages/snapshots/volee_tui__messages__tests__night_permission_120x40.snap`; ADR 0027. The agent of this step runs in a plain terminal: its conversation is there, and `↵` would not open it |
| Give an agent something to do | The name from the words, **WILL RUN**, `↵` | `tui/snapshots/volee_tui__screen_tests__launch_100x30.snap` |
| | It opens in volee; Claude Code may ask to trust the folder | guide/interface.md "New mission or lead" |
| Read its work, then merge | `1` *Merge it* opens the work first. **In Messages, `o` opens the conversation, not the work** | `tui/messages/snapshots/volee_tui__messages__tests__night_to_read_120x40.snap` |
| | What was left open | guide/decisions.md "Finished work" |
| | No branch deleted by a merge | `tui/act/snapshots/volee_tui__act__tests__merge_100x30.snap` |

## Is it safe?

[Its text](../../src/content/docs/start/security.md), in both languages, read again at `993305d03`. No line
of `git/carry.rs`, `git/mission.rs`, `cli/cmd/hook.rs`, `cli/cmd/login.rs`, SECURITY.md,
`dist-workspace.toml`, nor of the crates `prepare`, `rules`, `setup`, `live` and `mux`,
changed between 0.27.0 and that commit: what [facts.md](../facts.md) proves by them still holds.
Below, what changed, and what had to be read again.

| Heading | Claim | Proof |
| --- | --- | --- |
| In short | Nobody but the person allows a command | `daemon/delegation.rs:539` `may_decide` |
| | A lead may answer questions, off, never a permission | `daemon/delegation.rs:258` `may_answer`; `config/settings.rs`, `ROWS`; `tui/settings/window.rs`, `words`. **The 0.27.0 text said "nothing is decided" without this exception** |
| | The merge, the automatic one included | `daemon/acts.rs:791`, `:803`; crate `rules`, not changed |
| What leaves | The review: on until somebody chooses; the first screens write the choice | `config/settings.rs:207`; `tui/setup/mod.rs:703`; `tui/setup/view.rs:345`. Skipping them writes nothing. **0.27.0 wrote it in `config.lua`** |
| | Your opinion wakes a resting agent | ADR 0072, point 6; guide/decisions.md "An opinion" |
| | Another model reads the conversation again | ADR 0067, measured there |
| | In the window: the review and the reports, at once. Not the descriptions | `config/settings.rs`, `ROWS`; guide/configuration.md "Settings chosen in volee" |
| | `config.lua` wins | ADR 0066 |
| | No `git push`; `git fetch`, `git ls-remote` | No push outside tests; `tui/launch/run.rs:124`; `git/refs.rs:56` |
| What it reads | The record of each session, also while it runs: its model and its context | `daemon/ui.rs:2626` `meta`; `daemon/transcript.rs:449`. **The 0.27.0 text said "of a finished session"** |
| What it writes | `settings.json`, `tui.json`, `sound.json`, `repos.json`; `config.lua` once | ADR 0066; `config/repos.rs:145` |
| | The questions and the opinions stay | No removal of them in `store/questions.rs`; events and messages: `store/history.rs:68`, `store/letters.rs:320` |
| What it cannot prevent | No more than three agents: told, not checked | ADR 0070; `tui/launch/together.rs` |
| Never, 1 | Stops and starts again to change settings | ADR 0067; `daemon/tune/claude.rs`, `start`; `daemon/tune.rs:381` `next` |
| | Who may ask: the person, or the lead above for the model and the effort | `daemon/tune.rs`, `may_change`; at a launch, `:133` |
| | The person's yes again, when the mode was changed in the session | `daemon/tune.rs:332` `person_says` |
| Never, 5 | A folder goes by the file beside it, or one its tool wrote in it | `git/builds.rs:28`; `git/sensitive.rs:31`, `:267` `made_again`. A file kept by hand in it goes too: same file, first lines |
| | By the name alone: `__pycache__`, `.next` and seven others | `git/builds.rs:15` `ALWAYS` |
| | Another repository inside, a folder that cannot be read | `git/sensitive.rs:304` `would_go`, `unknown` |
| Never, 6 | A branch, with its expected commit | `git/cli.rs:937`; `daemon/acts.rs:1977` |
| Never, 7 | The three stops without asking | A copy: `daemon/actions/fix.rs:569`, `:659`, `daemon/tune/change.rs:602`. Work delivered: `daemon/release.rs`. A lead's change: `daemon/tune.rs` |
| The details | What ends with the agent, the words not sent, the old settings back once | ADR 0067; `daemon/tune/change.rs:586` `restore`; guide/interface.md "The settings of an agent" |
| | An address that hides another; opened with `e` only | `proto/web.rs:33`; ADR 0072, point 12 |
| Who can say yes | An opinion: the person only, and the agent is told | `daemon/questions/feedback.rs:456`; `proto/questions.rs:106` |

**Decided, and not in this branch**: volee will read what a running command writes, and show
it live (ADR 0074). There is no code for it at `993305d03`. "What it reads" then needs one
more line: the end of that output, only while it is on the screen, and kept nowhere. The full
text of a conversation opened with `t` (ADR 0073) is not there either.

## What volee is, How it works

Read again at `993305d03`. What is not here is in [facts.md](../facts.md) or above.

| Page | Claim | Proof |
| --- | --- | --- |
| What volee is | An agent that wants an opinion goes on | ADR 0072, point 5 |
| | The two ways it decides: a rule that merges, a lead that answers | `rules/settings.rs:155`; `daemon/delegation.rs:258` |
| | The exact commit, refused if the branch moved | `daemon/acts.rs:791` |
| | In plain terminals, macOS and Linux | `tui/live/io.rs:104`; `dist-workspace.toml` |
| How it works | A permission is held one hour, in the terminal too | `config/lib.rs`, `DEFAULT_PERMISSION_TIMEOUT` |
| | A mission can have a single agent | ADR 0061 |
| | What keeps a copy | `daemon/acts.rs:1587` `would_lose`; `git/cli.rs:626` |
| | Agents go on without volee | `cli/connect.rs:91`. In the seconds of a change of settings, an agent is stopped: volee finishes when it starts again (ADR 0067) |

## Answer an agent

[Its text](../../src/content/docs/guides/answer-an-agent.md), read at `ddc9a6935`, like the pages after it.
"The guide" is `docs/src/guide/` of that commit.

| Heading | Claim | Proof |
| --- | --- | --- |
| Two ways | Its conversation, at any time; its question there; Messages at the same time; the first answer counts | "The home page" above, "An agent that waits can be opened". Read again at `f3e5d5028`. The permission answered in the conversation was never tried |
| | In the conversation, the answer leaves at once | The keys go to the agent itself: guide/interface.md "The live view". The five seconds are those of volee's own answers (`tui/messages/outbox.rs`) |
| | The question takes the place of the prompt; `w` waits for its answer | `daemon/letters.rs`, `asks`; `tui/write.rs:139`; guide/interface.md "Writing to an agent" |
| | Another AI has no conversation there | reference/mcp.md; guide/troubleshooting.md, questions |
| From Messages | `M`, a digit, `↵`, `u`, `n` | guide/decisions.md, first table; `tui/messages/outbox.rs:23` |
| A command | The four answers and their words; the rule is the first one Claude Code suggests | `tui/messages/items.rs:722`, `:716` |
| | What it does, only when that is certain | `tui/messages/effect.rs:214`, `:477`; guide/decisions.md "Only facts are said there" |
| | `i` denies, with the reason | `tui/messages/snapshots/volee_tui__messages__tests__night_permission_120x40.snap` |
| A question | Ticks, several questions, read again before they leave | guide/decisions.md; `tui/messages/snapshots/volee_tui__messages__tests__several_120x40.snap` |
| | `o`, `c` | guide/decisions.md, first table |
| An opinion | `e`, `x`, a message, never a permission; what is written to the agent counts, for its last one | guide/decisions.md "An opinion"; ADR 0072 |
| No answer | One hour, one day | `config/lib.rs:622`, `:624` |
| | Afterwards its terminal only | guide/interface.md "A question volee no longer holds". Once its session ended, an answer goes as a message instead: left out |
| | An agent that waits in its words, in English or French | guide/interface.md "An agent that waits in its words" |
| | No key for a moment (0.7 s); read to its end | guide/decisions.md; `tui/messages/answer.rs:122` |
| | At once when the request would end, and when volee is left | `tui/messages/outbox.rs:4`, `:26` |
| | "Too late" | guide/troubleshooting.md, same title |
| | The badge, `n`, `ctrl+q`; whose the keys are, on the last line | guide/interface.md "What waits for you while you are in an agent"; `tui/live/snapshots/volee_tui__live__tests__foot.snap`. The keys on the bottom edge and the sentence under it are new in 0.30.0: First steps says so too |

## Read and merge its work

[Its text](../../src/content/docs/guides/read-and-merge.md), read at `ddc9a6935`.

| Heading | Claim | Proof |
| --- | --- | --- |
| Open | Finished: committed and stopped; stays until merged or put away | `rules/defaults.rs`, `finished`; guide/decisions.md "Finished work" |
| | From Messages, *Merge it* opens the work first | `tui/messages/snapshots/volee_tui__messages__tests__night_to_read_120x40.snap` |
| Read it | What each part holds; git for the changes | guide/decisions.md, table of sections; `daemon/acts.rs:568` (tests) |
| | The levels of risk | `rules/defaults.rs:31`; `rules/settings.rs:131`. Defaults: 200 lines or 10 files medium, 800 or 30 high, 50 with no test medium |
| An AI | `r`, its cost, by itself | `daemon/review.rs:112`; "Is it safe?" above |
| What `d` shows | Nothing to install; the colors of the theme; delta colors the code; the choice with lazygit; the person's own colors kept | Read at `f3e5d5028`: `tui/act/diff.rs:100`, `:154`, `:211`; `tui/act/shades.rs:33`, `:68`; guide/interface.md "The diff". With everything committed, lazygit has nothing to show and volee's own opens |
| A fix | The same conversation, started again if it had stopped; *not delivered* | `daemon/actions/fix.rs:1`. The text starts empty (`tui/act/mod.rs:1208`); the guide of `ddc9a6935` says that it is prefilled, and is being corrected |
| Merge | [Code hosts](../../src/content/docs/reference/code-hosts.md): proofs at the end of this file. A project with a remote goes through a pull request at the tip, by `gh`, whatever its host | `daemon/actions/merge.rs:76`, `:89`, `:101`; `git/remote.rs:13`. **First steps said that without `gh` volee merges on your machine: corrected** |
| | On the machine: base checked out, no change to a tracked file | `git/cli.rs:991` |
| | An agent started by volee is told not to push | `tui/launch/mod.rs:617`, `WORKER_MOVES` |
| | No branch deleted, the Journal | `tui/act/draw.rs:361` |
| Refusals | The branch moved; no pull request; a step not started, a version; a conflict; a guessed base | `daemon/acts.rs:791`; `daemon/actions/merge.rs:101`; `daemon/missions/mod.rs:124`; `git/error.rs:184`; `daemon/actions/merge.rs`, `guessed_base_refusal` |
| | *Not confirmed* | `daemon/actions/merge.rs:40`, `NotMerged::Unconfirmed` |
| By itself | Off, by project, never high | `rules/settings.rs:125`; `rules/engine.rs:320` |

**A sentence that goes with 0.31.0.** Told to the project on 28 December 2026: 0.30.0 keeps this,
and 0.31.0 is to correct it.

| What the program does today | The sentence that depends on it |
| --- | --- |
| With a remote and no open pull request, the merge window says "a merge commit on this machine" (`tui/act/draw.rs:326`), and `y` is then refused | "No pull request yet?" under "Merge", and its row under "When volee refuses to merge"; "Is the project on a code host?" in First steps; "Hosted elsewhere", "Merge", in Code hosts |

In it, only "even if the window said *a merge commit on this machine* just before" goes. The need
for a pull request stays.

**Sentences that go with 0.30.1.** Decided on 28 December 2026: from 0.30.1 on, an automatic merge
is to wait for the checks of the pull request. Until then these say that it does not, and advise to
make the checks required on the code host. To change that day, once read in the code:

- "Code hosts": "State of the checks", under GitHub.
- "Work with a lead": the row "Merge", for what happens when no check is shown.
- "Read and merge its work": "Let volee merge by itself".
- "Is it safe?", in English and in French: the row "Can it merge without me?".
- `SECURITY.md`, at the root: "An automatic merge never applies to a change rated high risk".
- [facts.md](../facts.md), section 6: the paragraph on the checks of a pull request.

The advice was not tried: it rests on what GitHub does with a required check, and on volee never
passing `--admin`.

**The rule of the merge is the same everywhere**: a project with a remote is merged through an
open pull request, by `gh`; one on the machine only, by a merge commit; one hosted elsewhere, not
at all. It is said in full on the page "Code hosts", and once in "What it works with" (home), "What
you need" (First steps, README), "What leaves your machine" (Is it safe?) and "Merge" (this page).

## Give work to an agent

[Its text](../../src/content/docs/guides/give-work.md), read at `ddc9a6935`.

| Heading | Claim | Proof |
| --- | --- | --- |
| Start one | `space a w`, the fields, `ctrl+o`, WILL RUN | `tui/snapshots/volee_tui__screen_tests__launch_100x30.snap`; guide/interface.md "New mission or lead" |
| | Sessions you opened yourself show up | guide/troubleshooting.md, "Do agents have to be started by volee?" |
| Where it works | `mission/<name>`, a worktree of its own | `daemon/trees.rs:463` |
| | From the base branch, or `origin`'s when yours lacks some of it | `git/mission.rs:121` |
| | No packages, no ignored file but those of `.worktreeinclude`; `p`, the exact commands | guide/interface.md "Preparing a project"; ADR 0053 |
| Talk to it when you like | The four cases, the `✉`, the draft kept | guide/interface.md "Writing to an agent" |
| | `↵`, `i`, `ctrl+q` | guide/interface.md "The live view" |
| The next step | A digit then `↵`, `a`, `+`; nothing proposed starts alone | guide/interface.md "The end of an action", "The actions of a mission"; ADR 0061 |
| Its model | Rests, stops, starts again; what is lost | ADR 0067; "Is it safe?" above |
| Too big | `space a m`, one branch by repository | ADR 0050 |
| | Three at once: told, not checked | `tui/launch/together.rs:13` |
| Folded | A name is never used twice, a free one is offered | guide/interface.md "New mission or lead"; `daemon/trees.rs:419` |
| | The two commands | guide/cli.md "Launching", "Writing, resuming, tidying". Not run |

## The roles, on the home page

"Who does what", in both languages ([notes](home-roles.md)), read at `4402acc05`.

| Claim | Proof |
| --- | --- |
| Optional: one agent, no other session | ADR 0061; guide/concepts.md "Who works for whom" |
| The lead opens a mission, its coordinator launches the workers | `tui/launch/lead.rs`, `brief`, "WHAT YOU LAUNCH"; `tui/launch/mod.rs`, `brief`, `Kind::Mission` |
| Side by side | `tui/launch/together.rs`, `SHARING`: an instruction, not a lock |
| Each agent is told when one below it stops | ADR 0030: a worker to its coordinator, a coordinator to its lead once all its workers rest |
| You merge, one change by repository | ADR 0050; `tui/launch/mod.rs`, `finishing`. A lead may do it when you ask: the page "Roles" says so |
| A permission comes straight to you | `daemon/delegation.rs`, `may_decide`; it is told to the agent above, and wakes nobody |
| The four agents and `make migrate` | [The demo](../home/demo/words.js) |

## Roles

[Its text](../../src/content/docs/guides/roles.md), read at `4402acc05`. The rights of a lead are proven under "Work
with a lead".

| Heading | Claim | Proof |
| --- | --- | --- |
| Opening | One agent needs no other session | ADR 0061; guide/concepts.md "Who works for whom" |
| One example | Lead, mission, coordinator, workers | `tui/launch/lead.rs`, `brief`; `tui/launch/mod.rs`, `brief` |
| | A permission is told to the agent above, wakes nobody, and is answered by the person only | guide/interface.md "Reports to the agent above"; `daemon/delegation.rs`, `may_decide` |
| | Reports go up by themselves, and wake | ADR 0030; `reports.wake` can turn the waking off |
| | Any of them can be opened, a worker too | `tui/can.rs:517`, `has_a_screen`: the role is not looked at |
| Three kinds | volee recognizes who asks | `daemon/delegation.rs`, `Caller`; ADR 0059 |
| Worker | Refused: merge, close, answer, its own settings | `daemon/delegation.rs`, `acting_lead`, `may_close`, `may_answer`; `daemon/tune.rs`, `may_change` |
| | Told: no push, no merge towards the base, no branch deleted, small parts | `tui/launch/mod.rs`, `WORKER_MOVES`; `tui/launch/together.rs` |
| | The exception, a release: who starts it is checked, the yes before each step is not | `daemon/missions/acts.rs:462`, `may_lead`; `daemon/missions/version.rs:350`, `RELEASE`, an instruction; `tui/launch/mod.rs`, `where_to_ask`, for the yes of a lead |
| | Any agent can start another | [facts.md](../facts.md), section 6; ADR 0059 |
| Coordinator | Refused: merge, close its own mission, answer, change a model | The same functions: each asks for a lead, or the person |
| | Without Edit, Write and NotebookEdit; the terminal stays | `tui/launch/mod.rs`, `HANDS_OUT`, added for all but a worker. No other tool is taken away: **a terminal command can still write a file** |
| | Three at once, files shared out, decides on a conflict | `tui/launch/together.rs`, `SHARING`; `tui/launch/mod.rs`, `Kind::Mission` |
| | Ends those that delivered | `volee release`: guide/cli.md; `daemon/release.rs` |
| Lead | Told never to change a file "in another way either" | `tui/launch/lead.rs`, `brief`, first lines |
| On its own | "It is a role, not a gap" | `tui/launch/lead.rs`, `brief` |
| Subagent | Started by an agent in its own session; what is shown, `◇` | guide/concepts.md "Agent" |
| Make it yours | `L`: nothing typed, one sentence at the next turn | `daemon/notices.rs`, `text`; guide/interface.md "Telling the session its role" |
| | A session made a lead has the rights, keeps its tools, has no instructions | `daemon/delegation.rs`, `may_link` ("the role is what gives a lead its rights"); a link starts nothing, so it takes no tool away |
| | Model, effort, permission mode, who answers | guide/interface.md "The settings of an agent", "New mission or lead" |
| | volee adds to what the agent reads | `tui/launch/mod.rs`, `plan`: `--append-system-prompt-file`. That Claude Code reads `CLAUDE.md` comes from its own documentation |
| | What the person says about how to work comes first | `tui/launch/together.rs`, `SHARING` |
| | The folder of the instructions, one `.md` for each start | `cli/cmd/launch.rs`, `setup`; `proto/paths.rs`, `STATE_SUBDIR`; `tui/launch/mod.rs`, `plan`. Elsewhere with `XDG_STATE_HOME` or `VOLEE_STATE_DIR` |
| | A `.json` beside some: a worker with a copy apart from that of its mission | `tui/launch/run.rs`, `from_head`, `own_settings` |
| | The text is in the program | `tui/launch/lead.rs`, `mod.rs`, `together.rs`: constants. Read in the code, not on a machine |

## Work with a lead

[Its text](../../src/content/docs/guides/work-with-a-lead.md), read at `ddc9a6935`. The table "in your place" is
proven under "Is it safe?" and in section 6 of [facts.md](../facts.md).

| Heading | Claim | Proof |
| --- | --- | --- |
| Start one | `space a l`; with nothing to do it takes stock, read-only, and ends with a question | `tui/launch/lead.rs:38`, `FIRST_MESSAGE`, and its brief. It is an instruction: nothing checks it |
| | Without its editing tools (said on "Roles") | `tui/launch/mod.rs:51`, `:964`. It keeps its shell |
| Ask it | An agent under it can be talked to as well | `tui/can.rs:517`. "Tell the lead too" is advice: nothing tells it |
| | One mission for each thing; parts that do not block each other at the same time | `tui/launch/lead.rs`, brief; `tui/launch/together.rs`. Instructions too |
| Follow | Reports to the lead, woken if it rests; the *reports* setting | ADR 0030; `config/settings.rs`, `ROWS`, `reports.wake` |
| | `+`, `M` then `tab` | guide/interface.md "The actions of a mission", "Between agents" |
| Take the result | One branch by repository, read once all rest | ADR 0050; guide/concepts.md "One branch for a mission" |
| In your place | Model and effort: yes. Permission mode, opinion: no | `daemon/tune.rs`, `may_change`; `daemon/questions/feedback.rs:456` |
| Let it answer | Off, `y`, its yes counts, never a permission | `tui/settings/snapshots/volee_tui__settings__tests__settings_asks_120x40.snap`; `daemon/delegation.rs:258`, `:539` |
| | Two minutes, or half of the hold | `daemon/delegation.rs:29` |
| | Told to leave a loss to the person | `tui/launch/mod.rs:500`, `asking` |
| | For one agent | guide/interface.md "The settings of an agent" |
| Your sessions | `L`, nothing typed, told at its next turn | guide/interface.md "Roles and linking" |

## Tidy up

[Its text](../../src/content/docs/guides/tidy-up.md), read at `ddc9a6935`.

| Heading | Claim | Proof |
| --- | --- | --- |
| Close | `space a c`, what the window says, `↵`; refused while one works or waits | guide/interface.md "Closing a mission"; `tui/snapshots/volee_tui__screen_tests__close_100x30.snap` |
| | Agents and the programs they left stop; only proven copies go | ADR 0028, ADR 0035 |
| | `space a z`, those that lose nothing | guide/interface.md "The missions that are over"; `tui/missions/snapshots/volee_tui__missions__tests__over_asked_100x30.snap` |
| Copies | `c`, `C`, read again before | guide/interface.md "Worktrees"; `tui/act/lists/snapshots/volee_tui__act__lists__tests__worktrees_120x40.snap` |
| | The reasons; *can go if you say so* | same; `tui/act/trees.rs:106` |
| | A build goes, with a file of yours in it | guide/interface.md "What a build makes again" |
| Put away | `s`, the branch stays, the command in the Journal; mission closed, all committed | guide/interface.md "Work nobody took"; ADR 0058 |
| Disk | `z` and `Z` | `tui/act/mod.rs:43` |
| Stop one | `space a k`, `y`; what stays; the exception | guide/interface.md "Ending an agent" |
| Bring back | `A`, `↵`, `a`; nothing starts by itself | guide/interface.md "Resuming the agents that were cut" |
| Folded | The branch command; `--remove`, `--dry-run` | guide/interface.md "Closing a mission". Not run |

**The guide disagrees with itself**: "The disk" says `f` and `F` for the builds, its table of keys
and the code say `z` and `Z`. The page follows the code.

## Make it yours

[Its text](../../src/content/docs/guides/make-it-yours.md), read at `ddc9a6935`.

| Heading | Claim | Proof |
| --- | --- | --- |
| Top | `volee demo` opens the settings and keeps nothing | guide/interface.md "Settings" |
| Change a setting | `,`, the arrows, at once, `r` | same; `tui/settings/snapshots/volee_tui__settings__tests__settings_sound_120x40.snap` |
| When it calls | Only a question rings; 30 minutes; the lines and their names | same snapshot; guide/configuration.md "Settings chosen in volee" |
| | Quiet hours, one sound when they end | guide/interface.md "Sound" |
| | *when unseen* | guide/interface.md "Notifications". A terminal that does not report its focus counts as looked at |
| | With volee closed too | guide/interface.md "Sound": the daemon plays them |
| Colors | `space u t`, `b`, follows the terminal | guide/interface.md "Themes" |
| Birds | What they show, five minutes, `r`, `f`, `x`, `space u b` | guide/birds.md |
| Who decides | The three lines and their defaults | guide/configuration.md "Settings chosen in volee" |
| | No agent changes them; it can edit the file; the top line says it | same section; ADR 0066 |
| Folded | The commands, what wins, `e` | guide/configuration.md; guide/interface.md "Settings" |

## When something is wrong

[Its text](../../src/content/docs/guides/troubleshooting.md), read at `ddc9a6935`. Nothing here was run: each
line comes from the guide or the code.

| Heading | Claim | Proof |
| --- | --- | --- |
| Top | Agents go on without volee, and ask in their terminal | guide/troubleshooting.md "What happens if volee is not running?"; section 6 of [facts.md](../facts.md) |
| Start here | `volee doctor` writes nothing and names the command | `cli/cmd/doctor.rs:1` (`--remove` is the exception, asked for by name) |
| I do not see it | `claude agents --json`, `-p`, `.` | guide/troubleshooting.md "An agent does not appear" |
| Its questions | `volee agents setup`, at its next turn | same, "An agent appears, but..." |
| Too late | A known limit | same, "volee says too late" |
| `STALE` | `q` then `volee`; else the two commands | same; `tui/snapshots/volee_tui__screen_tests__stale_window_100x30.snap` |
| `↵` | A plain terminal: `←` on its empty prompt | guide/interface.md "The live view" |
| Sound, `config.lua`, rules | The commands and the players | guide/troubleshooting.md, same titles |
| Does not start | The log, the three messages | same, "The daemon does not start" |
| Folded | Taken for an agent; copy; the old hook | same; ADR 0059 |
| Still wrong? | Private report | SECURITY.md |

## The README

[Its text](../../../README.md), read at `ddc9a6935`. It says less than the site, never something else:
what it says of the machine comes from "Is it safe?", proven above.

| Part | Claim | Proof |
| --- | --- | --- |
| Badge | Only the one of the CI, which GitHub makes | `.github/workflows/ci.yml` |
| Try it | The install line, `volee demo`, `M`, `?`, `q` | "The home page" and "First steps", above |
| What it does | The tree, the decisions, the merge, the missions | "Answer an agent", "Read and merge its work", "Give work to an agent" |
| Your machine | What it writes and sends; the memory not encrypted; the review on when the step is skipped | "Is it safe?"; sections 1 to 4 of [facts.md](../facts.md) |
| | The local files an agent can read | "Is it safe?", "What it reads and writes" |
| | The exceptions: lead, branches, the three stops, a mission closed by the agent above | "Is it safe?", "Never, 7"; `daemon/delegation.rs`, `may_end` and `may_close` |
| What you need | Versions, `gh`, what changes on another code host | "First steps"; `git/remote.rs:13`; `Cargo.toml`, `rust-version` |

**Before publishing**: the picture; the five addresses of the site, listed at the top of the file;
Rust 1.90 and Claude Code 2.1.330 read again.

## To try on the day, beside [to-try.md](../texts/to-try.md)

1. All of "First steps", in order, on a machine that never had volee: the sentence
   suggested for the first request must really make Claude Code ask, and the one for the first
   mission must really end with a commit.
2. The extract of `config.lua`, with `volee config check`.
3. A session opened by hand, in a plain terminal: `←` at its empty prompt, then `↵` in volee.
4. For the page "Agents": a question and an opinion from an AI volee does not list, through
   `volee mcp`.

## The page "Agents"

[Its text](../../src/content/docs/reference/agents.md) is for 0.30.0 too, read at the same commit.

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

## The page "Code hosts"

[Its text](../../src/content/docs/reference/code-hosts.md), read at `c46bb4e39`. *Tried* means: in a throwaway
repository, with `gh` 2.103.3 and git 2.56.0, without volee.

| Heading | Claim | Proof |
| --- | --- | --- |
| How volee tells | Only `origin`; two names at the end of its address; a folder, `file://` or no owner is "none" | `git/remote.rs:20` and its tests; `git/cli.rs:1134` |
| GitHub, merge | The open pull request at the tip, a draft marked ready, the method set or the first allowed | `daemon/actions/merge.rs:59`; `git/forge.rs`, `merge` |
| | The main branch here does not move | Nothing in `merge.rs` touches it when there is an address |
| | Without `gh`: refused | `git/error.rs:17`, "could not run". Read, not tried in volee |
| | GitHub Enterprise | The host is ignored: `git/remote.rs:16`; `gh` decides. **Not tried** |
| GitHub, read | One account of `gh` signed out, on any host, counts for all in the list of agents | `git/forge.rs`, `status`, reads the exit code of `gh auth status`, which is 1 "if an account on any host has authentication issues" (its `--help`); `daemon/agents_view.rs:1573`; `daemon/landed.rs:474`. **Read, not tried** |
| | The line *forge* of `volee daemon status`; merging does not ask it | `cli/cmd/daemon.rs:349`; `daemon/actions/mod.rs:662` hands `gh` over as it is |
| Not on the page | Of `group/team/app`, volee keeps `team/app` | `git/remote.rs:36`. True, with no effect to see: it is only compared with the pull requests that `gh` finds, and GitHub has no such groups |
| State of the checks | Read, and never shown | `ChecksState` is used by `daemon/actions/merge.rs:171` only; its one sentence, `core/delivery.rs`, `summary`, is called by tests only |
| | A lead is refused; the person and a rule are not | `daemon/actions/mod.rs:666`, `checks_passed` for `By::Lead` only |
| | No check shown to volee: nobody is refused | `git/forge.rs`, `status_check_rollup` and `checks_state`: a list that is empty or absent is `ChecksState::None`; `may_merge` lets it pass |
| | What GitHub requires still holds | `git/forge.rs`, `merge`: it never passes `--admin` |
| GitHub, tidy up | A merged pull request is a proof | `daemon/worktrees.rs`, `complete`; `daemon/acts.rs`, `delivery_proof` |
| Elsewhere, merge | The window says "a merge commit on this machine" | `tui/act/draw.rs:328`: no pull request is known |
| | `y` refuses; the reason comes from `gh` | `daemon/actions/merge.rs:98`. Tried: with a GitLab `origin`, and with a server of one's own, `gh pr list` ends with "none of the git remotes configured for this repository point to a known GitHub host. To tell gh about a new GitHub host, please use `gh auth login`" |
| | No fetch after a merge; one before a worker starts | `tui/launch/run.rs:111`; `tui/launch/mod.rs:987`: `Kind::Worker` only |
| | A merge commit is read in the history, in the base here or in `origin/<base>` | `daemon/acts.rs`, `delivery_proof`, `held_at` |
| | After a squash, the line of the agent changes once its session has ended | `daemon/agents_view.rs:1065`, `:1230`: `note_landed` when it is not alive |
| Elsewhere, tidy up | A squash is proven by comparing the changes | `daemon/acts.rs:1317`, `adds_nothing_to`. Tried with git: not before the fetch, yes after it |
| | Not when the same lines changed since | Tried with git: no proof. On GitHub, `held_by_merged` looks in the pull requests too |
| | `s` | guide/interface.md "Work nobody took"; ADR 0058 |
| Only on your machine | A merge commit in the main folder, on the base, clean; nothing pushed | `daemon/actions/merge.rs:182`, `local`; "Read and merge its work" above |
| Your agents work the same everywhere | Nothing else asks the code host, but for the tags of a version, by git | `git/refs.rs:56` |

## The reference pages

Read at `879851ea2`. The names were compared with the code by a script, and nothing was missing:
every option and subcommand of `cli/main.rs` and `cli/cmd/prepare.rs`, every key of
`volee-config/src/lib.rs` and `settings.rs`, every key of `volee-rules/src/settings.rs`, every
field of `change` and `facts`, every entry of `tui/leader.rs`. The keys outside the menu were read
one handler after the other; nothing compares them yet. Where the old pages and the code
disagreed, the code was followed:

| Page | The old page said | The code says |
| --- | --- | --- |
| Rules | `~` is not expanded in `auto_merge_repos` | It is: `rules/settings.rs`, `lists_with_home` |
| Rules | Migrations are `**/migrations/**` | And `**/migrate/**`: `rules/settings.rs`, `Default` |
| Environment | Nothing of `VOLEE_SETUP_MODEL` | `cli/cmd/setup.rs:290` reads it |
| Architecture | A mission is closed by an agent you asked | By you or the lead above: ADR 0028 |
