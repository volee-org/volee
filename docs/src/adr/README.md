# Decisions

volee records its significant design decisions as architecture decision
records (ADRs), in the [MADR](https://adr.github.io/madr/) style. An ADR is
never edited after it is accepted: a later ADR supersedes it.

| ADR | Decision |
| --- | --- |
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions |
| [0002](0002-one-daemon-holds-the-state.md) | One daemon holds the state, its clients only show it |
| [0003](0003-sources-of-truth.md) | Each kind of fact has one source |
| [0004](0004-multiplexers-are-optional.md) | Multiplexers are optional adapters |
| [0005](0005-git-through-the-cli.md) | Git is read through the git CLI behind a trait |
| [0006](0006-delivery-evidence.md) | Destructive actions require delivery evidence |
| [0007](0007-rust-license-platforms.md) | Rust, dual MIT/Apache-2.0, Unix first |
| [0008](0008-questions-through-mcp.md) | An agent of any harness can ask the person a question through MCP |
| [0009](0009-lua-config-and-rules.md) | Lua for configuration and rules |
| [0010](0010-held-permissions-and-questions.md) | A permission or a question is held by its hook until the person decides |
| [0011](0011-pre-review.md) | The pre-review is Claude Code's `/code-review`, run read-only, and an opinion |
| [0012](0012-finished-work.md) | Finished work is read from git first and the transcript second |
| [0013](0013-merge-and-fix-requests.md) | The daemon merges, and a fix request reaches the agent through Claude Code (what volee sends superseded by 0051) |
| [0014](0014-terminal-interface.md) | The interface is a terminal interface, a client of the daemon |
| [0015](0015-launching-and-proposing.md) | The client launches agents and proposes commands |
| [0016](0016-deciding-in-the-terminal.md) | Deciding in the terminal is guarded against accidents |
| [0017](0017-live-view.md) | A live view shows one agent's pane inside volee (resizing superseded by 0026) |
| [0018](0018-base-of-a-branch.md) | The base of a branch follows one rule |
| [0019](0019-closing-a-mission.md) | A mission is closed by the person (partly superseded by 0028) |
| [0020](0020-ending-an-agent.md) | The person ends an agent from the interface |
| [0021](0021-guided-start.md) | The guided start writes nothing the person did not agree to |
| [0022](0022-agents-hooks-at-account-level.md) | Agents' hooks at account level |
| [0023](0023-neutral-detection-of-ais.md) | The detection of AIs is neutral and may read the names of an AI's history folders |
| [0024](0024-terminal-inside-volee.md) | A terminal inside volee, where there is no pane to show |
| [0025](0025-roles-and-the-space-menu.md) | Roles you can link, and the menu `space` opens |
| [0026](0026-live-view-resizes-the-pane.md) | The live view makes a Rex pane as big as the view |
| [0027](0027-question-through-its-dialog.md) | A question is held like a permission, beside its terminal dialog |
| [0028](0028-closing-a-mission-tidies.md) | Closing a mission tidies what is proven done, and a lead may close it when asked |
| [0029](0029-stale-window-warning.md) | A window older than the installed volee says so |
| [0030](0030-reports-to-the-parent.md) | The agent above another hears when it ends, fails or asks, and is woken |
| [0031](0031-the-lead-answers-for-the-person.md) | The lead may answer for the person, when they let it |
| [0032](0032-sound-when-an-agent-needs-you.md) | The daemon plays a sound when an agent needs you |
| [0033](0033-agent-description.md) | Each agent has a one-line description, written once by a small model |
| [0034](0034-drones.md) | What an agent launched is shown under it, as drones |
| [0035](0035-closing-deletes-proven-branches.md) | Closing a mission deletes the branches and stops the programs it left, by proof |
| [0036](0036-the-lead-merges-and-tidies-on-request.md) | A lead merges and tidies when the person asks it to |
| [0037](0037-an-agent-opens-inside-volee.md) | An agent opens inside volee, whatever runs it |
| [0039](0039-a-popup-for-the-diff.md) | The diff opens in a popup over volee |
| [0040](0040-requests-over-the-live-view.md) | What waits for you shows over the live view |
| [0041](0041-keys-follow-what-is-seen.md) | A key typed for what was there never acts on what replaced it |
| [0042](0042-one-summary-per-session.md) | The daemon keeps one summary of each session's events |
| [0043](0043-old-events-are-erased.md) | Hook events are erased after 14 days, once what they said is stored |
| [0044](0044-the-messages-between-agents.md) | The text of the messages between agents is shown, on demand |
| [0045](0045-volee-lists-its-anomalies.md) | volee lists what is wrong by itself, when asked |
| [0046](0046-all-is-a-tree-that-folds.md) | All is a tree that folds, and what is folded is remembered |
| [0047](0047-the-tree-has-levels.md) | The Tree has levels, and what does not fit becomes an overview |
| [0048](0048-volee-selects-text-itself.md) | volee selects text itself, panel by panel |
| [0049](0049-worktrees-show-before-they-are-read.md) | The worktrees show before they are read, and what shows is no proof |
| [0050](0050-one-branch-per-mission.md) | A mission has one branch per repository, and its workers deliver into it |
| [0051](0051-writing-to-an-agent.md) | A message to an agent is stored first, handed over once, and proven |
| [0052](0052-resuming-the-agents-that-were-cut.md) | The agents that were cut are resumed when the person says so |
| [0053](0053-preparing-a-worktree.md) | A project is prepared before its agent, once the person agreed to exactly what runs |
| [0054](0054-the-birds.md) | The birds are a screen of their own, and draw only facts |
| [0055](0055-the-tree-is-a-tree-at-every-level.md) | The Tree is a tree at every level |
| [0056](0056-what-a-closed-mission-left.md) | What a closed mission left is listed under it |
| [0057](0057-a-yes-answers-what-was-read.md) | A yes answers what was read |
| [0058](0058-work-nobody-proved.md) | What becomes of work nobody proved is said, not guessed |
| [0059](0059-in-doubt-it-is-not-the-person.md) | In doubt, it is not the person |
| [0060](0060-one-frame-for-every-window.md) | Every window has one frame, over a screen that fades |
| [0061](0061-all-work-is-a-mission.md) | All work is a mission, and a mission is a list of actions |
| [0062](0062-one-colour-per-agent.md) | Each agent has one colour, chosen once by the daemon |
| [0063](0063-an-agent-keeps-its-role-in-a-new-session.md) | An agent keeps its role when its conversation has a new session |
| [0064](0064-a-conversation-has-two-modes.md) | A conversation opens in a window, with two modes |
| [0065](0065-an-agent-never-waits-in-silence.md) | An agent never waits for the person in silence |
| [0066](0066-settings-volee-writes.md) | The person's choices go in a file volee writes, and no agent changes them |
| [0067](0067-the-settings-of-one-agent.md) | The settings of an agent change while it lives |
| [0068](0068-a-mission-has-another-name.md) | A mission is shown with another name, and keeps its own |
| [0069](0069-messages-is-a-box-and-a-story.md) | Messages is a box to answer in, and a story to read |
| [0070](0070-agents-share-the-work.md) | Agents work at the same time, in small deliveries, unless the person says otherwise |
| [0071](0071-the-tree-is-the-only-screen.md) | The tree is the only screen, the rest opens over it |
| [0072](0072-an-agent-asks-what-you-think.md) | An agent can ask what you think, and go on |
| [0073](0073-text-is-selected-from-the-keyboard-too.md) | Text is selected from the keyboard too |
| [0074](0074-what-a-command-writes-is-shown.md) | What a command writes is shown, live |
| [0078](0078-each-role-has-instructions-of-its-own.md) | Each role has instructions of its own |
| [0079](0079-volee-looks-after-good-practice.md) | volee looks after good practice, and has no opinion on how somebody works |
| [0080](0080-a-heavy-lead-is-replaced-by-a-fresh-one.md) | A lead that has grown heavy is replaced by a fresh one |
| [0081](0081-what-the-setup-session-reads-is-enforced.md) | What the session of the guided start reads is enforced by a hook of volee |
| [0082](0082-closed-missions-have-a-page-of-their-own.md) | Closed missions have a page of their own, History |
| [0083](0083-an-act-reads-again-before-it-acts.md) | An act reads again before it acts |
| [0084](0084-a-fresh-coordinator-when-a-mission-grows.md) | A mission that grows gets a fresh coordinator above its agents |
| [0085](0085-the-work-that-is-left-is-handed-over.md) | The work that is left goes to another mission with its agent |
| [0086](0086-the-work-is-read-as-a-pull-request.md) | The work is read in volee as a pull request is read (proposed) |
| [0087](0087-a-lead-is-shown-with-another-name.md) | A lead is shown with another name, and keeps its own |
| [0088](0088-code-is-coloured-after-the-first-paint.md) | Code is coloured after the first paint, with the colours of the theme |
| [0089](0089-a-review-is-ended-where-it-is-read.md) | A review is ended where it is read (proposed) |
| [0090](0090-what-a-work-is-is-said-in-three-voices.md) | What a work is, is said in three voices that are never mixed (proposed) |
| [0091](0091-what-volee-writes-for-the-person-is-in-their-language.md) | What an AI writes for the person is in their language (proposed) |
| [0092](0092-a-change-is-explained-where-it-is-read.md) | A change is explained where it is read (proposed) |
| [0093](0093-one-subject-is-one-mission.md) | One subject is one mission (proposed) |
| [0094](0094-volee-protects-the-subscription.md) | volee protects the person's subscription (proposed) |

To propose a new decision, copy [the template](template.md), number it, and
open a pull request.
