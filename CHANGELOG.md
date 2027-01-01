# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
It is generated from the commit history with [git-cliff](https://git-cliff.org):
see [RELEASING.md](RELEASING.md).

## [0.34.0] - 2027-01-01

A finished work is read with what it is said before its diff: what was asked, what the agent says it did and what volee checked. A small model can explain a change before you read it, on a key, and everything an AI writes to you follows one language that you choose. The AI review is now a session volee starts itself.

Upgrading:

- **The database does not change**: 0.34.0 reads and writes the database of 0.33.0 as it is, and 0.33.0 opens it afterwards. What is new is kept in files beside the database (the explanations, the language chosen); an older volee ignores them.
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running.
- **You are asked one thing, once**: the language the AI writes to you in. `esc` keeps what volee guesses.
- **`config.lua` has two new keys, both optional**: `review.explain` (`on_a_key` by default) and `ai.language`.

### What changed in your hands

- **The review window says what the work is before its diff**: what was asked, what the agent says it did, and what volee checked, each line with whose word it is. volee says who wrote a request only when a fact says it ("volee cannot tell who wrote it" otherwise).
- **To review shows a finished work in three parts over one line of keys**: asked, done, to know; `↵` opens the review window, as `d` does.
- **`d` ends a review where it is read**: in the review window, `d` approves what you read; volee keeps the commit you approved, and the work comes back to To review when the agent commits again ("approved at <commit>, 1 commit since: it waits to be read again"). From a shell: `volee review <agent> --approve` and `--approve-back`. A work with changes that are not committed is approved as it is, and volee says so before.
- **The code of the review window is coloured**, after the first paint, and so are the types of your project: where the grammar of the language names a type, and in Rust a name that begins with a capital and has a small letter.
- **The keys.** In the review window, `a` shows the explanation in place of the diff and `r` the AI review, in the same pane: nothing is asked before `↵`. In To review, `a` opens the review window on the explanation and `v` shows the whole request as it was written.
- **The counts**: the lines a work added are green, the lines it removed a quieter red. Red stays for who waits and for what failed. "not committed" replaces "dirty".

### The AI review

- `r` in the review window and `review.auto` work as before from your side: the same key, the same place for the findings, the same setting. What runs changed: a session volee starts itself, with a request volee writes, that reads the change. **This is no longer Claude Code's `/code-review`; you can still run it yourself** in a session of your own.
- **Quick and thorough.** One reviewer reads quickly (six findings at most). A second one, which a high risk change has by default, reads thoroughly (twelve at most). The keys of the rules did not change: `reviewers` and `high_reviewers`.
- The review reads the change, the root `CLAUDE.md` and `AGENTS.md` and the files they name with `@`. It does not run your tests.
- "Nothing found" always says what was read, and a diff too large for one request names the files left out.

### The explanation of a change (new)

- The same session can explain a change before you read its diff: what it does, why, at most five places to look at first, what is not in it, and, when it helps, one path through the code. In the review window, the key `a`; from a shell: `volee review <agent> --explain`, `--with-review` (the review in the same session), `--again`, `--price`, `--stop-explain`.
- **Nothing is written until you ask.** The setting `review.explain` has three values: only on a key (the default, for everybody), when a work touches several parts, always. Ahead of time it shares one session with the automatic review: never two sessions for one commit.
- **What it costs is said before you ask**: the seconds first, then the tokens, which count in your quota; money as an equivalent, never a bill. Measured, the explanation alone: 21 s and 38,000 tokens read for a small change, 29 s and 69,000 for a medium one, 40 s and 279,000 for a large one; with the review in the same session: 19 s and 53,000, 35 s and 73,000, 33 s and 138,000. After, it says what it really cost and which model answered. Your own machine's figures replace these as soon as it has some.
- **volee checks what it can.** Each place must be a file and a line of that commit. Each link of the path must have its name on that exact line: a link not found is kept, marked and counted ("4 of 5 links found"). The rest is an opinion of a model, said to be one, and it gates nothing.
- **The parts touched.** Under the explanation, volee draws the parts of the project a change touches and the links between them, from git and the manifests of the project, with no model. The files that are in no part have a box of their own: no file of the change is left out.
- **Kept for the commit.** Asking again for the same commit asks nothing. After one more commit it is still shown, said to be of the older commit, until you ask again.
- Above 250 KB of diff nothing is asked, and volee says so. Only you ask and stop; an agent can read what is written.

### The language of the AI (new)

- One setting for the language an AI writes to you in: the agents volee starts are told it, and the review and the explanation follow it. `volee language` says what it is and how volee knows it; `volee language <name>` chooses it. Unset, it is a guess, and said to be one. **An install that exists is asked once.**
- **Asked first, and once.** A new install is asked in the first step of the guided start: one field, filled with what volee guesses (the language setting of Claude Code, else English), `↵` keeps what is written as your choice, `esc` passes and the guess stays a guess, `ctrl+c` quits (every letter is text there). An install that existed is asked once, in a window over the tree at a calm moment after the update: never on top of a question that waits, after the good-practice question, and never again once answered or passed.
- **In the Settings (`,`).** Two new lines under "who decides": the explanation of a change, with its three values and what each spends, and the language of the AI: your choice, or the guess said as a guess with where it comes from; `↵` types it, `r` goes back to the guess. A choice made in volee is kept over a line of `config.lua`, as for every setting.
- Inside an explanation, volee's own sentences are in your language when it is English or French; for another language they are in English, one line says so, and the model translates the few fixed words. Names of the code are never translated. volee's own screens stay in English.
- When an answer came back in another language than the one asked, volee says "asked in X, came back in Y": your own Claude Code instructions are read by every session and can win over volee's request.

### Security

- From 0.19.0 to 0.33.0, the session of the AI review had a shell limited to git commands and read the settings of the worktree it reviewed. A repository whose own configuration names a program could make that session run it, and the session could read or write a file outside the worktree. It needs a repository, or an agent working in it, that sets such a configuration, and a review of that work (asked with `r`, or by `review.auto`). No use of it is known. Everybody who uses the AI review should update.
- In 0.33.0 the findings of a second reviewer (a high risk change) were not read: the review showed fewer findings than were found. Repaired.

### Fixed

- A request relayed by an agent counts as yours only when volee can prove that the words are yours.
- **The findings of a review that answered with a list in JSON were lost.** Both forms are read now.
- A finding that names a function and no line is no longer lost; a finding is kept with its line only when that line is in that file at that commit.
- A work stays in To review on any doubt about what was approved.
- volee reads a change (the review window, `volee review`, the request of a review) with git's own driver only, whatever the repository it reads is set to.
- A stuck agent gets its advice when Claude Code calls its turn failed.
- In Worktrees, the reason a worktree stays keeps its columns beside "not committed".

### Known limits

- In the review window a line longer than its column ends with `…`: `u` shows one column, twice as wide, and `D` opens your own diff tool. The page of shortcuts says it, the window's help (`?`) does not yet.
- In the drawing of the parts, the word of an arrow may be cut, and a part that is not touched but depends on a touched one is not drawn.
- `u` takes the last answer back in To review, and chooses one or two columns in the review window.
- In French, a line of an explanation may begin with ":".
- Names of the code keep their backticks in the text a session wrote.
- Under 90 columns, "not committed" shifts the reason a worktree stays.
- `volee release` says a guessed wait before an opinion that is known to be asked.
- In Worktrees the reason on a row is cut once the weight of the folder is shown: `c` says it whole.
- When the repository's own git configuration names a program (a filesystem monitor, a filter, an ssh command, a hook), git runs it when volee reads the state of that repository, as any git does there; volee does not switch them off yet, except for what the review reads. Repaired first in the next version.
- The diff viewer you open yourself in a pane keeps your own git tools, on purpose; volee does not yet tell you when the repository, and not you, names such a program.
- That the review session cannot read outside its worktree, and does not load the worktree's own `CLAUDE.md`, is measured on Claude Code 2.1.358 and not promised by an option of Claude Code: volee keeps a probe to play again for each version.
- The account's MCP servers are listed to the review session; they were not called in two tries.

## [0.33.0] - 2026-12-31

The work of an agent is now read as a pull request: a window with the tree of the change beside its diff, where you mark the files you have read and write remarks that leave together as one fix request, shown to you before it goes. Finished work has a window of its own, To review, apart from what waits for an answer. With several leads the tree shows one at a time, with a tab for each. And volee costs less while your agents work than 0.31.0 did, where 0.32.0 cost about twice as much.

Upgrading:

- **The database does not change**: 0.33.0 reads and writes the database of 0.32.0 as it is, and 0.32.0 opens it afterwards. Going back to 0.32.0 needs no copy of the state. Three things to know if you do: a report that 0.33.0 had stopped waking the agent above for, after three wakes that did not carry it, is one a 0.32.0 started again wakes it for once more; a lead you gave another name is shown with the name of its launch again; and the files you marked read and your remarks stay where they are, unread by 0.32.0.
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **`config.lua` has no new key.**
- **The marks and the remarks of a review are kept beside the database**: one small file per branch in `reviews` of volee's state directory, for you alone to read (the folder and its files are closed to other accounts). A file is removed thirty days after it was last written, once its branch is gone or merged, and never while it holds a remark you did not send.
- **volee costs less while your agents work**: measured against 0.31.0 with the interface open, all agents at work. The daemon and the programs it runs (git, ps and the like) take together 49 ms of processor per second against 103 with 4 agents, 146 against 336 with 16, and 317 against 525 with 40: 40% to 57% less than 0.31.0, where 0.32.0 took up to twice what 0.31.0 did. The interface costs what it did in 0.31.0. No delay on the screen was measured worse: the median from a hook to the screen is 105 ms against 106 with 4 agents, 107 against 90 with 16, inside what two runs of one binary differ by, and 58 against 69 with 40. What it asks in return: a file edited by hand in the folder of an agent at rest, and not added to git, shows up to ten seconds later. A commit, a checkout, a file added and a merge are seen at once, as before.

### What changed in your hands

- **`d` on finished work opens the review window**, where 0.32.0 opened your own diff tool. That tool is `D` inside the window, when one is installed. On an agent still at work, `d` opens it as before.
- **`R` is To review**, from every screen, and `R` again closes it. It was the risk raised by hand in an open work: that is `K` now.
- **Finished work left Messages**. `M` keeps what waits for an answer and says on its first line how much To review has. The top line has two counts that are never added: who waits, then `N to review` (it said `finished`). `n` and `N` go to what waits and no longer walk through finished work.
- **`o` on a finished agent** opens its work over To review, on its line, and `esc` comes back to that line.
- **The settings of an agent are `S`**, where 0.32.0 had `,` then `tab` twice: one line there says where they went. `,` is the settings of volee and good practice only, everywhere, a conversation included.
- **`]` and `[` change the tab of the tree**, and `1` to `9` go straight to one, once you have two leads or more.
- **The sound of finished work** is the line `work to review` of the Settings. Its key of `config.lua` is still `sound.finished`.

### Added

- **tui**: Read the work of an agent as a pull request (ADR 0086). `d` on finished work, or `enter` on its line of To review, opens the review window: the tree of the change in reading order, by groups with their counts, generated files folded, beside the diff of the selected file, drawn by volee. `tab` goes from file to file, `]` and `[` from change to change, `T` gives the plain tree by path, and `u` puts the old and the new side by side with the words that changed marked (from 160 columns; under it the window stays in one column and says so). The wheel and a click work too, and `?` lists its keys
- **tui**: Mark a file read with `space` in the review window. A sign beside each file says whether it is read and the first line counts them (`3 of 12 files read`). A file stays read until it changes, and is still read when you close the window and open it again
- **tui**: Write remarks in the review window: `c` on the line under the cursor, or on the file from the tree, `C` on the whole change. Each is kept as a draft, and nothing leaves. `s` shows the one numbered fix request your drafts make, word for word, and asks: send, add a word for the whole change first, or not yet. Nothing leaves before your yes, and a request that could not be delivered leaves your remarks as drafts and says so
- **tui**: Give finished work a window of its own, To review (`R`): one line per work, with the size of its change and whether its check passed on it (`+32 −5 · 2 files · tested on this result`, or `changed since the test` when the branch moved since). The arrows go from one work to the next, a digit chooses what to do with it, and `m` merges from there, after asking
- **tui**: Show one lead at a time in the tree, with a tab per lead, once you have two or more: each tab says its number, the name of the lead and what matters most under it (who waits, finished work, how many are at work). `]` and `[` go to the next and the one before, `1` to `9` straight to one, and a click shows it. A tab hides agents and nothing else: the list has everybody, and a tab where somebody waits is never left out
- **tui**: Give the settings of an agent a window and a key of their own: `S` on the selected agent, a lead and a coordinator as a worker, and `S` in its conversation (in NORMAL). The cards, the panel and the menu (`space S`) name the key
- **cli**: Give a lead another name with `volee rename <lead> <new name>`, with the line `name` of its settings (`S`) or with `space a n`. Every screen then prints that name, and every name it had still finds it. Its session, its missions, its messages and its worktree do not move. A name that a lead or an agent has or had is refused in one line. Only you rename, never an agent. On a coordinator, the same renames its mission (ADR 0087)
- **docs**: A page of every shortcut in the guide, one table per place where the keys work, in the words the interface draws, with the keys that moved since 0.32.0 first

### Changed

- **daemon**: Ask git no more often than 0.31.0 did while agents work, where 0.32.0 asked twice as often: a folder that answered less than two seconds ago is not asked again while nothing shows its agent moving and git keeps nothing new of it
- **daemon**: Ask git every ten seconds, not five, about a folder all of whose agents rest
- **daemon**: Stop listing every program of the machine at each look at a lead: it is asked last, and only of a lead that has grown heavy
- **daemon**: Stop reading the last 4 MB of a long conversation at each change of it: the reading ends at the first reply that says its usage
- **store**: Keep the plan of the query that reads the hooks of a session: SQLite made it again at almost every call

### Fixed

- **tui**: Show an agent that says it is stuck as stuck: its card said `failed`, in red, and hid that it had said why it stopped
- **daemon**: Keep a report that three wakes could not carry: it is no longer given up in silence. The next turn of the agent above reads it, as does `volee report now`, and meanwhile its row, Messages, the Journal and `volee anomalies` say that it did not arrive. The reports that wait for one agent are bounded at fifty: over it the oldest that only tell are set aside, each said in the Journal, and never a question, a failure, a message or a permission
- **proto**: Write to a lead by its name after you went back to its earlier conversation: `volee tell` was refused for a moment because two sessions bore the name
- **daemon**: Say what comes next when your yes to the close of a mission is refused: that nothing was stopped or removed, that volee proposes it again once the mission is quiet, and how to close it yourself now
- **daemon**: Tell no lead that an agent is gone when its launch was given up: it could start again what had just been given up
- **tui**: Make every label of a key say what the key does there. No key changes; labels, sentences and the help do, and the help gains keys that acted and were missing. Right after a sudden change of the screen, `R` and `H` open their window as `M`, `J` and `W` do
- **tui**: In History, as in the Journal, a letter of an agent no longer acts on an agent you do not see: it says to go back to the agents first
- **daemon**: Say the real reason when your yes to resume an agent does not start it: it runs already, or git is still being read for it and you try again in a moment. volee no longer says `it has nothing left to do` of an agent it still proposes to resume. Nothing was lost before either: the agent stayed in the list and `A` resumed it; the sentence was wrong

### Known defects

- **`esc` pressed within half a second of a refused name does nothing, and says nothing.** When the field of a new name refuses what you wrote, wait a moment and press `esc` again.
- **The answers of an agent to your remarks are not shown in the review window.** The fix request asks it to answer each remark by its number, in its own words: you read the answers in its conversation.
- **The line of a work in To review does not say the files you read nor your remarks.** The review window says both.
- **The mouse has no gesture for the read mark nor for a remark**: `space`, `c` and `C` only.
- **`ctrl+u` and `ctrl+d` do not scroll the window of what an agent launched** (`O`). Page up and down, `u` and `d` do.
- **A daemon that stops while a launch is being given up leaves its worktree listed in Worktrees**, with no word that it was left. Nothing in it is removed.
- **The memory of the daemon still rises a little**: about 10 bytes an event (0.0107 MB for a thousand events, measured over 200000 events), under the bound this version was held to (0.02).
- **The seven journeys that open panes in Rex were not played by the release gate**: they run outside the fence that protects your own Claude Code. Since 0.32.0 no file of the adapters of the multiplexers nor of the live view changed.
- **`volee answer <name>` and `volee tell <name>` are refused when two different agents bear that name** and nothing ties them, for example a worker of today and one of a closed mission that ended long ago. The refusal lists both with their short ids: the same command with the start of the id goes through. What this version repairs is the name of one agent that went on in another conversation.
- **A lead whose question you closed with `esc`, then moved to the background, may not keep its role.** When you close the question of a lead with `esc` and then send its conversation to the background (the left arrow), Claude Code may hand the conversation to a program that was ready. volee then cannot prove that the new session is the same agent, since a turn you cut has no end to compare, and in doubt it moves no role: the session in the background is shown as nobody's, the old one is still shown as the lead, and what is under it stays under the old one. Nothing is started and nothing is lost, and volee does not say it on the screen yet. It does not happen when you answer the question, or let the lead end its turn before the left arrow. To give the role back by hand, take the ids of the two sessions from `volee ls` (their first 8 characters are enough; both bear the same name, so give the ids, not the name) and run, in this order, with the last line once per mission that was under the old session:

  ```sh
  volee link <new session> lead
  volee link <old session> alone
  volee link <coordinator> mission <name of the mission> --lead <new session>
  ```

  The new session is then the lead, the old one is on its own, and the coordinator and its workers are under the new one; a report that waited for the lead is delivered to the new one at its next turn, where it is also told its role. Nothing is typed in any session and nobody is stopped or started. The order matters: between the second and the third command the mission has no lead, and is shown under `Without a lead`.
- **After you resume several agents at once, the Journal may name one of them by the first eight characters of its session id** instead of its name (`resume f083e1d4: goes on where it was`), when the agent was already seen alive as the line was written. The resume itself is right and nothing is lost, and every later line names the agent. As in 0.32.0.
- **Still as in 0.32.0**, and not looked at again in this version: the code that makes each of them did not change.
  - On a small screen (80x24), in the page good practice, the last sentence of two rows is cut, with a `…` that says so: the row of the work that is left and the row of the coordinator. Widen the window, or run `volee practice`.
  - The line of History still says `not proven to be in its base` for a worktree that was kept for another reason. Worktrees says the true reason.
  - An advice can come one to two minutes late when nothing moves on the screen.

## [0.32.0] - 2026-12-30

volee now looks after good practice with your agents: what Claude Code's own documentation recommends, done or proposed at a calm moment, and only where you chose so. Closed missions get a page of their own, each role has instructions you can read and complete, and the guided start is fenced. Some of what this version brings is held back on purpose: it is off, or it asks first, and each says why.

Upgrading:

- **The database is upgraded, and 0.31.0 does not open it afterwards**: the first time the daemon of 0.32.0 opens the database it takes it from version 17 to 19, and volee 0.31.0 then refuses it (`the database schema is version 19, newer than the version 17 this volee supports`). Copy your state and your configuration first, with the old daemon stopped and before the new one starts once: `cp -Rp ~/.local/state/volee/daemon ~/volee-state-before` and `cp -Rp ~/.config/volee ~/volee-config-before`. Going back needs both copies: see "Going back to an older version" in the guide.
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **You are asked once about good practice**, in the interface, at a calm moment, with the cursor on **volee proposes**. Until you answer, volee does and says nothing new. A new installation is asked in the guided start, after the colors.
- **Write the new keys of `config.lua` only after the copy**: 0.31.0 does not know `practice`.
- **volee costs less at rest and more while your agents work**: measured against 0.31.0 with the interface open. At rest, the daemon with 40 agents takes 10.5 ms of processor per second against 28.3. At work, the daemon and the programs it runs (git, ps and the like) take together about 19% of a processor core against 13% with 4 agents all at work, about 6% of a core more; 55% against 35% with 16; and 107% against 52% with 40, a whole core against half of one. The programs alone go up to twice as much (93% of a core against 43% with 40 agents), and the interface executes 16% to 35% more instructions. No delay changes (the wait of a hook, the time from a hook to the screen), and memory and the database are not worse. The cause is being looked for: it is the first thing looked at in the next version.

### What changed in your hands

- **The settings of an agent** are `,` then `tab` twice: the first `tab` is the new page **good practice**. `,` in its conversation (in NORMAL) still opens them at once.
- **Closed missions leave the list**. They stayed folded under `closed (N)`; they are now in **History** (`H`). What one left is in **Worktrees** (`W`) under **left by MISSION**, and it is taken up from a shell with `volee mission close NAME`. `.` still shows the ended sessions.
- **`O` is new**: it opens what the selected agent launched and what each command writes, live. `R` is unchanged.
- **`H`, `!` and `U` are new**, where nothing was before: History, the advice under the top line, and letting go the next action of a mission that is held.
- **`to read` is now `finished`** on the top line and on the cards: what ended and you did not see yet.
- **A mission bears `▣`** in the rail, the list and the cards. `◆` stays for a lead.

### Good practice

You choose one position, for everything, for a project or for a mission, and you can set one practice apart by its name. **volee looks after it** (`look_after`): what costs you nothing is done and said in the Journal with how to undo it, and what has a cost is still only proposed. **volee proposes** (`propose`): nothing by itself, one advice at a time at a calm moment, and one key does it. **Never** (`never`): nothing is done and nothing is said. Whatever you choose, volee never deletes work, never merges on red and never publishes without your yes.

The page (`,` then `tab`) and `volee practice` show 12 practices, the ones this version has. Each row says in one word what volee does of it where you are: `does it`, `proposes`, `nothing`, `at a launch`, `always`.

Six follow your setting:

- **Quiet reports** (`quiet_reports`): a report that asks nothing waits for the next turn of the agent above and goes with it. One that needs the agent above still wakes it. A held report is shown, and `volee report now` (or `space a h`) sends it.
- **The automatic merge** (`auto_merge`): merges finished work of low risk whose checks pass. Only where you set it apart by its name, per project, or in a repository listed in `auto_merge_repos`. Never on checks that fail, still run or cannot be read.
- **Old guessed waits** (`old_guessed_waits`): a wait volee only guessed from an agent's words is set aside once it is older than 24 hours, and the Journal says it. A question, a permission and what an agent said with `volee waits` never leave this way. `volee waits --back <agent>` shows it again.
- **A finished mission is closed** (`close_finished`): only where you set it apart by its name. Only its own agents at rest are stopped, never a lead, and their conversations stay.
- **An agent that is stuck** (`stuck_agent`): adds a proposed action for a fresh agent. Only where you set it apart by its name. It starts nobody and stops nobody: you start the action.
- **The machine agents share** (`share_machine`): one whole test run goes at a time, and the next action of a mission waits, 15 minutes at most. Only where you set it apart by its name. `U` lets it go. No command of an agent is delayed or stopped.

Two act only on your yes, whatever is chosen:

- **A heavy session** (`heavy_session`): when a lead is heavy and rests with its cache warm, volee asks it once, late in its rest, to write its notes. The fresh conversation itself waits for your yes.
- **A coordinator when needed** (`coordinator_worth`): volee proposes a fresh coordinator above a mission that grows, and starts it only on your yes.

One is only by your command: **the work that is left** (`hand_over`). Its row says `nothing`.

Three speak when you launch an agent, in the interface:

- **A model by kind of task** (`model_by_task`): the launch fills in the model and the effort from the words of the task and says why. The one you name always wins.
- **Agents at once** (`agents_at_once`): a launch that puts more than 3 agents at work says it in one line, and starts as you asked. The number is fixed in this version.
- **Two agents on one file** (`same_file`): a launch whose task names a file that an action in hand also names says it in one line. It stops nothing and tells no agent. It protects the work, so no position turns it off.

Five are not in this version, and are not shown: a check in each brief (`check_in_brief`), instructions too long (`short_instructions`), a stop by the quota (`quota_stop`), the right percentage (`right_window`) and a command that only waits (`long_wait`). Nothing reads their setting yet: `volee practice set ... --only quota_stop` is refused and nothing is written, and a `config.lua` that names one of them still loads and it is ignored. What you already see of them does not depend on a setting: an agent a usage limit stopped says `waits for quota` and wakes nobody, and the percentage of a conversation is of the right window.

An advice is one part of the row under the top line, and `!` opens it: yes, not now, or always. One you answer "not now" twice is not said again, and `g` gives it back. Later, `,` then `tab` opens the page: `←→` changes the position, `s` goes from everything to the project and to the mission, `r` takes your choice away. Or write `practice = { ... }` in `config.lua`, or use `volee practice`.

### What ships off, or asks first, and why

Each has one named switch, and the settings window says the same sentence on its row.

- **The work that is left is handed over** (`hand_over`, ADR 0085) is **off**: volee makes no advice and hands nobody over by itself, whatever is chosen. Only your command does it: `volee mission handover <agent>`, `--dry-run` to see what it would do, `--back` to take it back. Why: a real run at the release gate showed an advice for the wrong agent and the wrong mission, work handed from one mission to another being at once proposed on to a third. It comes back with a rule that rests on a fact lasting as long as the commit does, and it will still ask first.
- **A heavy lead gets a fresh conversation** (`heavy_session`, ADR 0080) **asks first**, even where volee looks after it: `space a f`, or `volee fresh <lead>`, and `--back` undoes it. Why: nobody has proven yet that a fresh lead works as well as the one it replaces. A trial of quality that passes lifts it.
- **A coordinator above a mission that grows** (`coordinator_worth`, ADR 0084) **asks first**, even where it is set apart by its name. `volee mission coordinate --back` undoes it. Why: that start was not yet seen whole twice in a row.
- **The interface says nothing of what a closed mission left** when the mission is closed. Worktrees, under **left by MISSION**, and the line of the mission in History say it. Why: a window read the worktrees before the close was over and counted some that were going, and a window that says what Worktrees does not show is worse than none (ADR 0082).

### Added

- **tui**: Read the closed missions in History (`H`), the newest first: the day, the name, the project, the version or the pull request, who did it and the line left when it was closed. `↵` opens all that was kept of one (ADR 0082)
- **tui**: Open what an agent launched with `O`: how each command stands in plain words, and its output live. Click its line under a card to open it, and select and copy in it with the keys of Vim. Nothing there stops a command
- **tui**: Read the last lines of what an agent runs in the zoom and on the page of a mission
- **tui**: Read how full a conversation is against the window Claude Code compacts at, with one quiet word that says whether the prompt cache is `warm` or `cold`, and `waits for quota` on an agent a usage limit stopped
- **tui**: Read the instructions of each role (`volee instructions show lead`): the brief of a lead, a coordinator and a worker is one text, shorter than before. Your own instructions, one file per role in the folder `instructions` beside `config.lua`, are put first at each launch and never rewritten. The settings list them and open one. volee writes none and reads none from a repository (ADR 0078)
- **tui**: Get the advice of a launch, each with its reason and never imposed, and let a launch ask its questions first when you choose so
- **tui**: Tell the roles apart by a word, a sign and the frame of the card, and see apart what nobody leads
- **tui**: See an action a new agent was asked for and that nobody has, in For you, with what you can do about it
- **tui**: See that an agent you stopped with `esc` and that does not go on was interrupted, with one key to tell it to go on
- **tui**: See that a question an agent asked the agent above it got no answer: its row says so, it is never set aside by itself, and after 24 hours the row says that it has waited too long
- **tui**: Read the proof of a finished work, in its window, before the merge key, in the detail, in `volee ls` and in the report above: a repository declares its check command, volee sees its runs and ties the proof to the tree that is delivered. The automatic merge asks for it
- **setup**: Fence the session of the guided start (ADR 0081): it does a closed list of things without you, two commands of volee, a plain `ls` and reading the marks of a project. Everything else is refused, whatever your own settings allow, by a hook given to that session only. Nothing is written in a settings file of yours
- **daemon**: Hold the next action of a mission while the agent above has a question, and tell the coordinator what waits once an agent is stopped
- **daemon**: Let an agent say it is stuck
- **cli**: `volee practice`, `volee note`, `volee fresh`, `volee report now`, `volee mission handover` and `volee mission coordinate`

### Changed

- **daemon**: Read git again right before a merge, the close of a mission and the resuming of an agent, and say what changed since you read it (ADR 0083)
- **tui**: Say that finished work asks nothing, and let you say that you saw it

### Fixed

- **daemon**: Keep the temporary files of an agent when its settings change
- **daemon**: Do not start an agent whose action another one has, do not give an action again while its agent may still come, and tell an agent that comes too late that its action is taken
- **daemon**: Do not say that an action failed when its agent was stopped, nor that a launch failed while its agent may still come: volee says as a doubt that nobody knows whether it started, and that a launch never came, not that it is gone
- **daemon**: Carry a message stored for a session after its work went on in another one
- **daemon**: Do not make an act wait for a question that hangs since before it
- **daemon**: Keep a mission open when its last action is stuck, and say each reason of a mission that stays open once, and plainly
- **daemon**: Say that the machine did not answer in time when the programs cannot be read
- **tui**: Open a folded section of the rail again, by keys and by click
- **tui**: Say stuck, not finished, on a mission whose last action is stuck

### Known defects

- **After you went back to the earlier lead, writing to the lead by its name may be refused for a moment.** The way back of a fresh conversation (`volee fresh <lead> --back`) leaves two sessions that bear the name of the lead for a short while. A message sent to it by name (`volee tell`) is then refused: volee names the two sessions and says which to choose (`names 2 sessions ...: use the name of one, or more of its id`). Do as it says, or wait a moment. Nothing is sent to the wrong one.
- **A report or a message that could not be handed over is not tried again later.** After three failed tries volee gives up and says so: a red line in the Journal, and `NOT arrived` in Messages. If you see that line, read the agent again or send it once more. Unchanged since 0.31.0, and the first thing fixed next.
- **An agent that says it is stuck may be shown as failed** (`Ended with an error`), although it is alive and at rest: Claude Code's own listing gives that word for its last words, and volee copies it. Its action is marked stuck all the same. Where volee proposes, the advice of a fresh agent may not come while the agent shows failed: start the fresh agent from the action yourself, or write to the agent.
- **On a small screen (80x24), in the page good practice**, the last sentence of two rows is cut, with a `…` that says so: the row of the work that is left and the row of the coordinator. Widen the window, or run `volee practice`.
- **The line of History** still says `not proven to be in its base` for a worktree that was kept for another reason. Worktrees says the true reason.
- **An advice can come one to two minutes late** when nothing moves on the screen.
- **The seven journeys that open panes in Rex were not played by the release gate**: they run outside the fence that protects your own Claude Code. Since 0.31.0 no file of the Rex adapter nor of the live view changed, and the two files common to all multiplexers that did are covered by the journeys of tmux, tuios and herdr.

## [0.31.0] - 2026-12-29

The new tree. A trunk in the middle, your lead on top, a branch for each mission, and every agent on a card that keeps its place whatever it does. Under a card you read what the agent runs. The list is the same tree, put in lines. And 0.31.0 holds what 0.30.1 and 0.30.2 would have been: neither was published.

Upgrading:

- **The database does not change**: 0.30.0 opens the one of 0.31.0. To go back, still stop the daemon and copy `~/.local/state/volee/daemon` before you install (see "Going back to an older version" in the guide): 0.30.0 does not know what 0.31.0 writes when you choose a setting over a line of `config.lua`, and that choice does not count there. An install made with 0.31.0 also has the automatic review on again under 0.30.0.
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **The column ROLE is gone from the list**. The role is read where the row is: under which lead, under which mission, or under ON THEIR OWN. `◆` is before the name of what leads, a lead or a mission, and the panel under the rail says the role of the selected row in words.
- **Your hands have a few things to learn**:
  - `0` no longer does anything on the tree: volee does not switch to the overview by itself any more. The overview stays until `+`, from one start to the next.
  - `s` changes the order of the list.
  - In the settings, `r` takes your choice away: back to what `config.lua` says, or to the default.
- **On a narrow card, the word of an agent that waits for you comes before its name**: at 80x24 a long name is cut beside `permission`. The whole name is in the rail and in the list (`v`).
- **The tree draws cards at every size, where 0.30.0 fell back to the overview, and cards cost more to draw**: with 40 agents all at work, the interface takes about 3.9% of a processor core against 2.6%, with 16 about 2.7% against 1.6%, and with 4 about 1.8% against 1.2%. From the cards, `-` gives the overview, which costs what it did and stays from one start to the next. `animations = false`, or the line of the settings (`,`), brings 40 agents down to about 1.7%. The daemon, the database and a screen at rest cost what they did.
- **The automatic review is off until you choose it, on a new install**: it uses your quota. An install that already runs keeps it on.

### Added

- **tui**: Read what an agent runs under its card, by a clear name: what the agent said the command is for, or else its program and what it works on. Three lines at most, with since when. What has ended goes away, and a failure gives its exit code (`failed, exit 2`) and stays in red until the agent launches something else or ends its turn
- **tui**: Zoom on an agent (`+`) to see what has finished, how and when, then its last actions, when there is room for them
- **tui**: Tell whose mission is whose under several leads: select a lead and its missions and their agents light up, select an agent and its way up to its lead does. Nobody moves, only colours change
- **tui**: Sort the list with `s`: most urgent first, latest first, by name. It orders neighbours only, so a family is never split, and an agent goes up with the most urgent under it. The lower edge of the frame says the order, and volee keeps it from one start to the next
- **tui**: Read in the list what each agent does or is for, in a column of its own, and what it runs on the rows under it
- **tui**: Set aside a wait that volee only guessed with `x` from the open conversation too. A key that only works in the tree says so
- **tui**: Read in the settings, while your lead may answer for you, that Claude Code may still ask you before a merge. `volee doctor` says it too
- **daemon**: See the command an agent waits for among what it runs, and no more only those it left in the background

### Changed

- **tui**: Draw the tree around a trunk at every width: the lead on top, each mission on one side of the trunk, its coordinator beside it and its agents further out. Under 100 columns it was an indented list
- **tui**: Keep every card in its place: it depends on who is there and on the size of the screen, never on what an agent does. A mission keeps its side from one start to the next and has the same one on the great oak, a new one goes under the others of its side, and the first one takes the half the sessions on their own are not on
- **tui**: Share the sides out again once, at the first start after an older volee that had left every mission on one side
- **tui**: Make room before scrolling: the cards get shorter together, the curve then the model go first, then the missions that rest become one card, and only then does the tree scroll, with `▴ 2 more` and `▾ 5 more` on the frame
- **tui**: Go closer with `+` and back with `-`, from the overview to the cards, then into a lead, a mission or a worker. A mission that is zoomed has all that is of its coordinator above its agents
- **tui**: Say the state on the frame of a card with a word or a sign, never with a colour alone: red when the agent waits for you, yellow when it asks for an opinion, green when its work is finished, else its own colour
- **tui**: Say what is being prepared with a shorter word on a narrow card, before its name is cut: `prep 6 s`, `your yes?`, `no start`. The name then has all the room that is left
- **tui**: Draw the list as the tree put in lines: a branch before each name, down to what an agent runs. Only the name moves with the depth, and every other column is at the same place on every row
- **tui**: Say on a folded row of the list what it hides: `+3` agents, `◉1` that waits for you, `◐1` that would like an opinion, `▷2` things it runs
- **tui**: Let whole columns leave the list on a narrow screen, the model first and what the agent does last. The name, the state and since when stay, and a name too long loses its middle, not its end
- **tui**: Show a command as it was typed only in a request for permission. It may hold a password or a token, and the names volee gives in its place leave out options, paths, variables and addresses. What the agent itself says of its command is shown as it wrote it
- **tui**: Start the AI session of the guided start in an empty folder of volee's own, wherever you typed `volee`. When Claude Code asks whether you trust that folder, volee shows its whole reason and `t` opens the question inside volee: answer, close, and the session starts. volee never answers for you
- **tui**: Change every setting in volee, even one written in `config.lua`: your choice wins, both values are shown, and `r` goes back to the file, which volee never writes
- **daemon**: Make an automatic merge wait for the checks of the pull request: it is refused when a check fails or cannot be read, and happens once the running ones pass. Your lead is held to the same. Right after a push, volee waits two minutes before it says that a project has no checks. A merge you ask for does not change
- **daemon**: Read passing checks twice, a minute apart, before an automatic merge. The Journal says once that it waits for the second reading
- **daemon**: Leave the automatic review off until you choose it, on a new install: it uses your quota. An install that already runs keeps it on
- **daemon**: Say how a command ended only when something told it: done, failed, or `stopped`. When nothing did, volee says `ended`, and no more that it went well
- **cli**: Say what volee is in one sentence, the same in `volee --help`, the README and the welcome screen

### Fixed

- **tui**: Stop saying a mission finished, in green, while one of its agents still works: it says `1 finished · 1 working`, or `3 at work` when its coordinator has ended its own turn, and `finished` only once nobody works there. The list says the same
- **tui**: Keep a mission one line and one card when the session of the coordinator linked to it ended, or when two coordinators are linked to it: it is counted once, and its agents stay under it. The other coordinator is under the first one, as one of its agents, with its own branch and how many of its own agents work
- **tui**: Stop saying that the AI session of the guided start cannot read anything but your projects: volee asks it to read little, nothing prevents it from reading more with your rights and settings, and `m` does that step by hand
- **tui**: Stop saying on the bottom line that the request is gone after a merge from Messages. When a finished work leaves Messages for another reason, volee says what became of it
- **tui**: Select with a click a row of the list that the filter only keeps to show where a match is
- **tui**: Give its egg to the bird of an agent whose result is to read, even without a commit, and do not put to sleep one that asked its lead
- **tui**: Do not show in the Journal of the demo a kind of entry the real one never writes
- **daemon**: Do not bring back to the list, for the time git is read, agents that ended long ago, after volee is updated or restarted
- **daemon**: End a command that you cut with `esc` a few seconds after you cut it. Claude Code tells nobody, so volee looks at the programs of the machine, and says `ended`
- **daemon**: Say `stopped`, and when, for a background command that the agent stopped itself
- **daemon**: Do not call failed a command that ended after you pressed the left arrow. Claude Code loses its exit code then, and volee says `ended`

### Known limits

- What the AI of the guided start may read is asked, not enforced.
- A check listed for the first time more than a minute after all the others passed is not waited for, unless GitHub requires it.
- After the left arrow in a session that has no role in volee, the command it left in the background goes on, but volee no longer shows it.
- The zoom on the other coordinator of a mission still shows the actions of that mission. In the tree, an agent it launched hangs from the same line as it does, and reads as if it were under the first coordinator.
- When a coordinator has something for you to read while its agents work, the list says only `1 at work`. The tree says both where there is room.
- The side of the sessions on their own is kept when none is left. Close them all, launch your first mission, then open a session on its own: both may be on the same half.

## [0.30.0] - 2026-12-28

One screen. The tree of your agents is always there, and Messages, the Journal and the Worktrees open over it: `esc` brings you back exactly where you were. In Messages you choose, then you send, and nothing leaves by mistake. And an agent that ends its turn with a question no longer waits for you in silence.

Upgrading:

- **The database is upgraded the first time 0.30.0 opens it** (schema 15 to 17), and an older volee then refuses to start on it. To be able to go back, stop the daemon and copy `~/.local/state/volee/daemon` before you install (see "Going back to an older version" in the guide).
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **Your hands have a few things to learn**:
  - `1` to `5` no longer change the screen. `v` turns the tree into the list and back, `M` opens Messages, `J` the Journal, `W` the Worktrees. The bottom line shows them, and a digit pressed on the tree says so.
  - A digit only chooses an answer. `enter` sends it, and `u` takes it back for five seconds, from any screen. `enter` with nothing chosen sends nothing.
  - No key answers a permission from the tree any more: `M`, `1`, `enter`. You read the request whole first.
  - `q` closes the window that is open. On the tree, it quits.
- **The column For you is gone**: the top line says who waits for you, on every screen, and a click opens it.

### Added

- **tui**: Filter the tree and the list with `/`: who waits for you, who is at work, what is to read, the opinions asked for, one repository, one mission, or a word. The choices are on the frame too, to click, with how many agents each one holds. What you selected and the rail stay the same
- **tui**: Read on the top line who waits for you, by name and since when, even when a window is open. `n` goes to the next one from any screen
- **tui**: Give your opinion to an agent that goes on without you. It shows you a page, an image or a file (`e` opens it), you answer when you want with a choice or in your own words, and it gets your answer as a message. It is never counted among what waits for you. Its sound is off until you choose one
- **cli**: Let an agent ask for that opinion with `volee feedback "<text>"`, and an agent of another AI with the tool `ask_feedback`. Leads, coordinators and workers launched from now on are told when to use it
- **tui**: See that an agent asked the one above it: its card says `asked <who>`, and Messages shows the question apart, without a sound. It becomes yours, with the sound, when nobody answers in five minutes or when the one above has stopped
- **tui**: Find the settings in the menu of `space`, and on the bottom line with `,`

### Changed

- **tui**: Show one screen in place of five views: the tree, or the same agents as a list. Messages, the Journal and the Worktrees are windows over it, one at a time, and the Journal and the Worktrees open again where you left them
- **tui**: Choose an answer, then send it, everywhere: in Messages, over a conversation and among the birds. Close the window, and a choice you did not send is forgotten. What you wrote is kept
- **tui**: Show the request of the selected agent under the rail, always at the same place: to select an agent no longer changes the size of the tree
- **tui**: Draw the diff in the colors of your theme, readable on a dark ground as on a light one. Your own settings of `delta` or git still win
- **tui**: Say what lazygit shows, only what is not committed. When everything is committed, volee opens its own diff, the whole change against the base, and says why
- **tui**: Give the keys of an open conversation on its border, and say on the bottom line whose keys they are

### Fixed

- **daemon**: Call you when an agent ends its turn with a question while a command still runs behind it, or after you chose an answer in one of its questions and another agent wrote to it. volee listed it as finished, and it waited for you in silence
- **daemon**: Tell the agent above what one under it waits for, in the first words of the report, and no more only that it ended its turn
- **daemon**: Show a new state at once, without waiting for git. A slow disk or a large repository could hold it back
- **daemon**: Do not merge, close or tidy on what git did not answer. volee says that git is silent, and changes nothing
- **daemon**: Do not show an agent that ended as alive again for a moment, and do not start it again on a fix while a copy of it may run
- **daemon**: Give a launched agent its role when Claude Code is slow to list it. volee sometimes said that the session was there before, and the agent stayed without a mission until you linked it
- **daemon**: Give an action to the agent it was named for, also when it is still starting
- **daemon**: Finish what you asked, a merge or a close, when the window that asked is closed on the way
- **daemon**: Let a session that you linked as the coordinator of a mission lead it: launch agents there, get their reports and give the result of its action
- **git**: Name the files in conflict first when a merge is refused
- **tui**: Find the worktrees of a repository opened through a symbolic link when you close a mission

### Known limits

- You cut the turn of an agent with `esc`, another agent writes to it, and its answer ends with a question: volee calls you, sometimes for nothing. `x` sets it aside.
- Nothing says yet that an agent whose turn you cut did not go on after your answer.
- volee guesses the questions that agents write in their text, in English and in French. It may miss one, or take a polite offer for a question.
- volee may say that an open question was answered, or that it is too late. Answer it in the terminal of the agent (`o`).
- When a launch seems lost, look at the card of the agent before you give its action to another one: if the first one starts late, both do the work.
- When you ask for a new agent and its launch fails, the action goes after two minutes to an agent of the mission that is free.
- When git stays silent for more than about two minutes, even in one repository only, finished work may leave what is to read, and other agents wait for their news. It all comes back within seconds once git answers. 0.29.0 does it too.
- When you merge a finished work that you opened in Messages, the bottom line may say "That request is gone" and "Nothing was sent" although the merge is done. Trust the window: it says `Merged`, or why it did not merge.
- A small screen shows Messages, the Journal and the Worktrees instead of the tree, no longer beside it.
- In herdr, `esc` twice in quick succession then `/` may not open the filter, and what you type next acts as keys. Wait for the filter line before you type. 0.29.0 does it too.

## [0.29.0] - 2026-12-28

The birds live in a great oak, and find their place again. The trunk is in the middle, each mission is one branch on one side, and it stays there whoever comes or leaves, tomorrow too. What an agent launched is in its nest, and a mission you close leaves a cut on the trunk. The tree moves when something changes, but never makes you wait: the names, the states and the counts are right at once, and any key does its work.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **The database does not change**: 0.28.0 opens it too. From an older version, read "Upgrading" of each version in between as well.
- **Everybody has a new place among the birds**, the first time you open them. After that they keep it. The keys are the same, and `,` is new there.
- **volee now remembers the shape of the tree**, beside its other state. An older volee does not read it and does not touch it, so you can go back. Without it, or when it cannot be read, a new tree grows: nothing else is lost.

### Added

- **tui**: See the birds in a great oak, its trunk always in the middle. A mission is one branch, on one side, tied with a ribbon of its color, and a lead sits at the top. In every terminal: with finer pixels where volee knows that it draws them, with half blocks everywhere else
- **tui**: Find a bird where you left it. A mission keeps its side and its height when agents come and go, and the tree is the same when you open the birds again, after you quit volee or closed its terminal
- **tui**: Read the names in the tree: that of a mission is beside its ribbon, never on it, and none is under another bird
- **tui**: Find a mission you give another name at the same place, with its new name at once, in the film too
- **tui**: See in its nest what an agent launched, its subagents and its commands, red for one that failed. Choose the bird, and a small panel says each one in words, and for how long it has run
- **tui**: See that a mission was closed: its birds leave in a V, its branch goes back into the trunk and leaves a cut, which gets darker as others close. A new mission may grow from it
- **tui**: Open the settings of volee over the birds, with `,`

### Changed

- **tui**: Draw the whole tree again only when somebody has no place left, when a mission starts and the birds can be much larger, or when a lead comes or leaves. Before, one bird that came could move all the others
- **tui**: Follow what changes with a short movement that hides nothing. Any key or a click ends it at once, and still does its own work. With the animations switched off, nothing moves
- **tui**: Fold a team that has no room left into the nest of its coordinator, each worker in its own color and the one that waits for you in red, with its name, as soon as the team is there. They come out once there is room again
- **tui**: Keep the red bubble of the agent that waits for you when you choose another bird: what yours does is shown beside it when there is room, and the bottom line says who waits, and why
- **tui**: Make the feathers chosen with `f` the same choice as `plumage` in the settings: every open volee follows

### Fixed

- **tui**: Say who waits for you, and where, when you press `n` among the birds and there is nothing to open there: a dialog in the terminal of an agent, an agent that failed, a question that its lead has first. It said that nothing waited for you
- **tui**: Take that answer away as soon as somebody asks: it stayed beside the badge that said the contrary
- **daemon**: Work less while the birds or Between agents are on screen, when you ignore some projects: their folders were looked up again for every report volee keeps. With the birds on screen, 24 agents, 400 reports and 19 ignored projects, the daemon takes 9 % of a core instead of 33 %
- **daemon**: Do not say that an agent `was launched, and never came` while its project is still prepared, or waits for your yes, however long that takes. When the preparation failed, or you stopped it, its card says so and asks you what to do. One that really never came is still said
- **daemon**: When a session may be the agent that was launched for an action, and nothing proves it, say so instead of `never came`, and tell the coordinator not to give the action again: it could be done twice. The person says what that session is, with `L` on it

### Known limits

- Close a terminal while the tree is moving, and that last change is not kept: a mission may have another side when you come back.
- After a terminal closed without `q`, the film may start earlier than your last visit.
- With two windows of different sizes, the tree that is kept is the one of the last window where something changed. The heights differ from one to the other, and the sides only when teams would have to fold otherwise.
- In a window of 80x24, two leads are partly hidden by the birds of their first coordinators, and the panel of the chosen bird may cover a mission that just came. The names of the leads are not hidden.
- In a conversation, `n` may still say that nothing else waits for you when another agent waits in its own terminal, failed, or has a question that its lead has first. Among the birds and in the views, it is counted.
- In the film, a closed mission may bear the name of an open one, when the open one had the same name before you gave it another.

## [0.28.0] - 2026-12-28

What you had to write in a file or start again, you now change while everything runs. `,` opens the settings of volee, and those of one agent: its model, its effort, its permission mode and whether its lead answers for you, without losing its conversation. A mission takes a better name once you know what it is. And when you do not say how to share the work, your agents do several parts at the same time.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **The database does not change**: 0.27.0 opens it too, and your agents, missions and Journal are there. It shows a mission under its first name, and of what you chose with `,` it knows only the theme, the birds and the sounds: without a line in `config.lua`, the automatic review is on again and the lead no longer answers for you. 0.28.0 finds your choices again.
- **Agents that run already keep the instructions they started with**, also when you resume them or change their settings. Only a lead, a coordinator or a worker launched from now on is told how to share the work.
- **An agent may be shown as `may be the worker of checkout, not proven`**: volee did not write down which session it had started, and no longer guesses it from a name. Press `L` on it and say what it is: its role and its mission come back. Until then no agent can write to it through volee, and its settings cannot be changed.

### Added

- **tui**: Change the settings of volee with `,`, from any screen: whether the lead answers for you, the automatic review, the reports, the sounds, the reminder, the quiet hours, the notification, the theme and the birds. Each line says where its value comes from, and a change holds at once in every open window. What `config.lua` says still wins, and volee never writes that file
- **cli**: Do the same from a shell with `volee config ls`, `volee config set <name> <value>` and `volee config reset <name>`. No agent changes a setting, and only the window or `config.lua` lets the lead answer for you
- **tui**: Change the model, the effort, the permission mode of one agent, and whether its lead answers its questions: `,` then `tab`, or `,` in its conversation. volee waits for the end of its turn, stops it and starts it again on its conversation. The window says before your yes what is kept, what is lost and what ends with it, and the old settings come back when the agent does not start with the new ones
- **cli**: Do the same with `volee tune <agent>`. The lead above an agent may change its model and its effort, never its permissions, and no agent changes its own settings
- **tui**: Give a mission another name with `space a n`, or `volee mission rename`. Its agents, its branch, its folder and its history stay as they are, and every name it had still works in a command
- **tui**: Give a version to a mission that prepared none, with `v` in its zoom or `volee mission version`: what `volee fix` finds then goes there
- **cli**: Choose the permission mode of an agent when you launch it, with `--permission-mode`, and whether the lead answers for you, with `--lead-answers`
- **tui**: See on the top line of every window that the lead answers for you, as long as it does

### Changed

- **launch**: Tell a lead and a coordinator to share the work when you do not say how: parts that do not block each other start together, one part stays one part, never more than three agents at once without your yes, and small deliveries. What you ask comes first
- **daemon**: Recognise an agent by its session, never by its name and its folder. A session of yours with the name of an agent no longer takes its role or its mission. When Claude Code gives a session another name, its agent keeps the one it was launched with, and volee says both
- **cli**: Apply `volee theme set` at once in every open window
- **tui**: Keep the review you choose in the guided start where `,` can change it, no longer in `config.lua`

### Fixed

- **tui**: Lose nothing of what you did right before quitting with `q` or `ctrl+c`. An answer, a message or a launch could go without a word. volee now waits until it is answered, a few seconds at most, a minute for a launch, a merge, the close of a mission or the removal of a worktree, and writes in your terminal what nobody confirmed. The same key again leaves at once
- **daemon**: Say what a folder you filled by hand holds before its worktree goes, when it has the name of a build, such as `out` or `dist`. It was taken for a build on its name alone, and removed without a word
- **daemon**: Keep a worktree that holds a folder volee cannot read, and say when a git repository is inside a build

### Known limits

- volee waits only when you leave it with its own keys. An answer given right before you close the terminal, or before volee is killed, may still be lost, and nothing says so.
- A file of yours inside a real build, such as notes in the `target` of a Rust project, goes with that build.
- To change the settings of an agent is to stop it: what you typed in its prompt without sending it is lost, and so is a server or a command it left running.
- A worker goes on in a copy of its conversation. The old session stays in `claude agents`, stopped: leave it there, since both share one folder.
- Claude Code says that a model does not exist only at the next turn of the agent. volee then puts the old one back.
- The settings of an agent in a terminal or a pane, of another AI, or that volee did not launch, cannot be changed.
- How the work is shared is an instruction, not a lock: volee does not count your agents.
- With tuios 0.12.1, a character typed fast to an agent in a tuios pane may be lost when the machine is very busy, and volee cannot know it: read your line before `enter`. 0.27.0 does the same. According to tuios, 0.13.1 and later fix it; volee was not tried with them.

## [0.27.0] - 2026-12-28

The conversation of an agent opens in a window, with two modes, as in Vim. You open it to read, go back in what was said and look at the next agent, and nothing you press reaches anyone. `i`, and you write. What you type goes to that agent, whole, or nowhere: when the agent goes away in the middle of your sentence, the sentence stays in sight and no letter of it becomes a command. And a mission seen from closer says in sentences where it is.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **The database does not change**: 0.26.0 opens it too. From an older version, read "Upgrading" of 0.26.0 as well.
- **Your hands have three things to learn**:
  - `↵` opens a conversation to read it. Press `i` to write, or `i` in place of `↵` to open it and write at once.
  - `ctrl+q` stops writing, and pressed again it closes. `q` and `esc` close too, once you no longer write. `esc` still goes to the agent while you do.
  - What waits for you opens with `n` when you are not writing, so `ctrl+q` then `n` when you are, and with `n` among the birds. `f2` is shown nowhere any more. It still works in this version, unless you choose another key, and will go in a later one.
- **To choose other keys**, write `view = { back = "alt+q", requests = "alt+n" }` in `config.lua`. `back` replaces `ctrl+q`; `requests` adds a key that opens what waits for you while you write too. A function key that you had set still works.

### Added

- **tui**: Open a conversation in a window over volee, in NORMAL to read it (`↵`) or in INSERT to write (`i`). The name of the mode, the colour of the frame and the cursor say which one you are in, and a click never changes it
- **tui**: Give a conversation the whole screen with `f`, and the window back with `f` again. volee remembers which
- **tui**: Go from one conversation to the next with `]` and `[`, and open the diff of the agent with `d`, without closing anything first
- **tui**: Go back in what an agent said with `j`, `k`, `ctrl+u`, `ctrl+d` or the wheel, and copy it with the mouse. What the agent prints meanwhile does not move what you read, and a tmux pane stays as it was
- **tui**: Keep what you write to an agent that goes away in the middle of it: the window stays, says why, and shows what was not sent, for you to copy. Only `esc` and `ctrl+q` close it. volee writes that text nowhere else
- **tui**: Answer in your own words, with `i`, a request that waits, from its line over a conversation. A refusal leaves only once you read the whole request: when it is too long to be above the field, `↵` opens it, and `r` there has your words
- **tui**: Open an address that a program broke over several rows with a second `ctrl`+click, once volee has shown you the address it read
- **cli**: Read in `volee ls --json` how many commits an agent delivered to its mission (`delivered`)

### Changed

- **tui**: Say in sentences, when you zoom on a mission (`+`), where it is and where each of its agents is: what it is for, what it does or said last, what it waits for and from whom, what became of its work, and whether the mission is ready to merge, merged or published. The raw commands are gone from there, and `↓` reads on when it does not all fit
- **tui**: Offer no function key: many keyboards keep them for the screen and the sound

### Fixed

- **tui**: Do nothing with a sentence typed after `↵`, or after a click, when the conversation could not open: its letters were read as commands. The bottom line says that the keys wait, until you pause
- **tui**: Send whole and in order what you type while a conversation opens in a terminal of volee's own: what came before its program was ready could change on the way
- **tui**: Open the address under a `ctrl`+click when the pointer moved a little, when Claude Code broke the address over several rows, and in a terminal that calls it a right click. When nothing opens, volee says why
- **daemon**: List an agent that you linked to a mission in that mission, everywhere. It stayed under **No mission**
- **live**: Say that a tmux pane is gone when it closes with its program. With tmux 3.8, volee said that the agent had left a pane that was still there

### Known limits

- The first letter of a text typed or dictated in one go is a key like any other while you read: volee cannot know yet that more follows. The rest does nothing.
- What you typed in the very last moment before an agent went away may have reached a program that never read it. volee cannot tell, and says so.
- A program that draws the whole screen and does not read the mouse has no history that volee could show: it says so.
- An address broken over several rows opens at the first click only when the program names its target, as Claude Code does, and in tmux from its version 3.4.

## [0.26.0] - 2026-12-28

Nothing waits for you in silence any more. An agent that ends its turn with "I wait for your go" is counted, shown in red and heard like one that asks a question, and a question no longer runs out while you sleep. An agent keeps its role when you clear its conversation or send it to the background. And Messages is a new screen: whole requests that you answer with one digit, and the story of what your agents wrote to one another.

Upgrading:

- **The database is upgraded the first time 0.26.0 opens it** (schema 13 to 15), and 0.25.0 then refuses to start on it. To be able to go back, stop the daemon and copy `~/.local/state/volee/daemon` before you install (see "Going back to an older version" in the installation guide).
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **Accept the update of the connection to Claude Code that volee offers when it starts**, or run `volee agents setup`: it lets a question wait for a day. Until then Claude Code stops the hold after an hour, and only the terminal of the agent can answer while it still shows the question.
- **Some keys and screens changed**:
  - In Messages, a digit gives the answer it is in front of, and the answer leaves three seconds later: `u` takes it back until then. A refusal leaves at once.
  - The panel at the bottom is there only while the selected agent needs you. The rest of the time the view has its room, and the keys are on the selected card.
  - `+` on a lead now zooms on all its missions.
  - `x` says that an agent does not wait for you, where volee only guessed it.
- **An agent that waits for you now rings**, and what still waits after half an hour rings once more. `remind_after`, `quiet_hours` and `notify_unfocused`, in `sound` of `config.lua`, change that. 0.25.0 ignores a whole `config.lua` that has one of them.

### Added

- **tui**: See, count and hear an agent that waits for you in its words, without a question: `waits for you` when it says so itself with `volee waits "<why>"`, `seems to wait` when volee guesses it from the last words of its turn, in English or French. `w` answers it, `x` sets a guess aside
- **daemon**: Hear once more what still waits after half an hour, and never again after that. During the `quiet_hours` you choose, neither sound nor notification; at their end, one of each if something still waits
- **daemon**: Get the system notification when volee is open in a window you are not looking at too
- **tui**: Answer in Messages with the whole request in front of you, and what each answer does. When volee does not know what a command does, it says so
- **tui**: Read what your agents wrote to one another as a story, one line for each step of a mission, in their own words. `↵` unfolds a step into its messages, `f` shows one mission, one agent, or only what did not arrive
- **tui**: Know an agent by its colours, the same in the birds and in Messages, from its launch until its mission closes. Mauve is for a lead, and nobody wears red: red says that somebody waits for you
- **cli**: Let a session you opened yourself and linked to a mission deliver its work and say that it is done
- **cli**: Find with `volee anomalies` an agent that has waited for you for a quarter of an hour without asking

### Changed

- **daemon**: Hold a question for a day instead of an hour. Later, or once its session ended, you still answer it from volee when Claude Code can take the answer, and volee says when only the terminal can
- **daemon**: Give no next action to an agent that waits for you, and neither remind it nor release it, until you answer or set it aside. To start a step it proposed is an answer to words that only seem to wait
- **launch**: Tell every agent to ask you itself, with a question, and never to make you carry a sentence from one session to another
- **tui**: Show the panel at the bottom only when it serves, at the size of what it says. It opens by itself, moves no selection, and a key typed as it opens answers nothing
- **tui**: Say on the selected card the keys that work on it

### Fixed

- **daemon**: Keep the role, the mission, the workers, the reports and the messages of an agent after `/clear`, `←` or `/resume` in its session. volee started its former conversation again beside the new one, and the reports went to the wrong one
- **daemon**: Start no session again when volee cannot tell where its agent went on. For you says so, with the two commands that settle it
- **daemon**: Tell a cleared agent its role, its mission and the action it had in progress. If nobody writes to it for a minute, the agent above it is told
- **daemon**: Close no mission, and release no worker, on an agent that goes on in another session
- **daemon**: Forget no question when the daemon stops, or when the session that asked it is killed

- **daemon**: Show committed work to read even when the agent did not receive what was asked next. Merging it still waits for that action
- **tui**: Say what a close that failed really did, and send you to Worktrees for what it kept when no agent of the mission stays with it
- **tui**: Show the errors of the daemon without their code
- **tui**: Do nothing with a sentence typed after a key that could not open its line, such as `i` on a request that just came: its letters were read as commands, and a `y` could allow the request. The bottom line says that the keys wait, until you pause
- **daemon**: Ring once for finished work, not again when its agent works and rests with nothing more on its branch

### Known limits

- What volee guesses from the words of an agent can be wrong, both ways. A question asked with the question tool is always certain.
- An agent you talk to in its own terminal, and that ends its turn with a question, rings too: volee cannot see that you are reading it.
- After `←`, volee may wait for you to say, with `volee link`, that two sessions are one agent: when you had copied that conversation yourself, or when the daemon was stopped meanwhile.
- A copy you make by hand of the conversation of an agent, right before you quit it (ten seconds), may get its role.
- Codex, OpenCode and the others say that they wait with `ask_human` only.
- A question is asked to stay for a day. It was measured held for 65 minutes with a real Claude Code, not for a whole day: if Claude Code lets go of it sooner, volee keeps the question and says how to answer it.
- A session you opened by hand, killed while it waits for you in its words only, takes that wait with it. A question asked with the question tool stays.
- An action you start while its agent is still ending its turn may stay held. volee says by what, and how to free it: `x` when the agent does not wait for you, or write to it.
- `volee mission close`, typed in the instant after a launch, may say that no such mission is open. Type it again.

## [0.25.0] - 2026-12-27

All work is now a mission, and a mission is a list of actions. You say what you want, one agent does it on a branch of its own, says what came of it and proposes what comes next, and you choose. What was asked, by whom, and what came of it stay in one place until you close the mission. A coordinator is there only when you ask for one.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **Agents launched before this version stay where they are**: those that had no mission are listed under **No mission**, and that section goes with the last of them.
- **volee now chooses the model and the effort when you name none**, from the words of the task, and says why: `opus` for code or a review, `haiku` for tidying. `--model` and `--effort` always win, and `best` and `light` in `config.lua` change the two models.
- **If your rules merge by themselves** (`auto_merge`, in the repositories of `auto_merge_repos`): they now wait until each action asked of the mission has a result, given with `volee done`. An agent that forgets to say it leaves its work for you to merge.
- **Scripts: a program with no terminal can no longer add a worker to a mission.** It may still open one with `volee launch worker`. A scheduled job or a launcher is concerned; a command you type, through `ssh` too, is not.
- **Scripts: `volee launch worker --mission X` is refused when no open mission is called X**, and the refusal lists those that are open.
- **The database keeps its version**: 0.24.3 can still open it, and shows your missions, their agents and branches.
- **Avoid going back to 0.24.3 while missions are open**: a mission that it writes again may lose its actions (the Journal keeps them), and an agent it launches in a mission has no action there. It also ignores the whole `config.lua` when it has a key it does not know: take out `birds_after`, `claude.best`, `claude.light` and `repos.<name>.versions` first.

### Added

- **tui**: Open a mission from what you want, in your own words, with `space a w`: the name, the model and the effort follow your words until you change them. `space a m` opens the same window with a coordinator, for several agents or repositories
- **tui**: See what a mission has done, does and has next: `2 done · 1 doing · 1 next` on its line, and each action with its result when you zoom on it (`+`). `n` asks for one more, `s` starts one
- **tui**: Read what came of an action with `o`, and start what comes next with one digit. The same agent goes on, or a new one whose model and effort are said first. What an agent proposes never starts by itself
- **cli**: Do the same from a shell: `volee mission show`, `ask`, `start`, `drop` and `move`. An agent says that its action is done, and proposes the next ones, with `volee done`
- **cli**: Put what is wrong in a repository in the mission of its next version, whoever finds it, with `volee fix <repository> "<what is wrong>"`: two agents that find something no longer open two branches. `versions = false` turns the versions off for a repository
- **tui**: Follow a version until its release: what it waits for, whether volee saw all its tests pass, and a release that only you or the lead above can start
- **tui**: Close every mission that is over with one yes (`space a z`). Those that would lose something stay open, with the reason
- **tui**: Watch the birds when nobody has touched volee for five minutes. What you do then only brings your screen back. `space u b`, or `birds_after` in `config.lua`, chooses after how long, or never

### Changed

- **tui**: Show a mission of one agent as one card, one line and one bird. Its branch is shown once something is written on it
- **tui**: Take a mission that is over out of the Tree and the birds. It stays in the rail and in All, `to close`
- **cli**: Name what was asked and has no result before a mission closes: `volee mission close` refuses until you pass `--undone` with the numbers
- **daemon**: Let no rule of `config.lua` merge the work of a mission by itself while something asked of it has no result (`volee done`). 0.24.3 merged as soon as the agent rested, at times only a first part of the work. When only the word of the agent is missing, you can still read its work and merge it yourself
- **daemon**: Close no mission while an agent of it runs that the close does not stop
- **launch**: Tell agents to ask you with the question tool when only you can unblock them, never in a text nobody shows you
- **daemon**: Take the mission of an agent along when you link that agent, its only one, to a lead

### Fixed

- **daemon**: Leave ended an agent you quit in its own terminal, with `/exit` or `ctrl+c`: a report could start it again
- **daemon**: Say `delivered, can end` only of a worker whose commits are on the branch of its open mission. It was also said of one whose mission was closed, and whose new commit was nowhere else
- **daemon**: Keep a worktree on no branch when only `origin` had its commit at the last fetch: that branch may be gone since
- **daemon**: No longer list again, for a link you made by hand, the stopped sessions of a mission closed long ago

### Known limits

- `←` or `/clear` in the session of a coordinator can make volee start its former conversation again. This was already so in 0.24.3.
- volee sees the tests of a version pass only when the whole suite is run as a plain command (`cargo test`, not `cargo test | tail`). Otherwise it says that they are not known, and you may still release.
- An action that needs a new agent waits while no volee is open to launch it.
- An agent you take up outside volee in the very moment its mission closes can still lose its worktree.

## [0.24.3] - 2026-12-26

The birds and the Tree show the same agents again: whoever has open work keeps their place when their session is stopped.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running.
- **The database keeps its version**: 0.24.2 can still open it.

### Changed

- **tui**: Fold a worker that a closed mission left under that mission, in `closed (N)`, although its lead is at work. It stayed a card of the lead for as long as the lead lived (ADR 0056)

### Fixed

- **tui**: Keep the bird of a lead with work under it, and of everybody in an open mission, when their sessions are stopped: they sleep. The tree had an empty perch at its top, and missions had no branch
- **daemon**: Say the same in the film of the birds, for as long as the mission is open
- **daemon**: Keep in the Tree and in the birds a lead or a coordinator you linked by hand (`L`, `volee link`) when its session is stopped: it left both, although its mission was open
- **tui**: Rest the egg of a finished work on its nest, or on the wood when there are few twigs: it floated
- **tui**: Copy the line a triple click selects: now and then the clipboard kept its word only

### Known limits

- `ctrl+click` on a web address says now and then that there is none. The cause is not known yet.
- A lead whose session is stopped and who has no open work under it leaves the Tree and the birds, as before. `volee resume` still finds it.
- The journeys in Rex were not run for this release.

## [0.24.2] - 2026-12-26

volee is stricter about who is you. What only you decide is now refused to a program it cannot tell from an agent, where it was accepted before. It also keeps a branch or a worktree in cases where it lost work without a word, and lets your lead put old work away when you ask. The birds show who leads whom and say their messages in a bubble you can read, and every window has the same frame.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **The database keeps its version**: 0.24.1 can still open it.
- **What only you do is refused from a program with no terminal**: a scheduled job, a launcher, an editor that gives its commands none. Merging, deciding, writing as yourself and setting work aside are among them; reading works as before. Run the command in a terminal. Through `ssh` it works.
- **A command typed with `!` in Claude Code is the agent's**: when it is refused, the message gives the one to run in a terminal. When a terminal was opened by an agent and kept its name, put `env -u CLAUDE_CODE_SESSION_ID` before the command. The troubleshooting guide has each case.
- **A lead that is already running keeps the instructions it started with**: they do not mention `volee set-aside`.

### Security

- **daemon**: No longer take for you an agent volee does not list yet, nor a command an agent left in the background: either could merge, answer a permission or write in your name. You are known by your terminal with no AI above it, or by `ssh`; in doubt it is not you, and the refusal says why (ADR 0059)
- **daemon**: Give the rights of a lead only to what its own session runs, and no longer to whoever gives its session id
- **daemon**: Let only you change the risk of a work, which a rule may use to merge by itself, and choose the projects volee ignores. Any agent could
- **daemon**: Write what a launch runs once. Any agent, or a program it left behind, could change the options another agent was launched with, or launch over an old conversation, and your next `volee resume` ran them
- **daemon**: Let only you or a lead launch a lead

### Added

- **cli**: Put old work away from a shell with `volee set-aside <agent or worktree>...`, as `s` does in Worktrees: the branch always stays, and `--dry-run` only says what would go. Your lead can do it when you ask, for work under it or under nobody, and the Journal says who did it
- **tui**: Show in the birds who leads whom: a lead at the top, each coordinator where the branch of its mission is born, its workers under it. `↑` goes to who leads and `↓` to who is led
- **tui**: Read what the birds say in one bubble at a time, with who speaks to whom, for as long as its text takes to read. `m` opens the whole message. Those that had no time to show are counted, and are in Messages

### Changed

- **tui**: Give every window the same double frame, with its title on it and its keys on its last line, over a screen that fades. The frame is red only when you are asked to confirm a loss
- **tui**: No longer draw in the birds an ended agent that is in no mission: the bottom line counts it, and All lists it
- **daemon**: Keep a branch and its worktree when its pull request was merged but its files were changed again at the same place, and too little of its lines is left there. volee names the file, and you can set the work aside. More branches than before stay after you close a mission

### Fixed

- **daemon**: Closing a mission could remove a worktree and delete its local branch although the pull request had undone the work, then changed the same place
- **daemon**: Removing a worktree lost, without a word, a file git was told not to look at (`assume-unchanged`, `skip-worktree`) and a commit made on no branch. volee now keeps the worktree, and gives the command that shows the file or keeps the commit
- **daemon**: Take off the lists old workers whose work was published although some of their files were written again on the way, or that started from a release
- **daemon**: Read again a worker left by a closed mission whose branch is gone: it could neither be judged nor set aside, and stayed for ever
- **daemon**: Show the first list of worktrees sooner when there are many
- **cli**: Make `volee tidy` read only the worktree you name, and not all of them
- **tui**: Keep bold text when `NO_COLOR` is set

### Known limits

- Who is you is a guard against an agent that oversteps, not against a program built to deceive. An agent that opens a terminal of its own, detached from it (`tmux`, `script`), is still taken for you.
- Any program that runs as you can change volee's files: `config.lua`, its database, the instructions of a launch. The daemon's refusals do not protect them.
- When a pull request undid only a part of a work, with no conflict, closing the mission can still delete its local branch. The Journal keeps the command that brings it back.
- A work that was undone can still leave the lists when something else looks like it since: a file renamed, the same header, common lines. volee removes nothing by itself on that.
- At 80x24, with two leads, their birds are partly hidden by those of their coordinators. Their names are not.
- The journeys in Rex were not run for this release.

## [0.24.1] - 2026-12-25

This version finishes what 0.24.0 began with one branch per mission: what your missions leave behind no longer piles up. volee says who took over a work that no proof covers, asks you what becomes of it when you close the mission, and lets you put it away without losing its branch. The agents that have nothing left to do stop being proposed to resume.

Upgrading:

- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **The database keeps its version**: 0.24.0 can still open it. 0.24.0 does not show who took a work over, and closing a mission with it erases that note for the workers it leaves; their worktrees and branches stay.
- **New keys**: `space a z` on a stopped agent, or `s` in Worktrees, sets its work aside. In the window that closes a mission, `↑` `↓` go from one work to the next and `tab` changes what becomes of it.

### Added

- **tui**: Decide what becomes of each work nothing proves while you close its mission: it stays, somebody took it over, or it is set aside. Without an answer it stays, under the closed mission
- **tui**: Set aside work nobody will finish, with `space a z` or `s` in Worktrees: its worktree goes, its branch always stays, and the Journal keeps the command that brings it back. Only you can, and nothing is removed while a file would be lost
- **daemon**: Say who went on with a work: deduced when a branch or merged pull requests have each of its commits and still have their content, or noted with `volee release <worker> --taken-by <who>`. Once those pull requests are merged, its agent leaves the lists
- **tui**: Show how much of an unproven work the default branch already has, as a hint and never as a proof

### Changed

- **daemon**: No longer propose to resume a stopped worker that has nothing left to do: no commit, its last turn ended, and nothing waits for it. `volee resume <name>` still starts it
- **tui**: Fold the stopped workers of a lead that is gone under its name, and no longer among the agents on their own

### Fixed

- **daemon**: No longer propose to resume what a closed mission left, nor work that was taken over and released
- **tui**: Closing a mission could remove another worktree, one of yours included, when an agent of the mission had moved into it (a `cd`) and it was clean and merged. This was the case in 0.24.0; the branch stayed, and no commit was lost. volee now judges only the worktree the agent was given or started in. When it knows only where the last command ran, it keeps that worktree and says so
- **daemon**: Check, for each worktree a closed mission removes, who asks and that it belongs to that mission
- **tui**: No longer list the services of Claude Code as left by a mission, with a command to kill them
- **daemon**: Read what a stopped agent left where it works, and not where its last command ran: after a `cd`, one with a commit was no longer in the lists
- **daemon**: Sign a message with the role its author has now: one sent right after an agent became a lead said "the agent"
- **daemon**: Say why each waiting message waits, and not only the first
- **tui**: In the window that prepares a new worktree, show the commands again from the first one after `i` or `e` changed them, before you can agree
- **tui**: Choose the local files after the ninth in that window: `⇥` and `⇧⇥` go from one to the next, `space` copies it or not
- **tui**: List a worker that a closed mission left under that mission, even when its lead is stopped too

### Known limits

- A worker that asked its question without a question mark, committed nothing and stopped is not proposed to resume: `volee resume <name>` starts it.
- A work rewritten by who took it over, with another author, date or subject, or with little of its content left, is not recognized: say who has it, or set it aside.
- Saying who took a work over proves nothing: only merged pull requests make it leave the lists by itself.
- `volee mission close` does not ask what becomes of each work: what nothing proves stays.
- A stopped worker with a branch of its own in an open mission is still proposed to resume, even when it did nothing: volee does not tell it from one that delivered.
- A worker left by a mission that an older volee closed is not listed under that mission: volee does not guess it from a name.
- The journeys in Rex were not run for this release.

## [0.24.0] - 2026-12-25

A mission now has one branch to read and merge, however many agents worked on it. You can write to an agent without opening its conversation, resume those that a restart cut, and have the packages installed before an agent starts. Text can be selected with the mouse. And `b` shows your agents as birds in a tree, with a short film of what they did while you were away.

Upgrading:

- **The database is upgraded the first time 0.24.0 opens it** (schema 11 to 13), and 0.23.1 then refuses to start on it. To be able to go back, stop the daemon and copy `~/.local/state/volee/daemon` before you install (see "Going back to an older version" in the installation guide).
- **Restart the daemon, then quit and run volee again in every window**: `volee daemon stop && volee daemon start`. Your agents keep running. An open window says `STALE` until you do.
- **Nothing is installed in a new worktree until you agree**, project by project. In a project you never answered for, an agent starts at once, as before.
- **A mission that is already open goes on as it began**, one branch per worker, until you close it.
- **Some keys and gestures changed**:
  - In the Tree, the arrows follow the drawing: `←` `→` go to the mission or the card beside, `↑` `↓` along a column.
  - A double click copies a word and no longer opens the agent: `Enter` does. A click acts when the button is released.
  - A confirmation (`y`, and `Enter`, `a` or `x` in the window of `A`) waits for half a second after its window opened. A list longer than its window is read to its end first: `G` goes there.
  - New keys: `w` writes to the selected agent, `A` lists the agents to resume, `b` opens the birds. In Worktrees, `C` removes all that can go, `f` and `F` remove builds, `p` shows what prepares the project.

### Added

- **tui**: Read, review and merge a mission once per repository. Its workers share the branch `mission/<name>`, the finished work shows once, on the coordinator, and two workers who change the same file are told before the conflict
- **cli**: Deliver a worker's commits into its mission with `volee deliver`, and end a worker that is done with `volee release`, only once volee proved that all it did is in the mission's branch
- **tui**: Write to an agent, or to a mission, with `w`. A working agent reads it at its next step, a stopped one starts again, and volee says whether the message arrived, with the proof. Drafts are kept. From a shell: `volee tell`
- **tui**: Resume the agents that a restart, a closed terminal or Claude Code itself ended, with `A` or `volee resume`: same conversation, directory and role. Nothing starts by itself, and volee asks about those you may have ended yourself
- **tui**: Prepare each new worktree before its agent starts: volee finds the install command from the lock files, shows exactly what would run, and runs it once you agreed. It can copy local files you choose, never those of production nor keys. When a file it watches changes, the next agent waits for a new yes. Also with `volee prepare`
- **tui**: See what is free on the disk and what each worktree weighs, and remove the builds of worktrees no agent is in (`f`, `F`). The top line warns under 20 GB (`disk.warn_below`)
- **tui**: Select and copy text with the mouse in every panel and in an agent's screen, and open a web address with `ctrl`+click or `alt`+click
- **tui**: Watch your agents as birds in a tree with `b`: they weave at work, sleep at rest, turn red when they wait for you, and carry each other's messages. `r` plays what happened since you were last here in half a minute
- **tui**: Remove every worktree that can go in one yes with `C`, after volee named those that go and those that stay, each with the reason

### Changed

- **tui**: Keep the Tree a tree at every level: missions side by side under their lead when you zoom out, a mission and its workers on larger cards when you zoom in. The frame counts who is out of sight and who waits there, and a line says why volee chose the overview
- **tui**: Show the worktrees at once, grouped by mission, and complete each row as it is read
- **tui**: List what a closed mission left under `closed`, and no longer among the agents on their own
- **daemon**: Stop listing as "to read" the work of an ended agent once its commits are in a merged pull request, even when the release moved or removed one of its files

### Fixed

- **tui**: Keep a word typed in the wrong place from opening a window with one letter and saying yes with the next
- **tui**: Keep a click on the row that was under the button, even when the list moves
- **tui**: Tell you to restart the daemon when it is the daemon that is old, not the window
- **tui**: Say what quitting leaves undone while worktrees are being removed
- **git**: Never follow a link out of the project when copying the files of `.worktreeinclude`
- **mux**: Count a program that runs from a worktree as working in it, wherever it was started

### Known limits

- Preparing a worktree **does not run install scripts by default**, neither the project's nor its packages'. A package that needs its own (a native module) does not work until you add them with `i`. Adding them, or writing a command that runs the project's code, is to trust what your agents commit in it.
- The list of files volee watches after your yes is **never complete**: it does not follow what a script calls in turn. ADR 0053 gives the whole list. The commands of bundler, composer and poetry are not guessed.
- A preparation runs as you, without a sandbox. The one for uv needs a recent uv (tried with 0.10).
- An agent that ran in a terminal tab is resumed in Claude Code's background. An agent killed with `kill -9` counts as cut, even when you did it.
- Claude Code may hold a message for you in the agent's conversation. volee then says that nothing proves it arrived.
- When two messages wait for the same agent, the second one says "waits" without the reason. Both arrive, in order.
- A selection copies what is on screen: a shortened text is copied shortened, and a drag does not scroll.
- The birds are drawn with finer pixels only in Ghostty 1.2 or later, outside a multiplexer; `x` changes that by hand.
- The journeys in Rex were not run for this release.

## [0.23.1] - 2026-12-24

See a whole team at once. The Tree zooms out to every agent under a lead and in to one agent with all it launched, and All shows who leads whom, with branches that fold. Work that was already released stops asking to be read.

Nothing to do when you upgrade: the database does not change, and 0.23.0 can still open it.

### Added

- **tui**: Zoom the Tree: `-` shows a lead and all its agents, one line each, `+` shows one mission or one worker with everything it launched, `0` lets volee choose. When the cards do not fit the width, volee shows the overview by itself; your own choice wins and is remembered
- **tui**: Show All as a tree, each agent under the one that leads it. `←` folds a branch and `→` opens it; a folded branch says how many agents it hides and turns red when one waits for you

### Changed

- **tui**: Sort All by urgency between neighbours, a branch where someone waits first, and show filtered agents with the ones above them
- **daemon**: Stop listing as "to read" the work of an ended agent once it is proved to be in a merged pull request or in the base. `.` still shows these agents

### Fixed

- **tui**: Name the program that still runs in a worktree, and refuse to remove it, from Worktrees and with `volee tidy`
- **daemon**: Launch a worker in the repository the mission names, even when another one has the same name
- **daemon**: Give a coordinator the launch command with its repository filled in, so that its worker is less often sent to the main checkout
- **daemon**: No longer ring again, at each restart, for work that was already finished or a question already asked
- **daemon**: Ask GitHub again when it could not be reached at the start
- **tui**: Hold the end of a sentence after `esc` on a view that ended by itself, and `ctrl+c` on an agent that just opened by itself
- **tui**: Give back every refused text, each with its own refusal
- **tui**: Keep the first letters typed to an agent after `f2` closes the requests
- **tui**: Refuse to link a lead under a mission it leads

### Known limits

- An ended agent stays "to read" when nothing proves that its work was released: a file renamed since, or commits rewritten in the release.
- When a worker leaves its worktree to start a program, closing its mission shows the program and how to stop it, but does not stop it.
- Work that ends while no daemon runs does not ring; it is in the list.
- The journeys in Rex were not run for this release.

## [0.23.0] - 2026-12-24

You stay in volee. The diff opens in a window over it, every agent opens inside it, and what waits for you shows while you are with an agent: a red badge, and `f2` to answer without leaving. You can read what your agents write to one another, and tuios joins Rex, tmux and herdr. The daemon costs far less: on the same bench, 2.6 % of a processor core instead of 116 %.

Upgrading:

- **The database is upgraded the first time 0.23.0 opens it** (schema 10 to 11), and 0.22.0 then refuses to start on it. To be able to go back, stop the daemon and copy `~/.local/state/volee/daemon` before you install (see "Going back to an older version" in the installation guide).
- **Hook events older than 14 days are erased**, a minute after the first start. The journal, missions, launches, questions, reviews and descriptions stay. To keep every event, put `history = { days = 0 }` in `config.lua` once 0.23.0 is installed and before its daemon starts: 0.22.0 does not know this key and would set the whole file aside.
- **The text of the messages between agents is now shown**, on this machine only: nothing more is stored and nothing leaves.
- **`volee doctor` no longer writes anything**: it only diagnoses.

### Added

- **tui**: Read a diff in a window over volee, with delta or lazygit as you choose; your choice is remembered
- **tui**: Open every agent inside volee with `Enter`. `p` or `Shift+Enter` shows it in the multiplexer volee runs in
- **mux**: Find, show and open agents in tuios, and view tuios and herdr panes inside volee
- **tui**: See a red badge while you are with an agent when something waits for you, and answer it there with `f2` (`view.requests` changes the key)
- **tui**: Read what the agents wrote to one another in Messages, under "Between agents", and whether it was delivered when that is proved
- **cli**: List what volee finds wrong by itself with `volee anomalies`: a missing report, a message that did not arrive, a question that waits, a state nothing confirms. It repairs nothing
- **daemon**: Erase hook events older than 14 days, keeping what they said of each agent (`history.days`)

### Changed

- **tui**: Show a key only when it can act, and say why when it cannot
- **tui**: Read the open work again when its agent moves
- **daemon**: Keep one summary per session instead of reading its events again and again
- **daemon**: Close a mission only for you or for a lead above it, and take the end of an agent only from them
- **cli**: Make `volee doctor` a diagnosis that writes nothing

### Fixed

- **tui**: Never let a key typed for what was on screen act on what replaced it. Keys wait for half a second when something changes by itself, and the bottom line says so
- **tui**: Keep the text you were writing when its request leaves, or when it is refused
- **tui**: No longer take a chord with the command key for its plain letter
- **tui**: Say what waits to be read, what is merged, and how to add a repository
- **daemon**: Make `volee daemon stop` return only once the daemon is gone, and never leave two daemons on one database
- **daemon**: Let no agent give itself a role
- **daemon**: Let a lead or a coordinator launch again under the name of an agent that ended
- **daemon**: Describe an agent from its own task, not from rules many agents share
- **daemon**: Hide the git commands Claude Code runs for itself under each agent
- **git**: Recognize a branch replayed in a merged pull request, and keep one whose work was taken back or is incomplete
- **cli**: Go on when nobody reads what a command prints

### Known limits

- After more than three seconds of typing without looking, the end of a sentence can still act as keys when the screen changed by itself.
- A message between agents is marked delivered only when that is proved; otherwise it says "sent".
- `volee events` goes back two weeks unless you set `history.days`.
- The panes of tmux are not resized to the view.
- The journeys in Rex were not run for this release.

## [0.22.0] - 2026-12-24

Agents hear each other, and you hear them. The agent above a worker is told, and woken, when that worker ends, fails or asks; a sound calls you for a question; each agent has a line that says what it is for; each agent shows what it launched; and closing a mission stops the programs its agents left. If you let it, your lead answers its agents' questions for you.

Upgrading: the database is upgraded the first time 0.22.0 opens it, and 0.21.0 then refuses to start on it. To be able to go back, stop the daemon and copy `~/.local/state/volee/daemon` before you install (see "Going back to an older version" in the installation guide). Agents already running keep the instructions they started with.

### Added

- **daemon**: Tell the agent above when a worker or a coordinator ends, fails or asks, and wake it, or resume it, when it rests (`reports` in `config.lua`)
- **daemon**: Let your lead answer its agents' questions for you, publishing and installing included: `lead = { answers = true }`, off by default; tool permissions stay yours
- **cli**: Answer an agent's question from the command line with `volee answer`; with `--question <id>`, only the question you read
- **cli**: Let your lead merge finished work and remove a worktree when you ask it to, with `volee merge` and `volee tidy`; volee refuses it whatever a person should still decide
- **daemon**: Show under each agent what it launched: subagents, background commands, monitors and detached programs, with their state and last line
- **daemon**: Play a sound when an agent asks you a question, and on a permission or finished work if you want; choose it with `space u n` or `volee sound`, silence it with `sound = { enabled = false }`
- **daemon**: Describe each agent in one line, in your language. This makes one small haiku call per agent on your Claude account, and another when its task really changes; `descriptions = { model = false }` turns the calls off
- **cli**: Stop the programs a mission's agents left running when you close it: only those proven to be its own, asked to quit and never forced
- **cli**: Delete the local branch volee created for a worker when you close its mission, only once its work is proven in the base; the Journal keeps the command that brings it back
- **cli**: Take up what a closed mission left by closing it again, once the reason it stayed is gone

### Fixed

- **harness**: Show an agent that rests as idle, not as working for hours, so that its mission can be closed
- **daemon**: Keep a question in For you while a background subagent of the same session works on
- **daemon**: Keep the finished work of a background agent that ended readable and mergeable
- **daemon**: Count work squashed on the remote base as landed, even when your local base is behind
- **git**: Count a pull request as landed only when it went into the base of that work, and no longer count a merge somebody undid
- **daemon**: Refuse to merge when the pull request goes to another branch than the base you see, or when it changed since you read it
- **daemon**: Keep a worktree where a session of an ignored project works
- **cli**: Remove no worktree when the running programs cannot be read, and say when it is not known whether one was removed
- **daemon**: Keep a mission made by linking a session open until you close it
- **tui**: Keep a worktree that holds files git ignores when you remove it with `c`, and say what it holds
- **cli**: Close a mission faster, say each step, and say all that was done when one step fails
- **cli**: Write nothing on `volee mission close --dry-run`

### Documentation

- Say how to go back to an older version

## [0.21.0] - 2026-12-24

### Added

- **cli**: Close missions from the command line and tidy them, close past a frozen coordinator, warn about a stale window ([#214](https://github.com/volee-org/volee/pull/214))

### Fixed

- **tui**: Say back to volee when leaving an agent view ([#210](https://github.com/volee-org/volee/pull/210))

### Documentation

- Guided tour, README with GIFs and a polished guide for 0.20.0 ([#211](https://github.com/volee-org/volee/pull/211))

## [0.20.1] - 2026-12-18

### Fixed

- **tui**: Open a background session by claude attach, never in a guessed pane
- **tui**: Keep an expired question in For you and say where to answer it

## [0.20.0] - 2026-12-18

### Added

- **live**: Make a Rex pane as big as the view while it is open
- **daemon**: Hold a question through its PermissionRequest
- **setup**: Stop writing the PreToolUse entry that held a question
- **tui**: Offer to update an outdated Claude Code connection once
- **tui**: Name the perimeter of a lead in its brief
- **cli**: Warn when a daemon mixes its own state with the real account

### Fixed

- **tui**: Make the first-run screens regular and explicit
- **tui**: Say what the hidden count holds
- **tui**: Show the whole color sample, centre the theme picker and say when b is needed
- **tui**: Open the new dialog on the name, break its command between words and name a blank name only when it is invalid
- **tui**: Keep a space between what an agent waits for and since when in the For you column
- **tui**: Say "not linked" and "no link" in the link window, not "attachment"
- **tui**: Say on the last line of the diff pager that q returns to volee
- **tui**: Give the journal a column that says who did each entry
- **tui**: Show a short sentence as the lead's first message
- **tui**: Hand a launched agent the home of the client that launched it
- **tui**: End the lead's first turn on its question, never on a sentence
- **live**: Say GONE, not LEFT, when the pane closes just after its agent ends

### Documentation

- Say that the diff's pager names q as the way back to volee
- A question is held beside its terminal dialog (ADR 0027)

## [0.19.1] - 2026-12-17

volee works in any terminal, with or without a multiplexer, and knows what each session is for. Without Rex, tmux or herdr, an agent opens in a terminal of volee's own and ctrl+q brings you back; sessions have roles, a menu opens on space, and the first run guides you from the installer to a lead of your own.

- Roles: the rail ranks sessions as LEADS, MISSIONS and ON THEIR OWN, reads the rex-cockpit registry by itself, and counts the sessions without a role; `L` links one to a lead or a mission, and `volee link` does the same from a script. Nothing is typed into the session.
- A linked session is told its role once, at its next turn, through the answer to its next hook; `t` in the link window or `space a t` tells it now, and a session at rest is never woken: it hears it at its next prompt.
- A menu opens on `space`, with a line of help for each entry: new lead, worker or mission, link, close, end, git actions, themes, setup and all keys.
- The first run lists your sessions, offers to create your lead (which takes stock of your work in its first turn), and ends on a "you're set" screen; the installer prints the next step.
- `volee setup` asks before it connects Claude Code, and its session ends by saying what to do next.

Upgrading: nothing to migrate. `+`, `x`, `X`, `S`, `T` and `D` have moved into the space menu (`space a l/w/m`, `space a c`, `space a k`, `space u s/t/d`).

### Added

- **live**: Run a program on a terminal volee holds, for the live view
- **tui**: Open a terminal inside volee when there is no multiplexer
- **tui**: Make the setup session finish cleanly and say the next step
- **tui**: Guide a new person from the installer to the main screen
- **proto**: Add the role model, roles.json, the registry of rex-cockpit by default and volee link
- **tui**: Rank the rail by role and link a session with L
- **tui**: Move the creating and ending keys under the space menu
- **cli**: Ask before volee setup writes into Claude Code's account settings
- **tui**: Add the "your sessions" step to the guided start
- **tui**: Brief the lead to take stock first and record roles through the daemon
- **daemon**: Tell a linked session its role at its next turn, never by typing
- **tui**: Start the lead with a first message so it takes stock at once
- **tui**: Lead model choice, reopen the AI session, wrap the setup texts, end on the last screen

### Fixed

- **tui**: Name the menu sequence and the link key in the first-sessions hint
- **tui**: Show the last proposal of the setup session and the last screen after volee setup
- **tui**: Name the space menu keys in the sessions, set and brief texts
- **setup**: Match sessions to roles by identifier, never by a shared name
- **harness**: A session at rest that Claude Code lists as blocked waits for nobody
- **mux**: Find Rex on the PATH when the home is not the one it was installed under
- **tui**: Read the repositories again each time the new dialog opens
- **tui**: Wrap the new dialog's sentences and drop whole counters instead of cutting words
- **tui**: The card of merged work says merged and drops the merge key; esc keeps its verb
- **tui**: Tab leaves the path field when the path is already a repository
- **tui**: All keys is one menu word, the help lists the project keys, no cut label in the agents group
- **setup**: Keep the roles the person linked and show the proposed roles in the terminal
- **tui**: A coordinator and a lead end their turn and never wait in a loop
- **tui**: Say what the time on a permission card counts, and test linking a new mission

### Documentation

- Describe the sessions step, the lead and the connect question of volee setup
- Name the space menu keys where the old letters were still written

## [0.19.0] - 2026-12-16

volee is a light terminal interface that watches the coding agents on your machine, starting with Claude Code. It puts what waits for you on one screen: permission requests, questions, and finished work with its diff, an AI review and the merge.

- Start a lead, then missions and workers, and follow each branch and worktree from the same screen.
- Go to any agent's own terminal through the Rex, tmux and herdr adapters, or watch and type into its pane from volee.
- A guided start sets your theme and AI review, then lets an AI session list your projects; nothing is written until you confirm once.
- `volee agents setup` connects Claude Code once, at account level, so each of its sessions reports to volee; `volee agents status` shows it and `volee agents remove` takes it out.
- A project you do not want followed is set aside with one key, and comes back with another.
- Themes follow your terminal or Rex.app, or pick one of a dozen with `T`, Catppuccin among them.

Upgrading: volee starts with a fresh state in ~/.local/state/volee/daemon and never reads the database of an earlier install; the installer replaces the volee binary in ~/.local/bin.

### Added

- **store**: Keep the hook events Claude Code posts, raw, in SQLite
- Receive Claude Code's http hooks, with volee doctor and volee events
- **git**: Say how far a branch is behind and which commits are not in the base yet
- List agents with their branch, git facts and finished work
- Compare an agent's branch with the branch it was created from
- Remember merged branches across restarts and see squash merges through gh
- **rules**: Add the volee-rules crate, a sandboxed Lua rules engine
- **config**: Add the hold times of permission requests and questions
- **daemon**: Hold permission requests and questions until the person decides
- **cli**: Let doctor write the long permission timeout and the held question hook
- **store**: Keep AI pre-reviews and their findings per branch tip
- **config**: Add the [review] table of the AI pre-review
- **daemon**: Run Claude Code's /code-review as a read-only pre-review opinion
- **daemon**: Serve a finished change in layers from git and the transcript
- **config**: Make Lua the only configuration, config.lua next to rules.lua
- **rules**: Do not trust a repository's rules file to lower a risk or enable auto merge
- **daemon**: Evaluate the Lua rules on a worker thread and feed cards, layers, review and held questions
- **daemon**: Add the actions on a finished change: merge, fix request, comments, editors
- **rules**: Run automatic merge only in repositories the personal file lists
- **cli**: Make volee doctor report what a first run is missing
- **tui**: Show every agent in the terminal, and go to its own terminal
- **mux**: Add tmux and herdr adapters, tabs and typed floating panes
- **daemon**: Remember what volee launched and link it in the snapshot
- **tui**: Launch a worker, a mission or a lead, and propose a command
- **daemon**: Notify a waiting agent when no terminal interface is open
- **tui**: Decide, review and tidy from the terminal interface
- **tui**: View an agent's pane inside the terminal interface
- **tui**: Animate only what moves, with a setting to keep the screen still
- **tui**: Pulse an agent stopped on an error, and finished work only as it arrives
- **tui**: Close a mission and keep its ended agents until then
- **config**: Read a repository list volee owns beside config.lua
- **cli**: Detect the machine, list repositories and start a config
- **tui**: Themes, with a picker that previews them
- **tui**: End an agent with X, keeping its worktree and branch
- **tui**: Teach a new user with an empty tree, All first and a demo
- **cli**: Set volee up with a Claude Code session
- **tui**: Set volee up from the interface and add repositories by path
- **cli**: Open the setup session with s and the setup screens without AI
- **tui**: Choose the colors in the guided start
- **cli**: Let the setup session look and propose without asking
- **tui**: Choose the repositories of the proposed configuration one by one
- **daemon**: **Breaking:** Read an external agent registry only when one is named
- **setup**: Tick the repository volee was started in
- **daemon**: Say why a waiting session's hooks do not reach volee
- **cli**: Relay hooks to the daemon with `volee hook <Event>`
- **setup**: Wire agents' hooks at account level as commands
- **cli**: Add volee agents setup, status and remove
- **daemon**: Tell a silent session it joins at its next turn, and drop the restart advice
- **cli**: Migrate the earlier http hooks of this daemon out of known projects
- **setup**: Detect the coding AIs by their marks and history, read only
- **tui**: Rebuild the guided start as a few choices, then an AI that lists the projects
- **cli**: Wire the guided start to the agents setup and list projects in repos.json
- **daemon**: Ignore a project, its sessions and their events
- **tui**: Z ignores a project, z takes it back, P lists the projects
- **setup**: The AI proposes the whole list at once, one Enter validates it, Z ignores
- **setup**: Read the home without a question, the list is validated on volee's screen
- **setup**: Ignore journey, the list in one Enter, docs of ignoring a project

### Changed

- **Breaking:** Remove the terminal-owning crates and the TUI journeys
- **Breaking:** Cut the daemon and the CLI down to what builds without terminal ownership
- **mcp**: **Breaking:** Remove the spawn_worker, spawn_agent and start_mission tools
- **proto**: **Breaking:** Remove the request types no daemon serves any more
- **Breaking:** Remove volee-mux and the interface settings of volee-config
- Read an idle agent's git facts once, not at every poll
- **Breaking:** Remove the 0.x registry and its commands
- **Breaking:** Remove the code only the removed commands used
- **rules**: **Breaking:** Remove the card layers
- **Breaking:** Word the code as one product
- **daemon**: **Breaking:** Rename VOLEE_LAB_REGISTRY to VOLEE_AGENT_REGISTRY

### Fixed

- **core**: Subagent and task events are neither activity nor stop
- **git**: Give the default branch no base and never pick a descendant as base
- **daemon**: Stop the last plan step at its sentence and read open points under their heading
- **daemon**: Show uncommitted changes to tracked files in the work diff
- Follow the rules and the agent in the open work screen, resume when a fix cannot use the socket
- **store**: Refuse a volee 0.x database instead of migrating it, add the volee2 wrapper and the day-of-use guide
- **journeys**: Own the repository the journeys run in
- **journeys**: Stop and remove leftover journey sessions at the end of every run
- **daemon**: Resume a stopped session from its own directory
- **journeys**: Check the removal against real settings and exact git names
- **daemon**: Never leave a copy of a session working on a fix request
- **journeys**: Fail the resume journey when a copy was started
- **journeys**: Sweep the copies of a session, which name themselves
- **tui**: Show no age when no hook says since when
- **mux**: Never give the keyboard to a proposed command
- **tui**: Keep the diff pager open, sum up questions, test the socket actions
- **daemon**: Show the sessions before git is read after a start
- **git**: Keep the default branch as the base of a merged branch
- **mux**: An agent in the Rex session you are in is shown once focused
- **cli**: Suggest volee2, not volee, when run through that wrapper
- **daemon**: Tell an open page of a rules change that an evaluation saw first
- **tui**: Say a silent multiplexer cannot be reached, and never start one
- **tui**: Fold the blank rows of a pane taller than the view
- **tui**: Head the view of an agent that left as left, not gone
- **tui**: Leave the view with ctrl+q, and say why p does not apply
- **git**: Follow one rule for the base of a branch everywhere
- **cli**: List the agents and missions of the interface in ls and mission ls
- **daemon**: Keep the branch of an ended agent of a mission
- **config**: Write each block once in the example configuration
- **cli**: Write hooks only into a git repository the person means
- **cli**: Count the listed agents and stored hook events in daemon status
- **cli**: Show the build's commit and name the command the person typed
- **tui**: Keep the lists of Messages and Worktrees up to date
- **tui**: Keep the cursor on its row when a removal is confirmed or cancelled
- **tui**: Tell a lead how to follow what it launched and which model to give it
- **tui**: Say on its card that a work was merged, into what and at which commit
- **mux**: Cut the label of a proposed command to what Rex takes
- **Breaking:** Keep the database and the socket apart from those of volee 0.18
- **store**: Read an earlier database without creating a file beside it
- **harness**: Use one minimum Claude Code version, 2.1.330, everywhere
- **rules**: Expand a leading tilde in trusted_repos and auto_merge_repos
- **config**: Correct the example config.lua and test every setting in it
- **daemon**: Enforce two to six answers in ask_human
- **work**: Read the finished work at one tip and drop a late older read
- **cli**: Describe every launch argument and test the whole command tree
- **daemon**: Choose a free hook port when the default is taken and remember it
- **store**: Check an earlier database from a copy when its log has no index
- **tui**: Show Messages, Journal and Worktrees when no agent is listed
- **daemon**: Count a branch already part of its base as delivered
- **tui**: Tick a neighbour repository whose path the person typed
- **tui**: Build the merge confirmation from a read made at m
- **tui**: Say in the setup's whole-file popup that its keys only read
- **tui**: Say in one line why p cannot show a pane no client shows
- **tui**: Tab opens the rail panel under 100 columns
- **tui**: M asks at once on the work screen, says it is reading, and says when it opens the work first
- **cli**: Keep a repository path as typed when it goes through a symbolic link
- **tui**: Wrap the hooks lead in the bottom panel instead of cutting it
- **tui**: Show one greyed line when Rex is not found instead of three Rex themes
- **tui**: List a worker with nobody above it in the rail and the Tree
- **daemon,tui**: Keep finished work to read after its agent ended
- **tui,cli**: Refuse a name already in use before launching a worker, a mission or a lead
- **tui**: Show the name in use and the offered name on two lines of the dialog
- **tui**: Tell coordinators and leads the real finish flow, not a report to approve
- **tui**: Tell coordinators and leads never to wait with a background monitor
- **tui**: One line per repository in the guided start proposal, and a list that says what is out of sight
- **tui**: Keep why a neighbour is listed on its unticked proposal line
- **tui**: Tell the setup session that proposing means running propose with Bash
- **tui**: Scroll the key list when the terminal is too small to show it whole
- **tui**: Say that enter sends the chosen answer, not that it chooses
- **tui**: Make R move the risk up from the level shown, not set the one the rules gave
- **tui**: A result window no longer eats the next key, and the selection leaves an ended agent
- **setup**: Read only the marks of a project, show the list at once, q does not mark the setup seen
- **tui**: Close .env, key and pem files anywhere under the home to the setup session
- **tui**: Wrap the agents setup line and shorten the Rex themes text
- **tui**: Say what ignoring a folder covers, in the start list and the projects window

### Documentation

- **roadmap**: Record 0.18.0, keys after LazyVim ([#192](https://github.com/volee-org/volee/pull/192))
- **v2**: Add framing note
- **v2**: Record check results, settle architecture, add staged plan
- **v2**: Record Jeff's decisions on restart, ADRs, transcripts and merge
- **v2**: Record held-question, Lua surface and editor decisions
- **v2**: Reopen the restart question and add working rules
- **adr**: Mark the ADRs superseded by the v2 restart
- **architecture**: Rewrite the overview for v2 stage 1
- Record held permissions and questions (ADR 0038)
- **daemon**: Link no private module from the hook server docs
- Record the pre-review decision (ADR 0039) and its measurements
- Record how a finished change is read in layers (ADR 0040)
- Add the pre-review ADR 0039 to the ADR index
- Describe the review in the interface, with screenshots
- **architecture**: Describe the rules in the daemon and the retired discovery
- **v2**: Record the step 8 trial with screenshots and update the stale review message
- **v2**: Add the trial with a real haiku session to the step 8 proof
- **v2**: Record the step 9 trial with screenshots and describe the actions
- **v2**: Record the resume path run on a real stopped background session
- **docs**: Rebuild the book and the repository docs for volee v2
- **v2**: Record the installer trial run from a local artifact
- **docs**: Crop the inbox screenshot so no local path shows
- **v2**: Frame the terminal interface and draw its screens
- **v2**: Add the long-run vision of the terminal interface
- **v2**: Verify the tmux and herdr commands of the multiplexer adapters
- **v2**: Record the trial of the terminal interface's second stage
- Record that the client launches agents, and the stage 4 trial
- **tui**: Fix a link to a private item in the launch module
- Describe launching and proposing commands
- Describe deciding from the terminal interface
- **v2**: Record the trial of the terminal interface's third stage
- **tui**: Drop a redundant link target
- Add the scripts that record the demo of the terminal interface
- Keep the French captions of the demo out of the spell check
- **config**: Show the diff tool, editors and notifications in the example
- **v2**: Say how to start with the terminal interface
- **v2**: Record the final trial of the terminal interface
- **v2**: Record the stage 4 flows replayed on the installed build
- **v2**: Measure and mock up a live view of an agent inside volee
- **v2**: Record the live view as ADR 0045 and its trial
- **v2**: Describe the animations of the terminal interface and their cost
- **v2**: Record the cost of the live view beside the animations
- **v2**: Record ctrl+q as the way back from the view, and what p says
- **guide**: Describe the live view where the guide still said volee reads no screen
- **v2**: Report a new user trial of volee v2
- Record the one rule for the base of a branch (ADR 0046)
- Describe closing a mission (ADR 0047)
- Record the trial of closing a mission
- **v2**: Frame the guided start for new users, with mockups 49 to 61
- **v2**: Record Jeff's answers on the guided start
- Record the fixes of the small defects and their trial
- Record the trial of volee setup with a Claude Code session
- **cli**: Say what starting the daemon at login is for
- **tui**: Do not link private items from the public module doc
- **adr**: Keep the decisions that describe volee and drop the working notes
- Rewrite the README, the site and the project files
- Point the release gate at python3 journeys/run.py
- Align the guided start, doctor, permission mode and new-agent dialog with the interface
- Align the guide with the keys, the setup ticks and the hooks lead
- Say exactly which actions write a Journal line
- **tui**: Say how to reach the kind of a new agent, and that workers follow Claude Code's permission mode
- The guided start of 0.19, ADR 0023 and the AI detection
- **journeys**: Say command-hooks proves the account file wiring
- **setup**: Name the search bounds in words, not as links to private constants

### refactor

- **Breaking:** Remove the web page

## [0.18.0] - 2026-11-17

volee v0.18.0

### Added

- **tui**: Keys after LazyVim, a vim mode line and the command line in the middle ([#186](https://github.com/volee-org/volee/pull/186))
- **tui**: Open without the preview, and move the borders as LazyVim resizes its windows ([#187](https://github.com/volee-org/volee/pull/187))
- **tui**: Start a lead from the interface with the leader then a l ([#188](https://github.com/volee-org/volee/pull/188))

### Fixed

- **daemon**: Type a message at the prompt of an agent that rests in a volee host past its wake-up hook ([#185](https://github.com/volee-org/volee/pull/185))
- **tui**: Name both hints Claude Code shows for the left arrow ([#189](https://github.com/volee-org/volee/pull/189))

### Documentation

- **roadmap**: Record 0.17.2, the sessions in a terminal tab or a pane are TERMINALS again ([#184](https://github.com/volee-org/volee/pull/184))

## [0.17.2] - 2026-11-16

v0.17.2

### Fixed

- **tui**: Name the group of sessions in a terminal tab or a pane TERMINALS again ([#181](https://github.com/volee-org/volee/pull/181))

### Documentation

- **roadmap**: Record 0.17.1, sessions by hand or in the background and the answer above a pinned prompt ([#177](https://github.com/volee-org/volee/pull/177))

## [0.17.1] - 2026-11-13

v0.17.1

### Fixed

- **tui**: Group the agents nobody launched by whether they have a window, by hand or in the background ([#174](https://github.com/volee-org/volee/pull/174))
- **tui**: Fold the blank rows of every screen taller than its view, so that the preview shows an agent's answer again with Claude Code 2.1.323 ([#176](https://github.com/volee-org/volee/pull/176))

### Documentation

- **roadmap**: Record 0.17, the tree comes to life ([#173](https://github.com/volee-org/volee/pull/173))

## [0.17.0] - 2026-11-12

v0.17.0

### Added

- **tui**: Bring the tree to life like the cockpit, add a large zoom and a vim-like status line ([#171](https://github.com/volee-org/volee/pull/171))

### Documentation

- **roadmap**: Record 0.16, the cockpit's main screen ([#170](https://github.com/volee-org/volee/pull/170))

## [0.16.0] - 2026-11-11

v0.16.0

### Added

- **tui**: Show the terminal's own background under every theme ([#162](https://github.com/volee-org/volee/pull/162))
- **tui**: Rebuild the main screen after the cockpit: the selected agent's tree, colored cards, For you and a journal ([#164](https://github.com/volee-org/volee/pull/164))
- **daemon**: Show how much of its context an agent uses, from its status line ([#165](https://github.com/volee-org/volee/pull/165))

### Fixed

- **tui**: Say in a window where to go and which key to press to open a session in a terminal ([#161](https://github.com/volee-org/volee/pull/161))
- **mcp**: Tell an agent which row of the agent list is itself ([#163](https://github.com/volee-org/volee/pull/163))
- **tui**: Keep a coordinator's whole name in the list next to the right column ([#166](https://github.com/volee-org/volee/pull/166))
- **core**: Judge a mission's worker only on evidence read since it stopped ([#168](https://github.com/volee-org/volee/pull/168))
- **tui**: Send what is typed in edit mode before the agent's host answers, instead of dropping it ([#169](https://github.com/volee-org/volee/pull/169))

### Documentation

- **roadmap**: Record 0.15, a session typed in any terminal ([#160](https://github.com/volee-org/volee/pull/160))

## [0.15.0] - 2026-11-11

v0.15.0

### Added

- **tui**: Open a Claude Code session typed in a terminal once it left it ([#158](https://github.com/volee-org/volee/pull/158))

### Documentation

- **roadmap**: Record what 0.14.1 fixed ([#157](https://github.com/volee-org/volee/pull/157))

## [0.14.1] - 2026-11-11

v0.14.1

### Fixed

- **daemon**: Have a lead act on what you write to it through volee ([#155](https://github.com/volee-org/volee/pull/155))

### Documentation

- **roadmap**: Record what 0.14 delivered ([#153](https://github.com/volee-org/volee/pull/153))

## [0.14.0] - 2026-11-11

v0.14.0

### Added

- **mcp**: Let an agent ask you a question with the answers to choose from ([#149](https://github.com/volee-org/volee/pull/149))
- **daemon**: Merge a mission's work once you approved its report ([#150](https://github.com/volee-org/volee/pull/150))
- **cli**: Start a lead that launches agents and missions for you ([#151](https://github.com/volee-org/volee/pull/151))

### Documentation

- **roadmap**: Record what 0.13 delivered ([#148](https://github.com/volee-org/volee/pull/148))

## [0.13.0] - 2026-11-11

volee v0.13.0

### Added

- **daemon**: Open an agent of another AI where it runs, in its pane ([#144](https://github.com/volee-org/volee/pull/144))
- **cli**: Run any program as an agent with volee run ([#145](https://github.com/volee-org/volee/pull/145))
- **daemon**: List the agents tuios recognizes in its panes (Codex CLI, Gemini CLI, Aider) ([#146](https://github.com/volee-org/volee/pull/146))

## [0.12.3] - 2026-11-11

volee v0.12.3

### Fixed

- **tui**: Say what the preview and the wall fold of a replay, and show every row full size ([#142](https://github.com/volee-org/volee/pull/142))

## [0.12.2] - 2026-11-11

volee v0.12.2

### Fixed

- **tui**: Keep the screen of an agent at rest up to date in the preview and on the wall ([#137](https://github.com/volee-org/volee/pull/137))
- **tui**: Show the screen of a pane and of a volee host as it is, row for row ([#138](https://github.com/volee-org/volee/pull/138))

### Documentation

- The replay of a background session is its screen, and what volee changes of it ([#136](https://github.com/volee-org/volee/pull/136))

## [0.12.1] - 2026-11-11

volee v0.12.1

### Fixed

- The preview and the wall show an agent's cursor and every row of its screen, as the full-screen view does ([#133](https://github.com/volee-org/volee/pull/133))

## [0.12.0] - 2026-11-11

volee v0.12.0

### Added

- With VOLEE_LOG the interface logs to a file, and says what becomes of each key in edit mode ([#131](https://github.com/volee-org/volee/pull/131))
- The wall shows every agent that runs, the preview is live, and the mouse reaches an opened agent ([#129](https://github.com/volee-org/volee/pull/129))

## [0.11.0] - 2026-11-10

volee v0.11.0

### Added

- Enter opens any agent where it runs, and the list shows what runs ([#127](https://github.com/volee-org/volee/pull/127))

## [0.10.0] - 2026-11-10

v0.10.0

### Added

- Edit mode types into an agent inside volee, whose full-screen view is live ([#124](https://github.com/volee-org/volee/pull/124))

## [0.9.1] - 2026-11-09

volee v0.9.1

### Fixed

- Pressing a on a background session adopts it and takes it over, and an untrusted repository asks for trust ([#121](https://github.com/volee-org/volee/pull/121))

## [0.9.0] - 2026-11-09

volee v0.9.0

### Added

- **tui**: **Breaking:** Add which-key popups, a Space leader, vim keys, a command palette and a theme picker; make every key configurable ([#118](https://github.com/volee-org/volee/pull/118))

## [0.8.1] - 2026-11-09

volee v0.8.1

### Fixed

- Adopted agents receive messages, stop and resume like launched ones, and a failed adoption says why ([#116](https://github.com/volee-org/volee/pull/116))

## [0.8.0] - 2026-11-09

volee v0.8.0

### Added

- **Breaking:** Run every agent in a volee host, with exact screens, Ctrl+Q take over, a wall of screens, adoption, resume after reboot and OpenCode agents ([#114](https://github.com/volee-org/volee/pull/114))

## [0.7.0] - 2026-11-08

volee v0.7.0

### Added

- **daemon**: Preview a background session from the pane that shows it ([#112](https://github.com/volee-org/volee/pull/112))

## [0.6.2] - 2026-11-08

volee v0.6.2

### Fixed

- **tui**: Let an independent session's name take the room of its role ([#110](https://github.com/volee-org/volee/pull/110))

### Documentation

- Say where an agent's screen comes from and what a replay can miss ([#109](https://github.com/volee-org/volee/pull/109))

## [0.6.1] - 2026-11-08

volee v0.6.1

### Fixed

- **tui**: Follow relative moves and saved cursors when sizing a preview ([#106](https://github.com/volee-org/volee/pull/106))
- **tui**: Break wrapped full-screen lines between words ([#107](https://github.com/volee-org/volee/pull/107))

### Documentation

- Add the 0.4 releases, 0.5 and 0.6 to the roadmap ([#105](https://github.com/volee-org/volee/pull/105))

## [0.6.0] - 2026-11-08

volee v0.6.0

### Added

- **tui**: Wrap long lines in the full-screen view of an agent ([#103](https://github.com/volee-org/volee/pull/103))

## [0.5.1] - 2026-11-08

volee v0.5.1

### Fixed

- **tui**: Replay wide Claude Code screens without garbling the preview ([#101](https://github.com/volee-org/volee/pull/101))

### Documentation

- Show the full-screen view in the demo recording ([#100](https://github.com/volee-org/volee/pull/100))

## [0.5.0] - 2026-11-08

volee v0.5.0

### Added

- **tui**: Show an agent screen full size ([#98](https://github.com/volee-org/volee/pull/98))

### Fixed

- **tui**: Let a launch go on when its dialog closes, and say how it went ([#97](https://github.com/volee-org/volee/pull/97))

## [0.4.1] - 2026-11-08

volee v0.4.1

### Fixed

- **daemon**: Fail a launch that can never start its session ([#93](https://github.com/volee-org/volee/pull/93))
- **tui**: Say that a session started outside volee reports no activity ([#95](https://github.com/volee-org/volee/pull/95))

### Documentation

- Add setup recipes and say what package-manager scripts change ([#94](https://github.com/volee-org/volee/pull/94))

## [0.4.0] - 2026-11-07

volee v0.4.0

### Added

- **mux**: Show and reach Claude Code sessions in tmux panes ([#87](https://github.com/volee-org/volee/pull/87))
- **daemon**: Show the setup log as the preview of an agent with no session yet ([#91](https://github.com/volee-org/volee/pull/91))

### Fixed

- **cli**: Align volee config check on the longest repository name ([#88](https://github.com/volee-org/volee/pull/88))
- **mux**: Say that no tmux server is running in volee daemon status ([#89](https://github.com/volee-org/volee/pull/89))

### Documentation

- Present setup commands and tuios and tmux panes in the README ([#90](https://github.com/volee-org/volee/pull/90))

## [0.3.0] - 2026-11-07

volee v0.3.0

### Added

- **cli**: Print shell completion scripts ([#78](https://github.com/volee-org/volee/pull/78))
- **tui**: Forget an agent from the interface ([#83](https://github.com/volee-org/volee/pull/83))
- **daemon**: Run setup commands in a new worktree before its agent starts ([#85](https://github.com/volee-org/volee/pull/85))

### Fixed

- **cli**: Say that gh is not checked yet in volee daemon status ([#81](https://github.com/volee-org/volee/pull/81))
- **mux**: Bring tuios panes forward on the server the daemon reads ([#82](https://github.com/volee-org/volee/pull/82))
- **daemon**: Say a failed launch's cause without a doubled period ([#84](https://github.com/volee-org/volee/pull/84))

### Documentation

- Mark 0.1 and 0.2 done in the roadmap and list what 0.3 brings ([#80](https://github.com/volee-org/volee/pull/80))

## [0.2.0] - 2026-11-07

volee v0.2.0

### Added

- **cli**: Let people forget an agent that no longer runs ([#60](https://github.com/volee-org/volee/pull/60))
- **mcp**: Let agents of other harnesses join volee ([#68](https://github.com/volee-org/volee/pull/68))
- **mux**: Show and reach Claude Code sessions in tuios panes ([#69](https://github.com/volee-org/volee/pull/69))
- **daemon**: Run a failed launch again without a git step ([#70](https://github.com/volee-org/volee/pull/70))

### Fixed

- **tui**: Agree the top bar counters with their number ([#67](https://github.com/volee-org/volee/pull/67))
- **tui**: Make the zoom keys work from the agents list ([#71](https://github.com/volee-org/volee/pull/71))
- **daemon**: Forget the panes of a multiplexer the daemon no longer uses ([#72](https://github.com/volee-org/volee/pull/72))
- **daemon**: Refuse a mission without Claude Code before recording it ([#73](https://github.com/volee-org/volee/pull/73))
- **tui**: Name direct threads from your side and say how to see a tuios pane ([#74](https://github.com/volee-org/volee/pull/74))

## [0.1.0] - 2026-11-07

volee v0.1.0

### Added

- **core**: Add the event-sourced domain model ([#2](https://github.com/volee-org/volee/pull/2))
- **store**: Add the SQLite event log and the hook spool ([#3](https://github.com/volee-org/volee/pull/3))
- **daemon**: Add the daemon, the protocol and the first commands ([#4](https://github.com/volee-org/volee/pull/4))
- **mcp**: Add the MCP server agents use to talk to each other ([#6](https://github.com/volee-org/volee/pull/6))
- **core**: Add the mission supervisor rules ([#9](https://github.com/volee-org/volee/pull/9))
- **config**: Add the configuration file and `volee config` ([#10](https://github.com/volee-org/volee/pull/10))
- **daemon**: Run missions and their supervisor ([#14](https://github.com/volee-org/volee/pull/14))
- **git**: Add repository, worktree and delivery queries ([#12](https://github.com/volee-org/volee/pull/12))
- **harness**: Add the Claude Code adapter ([#11](https://github.com/volee-org/volee/pull/11))
- **daemon**: Discover Claude Code sessions and read their hooks ([#16](https://github.com/volee-org/volee/pull/16))
- **tui**: Add the interface foundation and the hierarchy view ([#17](https://github.com/volee-org/volee/pull/17))
- **daemon**: Keep workspaces and delivery evidence fresh ([#18](https://github.com/volee-org/volee/pull/18))
- **daemon**: Launch agents in their own worktrees ([#19](https://github.com/volee-org/volee/pull/19))
- **daemon**: Resume agents whose session ended to deliver their messages ([#20](https://github.com/volee-org/volee/pull/20))
- **daemon**: Preview, diff, take over and stop agents ([#21](https://github.com/volee-org/volee/pull/21))
- **daemon**: Summarize threads with a model, when the person opts in ([#26](https://github.com/volee-org/volee/pull/26))
- **tui**: Open the interface on the daemon's agents ([#27](https://github.com/volee-org/volee/pull/27))
- **daemon**: Tidy delivered worktrees with their evidence ([#28](https://github.com/volee-org/volee/pull/28))
- **daemon**: List sessions often only while someone watches ([#32](https://github.com/volee-org/volee/pull/32))
- **tui**: Add the network, repositories and timeline views ([#33](https://github.com/volee-org/volee/pull/33))
- **daemon**: Let people turn off background fetches ([#46](https://github.com/volee-org/volee/pull/46))
- **daemon**: Let volee ls ask for a fresh listing of sessions ([#48](https://github.com/volee-org/volee/pull/48))
- **tui**: Add messages, your own tools and launch dialogs ([#39](https://github.com/volee-org/volee/pull/39))
- **daemon**: List sessions less often while nothing changes ([#50](https://github.com/volee-org/volee/pull/50))

### Fixed

- **cli**: Start the daemon without the caller's session identity ([#15](https://github.com/volee-org/volee/pull/15))
- **core**: Never mark an agent lost while it starts a new session ([#23](https://github.com/volee-org/volee/pull/23))
- **core**: Keep a delivered worker delivered while it works again ([#22](https://github.com/volee-org/volee/pull/22))
- **daemon**: Adopt the session of an agent being launched or resumed ([#25](https://github.com/volee-org/volee/pull/25))
- **daemon**: Never resume an agent the human stopped or whose mission ended ([#34](https://github.com/volee-org/volee/pull/34))
- **cli**: Strip control characters from agent text ([#36](https://github.com/volee-org/volee/pull/36))
- **daemon**: Cap the agents a mission launches and match its repositories by path ([#37](https://github.com/volee-org/volee/pull/37))
- **cli**: Print agent names safely in msg, stop, logs, diff and attach ([#40](https://github.com/volee-org/volee/pull/40))
- **daemon**: Replace only a stale socket, never another file ([#41](https://github.com/volee-org/volee/pull/41))
- **daemon**: Launch agents in manual permission mode by default ([#38](https://github.com/volee-org/volee/pull/38))
- **cli**: Print the agent's last screen in volee logs, not its raw output ([#43](https://github.com/volee-org/volee/pull/43))
- **git**: Match pull requests by their head commit and repository ([#42](https://github.com/volee-org/volee/pull/42))
- **daemon**: Tell a resumed agent that its volee tools work again ([#44](https://github.com/volee-org/volee/pull/44))
- **tui**: Keep the demo within the routing volee enforces ([#45](https://github.com/volee-org/volee/pull/45))
- **cli**: Keep bidirectional formatting characters out of agent text ([#49](https://github.com/volee-org/volee/pull/49))
- **daemon**: Say what a failed launch kept and how to launch again ([#51](https://github.com/volee-org/volee/pull/51))
- **daemon**: Refuse a configured repository that is only a folder in another ([#53](https://github.com/volee-org/volee/pull/53))
- **cli**: Show what a waiting agent waits for in volee ls ([#54](https://github.com/volee-org/volee/pull/54))
- **harness**: Require Claude Code 2.1.319, the version volee was measured on ([#55](https://github.com/volee-org/volee/pull/55))
- **daemon**: Accept only a branch name as a launch's base ([#57](https://github.com/volee-org/volee/pull/57))
- **tui**: Never launch on Enter from a multi-line field ([#58](https://github.com/volee-org/volee/pull/58))

### Documentation

- Add the brand assets and polish the README header ([#5](https://github.com/volee-org/volee/pull/5))
- Fix the architecture diagram and the mermaid theme ([#29](https://github.com/volee-org/volee/pull/29))
- Describe what 0.1.0 actually does ([#35](https://github.com/volee-org/volee/pull/35))
- Add a getting started guide ([#24](https://github.com/volee-org/volee/pull/24))
- Present volee 0.1 in the README and the introduction ([#47](https://github.com/volee-org/volee/pull/47))
- Mark the interface, messaging and views milestones done ([#52](https://github.com/volee-org/volee/pull/52))
- Start the daemon in the first step of the guide, and say what tidy removes ([#56](https://github.com/volee-org/volee/pull/56))

[0.34.0]: https://github.com/volee-org/volee/compare/v0.33.0...v0.34.0
[0.33.0]: https://github.com/volee-org/volee/compare/v0.32.0...v0.33.0
[0.32.0]: https://github.com/volee-org/volee/compare/v0.31.0...v0.32.0
[0.31.0]: https://github.com/volee-org/volee/compare/v0.30.0...v0.31.0
[0.30.0]: https://github.com/volee-org/volee/compare/v0.29.0...v0.30.0
[0.29.0]: https://github.com/volee-org/volee/compare/v0.28.0...v0.29.0
[0.28.0]: https://github.com/volee-org/volee/compare/v0.27.0...v0.28.0
[0.27.0]: https://github.com/volee-org/volee/compare/v0.26.0...v0.27.0
[0.26.0]: https://github.com/volee-org/volee/compare/v0.25.0...v0.26.0
[0.25.0]: https://github.com/volee-org/volee/compare/v0.24.3...v0.25.0
[0.24.3]: https://github.com/volee-org/volee/compare/v0.24.2...v0.24.3
[0.24.2]: https://github.com/volee-org/volee/compare/v0.24.1...v0.24.2
[0.24.1]: https://github.com/volee-org/volee/compare/v0.24.0...v0.24.1
[0.24.0]: https://github.com/volee-org/volee/compare/v0.23.1...v0.24.0
[0.23.1]: https://github.com/volee-org/volee/compare/v0.23.0...v0.23.1
[0.23.0]: https://github.com/volee-org/volee/compare/v0.22.0...v0.23.0
[0.22.0]: https://github.com/volee-org/volee/compare/v0.21.0...v0.22.0
[0.21.0]: https://github.com/volee-org/volee/compare/v0.20.1...v0.21.0
[0.20.1]: https://github.com/volee-org/volee/compare/v0.20.0...v0.20.1
[0.20.0]: https://github.com/volee-org/volee/compare/v0.19.1...v0.20.0
[0.19.1]: https://github.com/volee-org/volee/compare/v0.19.0...v0.19.1
[0.19.0]: https://github.com/volee-org/volee/compare/v0.18.0...v0.19.0
[0.18.0]: https://github.com/volee-org/volee/compare/v0.17.2...v0.18.0
[0.17.2]: https://github.com/volee-org/volee/compare/v0.17.1...v0.17.2
[0.17.1]: https://github.com/volee-org/volee/compare/v0.17.0...v0.17.1
[0.17.0]: https://github.com/volee-org/volee/compare/v0.16.0...v0.17.0
[0.16.0]: https://github.com/volee-org/volee/compare/v0.15.0...v0.16.0
[0.15.0]: https://github.com/volee-org/volee/compare/v0.14.1...v0.15.0
[0.14.1]: https://github.com/volee-org/volee/compare/v0.14.0...v0.14.1
[0.14.0]: https://github.com/volee-org/volee/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/volee-org/volee/compare/v0.12.3...v0.13.0
[0.12.3]: https://github.com/volee-org/volee/compare/v0.12.2...v0.12.3
[0.12.2]: https://github.com/volee-org/volee/compare/v0.12.1...v0.12.2
[0.12.1]: https://github.com/volee-org/volee/compare/v0.12.0...v0.12.1
[0.12.0]: https://github.com/volee-org/volee/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/volee-org/volee/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/volee-org/volee/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/volee-org/volee/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/volee-org/volee/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/volee-org/volee/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/volee-org/volee/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/volee-org/volee/compare/v0.6.2...v0.7.0
[0.6.2]: https://github.com/volee-org/volee/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/volee-org/volee/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/volee-org/volee/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/volee-org/volee/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/volee-org/volee/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/volee-org/volee/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/volee-org/volee/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/volee-org/volee/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/volee-org/volee/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/volee-org/volee/releases/tag/v0.1.0
